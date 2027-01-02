use super::RenderError;
use image::DynamicImage;
use wgpu::Extent3d;

/// Represents an image that has been uploaded to the GPU.
pub struct Texture {
    pub tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    size: Extent3d,
    /// TODO: consider making Texture generic over the format
    format: wgpu::TextureFormat,
}

impl Texture {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &DynamicImage,
        filter_method: Option<wgpu::FilterMode>,
        address_mode: Option<wgpu::AddressMode>,
    ) -> Result<Self, RenderError> {
        // Phone build: encode RGBA8 textures as ETC2 at the selected texture
        // quality (1/4, 1/16 or 1/64 of lossless RGBA8 memory). If the GPU has
        // no ETC2 feature, use the lossless path below.
        #[cfg(target_os = "android")]
        if matches!(image, DynamicImage::ImageRgba8(_))
            && device
                .features()
                .contains(wgpu::Features::TEXTURE_COMPRESSION_ETC2)
        {
            let quality = crate::render::texture_compress::active_quality();
            if let Some(plan) =
                crate::render::texture_compress::upload_plan(image, quality, true, true)?
            {
                let lossless = u64::from(image.width()) * u64::from(image.height()) * 4;
                return Ok(Self::new_from_upload(
                    device,
                    queue,
                    plan,
                    filter_method,
                    address_mode,
                    lossless,
                ));
            }
        }

        let format = match image {
            DynamicImage::ImageLuma8(_) => wgpu::TextureFormat::R8Unorm,
            DynamicImage::ImageLumaA8(_) => panic!("ImageLuma8 unsupported"),
            DynamicImage::ImageRgb8(_) => panic!("ImageRgb8 unsupported"),
            DynamicImage::ImageRgba8(_) => wgpu::TextureFormat::Rgba8UnormSrgb,
            DynamicImage::ImageLuma16(_) => panic!("ImageLuma16 unsupported"),
            DynamicImage::ImageLumaA16(_) => panic!("ImageLumaA16 unsupported"),
            DynamicImage::ImageRgb16(_) => panic!("ImageRgb16 unsupported"),
            DynamicImage::ImageRgba16(_) => panic!("ImageRgba16 unsupported"),
            _ => panic!("unsupported format"),
        };

        // TODO: Actually handle images that aren't in rgba format properly.
        let buffer = image.as_flat_samples_u8().ok_or_else(|| {
            RenderError::CustomError(
                "We currently do not support color formats using more than 4 bytes / pixel.".into(),
            )
        })?;

        let bytes_per_pixel = u32::from(buffer.layout.channels);

        let size = Extent3d {
            width: image.width(),
            height: image.height(),
            depth_or_array_layers: 1,
        };

        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            buffer.as_slice(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width() * bytes_per_pixel),
                rows_per_image: Some(image.height()),
            },
            Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
        );

        let sampler_info = wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_v: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_w: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            mag_filter: filter_method.unwrap_or(wgpu::FilterMode::Nearest),
            min_filter: filter_method.unwrap_or(wgpu::FilterMode::Nearest),
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        };

        let view = tex.create_view(&wgpu::TextureViewDescriptor {
            label: None,
            format: Some(format),
            dimension: Some(wgpu::TextureViewDimension::D2),
            usage: None,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        });

        let uploaded = u64::from(image.width()) * u64::from(image.height()) * u64::from(bytes_per_pixel);
        let lossless = u64::from(image.width()) * u64::from(image.height()) * 4;
        crate::memory_report::texture_uploaded(uploaded, lossless);

        Ok(Self {
            tex,
            view,
            sampler: device.create_sampler(&sampler_info),
            size,
            format,
        })
    }

    /// Upload an already prepared texture (compressed or scaled) and track the
    /// uploaded bytes in the memory report.
    fn new_from_upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plan: crate::render::texture_compress::TextureUpload,
        filter_method: Option<wgpu::FilterMode>,
        address_mode: Option<wgpu::AddressMode>,
        lossless_bytes: u64,
    ) -> Self {
        let format = plan.format;
        let size = Extent3d {
            width: plan.width,
            height: plan.height,
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let (block_w, block_h) = format.block_dimensions();
        let block_size = format.block_copy_size(None).unwrap_or(4);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &plan.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(plan.width / block_w.max(1) * block_size),
                rows_per_image: Some(plan.height / block_h.max(1)),
            },
            size,
        );
        let sampler_info = wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_v: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_w: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            mag_filter: filter_method.unwrap_or(wgpu::FilterMode::Nearest),
            min_filter: filter_method.unwrap_or(wgpu::FilterMode::Nearest),
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        };
        let view = tex.create_view(&wgpu::TextureViewDescriptor {
            label: None,
            format: Some(format),
            dimension: Some(wgpu::TextureViewDimension::D2),
            usage: None,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        });
        crate::memory_report::texture_uploaded(plan.data.len() as u64, lossless_bytes);
        Self {
            tex,
            view,
            sampler: device.create_sampler(&sampler_info),
            size,
            format,
        }
    }

    /// Upload a lossless RGBA8 texture with a prebuilt CPU mip chain (used by
    /// the terrain atlas on desktop). `mip_tails` are levels 1..N in order.
    pub fn new_rgba8_with_mips(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        base: &image::RgbaImage,
        mip_tails: &[image::RgbaImage],
        filter_method: Option<wgpu::FilterMode>,
        address_mode: Option<wgpu::AddressMode>,
    ) -> Result<Self, RenderError> {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let size = Extent3d {
            width: base.width(),
            height: base.height(),
            depth_or_array_layers: 1,
        };
        let mip_level_count = 1 + mip_tails.len() as u32;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rgba8 with mips"),
            size,
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut uploaded = 0u64;
        for (level, img) in std::iter::once(base).chain(mip_tails.iter()).enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                img.as_raw(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(img.width() * 4),
                    rows_per_image: Some(img.height()),
                },
                Extent3d {
                    width: img.width(),
                    height: img.height(),
                    depth_or_array_layers: 1,
                },
            );
            uploaded += u64::from(img.width()) * u64::from(img.height()) * 4;
        }
        let filter = filter_method.unwrap_or(wgpu::FilterMode::Linear);
        let sampler_info = wgpu::SamplerDescriptor {
            label: Some("rgba8 mip sampler"),
            address_mode_u: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_v: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_w: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: if mip_level_count > 1 {
                wgpu::FilterMode::Linear
            } else {
                wgpu::FilterMode::Nearest
            },
            ..Default::default()
        };
        let view = tex.create_view(&wgpu::TextureViewDescriptor {
            label: Some("rgba8 mip view"),
            format: Some(format),
            dimension: Some(wgpu::TextureViewDimension::D2),
            usage: None,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        });
        let lossless = u64::from(base.width()) * u64::from(base.height()) * 4;
        crate::memory_report::texture_uploaded(uploaded, lossless);
        Ok(Self {
            tex,
            view,
            sampler: device.create_sampler(&sampler_info),
            size,
            format,
        })
    }

    /// Upload a precompressed ETC2 RGBA8 texture and its mip chain straight
    /// from the phone pack (no CPU decode or encode at start-up).
    pub fn new_etc2_mips(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        levels: &[Vec<u8>],
        filter_method: Option<wgpu::FilterMode>,
        address_mode: Option<wgpu::AddressMode>,
    ) -> Result<Self, RenderError> {
        let format = wgpu::TextureFormat::Etc2Rgba8UnormSrgb;
        if levels.is_empty() {
            return Err(RenderError::CustomError(
                "precompressed ETC2 texture has no mip levels".into(),
            ));
        }
        let sizes = crate::render::texture_compress::etc2_mip_sizes(width, height);
        if sizes.len() != levels.len() {
            return Err(RenderError::CustomError(format!(
                "precompressed ETC2 texture has {} levels but {}x{} needs {}",
                levels.len(),
                width,
                height,
                sizes.len()
            )));
        }
        for ((lw, lh), data) in sizes.iter().zip(levels.iter()) {
            let expected = (*lw as usize) * (*lh as usize);
            if data.len() != expected {
                return Err(RenderError::CustomError(format!(
                    "precompressed ETC2 level {lw}x{lh} has {} bytes, expected {expected}",
                    data.len()
                )));
            }
        }
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("etc2 with mips"),
            size,
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let (block_w, block_h) = format.block_dimensions();
        let block_size = format.block_copy_size(None).unwrap_or(16);
        let mut uploaded = 0u64;
        for (level, ((lw, lh), data)) in sizes.iter().zip(levels.iter()).enumerate() {
            if *lw % block_w != 0 || *lh % block_h != 0 {
                return Err(RenderError::CustomError(format!(
                    "precompressed ETC2 level {lw}x{lh} is not a multiple of {block_w}x{block_h}"
                )));
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(lw / block_w * block_size),
                    rows_per_image: Some(lh / block_h),
                },
                Extent3d {
                    width: *lw,
                    height: *lh,
                    depth_or_array_layers: 1,
                },
            );
            uploaded += u64::from(*lw) * u64::from(*lh);
        }
        let filter = filter_method.unwrap_or(wgpu::FilterMode::Linear);
        let sampler_info = wgpu::SamplerDescriptor {
            label: Some("etc2 mip sampler"),
            address_mode_u: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_v: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            address_mode_w: address_mode.unwrap_or(wgpu::AddressMode::ClampToEdge),
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: if levels.len() > 1 {
                wgpu::FilterMode::Linear
            } else {
                wgpu::FilterMode::Nearest
            },
            ..Default::default()
        };
        let view = tex.create_view(&wgpu::TextureViewDescriptor {
            label: Some("etc2 mip view"),
            format: Some(format),
            dimension: Some(wgpu::TextureViewDimension::D2),
            usage: None,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        });
        let lossless = u64::from(width) * u64::from(height) * 4;
        crate::memory_report::texture_uploaded(uploaded, lossless);
        Ok(Self {
            tex,
            view,
            sampler: device.create_sampler(&sampler_info),
            size,
            format,
        })
    }

    pub fn new_dynamic(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
    ) -> Self {
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };

        let tex_info = wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            // TODO: nondynamic version doesn't seeem to have different usage, unify code?
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        };

        let sampler_info = wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        };

        let view_info = wgpu::TextureViewDescriptor {
            label: None,
            format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
            dimension: Some(wgpu::TextureViewDimension::D2),
            usage: None,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        };

        let texture = Self::new_raw(device, &tex_info, &view_info, &sampler_info);
        texture.clear(queue); // Needs to be fully initialized for partial writes to work on Dx12 AMD
        texture
    }

    /// Note: the user is responsible for making sure the texture is fully
    /// initialized before doing partial writes on Dx12 AMD: <https://github.com/gfx-rs/wgpu/issues/1306>
    pub fn new_raw(
        device: &wgpu::Device,
        texture_info: &wgpu::TextureDescriptor,
        view_info: &wgpu::TextureViewDescriptor,
        sampler_info: &wgpu::SamplerDescriptor,
    ) -> Self {
        let tex = device.create_texture(texture_info);
        let view = tex.create_view(view_info);

        Self {
            tex,
            view,
            sampler: device.create_sampler(sampler_info),
            size: texture_info.size,
            format: texture_info.format,
        }
    }

    /// Clears the texture data to 0
    pub fn clear(&self, queue: &wgpu::Queue) {
        let size = self.size;
        let byte_len = size.width as usize
            * size.height as usize
            * size.depth_or_array_layers as usize
            * self.format.block_copy_size(None).unwrap() as usize;
        let zeros = vec![0; byte_len];

        self.update(queue, [0, 0], [size.width, size.height], &zeros);
    }

    /// Update a texture with the given data (used for updating the glyph cache
    /// texture).
    pub fn update(&self, queue: &wgpu::Queue, offset: [u32; 2], size: [u32; 2], data: &[u8]) {
        let bytes_per_pixel = self.format.block_copy_size(None).unwrap();

        debug_assert_eq!(
            data.len(),
            size[0] as usize * size[1] as usize * bytes_per_pixel as usize
        );
        // TODO: Only works for 2D images
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.tex,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: offset[0],
                    y: offset[1],
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * bytes_per_pixel),
                rows_per_image: Some(size[1]),
            },
            Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
    }

    // TODO: remove `get` from this name
    /// Get dimensions of the represented image.
    pub fn get_dimensions(&self) -> vek::Vec3<u32> {
        vek::Vec3::new(
            self.size.width,
            self.size.height,
            self.size.depth_or_array_layers,
        )
    }
}
