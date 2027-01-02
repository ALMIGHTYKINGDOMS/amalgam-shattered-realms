#!/usr/bin/env python3
"""Precompress the overworld library terrain atlas to ETC2 RGBA8 for the phone pack.

The phone base pack stores the terrain atlas as ETC2 RGBA8 mip chains
(`Full`, `Half`, `Low`) instead of 8,352 32x32 PNG files. The game then uploads
the mip chain straight to the GPU at start-up: no PNG decode and no CPU ETC2
encode on the phone.

Requirements: Pillow and numpy (already present on David's PC). The encoder is
vectorised over blocks and emits standard ETC2 RGBA8 blocks (8-byte EAC alpha
block + 8-byte ETC1/ETC2 color block, 4x4 blocks) matching the Rust decoder in
`voxygen/src/render/texture_compress.rs`.
"""

from pathlib import Path
import re

import numpy as np
from PIL import Image

ETC_TABLES = [
    (2, 8),
    (5, 17),
    (9, 29),
    (13, 42),
    (18, 60),
    (24, 80),
    (33, 106),
    (47, 183),
]
EAC_TABLE0 = [-3, -6, -9, -15, 2, 5, 8, 14]


def _split_pixels(flip):
    """Map block pixel order (i = x*4+y) to (subblock, position 0..7)."""
    mapping = []
    for i in range(16):
        x, y = divmod(i, 4)
        sub = int(y >= 2) if flip else int(x >= 2)
        mapping.append((sub, i))
    # Re-index the position inside each subblock (0..7).
    out = []
    counts = [0, 0]
    for sub, _ in mapping:
        out.append((sub, counts[sub]))
        counts[sub] += 1
    return out


SPLIT_MAPS = {False: _split_pixels(False), True: _split_pixels(True)}


def _encode_alpha(alphas):
    """Encode (N,16) uint8 alpha pixels to (N,8) uint8 EAC blocks."""
    n = alphas.shape[0]
    out = np.zeros((n, 8), dtype=np.uint8)
    constant = np.all(alphas == alphas[:, :1], axis=1)
    const_base = alphas[:, 0].astype(np.uint64)
    words = const_base << np.uint64(56)
    out[constant] = words[constant].astype(">u8").view(np.uint8).reshape(-1, 8)

    nonconst = ~constant
    if np.any(nonconst):
        a = alphas[nonconst].astype(np.int32)
        m = a.shape[0]
        base = np.clip((a.sum(axis=1) + 8) // 16, 0, 255).astype(np.int32)
        table = np.array(EAC_TABLE0, dtype=np.int32)
        shifts = 45 - 3 * np.arange(16, dtype=np.int64)
        best_sse = np.full((m,), np.iinfo(np.int64).max, dtype=np.int64)
        best_words = np.zeros((m,), dtype=np.uint64)
        for mult in range(1, 16):
            values = np.clip(base[:, None, None] + table[None, None, :] * mult, 0, 255)
            diff = a[:, :, None] - values
            err = np.abs(diff)
            idx = np.argmin(err, axis=2).astype(np.uint64)
            sse = np.take_along_axis(err, idx.astype(np.int64)[:, :, None], axis=2)[:, :, 0]
            sse_sum = sse.sum(axis=1, dtype=np.int64)
            better = sse_sum < best_sse
            if np.any(better):
                w = (
                    (base[better].astype(np.uint64) << np.uint64(56))
                    | (np.uint64(mult) << np.uint64(52))
                )
                idx_b = idx[better]
                for i in range(16):
                    w = w | (idx_b[:, i] << np.uint64(int(shifts[i])))
                best_words[better] = w
                best_sse[better] = sse_sum[better]
        out[nonconst] = best_words.astype(">u8").view(np.uint8).reshape(-1, 8)
    return out


def _eval_subblocks(subs, bases_q):
    """Find best ETC1 table and modifiers for (N,2,8,3) subblocks.

    bases_q is (N,2,3) quantized 4-bit base colors.
    Returns (sse (N,2), base_q, table (N,2), indices (N,2,8)).
    """
    n = subs.shape[0]
    subs_i16 = subs.astype(np.int16)
    expanded = bases_q.astype(np.int16) * 17
    best_sse = np.full((n, 2), np.iinfo(np.int32).max, dtype=np.int32)
    best_idx = np.zeros((n, 2, 8), dtype=np.uint8)
    best_table = np.zeros((n, 2), dtype=np.uint8)
    best_base = bases_q.astype(np.uint8)
    for table_idx, (a, b) in enumerate(ETC_TABLES):
        mods = (a, b, -a, -b)
        errs = []
        for mod in mods:
            dec = np.clip(expanded + mod, 0, 255).astype(np.int16)
            diff = subs_i16 - dec[:, :, None, :]
            diff32 = diff.astype(np.int32)
            err = np.sum(diff32 * diff32, axis=(2, 3), dtype=np.int32)
            errs.append(err)
        err_stack = np.stack(errs, axis=2)  # (N,2,4)
        idx = np.argmin(err_stack, axis=2).astype(np.uint8)
        sse = np.take_along_axis(err_stack, idx.astype(np.int64)[:, :, None], axis=2)[:, :, 0]
        better = sse < best_sse
        if np.any(better):
            best_sse[better] = sse[better]
            idx_flat = idx[better]
            if idx_flat.ndim == 1:
                idx_flat = idx_flat[:, None]
            best_idx[better] = idx_flat
            best_table[better] = table_idx
            best_base[better] = bases_q[better]
    return best_sse, best_base, best_table, best_idx


def _encode_color(rgb):
    """Encode (N,16,3) uint8 color pixels to (N,8) uint8 ETC1 individual blocks."""
    n = rgb.shape[0]
    pix = rgb.astype(np.int16)
    best_block_sse = np.full((n,), np.iinfo(np.int64).max, dtype=np.int64)
    best_words = np.zeros((n,), dtype=np.uint64)
    bit_shifts_lsb = np.arange(16, dtype=np.uint64)
    bit_shifts_msb = bit_shifts_lsb + np.uint64(16)

    for flip in (False, True):
        mapping = SPLIT_MAPS[flip]
        sub_idx = [[], []]
        for i, (sub, _pos) in enumerate(mapping):
            sub_idx[sub].append(i)
        sub_pixels = np.stack(
            [pix[:, sub_idx[0], :], pix[:, sub_idx[1], :]], axis=1
        )  # (N,2,8,3)
        s = sub_pixels.sum(axis=2)  # (N,3)
        avg = (s + 4) // 8
        mn = sub_pixels.min(axis=2)
        mx = sub_pixels.max(axis=2)
        mid = (mn + mx + 1) // 2

        def quant4(v):
            return np.clip((v * 15 + 127) // 255, 0, 15).astype(np.int16)

        # Evaluate both base candidates and keep the better one per subblock.
        flip_sse = np.full((n, 2), np.iinfo(np.int32).max, dtype=np.int32)
        flip_base = np.zeros((n, 2, 3), dtype=np.uint8)
        flip_table = np.zeros((n, 2), dtype=np.uint8)
        flip_idx = np.zeros((n, 2, 8), dtype=np.uint8)
        for cand in (avg, mid):
            bases_q = quant4(cand)
            sse, base, table, idx = _eval_subblocks(sub_pixels, bases_q)
            better = sse < flip_sse
            flip_sse[better] = sse[better]
            flip_base[better] = base[better]
            flip_table[better] = table[better]
            flip_idx[better] = idx[better]
        total_sse = flip_sse[:, 0].astype(np.int64) + flip_sse[:, 1].astype(np.int64)
        better = total_sse < best_block_sse
        if not np.any(better):
            continue
        best_block_sse[better] = total_sse[better]
        base = flip_base[better]
        table = flip_table[better]
        idx_b = flip_idx[better]
        # Assemble block pixel indices in i = x*4+y order.
        idx_all = np.zeros((base.shape[0], 16), dtype=np.uint8)
        for i, (sub, pos) in enumerate(mapping):
            idx_all[:, i] = idx_b[:, sub, pos]
        w = np.zeros((base.shape[0],), dtype=np.uint64)
        w |= (base[:, 0, 0].astype(np.uint64) & np.uint64(0xF)) << np.uint64(60)
        w |= (base[:, 1, 0].astype(np.uint64) & np.uint64(0xF)) << np.uint64(56)
        w |= (base[:, 0, 1].astype(np.uint64) & np.uint64(0xF)) << np.uint64(52)
        w |= (base[:, 1, 1].astype(np.uint64) & np.uint64(0xF)) << np.uint64(48)
        w |= (base[:, 0, 2].astype(np.uint64) & np.uint64(0xF)) << np.uint64(44)
        w |= (base[:, 1, 2].astype(np.uint64) & np.uint64(0xF)) << np.uint64(40)
        w |= (table[:, 0].astype(np.uint64) & np.uint64(7)) << np.uint64(37)
        w |= (table[:, 1].astype(np.uint64) & np.uint64(7)) << np.uint64(34)
        if flip:
            w |= np.full((base.shape[0],), np.uint64(1) << np.uint64(32), dtype=np.uint64)
        idx64 = idx_all.astype(np.uint64)
        lsb = idx64 & np.uint64(1)
        msb = (idx64 >> np.uint64(1)) & np.uint64(1)
        w |= np.sum(lsb << bit_shifts_lsb[None, :], axis=1, dtype=np.uint64)
        w |= np.sum(msb << bit_shifts_msb[None, :], axis=1, dtype=np.uint64)
        best_words[better] = w
    return best_words.astype(">u8").view(np.uint8).reshape(-1, 8)


def encode_etc2_rgba8(rgba: np.ndarray) -> bytes:
    """Encode an HxWx4 uint8 RGBA array (H,W multiples of 4) to ETC2 RGBA8."""
    h, w = rgba.shape[0], rgba.shape[1]
    if h % 4 or w % 4:
        raise ValueError(f"ETC2 size must be a multiple of 4, got {w}x{h}")
    bh, bw = h // 4, w // 4
    # Axes (by, y, bx, x, c) -> (by, bx, x, y, c): pixel i = x*4 + y, as in the
    # Rust encoder/decoder.
    blocks = (
        rgba.reshape(bh, 4, bw, 4, 4)
        .transpose(0, 2, 3, 1, 4)
        .reshape(bh * bw, 16, 4)
    )
    alpha = _encode_alpha(blocks[:, :, 3])
    color = _encode_color(blocks[:, :, :3])
    out = np.concatenate([alpha, color], axis=1)  # (N, 16)
    return out.tobytes()


def scaled_dims(w, h, quality):
    div = {"Full": 1, "Half": 2, "Low": 4}[quality]
    def round4(v):
        base = max(1, v // div)
        return max(4, ((base + 3) // 4) * 4)
    return round4(w), round4(h)


def mip_sizes(w, h):
    sizes = []
    while True:
        sizes.append((w, h))
        nw, nh = w // 2, h // 2
        if nw < 4 or nh < 4 or nw % 4 or nh % 4:
            break
        w, h = nw, nh
    return sizes


def _find_asset(assets_root, asset_id):
    base = assets_root / asset_id.replace(".", "/")
    for ext in (".png", ".jpg", ".jpeg"):
        path = Path(str(base) + ext)
        if path.is_file():
            return path
    raise FileNotFoundError(f"missing terrain library texture {asset_id}")


def _load_tile(assets_root, asset_id, kind, tile):
    path = _find_asset(assets_root, asset_id)
    with Image.open(path) as img:
        if kind == "albedo":
            img = img.convert("RGBA")
        elif kind == "normal":
            img = img.convert("RGB").convert("RGBA")
        else:
            img = img.convert("RGB")
            r, g, b = img.split()
            img = Image.merge("RGBA", (r, r, r, Image.new("L", img.size, 255)))
        if img.size != (tile, tile):
            img = img.resize((tile, tile), Image.Resampling.BILINEAR)
        return np.asarray(img, dtype=np.uint8)


def build_library_atlas(assets_root):
    """Build the 2304x1728 library terrain atlas RGBA arrays (3 maps)."""
    manifest_path = Path(assets_root) / "voxygen/texture/overworld_library/manifest.ron"
    text = manifest_path.read_text(encoding="utf-8")
    def field(name):
        m = re.search(rf"\b{name}:\s*(\d+)", text)
        if not m:
            raise ValueError(f"missing {name} in {manifest_path}")
        return int(m.group(1))
    tile = field("atlas_tile_size")
    pad = field("padding")
    columns = field("columns")
    rows = field("rows")
    slot = tile + 2 * pad
    layers = re.findall(
        r'OverworldLayer\(id: "([^"]+)", albedo: "([^"]+)", normal: "([^"]+)", roughness: "([^"]+)"\)',
        text,
    )
    if len(layers) > columns * rows:
        raise ValueError("library manifest has more layers than atlas slots")
    width, height = columns * slot, rows * slot
    maps = {
        "albedo": np.zeros((height, width, 4), dtype=np.uint8),
        "normal": np.zeros((height, width, 4), dtype=np.uint8),
        "roughness": np.zeros((height, width, 4), dtype=np.uint8),
    }
    for i, (_layer_id, albedo, normal, roughness) in enumerate(layers):
        col = i % columns
        row = i // columns
        ox, oy = col * slot, row * slot
        for name, asset_id in (("albedo", albedo), ("normal", normal), ("roughness", roughness)):
            tile_px = _load_tile(assets_root, asset_id, name, tile)
            padded = np.pad(tile_px, ((pad, pad), (pad, pad), (0, 0)), mode="wrap")
            maps[name][oy:oy + slot, ox:ox + slot] = padded
    return maps, width, height


def build_precompiled_files(assets_root, log=print):
    """Return {relative asset path: bytes} for all 9 ETC2 terrain atlas files."""
    maps, width, height = build_library_atlas(Path(assets_root))
    out = {}
    base_dir = "voxygen/texture/overworld_library/precompiled"
    for quality in ("Full", "Half", "Low"):
        qw, qh = scaled_dims(width, height, quality)
        sizes = mip_sizes(qw, qh)
        for name, full in maps.items():
            img = Image.fromarray(full)
            if (qw, qh) != (width, height):
                img = img.resize((qw, qh), Image.Resampling.BILINEAR)
            levels = []
            current = img
            for lw, lh in sizes:
                if current.size != (lw, lh):
                    current = current.resize((lw, lh), Image.Resampling.BOX)
                arr = np.asarray(current, dtype=np.uint8)
                levels.append(encode_etc2_rgba8(arr))
            data = b"".join(levels)
            rel = f"{base_dir}/terrain_{quality.lower()}_{name}.etc2"
            out[rel] = data
            log(
                f"ETC2 atlas: {quality} {name} {qw}x{qh} {len(sizes)} mips "
                f"{len(data) / (1024 * 1024):.2f} MiB"
            )
    return out


if __name__ == "__main__":
    import sys
    root = Path(__file__).resolve().parents[2]
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "target/etc2"
    files = build_precompiled_files(root / "assets")
    for rel, data in files.items():
        path = target / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
