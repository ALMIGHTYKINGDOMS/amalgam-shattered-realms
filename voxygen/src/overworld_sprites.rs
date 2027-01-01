//! Overworld sprite replacements: new plant card models and ore faces replace
//! the old voxel sprite overlays. Any sprite without a new model keeps using
//! the voxel sprite path.

use common::terrain::SpriteKind;

/// Plant card atlas slots (2x2 atlas built from the new plant PNGs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantModel {
    Grass,
    Flower,
    Reed,
    Crop,
}

impl PlantModel {
    pub fn slot(self) -> u32 {
        match self {
            PlantModel::Grass => 0,
            PlantModel::Flower => 1,
            PlantModel::Reed => 2,
            PlantModel::Crop => 3,
        }
    }
}

/// New plant model for an old plant sprite kind, if one exists.
pub fn plant_model(sprite: SpriteKind) -> Option<PlantModel> {
    use SpriteKind::*;
    Some(match sprite {
        // Grasses, ferns and low wild plants.
        LongGrass | MediumGrass | ShortGrass | LargeGrass | TaigaGrass | SavannaGrass
        | TallSavannaGrass | RedSavannaGrass | GrassBlue | GrassBlueShort | GrassBlueMedium
        | GrassBlueLong | JungleRedGrass | Fern | JungleFern | SavannaBush | DeadBush
        | Welwitch | LeafyPlant | DeadPlant => PlantModel::Grass,
        // Flowers.
        BlueFlower | PinkFlower | PurpleFlower | RedFlower | WhiteFlower | YellowFlower
        | Sunflower | Moonbell | Pyrebloom | LushFlower | LanternFlower | WildFlax => {
            PlantModel::Flower
        },
        // Reeds.
        Reed | SporeReed => PlantModel::Reed,
        // Farm crops and berries.
        Corn | WheatYellow | WheatGreen | Lettuce | Pumpkin | Carrot | Tomato | Radish
        | Turnip | Flax | Cotton | LingonBerry | Blueberry => PlantModel::Crop,
        _ => return None,
    })
}

/// Old ore overlay sprites now use the ore face of their block texture.
pub fn is_ore_overlay(sprite: SpriteKind) -> bool {
    use SpriteKind::*;
    matches!(
        sprite,
        Coal | Copper
            | Iron
            | Tin
            | Silver
            | Gold
            | Cobalt
            | Velorite
            | Lodestone
            | Bloodstone
            | Amethyst
            | Ruby
    )
}

/// True when the old voxel sprite for this kind must not be drawn because a
/// new plant model or ore face takes its place.
pub fn replaces_voxel_sprite(sprite: SpriteKind) -> bool {
    plant_model(sprite).is_some() || is_ore_overlay(sprite)
}
