//! Shared mining feel rules: material profiles, tool tiers, speed, bonus drops,
//! crack stages and visual/audio feedback identifiers.
//!
//! The server uses these rules for hit progress and bonus drops. The client
//! uses the same profiles for particles and sounds so both sides agree on what
//! a block is made of.

use crate::{
    comp::inventory::item::{Quality, ToolKind},
    terrain::{Block, BlockKind, SpriteKind, sprite::Category},
};
use vek::*;

/// The seven material families used for mining feedback and sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MiningMaterial {
    Stone,
    Dirt,
    Grass,
    Wood,
    Sand,
    Metal,
    Glass,
}

/// Particle shape family for a material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParticleShape {
    /// Hard material chips.
    Chips,
    /// Dirt clods.
    Clods,
    /// Grass blades and leaves.
    Blades,
    /// Wood splinters.
    Splinters,
    /// Sand puffs.
    Puffs,
    /// Bright metal ore sparks.
    Sparks,
    /// Glass shards.
    Shards,
}

/// The tool class that produced a hit, used to pick sounds and volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolClass {
    Hand,
    Pick,
    Axe,
    Shovel,
    Other,
}

/// Sound style for one mining hit or break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiningSound {
    pub material: MiningMaterial,
    pub tool: ToolClass,
    pub breaking: bool,
    pub strong: bool,
}

impl MiningSound {
    /// Relative playback volume. Empty hands on stone are quiet and dull;
    /// proper tools and breaks are louder.
    pub fn volume(self) -> f32 {
        let base = match (self.material, self.tool) {
            (MiningMaterial::Stone, ToolClass::Hand) => 0.35,
            (MiningMaterial::Metal, ToolClass::Hand) => 0.4,
            (MiningMaterial::Glass, ToolClass::Hand) => 0.4,
            (MiningMaterial::Wood, ToolClass::Hand) => 0.45,
            (MiningMaterial::Dirt | MiningMaterial::Grass | MiningMaterial::Sand, ToolClass::Hand) => {
                0.5
            }
            (_, ToolClass::Pick) => 1.0,
            (_, ToolClass::Axe) if self.material == MiningMaterial::Wood => 1.05,
            (_, ToolClass::Shovel)
                if matches!(
                    self.material,
                    MiningMaterial::Dirt | MiningMaterial::Grass | MiningMaterial::Sand
                ) =>
            {
                0.95
            }
            (_, ToolClass::Axe | ToolClass::Shovel) => 0.75,
            (_, ToolClass::Other) => 0.6,
        };
        if self.strong {
            base * 1.15
        } else {
            base
        }
    }
}

/// Everything needed to show and compute mining for one block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiningProfile {
    pub material: MiningMaterial,
    pub shape: ParticleShape,
    pub color: Rgb<u8>,
    pub required_tool: ToolKind,
    /// Base hits on a normal rock-like block or base sprite damage threshold.
    pub hardness: u8,
    /// Minimum tool tier required for the bonus drop and metal mining quality.
    pub required_tier: u8,
}

impl MiningProfile {
    pub const fn for_material(material: MiningMaterial) -> Self {
        match material {
            MiningMaterial::Stone => Self {
                material,
                shape: ParticleShape::Chips,
                color: Rgb::new(128, 128, 132),
                required_tool: ToolKind::Pick,
                hardness: 4,
                required_tier: 0,
            },
            MiningMaterial::Dirt => Self {
                material,
                shape: ParticleShape::Clods,
                color: Rgb::new(120, 85, 55),
                required_tool: ToolKind::Shovel,
                hardness: 2,
                required_tier: 0,
            },
            MiningMaterial::Grass => Self {
                material,
                shape: ParticleShape::Blades,
                color: Rgb::new(85, 150, 60),
                required_tool: ToolKind::Shovel,
                hardness: 2,
                required_tier: 0,
            },
            MiningMaterial::Wood => Self {
                material,
                shape: ParticleShape::Splinters,
                color: Rgb::new(132, 92, 52),
                required_tool: ToolKind::Axe,
                hardness: 4,
                required_tier: 0,
            },
            MiningMaterial::Sand => Self {
                material,
                shape: ParticleShape::Puffs,
                color: Rgb::new(215, 195, 140),
                required_tool: ToolKind::Shovel,
                hardness: 2,
                required_tier: 0,
            },
            MiningMaterial::Metal => Self {
                material,
                shape: ParticleShape::Sparks,
                color: Rgb::new(190, 196, 208),
                required_tool: ToolKind::Pick,
                hardness: 6,
                required_tier: 2,
            },
            MiningMaterial::Glass => Self {
                material,
                shape: ParticleShape::Shards,
                color: Rgb::new(185, 225, 235),
                required_tool: ToolKind::Pick,
                hardness: 3,
                required_tier: 0,
            },
        }
    }
}

/// Tool quality tiers used for speed and bonus drops.
/// `0` is a low-tier stone tool, `2` is steel/moderate, and higher is better.
pub fn tool_tier(quality: Option<Quality>) -> u8 {
    match quality {
        None | Some(Quality::Low) => 0,
        Some(Quality::Common) => 1,
        Some(Quality::Moderate) => 2,
        Some(Quality::High) => 3,
        Some(Quality::Epic) => 4,
        Some(Quality::Legendary) => 5,
        Some(Quality::Artifact) => 6,
        Some(Quality::Debug) => 7,
    }
}

/// Attack-speed multiplier for a tool tier. Better pickaxes swing faster.
pub fn tool_tier_speed(tier: u8) -> f32 {
    match tier {
        0 => 1.0,
        1 => 1.25,
        2 => 1.6,
        3 => 2.0,
        4 => 2.5,
        5 => 3.1,
        6 => 3.8,
        _ => 4.8,
    }
}

/// Speed multiplier applied to held mining tool abilities from item quality.
pub fn tool_attack_speed(quality: Quality) -> f32 { tool_tier_speed(tool_tier(Some(quality))) }

/// Classify an active item kind into a tool class.
pub fn tool_class(tool: Option<ToolKind>) -> ToolClass {
    match tool {
        Some(ToolKind::Pick) => ToolClass::Pick,
        Some(ToolKind::Axe) => ToolClass::Axe,
        Some(ToolKind::Shovel) => ToolClass::Shovel,
        None | Some(ToolKind::Empty | ToolKind::Farming | ToolKind::Natural) => ToolClass::Hand,
        Some(_) => ToolClass::Other,
    }
}

/// `true` when the held item is an empty hand for mining.
pub fn is_hand(tool: Option<ToolKind>) -> bool { tool_class(tool) == ToolClass::Hand }

/// Mining speed multiplier for one profile and tool.
///
/// Proper tools are fastest and improve with tier. Wrong tools are slower.
/// An empty hand on stone barely works; hand on metal is nearly hopeless.
pub fn mining_speed(profile: &MiningProfile, tool: Option<ToolKind>, quality: Option<Quality>) -> f32 {
    if tool == Some(profile.required_tool) {
        return tool_tier_speed(tool_tier(quality));
    }
    if is_hand(tool) {
        return match profile.material {
            MiningMaterial::Stone => 0.15,
            MiningMaterial::Metal => 0.08,
            MiningMaterial::Glass => 0.12,
            MiningMaterial::Dirt | MiningMaterial::Grass | MiningMaterial::Sand => 0.5,
            MiningMaterial::Wood => 0.35,
        };
    }
    match profile.material {
        MiningMaterial::Stone => 0.35,
        MiningMaterial::Metal => 0.2,
        MiningMaterial::Glass => 0.3,
        MiningMaterial::Dirt | MiningMaterial::Grass => 0.55,
        MiningMaterial::Sand => 0.45,
        MiningMaterial::Wood => 0.5,
    }
}

/// Required hits (natural blocks) or damage threshold (sprite blocks) after
/// applying the tool and its quality tier.
pub fn required_hits(
    base_hits: u8,
    profile: &MiningProfile,
    tool: Option<ToolKind>,
    quality: Option<Quality>,
) -> u8 {
    let base = u32::from(base_hits.max(1));
    let speed = mining_speed(profile, tool, quality).max(0.01);
    ((base as f32 / speed).ceil() as u32).clamp(1, u32::from(u8::MAX)) as u8
}

/// Chance for one extra drop when a block breaks. Only a proper tool at or
/// above the material's required tier can roll a bonus drop.
pub fn bonus_drop_chance(
    profile: &MiningProfile,
    tool: Option<ToolKind>,
    quality: Option<Quality>,
) -> f32 {
    if tool != Some(profile.required_tool) {
        return 0.0;
    }
    let tier = tool_tier(quality);
    if tier < profile.required_tier {
        return 0.0;
    }
    let bonus_tiers = u32::from(tier - profile.required_tier);
    (0.08 + 0.04 * bonus_tiers as f32).min(0.30)
}

/// Deterministic bonus drop roll. `roll` is in `[0, 1)`.
pub fn bonus_drop_roll(
    profile: &MiningProfile,
    tool: Option<ToolKind>,
    quality: Option<Quality>,
    roll: f32,
) -> bool {
    roll.is_finite() && roll >= 0.0 && roll < bonus_drop_chance(profile, tool, quality)
}

/// Number of crack overlay stages used by the client particle overlay.
pub const CRACK_STAGES: u8 = 4;

/// Crack overlay stage from 0 (no crack) to 4 (about to break).
pub fn crack_stage(hit: u8, required: u8) -> u8 {
    if hit == 0 || required == 0 {
        return 0;
    }
    let hit = u32::from(hit.min(required));
    let required = u32::from(required);
    let stage = (hit * 4 + required - 1) / required;
    stage.clamp(1, 4) as u8
}

/// Dark crack colour matched to this block's own colour.
pub fn crack_color(profile: &MiningProfile) -> Rgb<u8> {
    Rgb::new(
        profile.color.r / 5 + 8,
        profile.color.g / 5 + 8,
        profile.color.b / 5 + 8,
    )
}

/// Sound style for a mining hit or break.
pub fn sound_for(
    profile: &MiningProfile,
    tool: Option<ToolKind>,
    breaking: bool,
    strong: bool,
) -> MiningSound {
    MiningSound {
        material: profile.material,
        tool: tool_class(tool),
        breaking,
        strong,
    }
}

fn material_for_sprite(sprite: SpriteKind) -> MiningMaterial {
    use SpriteKind::*;
    match sprite {
        // Ores, gems and metal-like resources.
        Amethyst | Ruby | Sapphire | Emerald | Topaz | Diamond | Bloodstone | Coal | Cobalt
        | Copper | Iron | Tin | Silver | Gold | Velorite | VeloriteFrag | Lodestone => {
            MiningMaterial::Metal
        },
        Mud | Grave => MiningMaterial::Dirt,
        Twigs | Wood | Bamboo | Hardwood | Ironwood | Frostwood | Eldwood => MiningMaterial::Wood,
        Stones | Stones2 | Gravestone | Seamforge | SmallCrate | Locker | Vault => {
            MiningMaterial::Stone
        },
        // Glass, windows, crystal and ice.
        GlassKeyhole | GlassBarrier | Window1 | Window2 | Window3 | Window4 | WitchWindow
        | WindowArabic | IceCrystal | GlowIceCrystal | CrystalHigh | CrystalLow | IceSpike
        | DiamondLight => MiningMaterial::Glass,
        // Metal fittings and structures.
        MetalChain | IronSpike | Bell | DropGate | DropGateBottom | SeaDecorChain | GearWheel0
        | ForgeTools | Quench0 | SmithingTable => MiningMaterial::Metal,
        Apple | Coconut | Seashells | Melon => MiningMaterial::Grass,
        _ => match sprite.category() {
            Category::Plant => MiningMaterial::Grass,
            Category::Resource => match sprite {
                Twigs | Wood | Bamboo | Hardwood | Ironwood | Frostwood | Eldwood => {
                    MiningMaterial::Wood
                },
                _ => MiningMaterial::Stone,
            },
            Category::MineableResource => MiningMaterial::Metal,
            Category::Structural
            | Category::Decor
            | Category::Misc
            | Category::Void => MiningMaterial::Stone,
            Category::Lamp => MiningMaterial::Metal,
            Category::Container | Category::Modular | Category::Furniture => MiningMaterial::Wood,
        },
    }
}

/// Build a profile for a sprite block. Stored block colour wins when present;
/// otherwise the material's default colour is used.
pub fn profile_for_sprite(sprite: SpriteKind, color: Option<Rgb<u8>>) -> MiningProfile {
    let material = material_for_sprite(sprite);
    let mut profile = MiningProfile::for_material(material);
    if let Some(color) = color {
        profile.color = color;
    }
    profile
}

/// Build a profile for any block kind or sprite. Every block type resolves to
/// a material, particle shape and sound style.
pub fn profile_for_block(block: &Block) -> MiningProfile {
    if let Some(sprite) = block.get_sprite() {
        return profile_for_sprite(sprite, block.get_color());
    }
    let material = match block.kind() {
        BlockKind::Earth => MiningMaterial::Dirt,
        BlockKind::Grass | BlockKind::Leaves | BlockKind::ArtLeaves | BlockKind::GlowingMushroom => {
            MiningMaterial::Grass
        }
        BlockKind::Sand | BlockKind::Snow | BlockKind::ArtSnow => MiningMaterial::Sand,
        BlockKind::Wood => MiningMaterial::Wood,
        BlockKind::Ice
        | BlockKind::IceStone
        | BlockKind::GlowingCrystal
        | BlockKind::CrystalLight
        | BlockKind::IceLight => MiningMaterial::Glass,
        BlockKind::GlowingFungus
        | BlockKind::MossLight
        | BlockKind::FungalLight => MiningMaterial::Grass,
        BlockKind::MineRail | BlockKind::Minecart => MiningMaterial::Metal,
        BlockKind::Rock
        | BlockKind::WeakRock
        | BlockKind::GlowingRock
        | BlockKind::GlowingWeakRock
        | BlockKind::RealmBlock
        | BlockKind::GlowingRealmBlock
        | BlockKind::RuneStone
        | BlockKind::SkyStone
        | BlockKind::MossStone
        | BlockKind::CrystalStone
        | BlockKind::FungalStone
        | BlockKind::LavaStone
        | BlockKind::AbyssStone
        | BlockKind::SkyOre
        | BlockKind::MossOre
        | BlockKind::CrystalOre
        | BlockKind::FungalOre
        | BlockKind::IceOre
        | BlockKind::LavaOre
        | BlockKind::AbyssOre
        | BlockKind::LavaLight
        | BlockKind::AbyssLight
        | BlockKind::MineOre
        | BlockKind::CrystalCluster
        | BlockKind::MushroomShelf
        | BlockKind::IceSpike
        | BlockKind::LavaCrust
        | BlockKind::HangingMoss
        | BlockKind::AbyssPillar
        | BlockKind::Misc
        | BlockKind::Air
        | BlockKind::Water
        | BlockKind::Lava => MiningMaterial::Stone,
    };
    let mut profile = MiningProfile::for_material(material);
    if let Some(color) = block.get_color() {
        profile.color = color;
    }
    profile
}

/// Fallback profile when the client no longer has the broken block in terrain.
/// Uses the server-provided colour when present and the tool otherwise.
pub fn profile_from_color(color: Option<Rgb<u8>>, tool: Option<ToolKind>) -> MiningProfile {
    let material = match color {
        Some(c) if c.g > c.r && c.g > c.b => MiningMaterial::Grass,
        Some(c) if c.b > c.r && c.b >= c.g => MiningMaterial::Glass,
        Some(c) if c.r > 175 && c.g > 150 && c.b < 160 => MiningMaterial::Sand,
        Some(c) if c.r > c.b.saturating_mul(2) && c.g < c.r.saturating_mul(3) / 4 => {
            if tool == Some(ToolKind::Axe) {
                MiningMaterial::Wood
            } else {
                MiningMaterial::Dirt
            }
        }
        Some(c) if c.r > 150 && c.g > 150 && c.b > 150 && tool == Some(ToolKind::Pick) => {
            MiningMaterial::Metal
        }
        Some(_) => match tool {
            Some(ToolKind::Axe) => MiningMaterial::Wood,
            Some(ToolKind::Shovel) => MiningMaterial::Dirt,
            _ => MiningMaterial::Stone,
        },
        None => match tool {
            Some(ToolKind::Axe) => MiningMaterial::Wood,
            Some(ToolKind::Shovel) => MiningMaterial::Dirt,
            _ => MiningMaterial::Stone,
        },
    };
    let mut profile = MiningProfile::for_material(material);
    if let Some(color) = color {
        profile.color = color;
    }
    profile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::inventory::item::Quality;
    use strum::IntoEnumIterator;

    fn blocked(material: MiningMaterial) -> MiningProfile { MiningProfile::for_material(material) }

    #[test]
    fn tool_rules_per_material() {
        assert_eq!(blocked(MiningMaterial::Stone).required_tool, ToolKind::Pick);
        assert_eq!(blocked(MiningMaterial::Metal).required_tool, ToolKind::Pick);
        assert_eq!(blocked(MiningMaterial::Glass).required_tool, ToolKind::Pick);
        assert_eq!(blocked(MiningMaterial::Dirt).required_tool, ToolKind::Shovel);
        assert_eq!(blocked(MiningMaterial::Grass).required_tool, ToolKind::Shovel);
        assert_eq!(blocked(MiningMaterial::Sand).required_tool, ToolKind::Shovel);
        assert_eq!(blocked(MiningMaterial::Wood).required_tool, ToolKind::Axe);

        // Proper tool gets full speed; wrong tools and hands do not.
        for material in [
            MiningMaterial::Stone,
            MiningMaterial::Dirt,
            MiningMaterial::Grass,
            MiningMaterial::Wood,
            MiningMaterial::Sand,
            MiningMaterial::Metal,
            MiningMaterial::Glass,
        ] {
            let profile = blocked(material);
            assert_eq!(mining_speed(&profile, Some(profile.required_tool), Some(Quality::Low)), 1.0);
            assert!(mining_speed(&profile, None, None) < 1.0);
            let wrong = if profile.required_tool == ToolKind::Pick {
                ToolKind::Axe
            } else {
                ToolKind::Pick
            };
            assert!(mining_speed(&profile, Some(wrong), Some(Quality::High)) < 1.0);
        }
    }

    #[test]
    fn speed_order_and_tiers() {
        let stone = blocked(MiningMaterial::Stone);
        let stone_pick_hits = required_hits(4, &stone, Some(ToolKind::Pick), Some(Quality::Low));
        let stone_axe_hits = required_hits(4, &stone, Some(ToolKind::Axe), Some(Quality::Low));
        let stone_hand_hits = required_hits(4, &stone, None, None);
        assert!(stone_pick_hits < stone_axe_hits);
        assert!(stone_axe_hits < stone_hand_hits);
        assert!(stone_hand_hits >= 20, "empty hand on stone must barely work");

        let steel_pick = required_hits(
            4,
            &stone,
            Some(ToolKind::Pick),
            Some(Quality::Moderate),
        );
        let high_pick = required_hits(4, &stone, Some(ToolKind::Pick), Some(Quality::High));
        assert!(steel_pick < stone_pick_hits);
        assert!(high_pick < steel_pick);

        let metal = blocked(MiningMaterial::Metal);
        let copper = required_hits(3, &metal, Some(ToolKind::Pick), Some(Quality::Moderate));
        let gold = required_hits(6, &metal, Some(ToolKind::Pick), Some(Quality::Moderate));
        assert!(copper < gold, "harder ores take more hits");

        let wood = blocked(MiningMaterial::Wood);
        let wood_axe = required_hits(4, &wood, Some(ToolKind::Axe), Some(Quality::Low));
        let wood_pick = required_hits(4, &wood, Some(ToolKind::Pick), Some(Quality::Low));
        let wood_hand = required_hits(4, &wood, None, None);
        assert!(wood_axe < wood_pick);
        assert!(wood_pick < wood_hand);
    }

    #[test]
    fn bonus_drop_chance_needs_right_tier_and_tool() {
        let metal = blocked(MiningMaterial::Metal);
        assert_eq!(
            bonus_drop_chance(&metal, Some(ToolKind::Pick), Some(Quality::Low)),
            0.0
        );
        assert_eq!(
            bonus_drop_chance(&metal, Some(ToolKind::Pick), Some(Quality::Common)),
            0.0
        );
        let steel = bonus_drop_chance(&metal, Some(ToolKind::Pick), Some(Quality::Moderate));
        assert!(steel > 0.0 && steel <= 0.30);
        assert_eq!(
            bonus_drop_chance(&metal, Some(ToolKind::Axe), Some(Quality::Legendary)),
            0.0
        );
        let high = bonus_drop_chance(&metal, Some(ToolKind::Pick), Some(Quality::High));
        assert!(high > steel);
        assert!(bonus_drop_roll(&metal, Some(ToolKind::Pick), Some(Quality::Moderate), 0.0));
        assert!(!bonus_drop_roll(&metal, Some(ToolKind::Pick), Some(Quality::Moderate), 0.99));
        assert!(!bonus_drop_roll(&metal, Some(ToolKind::Pick), Some(Quality::Low), 0.0));

        let stone = blocked(MiningMaterial::Stone);
        assert!(bonus_drop_chance(&stone, Some(ToolKind::Pick), Some(Quality::Low)) > 0.0);
    }

    #[test]
    fn crack_grows_in_steps_and_matches_color() {
        let profile = blocked(MiningMaterial::Stone);
        assert_eq!(crack_stage(0, 4), 0);
        assert_eq!(crack_stage(1, 4), 1);
        assert_eq!(crack_stage(2, 4), 2);
        assert_eq!(crack_stage(3, 4), 3);
        assert_eq!(crack_stage(4, 4), 4);
        let crack = crack_color(&profile);
        assert!(crack.r < profile.color.r && crack.g < profile.color.g && crack.b < profile.color.b);
        assert_eq!(profile_for_block(&Block::new(BlockKind::Rock, Rgb::new(90, 100, 110))).color, Rgb::new(90, 100, 110));
    }

    #[test]
    fn every_block_and_sprite_resolves_to_particle_and_sound() {
        for kind in BlockKind::iter() {
            let block = Block::new(kind, Rgb::new(120, 110, 100));
            let profile = profile_for_block(&block);
            assert!(profile.shape != ParticleShape::Chips || profile.material == MiningMaterial::Stone);
            let hand = sound_for(&profile, None, false, false);
            assert_eq!(hand.tool, ToolClass::Hand);
            assert_eq!(hand.material, profile.material);
            let proper = sound_for(&profile, Some(profile.required_tool), true, true);
            assert_eq!(proper.tool, tool_class(Some(profile.required_tool)));
            assert!(proper.volume() >= hand.volume());
        }

        for sprite in SpriteKind::iter() {
            let block = Block::air(sprite);
            let profile = profile_for_block(&block);
            let hand = sound_for(&profile, None, false, false);
            assert_eq!(hand.material, profile.material);
            assert!(hand.volume() > 0.0);
            assert!(profile.shape == MiningProfile::for_material(profile.material).shape);
        }
    }

    #[test]
    fn hand_on_stone_is_dull_and_slow() {
        let stone = blocked(MiningMaterial::Stone);
        let hand = sound_for(&stone, None, false, false);
        let pick = sound_for(&stone, Some(ToolKind::Pick), false, true);
        assert_eq!(hand.tool, ToolClass::Hand);
        assert!(hand.volume() < 0.5);
        assert!(pick.volume() > hand.volume());
        assert!(mining_speed(&stone, None, None) <= 0.2);
        assert!(required_hits(4, &stone, None, None) > 4 * 5);
    }
}
