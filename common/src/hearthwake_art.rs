//! Art registries for Round 7 Hearthwake content.
//!
//! Every Hearthwake job has its own villager model, texture, idle animation and
//! work animation. Every Hearthwake delve boss has its own model, texture,
//! animation and sound calls. The two realm portals (entry and return) each have
//! their own model, texture, glow and sound.

use crate::villagers::VillagerJob;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VillagerArt {
    pub job: VillagerJob,
    pub model: &'static str,
    pub texture: &'static str,
    pub idle_animation: &'static str,
    pub work_animation: &'static str,
    pub sound_family: &'static str,
}

pub const HEARTHWAKE_VILLAGER_ART: [VillagerArt; 14] = [
    VillagerArt { job: VillagerJob::Farmer, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_farmer.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_farmer.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_farmer.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_farmer.ron", sound_family: "hearthwake_villager_farmer" },
    VillagerArt { job: VillagerJob::Blacksmith, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_blacksmith.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_blacksmith.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_blacksmith.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_blacksmith.ron", sound_family: "hearthwake_villager_blacksmith" },
    VillagerArt { job: VillagerJob::Baker, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_baker.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_baker.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_baker.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_baker.ron", sound_family: "hearthwake_villager_baker" },
    VillagerArt { job: VillagerJob::Butcher, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_butcher.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_butcher.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_butcher.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_butcher.ron", sound_family: "hearthwake_villager_butcher" },
    VillagerArt { job: VillagerJob::Fisherman, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_fisherman.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_fisherman.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_fisherman.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_fisherman.ron", sound_family: "hearthwake_villager_fisherman" },
    VillagerArt { job: VillagerJob::Miner, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_miner.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_miner.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_miner.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_miner.ron", sound_family: "hearthwake_villager_miner" },
    VillagerArt { job: VillagerJob::Woodcutter, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_woodcutter.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_woodcutter.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_woodcutter.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_woodcutter.ron", sound_family: "hearthwake_villager_woodcutter" },
    VillagerArt { job: VillagerJob::Guard, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_guard.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_guard.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_guard.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_guard.ron", sound_family: "hearthwake_villager_guard" },
    VillagerArt { job: VillagerJob::Merchant, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_merchant.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_merchant.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_merchant.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_merchant.ron", sound_family: "hearthwake_villager_merchant" },
    VillagerArt { job: VillagerJob::Innkeeper, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_innkeeper.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_innkeeper.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_innkeeper.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_innkeeper.ron", sound_family: "hearthwake_villager_innkeeper" },
    VillagerArt { job: VillagerJob::Priest, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_priest.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_priest.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_priest.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_priest.ron", sound_family: "hearthwake_villager_priest" },
    VillagerArt { job: VillagerJob::TownCrier, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_town_crier.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_town_crier.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_town_crier.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_town_crier.ron", sound_family: "hearthwake_villager_town_crier" },
    VillagerArt { job: VillagerJob::Hearthkeeper, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_hearthkeeper.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_hearthkeeper.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_hearthkeeper.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_hearthkeeper.ron", sound_family: "hearthwake_villager_hearthkeeper" },
    VillagerArt { job: VillagerJob::Ruler, model: "assets/voxygen/voxel/realm_villagers/hearthwake_villager_ruler.vox", texture: "assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_ruler.png", idle_animation: "assets/common/realm_art/animations/hearthwake_villager_ruler.ron", work_animation: "assets/common/realm_art/animations/hearthwake_villager_ruler.ron", sound_family: "hearthwake_villager_ruler" },
];

pub fn villager_art(job: VillagerJob) -> &'static VillagerArt {
    HEARTHWAKE_VILLAGER_ART
        .iter()
        .find(|art| art.job == job)
        .expect("every Hearthwake job has its own art")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelveBossArt {
    pub id: &'static str,
    pub name: &'static str,
    pub entity_config: &'static str,
    pub model: &'static str,
    pub texture: &'static str,
    pub animation: &'static str,
    pub sound_family: &'static str,
}

pub const HEARTHWAKE_DELVE_BOSS_ART: [DelveBossArt; 10] = [
    DelveBossArt { id: "delve_ashborn_warden", name: "Ashborn Warden", entity_config: "common.entity.bosses.hearthwake_delve_ashborn_warden", model: "assets/voxygen/voxel/realm_delve_bosses/delve_ashborn_warden.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_ashborn_warden.png", animation: "assets/common/realm_art/animations/hearthwake_delve_ashborn_warden.ron", sound_family: "hearthwake_delve_ashborn_warden" },
    DelveBossArt { id: "delve_emberroot_matron", name: "Emberroot Matron", entity_config: "common.entity.bosses.hearthwake_delve_emberroot_matron", model: "assets/voxygen/voxel/realm_delve_bosses/delve_emberroot_matron.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_emberroot_matron.png", animation: "assets/common/realm_art/animations/hearthwake_delve_emberroot_matron.ron", sound_family: "hearthwake_delve_emberroot_matron" },
    DelveBossArt { id: "delve_oldgrowth_keeper", name: "Oldgrowth Keeper", entity_config: "common.entity.bosses.hearthwake_delve_oldgrowth_keeper", model: "assets/voxygen/voxel/realm_delve_bosses/delve_oldgrowth_keeper.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_oldgrowth_keeper.png", animation: "assets/common/realm_art/animations/hearthwake_delve_oldgrowth_keeper.ron", sound_family: "hearthwake_delve_oldgrowth_keeper" },
    DelveBossArt { id: "delve_mill_revenant", name: "Mill Revenant", entity_config: "common.entity.bosses.hearthwake_delve_mill_revenant", model: "assets/voxygen/voxel/realm_delve_bosses/delve_mill_revenant.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_mill_revenant.png", animation: "assets/common/realm_art/animations/hearthwake_delve_mill_revenant.ron", sound_family: "hearthwake_delve_mill_revenant" },
    DelveBossArt { id: "delve_deep_keep_gatekeeper", name: "Deep Keep Gatekeeper", entity_config: "common.entity.bosses.hearthwake_delve_deep_keep_gatekeeper", model: "assets/voxygen/voxel/realm_delve_bosses/delve_deep_keep_gatekeeper.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_deep_keep_gatekeeper.png", animation: "assets/common/realm_art/animations/hearthwake_delve_deep_keep_gatekeeper.ron", sound_family: "hearthwake_delve_deep_keep_gatekeeper" },
    DelveBossArt { id: "delve_hollow_warden", name: "Hollow Warden", entity_config: "common.entity.bosses.hearthwake_delve_hollow_warden", model: "assets/voxygen/voxel/realm_delve_bosses/delve_hollow_warden.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_hollow_warden.png", animation: "assets/common/realm_art/animations/hearthwake_delve_hollow_warden.ron", sound_family: "hearthwake_delve_hollow_warden" },
    DelveBossArt { id: "delve_granary_boglight", name: "Granary Boglight", entity_config: "common.entity.bosses.hearthwake_delve_granary_boglight", model: "assets/voxygen/voxel/realm_delve_bosses/delve_granary_boglight.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_granary_boglight.png", animation: "assets/common/realm_art/animations/hearthwake_delve_granary_boglight.ron", sound_family: "hearthwake_delve_granary_boglight" },
    DelveBossArt { id: "delve_bell_tower_ravager", name: "Bell Tower Ravager", entity_config: "common.entity.bosses.hearthwake_delve_bell_tower_ravager", model: "assets/voxygen/voxel/realm_delve_bosses/delve_bell_tower_ravager.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_bell_tower_ravager.png", animation: "assets/common/realm_art/animations/hearthwake_delve_bell_tower_ravager.ron", sound_family: "hearthwake_delve_bell_tower_ravager" },
    DelveBossArt { id: "delve_first_flame_sentinel", name: "First Flame Sentinel", entity_config: "common.entity.bosses.hearthwake_delve_first_flame_sentinel", model: "assets/voxygen/voxel/realm_delve_bosses/delve_first_flame_sentinel.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_first_flame_sentinel.png", animation: "assets/common/realm_art/animations/hearthwake_delve_first_flame_sentinel.ron", sound_family: "hearthwake_delve_first_flame_sentinel" },
    DelveBossArt { id: "delve_tideglass_abyss_walker", name: "Tideglass Abyss Walker", entity_config: "common.entity.bosses.hearthwake_delve_tideglass_abyss_walker", model: "assets/voxygen/voxel/realm_delve_bosses/delve_tideglass_abyss_walker.vox", texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_tideglass_abyss_walker.png", animation: "assets/common/realm_art/animations/hearthwake_delve_tideglass_abyss_walker.ron", sound_family: "hearthwake_delve_tideglass_abyss_walker" },
];

impl DelveBossArt {
    /// Sound call file for a clip. `clip` is idle, attack, hurt or death.
    pub fn sound_file(&self, clip: &str, variant: u8) -> String {
        format!(
            "assets/voxygen/audio/sfx/overworld_mobs/{}__{}__{}.ogg",
            self.sound_family, clip, variant
        )
        .replace("__", "_")
    }
}

pub fn delve_boss_art(id: &str) -> Option<&'static DelveBossArt> {
    HEARTHWAKE_DELVE_BOSS_ART.iter().find(|art| art.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalDirection {
    /// Built by the player from crafted realm materials, leads into Hearthwake.
    ToHearthwake,
    /// Paired return portal that leads back out of Hearthwake.
    Return,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalArt {
    pub direction: PortalDirection,
    pub name: &'static str,
    pub model: &'static str,
    pub texture: &'static str,
    pub glow_color: [u8; 3],
    pub glow_strength: u8,
    pub ambient_sound: &'static str,
    pub enter_sound: &'static str,
}

pub const HEARTHWAKE_PORTAL_ART: [PortalArt; 2] = [
    PortalArt {
        direction: PortalDirection::ToHearthwake,
        name: "Hearthwake Embergate",
        model: "assets/voxygen/voxel/realm_portals/hearthwake_portal.vox",
        texture: "assets/voxygen/texture/realm_portals/hearthwake_portal.png",
        glow_color: [255, 150, 60],
        glow_strength: 14,
        ambient_sound: "assets/voxygen/audio/sfx/ambient/hearthwake_portal_enter.ogg",
        enter_sound: "assets/voxygen/audio/sfx/ambient/hearthwake_portal_enter.ogg",
    },
    PortalArt {
        direction: PortalDirection::Return,
        name: "Hearthwake Homegate",
        model: "assets/voxygen/voxel/realm_portals/hearthwake_return_portal.vox",
        texture: "assets/voxygen/texture/realm_portals/hearthwake_return_portal.png",
        glow_color: [120, 220, 255],
        glow_strength: 10,
        ambient_sound: "assets/voxygen/audio/sfx/ambient/hearthwake_portal_return.ogg",
        enter_sound: "assets/voxygen/audio/sfx/ambient/hearthwake_portal_return.ogg",
    },
];

pub fn portal_art(direction: PortalDirection) -> &'static PortalArt {
    HEARTHWAKE_PORTAL_ART
        .iter()
        .find(|art| art.direction == direction)
        .expect("both Hearthwake portal directions have art")
}

fn project_file(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::HEARTHWAKE_DELVE_BOSSES;
    use crate::villagers::VILLAGER_JOBS;
    use std::collections::HashSet;

    #[test]
    fn every_hearthwake_job_has_its_own_model_texture_and_animations() {
        let mut paths = HashSet::new();
        assert_eq!(HEARTHWAKE_VILLAGER_ART.len(), 14);
        for job in VILLAGER_JOBS.iter().copied().chain([
            VillagerJob::Hearthkeeper,
            VillagerJob::Ruler,
        ]) {
            let art = villager_art(job);
            assert_eq!(art.job, job);
            for path in [art.model, art.texture, art.idle_animation] {
                assert!(project_file(path).is_file(), "missing {path}");
                assert!(paths.insert(path), "shared villager art path {path}");
            }
            assert!(project_file(art.work_animation).is_file(), "missing work animation");
            let anim = std::fs::read_to_string(project_file(art.work_animation)).expect("anim");
            assert!(anim.contains("clip: \"idle\""), "{} missing idle", art.work_animation);
            assert!(anim.contains("clip: \"work\""), "{} missing work", art.work_animation);
        }
    }

    #[test]
    fn all_ten_delve_bosses_have_own_models_textures_animations_and_calls() {
        assert_eq!(HEARTHWAKE_DELVE_BOSSES.len(), 10);
        assert_eq!(HEARTHWAKE_DELVE_BOSS_ART.len(), 10);
        let manifest = std::fs::read_to_string(project_file("assets/common/overworld_art/mob_art.ron"))
            .expect("mob_art");
        let mut unique = HashSet::new();
        let mut unique_sounds = HashSet::new();
        for boss in HEARTHWAKE_DELVE_BOSSES {
            let art = delve_boss_art(boss.id).unwrap_or_else(|| panic!("missing art {}", boss.id));
            assert_eq!(art.entity_config, boss.entity_config);
            for path in [art.model, art.texture, art.animation] {
                assert!(project_file(path).is_file(), "missing {path}");
                assert!(unique.insert(path), "boss art path shared: {path}");
            }
            assert!(manifest.contains(art.model), "manifest missing model {}", art.model);
            assert!(manifest.contains(art.texture), "manifest missing texture {}", art.texture);
            assert!(manifest.contains(art.animation), "manifest missing animation {}", art.animation);
            assert!(manifest.contains(art.sound_family), "manifest missing sound {}", art.sound_family);
            let entity = format!("assets/common/entity/bosses/{}.ron", art.entity_config.rsplit('.').next().unwrap());
            let entity = std::fs::read_to_string(project_file(&entity)).expect("entity config");
            assert!(entity.contains(&format!("common.loot_tables.bosses.hearthwake_{}", boss.id)));
            let anim = std::fs::read_to_string(project_file(art.animation)).expect("anim");
            for clip in ["idle", "walk", "attack", "death"] {
                assert!(anim.contains(&format!("clip: \"{clip}\"")), "{} missing {clip}", art.id);
            }
            for clip in ["idle", "attack", "hurt", "death"] {
                let variants = if clip == "idle" || clip == "attack" { 2 } else { 1 };
                for v in 1..=variants {
                    let sound = art.sound_file(clip, v);
                    assert!(project_file(&sound).is_file(), "missing sound {sound}");
                    assert!(unique_sounds.insert(sound), "boss sound shared");
                }
            }
        }
    }

    #[test]
    fn hearthwake_and_return_portals_have_own_model_glow_and_sound() {
        let a = portal_art(PortalDirection::ToHearthwake);
        let b = portal_art(PortalDirection::Return);
        assert_ne!(a.model, b.model);
        assert_ne!(a.texture, b.texture);
        assert_ne!(a.ambient_sound, b.ambient_sound);
        assert_ne!(a.glow_color, b.glow_color);
        assert_ne!(a.glow_strength, b.glow_strength);
        for art in [a, b] {
            for path in [art.model, art.texture, art.ambient_sound, art.enter_sound] {
                let p = project_file(path);
                assert!(p.is_file(), "missing {path}");
                assert!(p.metadata().unwrap().len() > 100, "empty asset {path}");
            }
            let anim = std::fs::read(project_file(art.model)).unwrap();
            assert!(anim.starts_with(b"VOX "), "{} is not a vox model", art.model);
        }
        let recipe = std::fs::read_to_string(project_file("assets/common/realm_portal_recipes.ron"))
            .expect("recipes");
        let recipe = recipe.split("realm_portal_frame_hearthwake_reach").nth(1).unwrap();
        assert!(recipe.contains("hearthwake_emberbark_iron_bar"));
        assert!(recipe.contains("rune_stone"));
    }
}
