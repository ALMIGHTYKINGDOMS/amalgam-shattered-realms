//! Overworld tree model catalog.
//!
//! `assets/voxygen/texture/overworld/trees.ron` lists the modelled tree
//! species (oak, pine, birch, palm, cherry), three sizes each, with a full
//! model and a low detail model for past 30 m. The client renderer builds
//! crossed cards from these entries. World generation uses the catalog to know
//! which species have a model and therefore must not also write the old block
//! tree (leaves and upper wood).

use crate::terrain::BlockKind;
use serde::Deserialize;
use std::sync::OnceLock;
use vek::Rgb;

const CATALOG_RON: &str = include_str!("../../assets/voxygen/texture/overworld/trees.ron");

#[derive(Clone, Debug, Deserialize)]
pub struct TreeCatalog {
    pub lod_distance: f32,
    pub species: Vec<TreeSpecies>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TreeSpecies {
    pub id: String,
    pub sizes: Vec<TreeModel>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TreeModel {
    pub size: String,
    pub lod: String,
    pub bark_layer: String,
    pub leaf_layer: String,
    pub height: f32,
    pub trunk_segments: u32,
    pub branches: u32,
    pub leaf_clusters: u32,
}

static CATALOG: OnceLock<Option<TreeCatalog>> = OnceLock::new();

/// Parse the tree catalog once. A broken asset yields `None` so the game falls
/// back to the old block trees.
pub fn catalog() -> Option<&'static TreeCatalog> {
    CATALOG
        .get_or_init(|| match ron::from_str::<TreeCatalog>(CATALOG_RON) {
            Ok(catalog) => {
                if catalog.species.is_empty() || catalog.lod_distance <= 0.0 {
                    None
                } else {
                    Some(catalog)
                }
            }
            Err(err) => {
                tracing::warn!("Tree model catalog is invalid: {err}");
                None
            }
        })
        .as_ref()
}

/// Find one model for the species, size (`small`, `medium`, `large`) and
/// detail level (`low` past the LOD distance).
pub fn model_for(species: &str, size: &str, low_lod: bool) -> Option<&'static TreeModel> {
    let catalog = catalog()?;
    let species = catalog.species.iter().find(|s| s.id == species)?;
    let lod = if low_lod { "low" } else { "full" };
    species
        .sizes
        .iter()
        .find(|m| m.size == size && m.lod == lod)
        .or_else(|| species.sizes.iter().find(|m| m.size == size))
}

/// True when the species has at least one usable model.
pub fn has_model(species: &str) -> bool {
    model_for(species, "medium", false).is_some()
}

/// The canonical trunk marker block for a modelled species. World generation
/// keeps a short trunk of these blocks as a marker and as real wood; the
/// renderer reads them from terrain chunks to place the tree model.
pub fn trunk_marker(species: &str) -> Option<(BlockKind, Rgb<u8>)> {
    if !has_model(species) {
        return None;
    }
    Some(match species {
        "oak" => (BlockKind::Wood, Rgb::new(150, 98, 41)),
        "pine" => (BlockKind::Wood, Rgb::new(112, 78, 48)),
        "birch" => (BlockKind::Wood, Rgb::new(220, 170, 160)),
        "palm" => (BlockKind::Wood, Rgb::new(128, 105, 70)),
        "cherry" => (BlockKind::Wood, Rgb::new(105, 58, 42)),
        _ => return None,
    })
}

/// Match a block against the modelled species markers.
pub fn species_for_marker(kind: BlockKind, color: Rgb<u8>) -> Option<&'static str> {
    const SPECIES: [&str; 5] = ["oak", "pine", "birch", "palm", "cherry"];
    SPECIES.into_iter().find(|species| {
        trunk_marker(species)
            .is_some_and(|(marker_kind, marker_col)| marker_kind == kind && marker_col == color)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_tree_catalog() {
        let catalog = catalog().expect("tree catalog should parse");
        assert!((catalog.lod_distance - 30.0).abs() < f32::EPSILON);
        for species in ["oak", "pine", "birch", "palm", "cherry"] {
            assert!(has_model(species), "{species} should have a model");
            for size in ["small", "medium", "large"] {
                assert!(model_for(species, size, false).is_some());
                assert!(model_for(species, size, true).is_some());
            }
        }
        assert!(!has_model("acacia"));
    }
}
