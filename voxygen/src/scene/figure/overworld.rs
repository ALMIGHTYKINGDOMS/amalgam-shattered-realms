//! Draws the new per-mob overworld models in the figure renderer.
//!
//! Each overworld mob has one VOX model in the art manifest. If the manifest
//! has an entry for the entity body and the VOX loads, the model replaces the
//! old part-voxel meshes. If anything is missing, `None` is returned and the
//! renderer keeps the old model.

use common::{
    assets::{AssetExt, DotVox},
    comp::Body,
    figure::Segment,
};

pub fn mob_segment(body: &Body) -> Option<Segment> {
    let id = common::overworld_art::mob_id_for_body(body)?;
    let entry = common::overworld_art::resolve_mob_art(id)?;
    let spec = common::overworld_art::asset_spec_for_model(&entry.model)?;
    let vox = DotVox::load(&spec).ok()?;
    let segment = Segment::from_vox_model_index(&vox.read().0, 0, None);
    if segment.sz.x == 0 || segment.sz.y == 0 || segment.sz.z == 0 || segment.sz.z > 255 {
        return None;
    }
    Some(segment)
}
