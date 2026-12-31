//! Realistic PBR texture pack manifest and loader.
//!
//! The pack lives under `assets/voxygen/texture/pbr/` and holds an albedo,
//! normal and roughness map for each main block/surface family. The terrain
//! mesher currently uses per-vertex colours, so the maps are loaded and
//! validated here and are ready for shader sampling when the terrain pipeline
//! gains UVs.

use common::assets::{self, AssetExt, Ron};
use serde::{Deserialize, Serialize};

pub const PBR_PACK_MANIFEST: &str = "voxygen.texture.pbr.manifest";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceFamily {
    Grass,
    Earth,
    Rock,
    Sand,
    Snow,
    Wood,
    Leaves,
    Ice,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PbrMaterial {
    pub family: SurfaceFamily,
    pub name: String,
    pub size: u32,
    pub albedo: String,
    pub normal: String,
    pub roughness: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PbrTexturePack {
    pub name: String,
    pub tile_size: u32,
    pub materials: Vec<PbrMaterial>,
}

impl PbrTexturePack {
    /// Load the manifest from the asset cache.
    pub fn load() -> Result<Self, String> {
        let handle = Ron::<PbrTexturePack>::load(PBR_PACK_MANIFEST)
            .map_err(|err| format!("Could not load {PBR_PACK_MANIFEST}: {err}"))?;
        Ok(handle.read().0.clone())
    }

    /// Check that the manifest covers all families and every map exists as an
    /// image asset.
    pub fn validate(&self) -> Result<(), String> {
        if self.tile_size == 0 {
            return Err("PBR pack tile_size must be positive".into());
        }
        for family in [
            SurfaceFamily::Grass,
            SurfaceFamily::Earth,
            SurfaceFamily::Rock,
            SurfaceFamily::Sand,
            SurfaceFamily::Snow,
            SurfaceFamily::Wood,
            SurfaceFamily::Leaves,
            SurfaceFamily::Ice,
        ] {
            if !self.materials.iter().any(|m| m.family == family) {
                return Err(format!("PBR pack is missing family {family:?}"));
            }
        }
        for material in &self.materials {
            if material.size == 0 || material.size != self.tile_size {
                return Err(format!(
                    "PBR material '{}' has size {} but pack tile_size is {}",
                    material.name, material.size, self.tile_size
                ));
            }
            for (label, id) in [
                ("albedo", &material.albedo),
                ("normal", &material.normal),
                ("roughness", &material.roughness),
            ] {
                assets::Image::load(id).map_err(|err| {
                    format!(
                        "PBR material '{}' {label} map '{}' is missing: {err}",
                        material.name, id
                    )
                })?;
            }
        }
        Ok(())
    }
}

/// Families in the order used by the combined PBR terrain atlas (4 columns x 2 rows).
pub const PBR_ATLAS_FAMILIES: [SurfaceFamily; 8] = [
    SurfaceFamily::Grass,
    SurfaceFamily::Earth,
    SurfaceFamily::Rock,
    SurfaceFamily::Sand,
    SurfaceFamily::Snow,
    SurfaceFamily::Wood,
    SurfaceFamily::Leaves,
    SurfaceFamily::Ice,
];

/// Loads the PBR pack and packs its albedo, normal and roughness maps into three
/// 4x2 tile atlases that the terrain shader can sample.
pub fn build_pbr_atlas_images(
    pack: &PbrTexturePack,
) -> Result<([image::RgbaImage; 3], vek::Vec2<u16>), String> {
    let tile = pack.tile_size;
    let (cols, rows) = (4u32, 2u32);
    let (width, height) = (cols * tile, rows * tile);
    let mut albedo = image::RgbaImage::new(width, height);
    let mut normal = image::RgbaImage::new(width, height);
    let mut roughness = image::RgbaImage::new(width, height);

    for (i, family) in PBR_ATLAS_FAMILIES.iter().enumerate() {
        let material = pack
            .materials
            .iter()
            .find(|m| m.family == *family)
            .ok_or_else(|| format!("PBR atlas is missing family {family:?}"))?;
        let col = (i as u32) % cols;
        let row = (i as u32) / cols;
        for (dest, asset_id) in [
            (&mut albedo, &material.albedo),
            (&mut normal, &material.normal),
            (&mut roughness, &material.roughness),
        ] {
            let source = assets::Image::load(asset_id)
                .map_err(|err| format!("Could not load PBR map '{asset_id}': {err}"))?
                .read()
                .to_image()
                .to_rgba8();
            let copy_w = tile.min(source.width());
            let copy_h = tile.min(source.height());
            for y in 0..copy_h {
                for x in 0..copy_w {
                    dest.put_pixel(
                        col * tile + x,
                        row * tile + y,
                        *source.get_pixel(x, y),
                    );
                }
            }
        }
    }

    Ok(([albedo, normal, roughness], vek::Vec2::new(width as u16, height as u16)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_realistic_pbr_pack() {
        let pack = PbrTexturePack::load().expect("pbr manifest should load");
        assert_eq!(pack.tile_size, 64);
        assert_eq!(pack.materials.len(), 8);
        pack.validate().expect("pbr pack should validate");
    }
}
