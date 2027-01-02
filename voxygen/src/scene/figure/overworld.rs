//! Draws the new per-mob overworld models in the figure renderer.
//!
//! Each overworld mob has one VOX model and one 512x512 palette texture. If the
//! entity has a manifest id, or a body fallback entry, and both load, the model
//! replaces the old part-voxel meshes. Voxel colours are sampled from the mob
//! texture at load time, so the texture detail shows in game. If anything is
//! missing, `None` is returned and the renderer keeps the old model.

use common::{
    assets::{AssetExt, DotVox, Image, Ron},
    comp::Body,
    figure::Segment,
    vol::{ReadVol, WriteVol},
};
use serde::Deserialize;
use vek::*;

/// Minimal shape of the navy animation files so the loader checks and stages
/// them together with the navy VOX and texture files.
#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct NavyAnimation {
    family: String,
    archetype: String,
    clips: Vec<NavyAnimationClip>,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct NavyAnimationClip {
    clip: String,
    duration: f32,
    looped: bool,
}

fn path_to_spec(path: &str, ext: &str) -> Option<String> {
    Some(
        path.strip_prefix("assets/")?
            .strip_suffix(ext)?
            .replace('/', "."),
    )
}

/// Load a navy animation set by navy art id.
pub fn navy_animation(id: &str) -> Option<NavyAnimation> {
    let art = common::navy::NAVY_ART.iter().find(|art| art.id == id)?;
    let spec = path_to_spec(art.animation_file, ".ron")?;
    let handle = Ron::<NavyAnimation>::load(&spec).ok()?;
    Some(handle.read().0.clone())
}

pub fn mob_segment(body: &Body, mob_id: Option<&str>) -> Option<Segment> {
    let (model_path, texture_path) = if let Some(entry) =
        common::overworld_art::resolve_mob_art_for(mob_id, Some(body))
    {
        (entry.model.clone(), entry.texture.clone())
    } else if let Some(art) = mob_id.and_then(|id| {
        common::navy::NAVY_ART.iter().find(|art| art.id == id)
    }) {
        // Navy art entries keep their own VOX, PNG texture and animation set.
        let _ = navy_animation(art.id);
        (art.model_file.to_owned(), art.texture_file.to_owned())
    } else {
        return None;
    };
    let spec = common::overworld_art::asset_spec_for_model(&model_path)?;
    let vox = DotVox::load(&spec).ok()?;
    let mut segment = Segment::from_vox_model_index(&vox.read().0, 0, None);
    if segment.sz.x == 0 || segment.sz.y == 0 || segment.sz.z == 0 || segment.sz.z > 255 {
        return None;
    }
    if let Some(tex_spec) = common::overworld_art::asset_spec_for_texture(&texture_path)
        && let Ok(tex) = Image::load(&tex_spec)
    {
        let image = tex.read().to_image().to_rgba8();
        let (tw, th) = (image.width().max(1) as f32, image.height().max(1) as f32);
        let sz = Vec3::new(segment.sz.x as f32, segment.sz.y as f32, segment.sz.z as f32);
        for z in 0..segment.sz.z {
            for y in 0..segment.sz.y {
                for x in 0..segment.sz.x {
                    let pos = Vec3::new(x as i32, y as i32, z as i32);
                    let Ok(cell) = segment.get(pos) else { continue };
                    let Some(base) = cell.get_color() else { continue };
                    // Map the voxel position into the texture. Use all three axes so
                    // the texture detail appears on every face of the model.
                    let u = ((x as f32 + z as f32 * 0.5) / (sz.x + sz.z as f32 * 0.5 + 1.0) * tw)
                        as u32 % image.width().max(1);
                    let v = ((y as f32 + z as f32 * 0.5) / (sz.y + sz.z as f32 * 0.5 + 1.0) * th)
                        as u32 % image.height().max(1);
                    let px = image.get_pixel(u, v);
                    if px[3] == 0 {
                        continue;
                    }
                    // Multiply by the texture colour so the sampled picture detail
                    // modulates the mob palette instead of replacing it flatly.
                    let tex = Rgb::new(px[0], px[1], px[2]);
                    let mix = |a: u8, b: u8| -> u8 {
                        (((a as u16) * (b as u16)) / 255).min(255) as u8
                    };
                    let out = Rgb::new(mix(base.r, tex.r), mix(base.g, tex.g), mix(base.b, tex.b));
                    let _ = segment.set(pos, cell.map_rgb(|_| out));
                }
            }
        }
    }
    Some(segment)
}
