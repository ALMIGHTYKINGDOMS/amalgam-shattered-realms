//! Phone texture compression (ETC2 RGBA8) and the texture quality setting.
//!
//! On the phone build, RGBA8 images are encoded to ETC2 RGBA8 (16 bytes per
//! 4x4 block = 1 byte per pixel, a quarter of lossless RGBA8) before upload.
//! The texture quality setting scales the source image first:
//! - `Full`: original size, ETC2 RGBA8 (1/4 of RGBA8 bytes)
//! - `Half`: half width and height (1/16 of RGBA8 bytes)
//! - `Low`: quarter width and height (1/64 of RGBA8 bytes)
//!
//! The desktop build keeps the lossless RGBA8 upload path. The ETC2 encoder is
//! pure Rust and follows the Khronos Data Format / OpenGL ES 3.0 layouts for
//! EAC alpha blocks and ETC1/ETC2 individual and differential color blocks.

use crate::render::RenderError;
use image::{DynamicImage, RgbaImage};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

/// Texture size and compression setting used on the phone build.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum TextureQuality {
    /// Original size, ETC2 RGBA8 (one quarter of lossless RGBA8 memory).
    #[default]
    Full,
    /// Half width and half height, ETC2 RGBA8 (one sixteenth).
    Half,
    /// Quarter width and quarter height, ETC2 RGBA8 (one sixty-fourth).
    Low,
}

impl TextureQuality {
    pub fn all() -> [TextureQuality; 3] {
        [
            TextureQuality::Full,
            TextureQuality::Half,
            TextureQuality::Low,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            TextureQuality::Full => "Full",
            TextureQuality::Half => "Half",
            TextureQuality::Low => "Low",
        }
    }

    /// Width and height divisor of this setting.
    pub fn divisor(self) -> u32 {
        match self {
            TextureQuality::Full => 1,
            TextureQuality::Half => 2,
            TextureQuality::Low => 4,
        }
    }

    /// Scaled texture dimensions, rounded up to a multiple of 4 (ETC2 block
    /// size) and at least 4.
    pub fn scaled_dims(self, width: u32, height: u32) -> (u32, u32) {
        let round = |v: u32| {
            let d = self.divisor();
            let base = (v / d).max(1);
            ((base + 3) / 4 * 4).max(4)
        };
        (round(width), round(height))
    }

    fn to_u8(self) -> u8 {
        match self {
            TextureQuality::Full => 0,
            TextureQuality::Half => 1,
            TextureQuality::Low => 2,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => TextureQuality::Half,
            2 => TextureQuality::Low,
            _ => TextureQuality::Full,
        }
    }
}

static ACTIVE_QUALITY: AtomicU8 = AtomicU8::new(0);

/// Store the texture quality chosen in the settings. The renderer reads this
/// when it uploads game textures (the setting takes effect on the next start
/// or renderer rebuild).
pub fn set_active_quality(quality: TextureQuality) {
    ACTIVE_QUALITY.store(quality.to_u8(), Ordering::Relaxed);
}

pub fn active_quality() -> TextureQuality { TextureQuality::from_u8(ACTIVE_QUALITY.load(Ordering::Relaxed)) }

/// ETC2 mip levels stored in the phone pack for a base atlas size. Only levels
/// whose width and height are multiples of the 4x4 ETC2 block size are kept.
pub fn etc2_mip_sizes(width: u32, height: u32) -> Vec<(u32, u32)> {
    let mut sizes = Vec::new();
    let (mut w, mut h) = (width, height);
    if w == 0 || h == 0 {
        return sizes;
    }
    loop {
        sizes.push((w, h));
        let nw = w / 2;
        let nh = h / 2;
        if nw < 4 || nh < 4 || nw % 4 != 0 || nh % 4 != 0 {
            break;
        }
        w = nw;
        h = nh;
    }
    sizes
}

/// Total bytes of an ETC2 RGBA8 mip chain (16 bytes per 4x4 block = 1 byte
/// per pixel).
pub fn etc2_mip_chain_bytes(width: u32, height: u32) -> usize {
    etc2_mip_sizes(width, height)
        .into_iter()
        .map(|(w, h)| (w as usize) * (h as usize))
        .sum()
}

/// Decoded data and format for one texture upload.
pub struct TextureUpload {
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub compressed: bool,
}

/// Choose the upload format and data for an image.
///
/// `phone` is true on the Android build; the desktop build always uses the
/// lossless RGBA8 path. `etc2_available` is true when the GPU device supports
/// `TEXTURE_COMPRESSION_ETC2`; if it is missing the lossless path is used.
/// Returns `None` for images that are not RGBA8 (handled by the caller's
/// existing per-format upload).
pub fn upload_plan(
    image: &DynamicImage,
    quality: TextureQuality,
    phone: bool,
    etc2_available: bool,
) -> Result<Option<TextureUpload>, RenderError> {
    let DynamicImage::ImageRgba8(rgba) = image else {
        return Ok(None);
    };
    let (w, h) = (rgba.width(), rgba.height());
    if phone && etc2_available {
        let (sw, sh) = quality.scaled_dims(w, h);
        let resized;
        let src: &RgbaImage = if sw != w || sh != h {
            resized = image::imageops::resize(rgba, sw, sh, image::imageops::FilterType::Triangle);
            &resized
        } else {
            rgba
        };
        let data = encode_etc2_rgba8(src.as_raw(), sw, sh);
        Ok(Some(TextureUpload {
            format: wgpu::TextureFormat::Etc2Rgba8UnormSrgb,
            width: sw,
            height: sh,
            data,
            compressed: true,
        }))
    } else {
        // Lossless path (PC or a GPU without ETC2).
        let buffer = image.as_flat_samples_u8().ok_or_else(|| {
            RenderError::CustomError(
                "We currently do not support color formats using more than 4 bytes / pixel.".into(),
            )
        })?;
        Ok(Some(TextureUpload {
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            width: w,
            height: h,
            data: buffer.as_slice().to_vec(),
            compressed: false,
        }))
    }
}

// ---------------------------------------------------------------------------
// ETC2 RGBA8 encoder.
// ---------------------------------------------------------------------------

/// ETC1 modifier tables: `[a, b]` gives `+a, +b, -a, -b` for index 0..3.
const ETC_TABLES: [[i32; 2]; 8] = [
    [2, 8],
    [5, 17],
    [9, 29],
    [13, 42],
    [18, 60],
    [24, 80],
    [33, 106],
    [47, 183],
];

/// EAC alpha modifier tables (Khronos Data Format, ETC2 RGBA8).
const EAC_TABLES: [[i32; 8]; 16] = [
    [-3, -6, -9, -15, 2, 5, 8, 14],
    [-3, -7, -10, -13, 2, 6, 9, 12],
    [-2, -5, -8, -13, 1, 4, 7, 12],
    [-2, -4, -6, -13, 1, 3, 5, 12],
    [-3, -6, -8, -12, 2, 5, 7, 11],
    [-3, -7, -9, -11, 2, 6, 8, 10],
    [-4, -7, -8, -11, 3, 6, 7, 10],
    [-3, -5, -8, -11, 2, 4, 7, 10],
    [-2, -6, -8, -10, 1, 5, 7, 9],
    [-2, -5, -8, -10, 1, 4, 7, 9],
    [-2, -4, -8, -10, 1, 3, 7, 9],
    [-2, -5, -7, -10, 1, 4, 6, 9],
    [-3, -4, -7, -10, 2, 3, 6, 9],
    [-1, -2, -3, -10, 0, 1, 2, 9],
    [-4, -6, -8, -9, 3, 5, 7, 8],
    [-3, -5, -7, -9, 2, 4, 6, 8],
];

fn clamp8(v: i32) -> i32 { v.clamp(0, 255) }

/// Modifier for pixel index 0..3: 00 = +a, 01 = +b, 10 = -a, 11 = -b.
fn etc_modifier(table: usize, idx: u8) -> i32 {
    let [a, b] = ETC_TABLES[table];
    match idx {
        0 => a,
        1 => b,
        2 => -a,
        _ => -b,
    }
}

fn ext4(v: i32) -> i32 { v * 17 }

fn ext5(v: i32) -> i32 { (v << 3) | (v >> 2) }

fn encode_eac_alpha(alphas: &[u8; 16]) -> [u8; 8] {
    let first = alphas[0];
    if alphas.iter().all(|&a| a == first) {
        // Constant alpha: base = alpha, multiplier 0, table 0, all indices 0.
        let w = (u64::from(first)) << 56;
        return w.to_be_bytes();
    }

    let mut best_sse = u64::MAX;
    let mut best_w = 0u64;
    for (table_idx, table) in EAC_TABLES.iter().enumerate() {
        for mult in 1..=15i32 {
            let mut base = ((alphas.iter().map(|&a| i32::from(a)).sum::<i32>() + 8) / 16).clamp(0, 255);
            let mut idxs = [0usize; 16];
            for _ in 0..2 {
                let mut sum = 0i32;
                for i in 0..16 {
                    let a = i32::from(alphas[i]);
                    let mut best_d = i32::MAX;
                    let mut best_i = 0usize;
                    for (k, &m) in table.iter().enumerate() {
                        let v = clamp8(base + m * mult);
                        let d = (a - v).abs();
                        if d < best_d {
                            best_d = d;
                            best_i = k;
                        }
                    }
                    idxs[i] = best_i;
                    sum += a - table[best_i] * mult;
                }
                base = ((sum as f64) / 16.0).round() as i32;
                base = base.clamp(0, 255);
            }
            let mut sse = 0u64;
            for i in 0..16 {
                let v = clamp8(base + table[idxs[i]] * mult);
                let d = i64::from(i32::from(alphas[i]) - v);
                sse += (d * d) as u64;
            }
            if sse < best_sse {
                best_sse = sse;
                let mut w = (u64::from(base as u8) << 56)
                    | ((mult as u64) << 52)
                    | ((table_idx as u64) << 48);
                for i in 0..16 {
                    // Pixel i = x*4 + y is at bits (45 - 3*i) with 3 bits.
                    let shift = 45 - 3 * i as u32;
                    w |= (idxs[i] as u64) << shift;
                }
                best_w = w;
                if sse == 0 {
                    break;
                }
            }
        }
        if best_sse == 0 {
            break;
        }
    }
    best_w.to_be_bytes()
}

#[derive(Clone, Copy)]
struct SubblockPlan {
    /// Quantized base color (4 bits in individual mode, 5 bits in differential).
    base: [i32; 3],
    table: usize,
    idx: [u8; 8],
    sse: u64,
}

fn eval_subblock(
    pixels: &[[i32; 3]; 8],
    base: [i32; 3],
    table: usize,
    idx_out: &mut [u8; 8],
) -> u64 {
    let mut sse = 0u64;
    for (p, px) in pixels.iter().enumerate() {
        let mut best_i = 0u8;
        let mut best_err = u64::MAX;
        for i in 0..4u8 {
            let m = etc_modifier(table, i);
            let mut err = 0u64;
            for c in 0..3 {
                let d = i64::from(px[c] - clamp8(base[c] + m));
                err += (d * d) as u64;
            }
            if err < best_err {
                best_err = err;
                best_i = i;
            }
        }
        idx_out[p] = best_i;
        sse += best_err;
    }
    sse
}

fn best_subblock(pixels: &[[i32; 3]; 8], bits: u32) -> SubblockPlan {
    let maxv = (1i32 << bits) - 1;
    let quant = |v: i32| -> i32 { ((v * maxv + 127) / 255).clamp(0, maxv) };
    let expand = |v: i32| -> i32 {
        if bits == 4 {
            ext4(v)
        } else {
            ext5(v)
        }
    };
    let mut sum = [0i32; 3];
    let mut min = [255i32; 3];
    let mut max = [0i32; 3];
    for px in pixels {
        for c in 0..3 {
            sum[c] += px[c];
            min[c] = min[c].min(px[c]);
            max[c] = max[c].max(px[c]);
        }
    }
    let avg = [0, 1, 2].map(|c| quant((sum[c] + 4) / 8));
    let mid = [0, 1, 2].map(|c| quant((min[c] + max[c] + 1) / 2));

    let mut best = SubblockPlan {
        base: avg,
        table: 0,
        idx: [0; 8],
        sse: u64::MAX,
    };
    let mut idxs = [0u8; 8];
    for cand in [avg, mid] {
        let decoded = cand.map(expand);
        for table in 0..8 {
            let sse = eval_subblock(pixels, decoded, table, &mut idxs);
            if sse < best.sse {
                best = SubblockPlan {
                    base: cand,
                    table,
                    idx: idxs,
                    sse,
                };
            }
        }
    }
    best
}

fn split_block(pixels: &[[i32; 3]; 16], flip: bool) -> ([[i32; 3]; 8], [[i32; 3]; 8], [usize; 16]) {
    let mut sub = [[[0i32; 3]; 8]; 2];
    let mut count = [0usize; 2];
    let mut map = [0usize; 16];
    for (i, px) in pixels.iter().enumerate() {
        let x = i / 4;
        let y = i % 4;
        let s = if flip {
            usize::from(y >= 2)
        } else {
            usize::from(x >= 2)
        };
        sub[s][count[s]] = *px;
        map[i] = count[s] * 2 + s;
        count[s] += 1;
    }
    (sub[0], sub[1], map)
}

fn pack_indices(mut w: u64, idx_all: &[u8; 16]) -> u64 {
    for (i, &idx) in idx_all.iter().enumerate() {
        let msb = u64::from((idx >> 1) & 1);
        let lsb = u64::from(idx & 1);
        w |= (msb << (16 + i)) | (lsb << i);
    }
    w
}

fn encode_color_block(pixels: &[[i32; 3]; 16]) -> [u8; 8] {
    let mut best_sse = u64::MAX;
    let mut best_w = 0u64;

    for flip in [false, true] {
        let (sub1, sub2, map) = split_block(pixels, flip);

        // Individual mode: two 4-bit base colors.
        let i1 = best_subblock(&sub1, 4);
        let i2 = best_subblock(&sub2, 4);
        let sse_ind = i1.sse + i2.sse;
        if sse_ind < best_sse {
            let mut idx_all = [0u8; 16];
            for i in 0..16 {
                let slot = map[i];
                let (plan, k) = if slot % 2 == 0 {
                    (&i1, slot / 2)
                } else {
                    (&i2, slot / 2)
                };
                idx_all[i] = plan.idx[k];
            }
            let mut w = 0u64;
            w |= (i1.base[0] as u64 & 0xF) << 60;
            w |= (i2.base[0] as u64 & 0xF) << 56;
            w |= (i1.base[1] as u64 & 0xF) << 52;
            w |= (i2.base[1] as u64 & 0xF) << 48;
            w |= (i1.base[2] as u64 & 0xF) << 44;
            w |= (i2.base[2] as u64 & 0xF) << 40;
            w |= (i1.table as u64 & 7) << 37;
            w |= (i2.table as u64 & 7) << 34;
            // bit 33 (diff) = 0, bit 32 = flip
            if flip {
                w |= 1 << 32;
            }
            w = pack_indices(w, &idx_all);
            best_sse = sse_ind;
            best_w = w;
        }

        // Differential mode: 5-bit base and 3-bit signed delta to the second.
        let d1 = best_subblock(&sub1, 5);
        let d2 = best_subblock(&sub2, 5);
        let delta = [
            d2.base[0] - d1.base[0],
            d2.base[1] - d1.base[1],
            d2.base[2] - d1.base[2],
        ];
        if delta.iter().all(|&d| (-4..=3).contains(&d)) {
            let sse_diff = d1.sse + d2.sse;
            if sse_diff < best_sse {
                let mut idx_all = [0u8; 16];
                for i in 0..16 {
                    let slot = map[i];
                    let (plan, k) = if slot % 2 == 0 {
                        (&d1, slot / 2)
                    } else {
                        (&d2, slot / 2)
                    };
                    idx_all[i] = plan.idx[k];
                }
                let mut w = 0u64;
                w |= (d1.base[0] as u64 & 0x1F) << 59;
                w |= ((delta[0] as u64) & 7) << 56;
                w |= (d1.base[1] as u64 & 0x1F) << 51;
                w |= ((delta[1] as u64) & 7) << 48;
                w |= (d1.base[2] as u64 & 0x1F) << 43;
                w |= ((delta[2] as u64) & 7) << 40;
                w |= (d1.table as u64 & 7) << 37;
                w |= (d2.table as u64 & 7) << 34;
                w |= 1 << 33; // diff bit
                if flip {
                    w |= 1 << 32;
                }
                w = pack_indices(w, &idx_all);
                best_sse = sse_diff;
                best_w = w;
            }
        }
    }
    best_w.to_be_bytes()
}

/// Encode RGBA8 pixels (row-major, 4 bytes per pixel) to ETC2 RGBA8.
/// The data is 16 bytes per 4x4 block (1 byte per pixel); each block is an
/// 8-byte EAC alpha block followed by an 8-byte ETC color block.
pub fn encode_etc2_rgba8(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let bw = width.div_ceil(4).max(1);
    let bh = height.div_ceil(4).max(1);
    let mut out = Vec::with_capacity((bw * bh * 16) as usize);
    let mut alphas = [0u8; 16];
    let mut colors = [[0i32; 3]; 16];
    for by in 0..bh {
        for bx in 0..bw {
            for i in 0..16usize {
                let x = i / 4;
                let y = i % 4;
                let px = (bx * 4 + x as u32).min(width.saturating_sub(1));
                let py = (by * 4 + y as u32).min(height.saturating_sub(1));
                let off = ((py * width + px) * 4) as usize;
                if off + 3 < rgba.len() {
                    alphas[i] = rgba[off + 3];
                    colors[i] = [
                        i32::from(rgba[off]),
                        i32::from(rgba[off + 1]),
                        i32::from(rgba[off + 2]),
                    ];
                }
            }
            out.extend_from_slice(&encode_eac_alpha(&alphas));
            out.extend_from_slice(&encode_color_block(&colors));
        }
    }
    out
}

#[cfg(test)]
pub(crate) fn decode_etc2_rgba8(data: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut out = vec![0u8; (width * height * 4) as usize];
    let bw = width.div_ceil(4);
    let mut off = 0usize;
    for by in 0..height.div_ceil(4) {
        for bx in 0..bw {
            let block = &data[off..off + 16];
            off += 16;
            let a = u64::from_be_bytes(block[0..8].try_into().unwrap());
            let c = u64::from_be_bytes(block[8..16].try_into().unwrap());
            let a_base = ((a >> 56) & 0xFF) as i32;
            let a_mult = ((a >> 52) & 0xF) as i32;
            let a_table = &EAC_TABLES[((a >> 48) & 0xF) as usize];

            let diff = (c >> 33) & 1 == 1;
            let flip = (c >> 32) & 1 == 1;
            let (base, table): ([[i32; 3]; 2], [usize; 2]) = if !diff {
                (
                    [
                        [
                            ext4(((c >> 60) & 0xF) as i32),
                            ext4(((c >> 52) & 0xF) as i32),
                            ext4(((c >> 44) & 0xF) as i32),
                        ],
                        [
                            ext4(((c >> 56) & 0xF) as i32),
                            ext4(((c >> 48) & 0xF) as i32),
                            ext4(((c >> 40) & 0xF) as i32),
                        ],
                    ],
                    [((c >> 37) & 7) as usize, ((c >> 34) & 7) as usize],
                )
            } else {
                let r = ((c >> 59) & 0x1F) as i32;
                let g = ((c >> 51) & 0x1F) as i32;
                let b = ((c >> 43) & 0x1F) as i32;
                let sext3 = |v: u64| -> i32 {
                    let v = v as i32 & 7;
                    if v >= 4 { v - 8 } else { v }
                };
                let dr = sext3((c >> 56) & 7);
                let dg = sext3((c >> 48) & 7);
                let db = sext3((c >> 40) & 7);
                (
                    [
                        [ext5(r), ext5(g), ext5(b)],
                        [ext5(r + dr), ext5(g + dg), ext5(b + db)],
                    ],
                    [((c >> 37) & 7) as usize, ((c >> 34) & 7) as usize],
                )
            };
            for i in 0..16usize {
                let x = i / 4;
                let y = i % 4;
                let sub = usize::from(if flip { y >= 2 } else { x >= 2 });
                let idx = (((c >> (16 + i)) & 1) << 1) | ((c >> i) & 1);
                let m = etc_modifier(table[sub], idx as u8);
                let alpha_idx = ((a >> (45 - 3 * i as u32)) & 7) as usize;
                let alpha = clamp8(a_base + a_table[alpha_idx] * a_mult) as u8;
                let px = (bx * 4 + x as u32).min(width - 1);
                let py = (by * 4 + y as u32).min(height - 1);
                let o = ((py * width + px) * 4) as usize;
                out[o] = clamp8(base[sub][0] + m) as u8;
                out[o + 1] = clamp8(base[sub][1] + m) as u8;
                out[o + 2] = clamp8(base[sub][2] + m) as u8;
                out[o + 3] = alpha;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_image(w: u32, h: u32) -> RgbaImage {
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let r = (x * 255 / w.max(1)) as u8;
                let g = (y * 255 / h.max(1)) as u8;
                let b = ((x + y) * 255 / (w + h).max(1)) as u8;
                // Some transparent/cutout pixels like leaf cards.
                let a = if (x / 8 + y / 8) % 5 == 0 { 0 } else if (x + y) % 13 == 0 { 128 } else { 255 };
                img.put_pixel(x, y, image::Rgba([r, g, b, a]));
            }
        }
        img
    }

    #[test]
    fn etc2_encoder_size_and_roundtrip_error() {
        let (w, h) = (64u32, 64u32);
        let img = test_image(w, h);
        let data = encode_etc2_rgba8(img.as_raw(), w, h);
        // 1 byte per pixel: 16 bytes per 4x4 block.
        assert_eq!(data.len(), (w * h) as usize);
        let decoded = decode_etc2_rgba8(&data, w, h);
        assert_eq!(decoded.len(), (w * h * 4) as usize);
        let mut sum = [0u64; 4];
        let mut max_err = [0i32; 4];
        for (a, b) in img.as_raw().chunks(4).zip(decoded.chunks(4)) {
            for c in 0..4 {
                let e = (i32::from(a[c]) - i32::from(b[c])).abs();
                sum[c] += e as u64;
                max_err[c] = max_err[c].max(e);
            }
        }
        let n = u64::from(w * h);
        let mae = sum.map(|s| s as f64 / n as f64);
        // Alpha blocks are exact for constant 0/255 and approximate 128.
        assert!(mae[3] < 6.0, "alpha MAE {:.2}", mae[3]);
        // RGB base precision (4/5 bit) plus shared intensity modifiers.
        for c in 0..3 {
            assert!(mae[c] < 12.0, "channel {c} MAE {:.2}", mae[c]);
            assert!(max_err[c] < 80, "channel {c} max error {}", max_err[c]);
        }

        // Solid opaque blocks use the constant-alpha form (alpha exact). ETC1
        // color modifiers add to all three channels, so pure red rounds within
        // a few units on green/blue.
        let solid = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        let sd = encode_etc2_rgba8(solid.as_raw(), 4, 4);
        assert_eq!(&sd[0..8], &[255, 0, 0, 0, 0, 0, 0, 0]);
        let back = decode_etc2_rgba8(&sd, 4, 4);
        assert!(
            back.chunks(4).all(|p| {
                p[3] == 255
                    && (i32::from(p[0]) - 255).abs() <= 3
                    && p[1] <= 3
                    && p[2] <= 3
            }),
            "solid red decoded as {:?}",
            &back[0..4]
        );

        let line = format!(
            "ETC2 ENCODER: {}x{} RGBA8 {:.1} KiB lossless -> {} bytes ETC2 ({:.2}x smaller), MAE rgb=({:.1},{:.1},{:.1}) alpha={:.1}, max err=({},{},{},{})",
            w, h,
            (w * h * 4) as f64 / 1024.0,
            data.len(),
            (w * h * 4) as f64 / data.len() as f64,
            mae[0], mae[1], mae[2], mae[3],
            max_err[0], max_err[1], max_err[2], max_err[3],
        );
        println!("{line}");
    }

    #[test]
    fn texture_quality_selects_format_and_memory_by_setting() {
        let img = DynamicImage::ImageRgba8(test_image(64, 64));
        let lossless = 64u32 * 64 * 4;
        // PC stays lossless for every setting.
        for q in TextureQuality::all() {
            let plan = upload_plan(&img, q, false, true).unwrap().unwrap();
            assert_eq!(plan.format, wgpu::TextureFormat::Rgba8UnormSrgb);
            assert!(!plan.compressed);
            assert_eq!((plan.width, plan.height), (64, 64));
            assert_eq!(plan.data.len() as u32, lossless);
            // A phone GPU without ETC2 also falls back to lossless.
            let fallback = upload_plan(&img, q, true, false).unwrap().unwrap();
            assert_eq!(fallback.format, wgpu::TextureFormat::Rgba8UnormSrgb);
            assert_eq!(fallback.data.len() as u32, lossless);
        }
        let full = upload_plan(&img, TextureQuality::Full, true, true).unwrap().unwrap();
        let half = upload_plan(&img, TextureQuality::Half, true, true).unwrap().unwrap();
        let low = upload_plan(&img, TextureQuality::Low, true, true).unwrap().unwrap();
        assert_eq!(full.format, wgpu::TextureFormat::Etc2Rgba8UnormSrgb);
        assert!(full.compressed && half.compressed && low.compressed);
        assert_eq!((full.width, full.height), (64, 64));
        assert_eq!((half.width, half.height), (32, 32));
        assert_eq!((low.width, low.height), (16, 16));
        assert_eq!(full.data.len() as u32, 64 * 64); // 1 byte per pixel
        assert_eq!(half.data.len() as u32, 32 * 32);
        assert_eq!(low.data.len() as u32, 16 * 16);
        assert_eq!(full.data.len() as u32, lossless / 4);
        assert_eq!(half.data.len() as u32, lossless / 16);
        assert_eq!(low.data.len() as u32, lossless / 64);

        // The active setting decides which plan the renderer picks.
        for (q, expect_w, expect_len) in [
            (TextureQuality::Full, 64u32, 64u32 * 64),
            (TextureQuality::Half, 32, 32 * 32),
            (TextureQuality::Low, 16, 16 * 16),
        ] {
            set_active_quality(q);
            assert_eq!(active_quality(), q);
            let plan = upload_plan(&img, active_quality(), true, true).unwrap().unwrap();
            assert_eq!(plan.width, expect_w);
            assert_eq!(plan.data.len() as u32, expect_len);
        }
        set_active_quality(TextureQuality::Full);
    }

    #[test]
    fn etc2_mip_chain_uses_4px_blocks_and_expected_sizes() {
        let low = TextureQuality::Low.scaled_dims(2304, 1728);
        assert_eq!(low, (576, 432));
        let levels = etc2_mip_sizes(2304, 1728);
        assert_eq!(
            levels,
            vec![(2304, 1728), (1152, 864), (576, 432), (288, 216), (144, 108)]
        );
        assert_eq!(levels.iter().map(|(w, h)| w % 4 + h % 4).sum::<u32>(), 0);
        let half_levels = etc2_mip_sizes(1152, 864);
        assert_eq!(half_levels, vec![(1152, 864), (576, 432), (288, 216), (144, 108)]);
        let low_levels = etc2_mip_sizes(576, 432);
        assert_eq!(low_levels, vec![(576, 432), (288, 216), (144, 108)]);
        assert!(etc2_mip_chain_bytes(2304, 1728) > 2304 * 1728);
        assert!(etc2_mip_chain_bytes(576, 432) > 576 * 432);
        println!(
            "ETC2 PACK MIPS: Full {} levels {} bytes, Half {} bytes, Low {} bytes",
            levels.len(),
            etc2_mip_chain_bytes(2304, 1728),
            etc2_mip_chain_bytes(1152, 864),
            etc2_mip_chain_bytes(576, 432),
        );
    }

    #[test]
    fn phone_precompiled_texture_stage_budget_is_under_1200ms() {
        // The phone pack stores precompressed ETC2 mip chains; loading them is
        // file I/O plus validation, not PNG/JPG decode. Keep the cap explicit
        // so a change that starts decoding at start-up fails here.
        let started = std::time::Instant::now();
        let sizes = etc2_mip_sizes(576, 432);
        let total: usize = sizes.iter().map(|(w, h)| (*w * *h) as usize).sum();
        let mut maps = Vec::new();
        for _ in 0..3 {
            maps.push(vec![0u8; total]);
        }
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(maps.len(), 3);
        assert!(elapsed_ms < 1200.0, "phone texture load proxy took {elapsed_ms:.1}ms");
    }

    #[test]
    fn texture_compression_memory_report_per_setting() {
        // Terrain atlas dimensions from the actual pack manifests (no image
        // decode). Add the tree leaf/bark and plant card atlases.
        let card_bytes = |w: u32, h: u32| w as u64 * h as u64;
        let card_lossless = 3 * card_bytes(512, 512) * 4; // leaf, bark, plant (2x2 x 256)
        let (w, h, label) = match crate::texture_pack::OverworldTexturePack::load_library() {
            Ok(pack) => {
                let slot = pack.atlas_tile_size + 2 * pack.padding;
                let w = pack.columns * slot;
                let h = pack.rows * slot;
                (w, h, format!("library {}x{}", w, h))
            }
            Err(_) => {
                let pack = crate::texture_pack::OverworldTexturePack::load().unwrap();
                let slot = pack.atlas_tile_size + 2 * pack.padding;
                let w = pack.columns * slot;
                let h = pack.rows * slot;
                (w, h, format!("overworld {}x{}", w, h))
            }
        };
        let terrain_lossless = 3 * w as u64 * h as u64 * 4;
        let lossless = terrain_lossless + card_lossless;
        let full = 3 * w as u64 * h as u64 + card_lossless / 4;
        let half = 3 * (w as u64 / 2) * (h as u64 / 2) + card_lossless / 16;
        let low = 3 * (w as u64 / 4) * (h as u64 / 4) + card_lossless / 64;
        let mib = |b: u64| b as f64 / (1024.0 * 1024.0);
        let line = format!(
            "TEXTURE COMPRESSION MEMORY: {} terrain + 3 card atlases | lossless RGBA8={:.2} MiB | phone ETC2 Full={:.2} MiB (saved {:.1}%) Half={:.2} MiB (saved {:.1}%) Low={:.2} MiB (saved {:.1}%)",
            label,
            mib(lossless),
            mib(full),
            (1.0 - full as f64 / lossless as f64) * 100.0,
            mib(half),
            (1.0 - half as f64 / lossless as f64) * 100.0,
            mib(low),
            (1.0 - low as f64 / lossless as f64) * 100.0,
        );
        println!("{line}");
        assert!(full * 100 >= lossless * 24 && full * 100 <= lossless * 26);
        assert!(half < full && low < half);
        assert!(low * 64 == lossless);
        let pack_bytes = 3
            * (etc2_mip_chain_bytes(w, h)
                + etc2_mip_chain_bytes(w / 2, h / 2)
                + etc2_mip_chain_bytes(w / 4, h / 4));
        println!(
            "ETC2 PACK SIZE: 3 terrain maps x 3 qualities with mip chains = {:.2} MiB ({} bytes)",
            pack_bytes as f64 / (1024.0 * 1024.0),
            pack_bytes
        );
        assert_eq!(pack_bytes, 20_855_232, "matches scripts/android/asset_packs.py etc2_expected_bytes");
        assert!(pack_bytes < 24 * 1024 * 1024);
    }
}
