//! Manages individual sfx event system, listens for sfx events, and requests
//! playback at the requested position and volume
//!
//! Veloren's sfx are managed through a configuration which lives in the
//! codebase under `/assets/voxygen/audio/sfx.ron`.
//!
//! If there are errors while reading or deserialising the configuration file, a
//! warning is logged and sfx will be disabled.
//!
//! Each entry in the configuration consists of an
//! [SfxEvent](../../../veloren_common/event/enum.SfxEvent.html) item, with some
//! additional information to allow playback:
//! - `files` - the paths to the `.wav` files to be played for the sfx. minus
//!   the file extension. This can be a single item if the same sound can be
//!   played each time, or a list of files from which one is chosen at random to
//!   be played.
//! - `threshold` - the time that the system should wait between successive
//!   plays. This avoids playing the sound with very fast successive repetition
//!   when the character can maintain a state over a long period, such as
//!   running or climbing.
//!
//! The following snippet details some entries in the configuration and how they
//! map to the sound files:
//! ```ignore
//! Run(Grass): ( // depends on underfoot block
//!    files: [
//!        "voxygen.audio.sfx.footsteps.stepgrass_1",
//!        "voxygen.audio.sfx.footsteps.stepgrass_2",
//!        "voxygen.audio.sfx.footsteps.stepgrass_3",
//!        "voxygen.audio.sfx.footsteps.stepgrass_4",
//!        "voxygen.audio.sfx.footsteps.stepgrass_5",
//!        "voxygen.audio.sfx.footsteps.stepgrass_6",
//!    ],
//!    threshold: 1.6, // travelled distance before next play
//! ),
//! Wield(Sword): ( // depends on the player's weapon
//!    files: [
//!        "voxygen.audio.sfx.weapon.sword_out",
//!    ],
//!    threshold: 0.5, // wait 0.5s between plays
//! ),
//! ...
//! ```
//!
//! These items (for example, the `Wield(Sword)` occasionally depend on some
//! property which varies in game. The
//! [SfxEvent](../../../veloren_common/event/enum.SfxEvent.html) documentation
//! provides links to those variables, some examples are provided her for longer
//! items:
//!
//! ```ignore
//! // An inventory action
//! Inventory(Dropped): (
//!     files: [
//!        "voxygen.audio.sfx.footsteps.stepgrass_4",
//!    ],
//!    threshold: 0.5,
//! ),
//! // An inventory action which depends upon the item
//! Inventory(Consumed(Apple)): (
//!    files: [
//!        "voxygen.audio.sfx.inventory.consumable.apple",
//!    ],
//!    threshold: 0.5
//! ),
//! // An attack ability which depends on the weapon
//! Attack(DashMelee, Sword): (
//!     files: [
//!         "voxygen.audio.sfx.weapon.sword_dash_01",
//!         "voxygen.audio.sfx.weapon.sword_dash_02",
//!     ],
//!     threshold: 1.2,
//! ),
//! ```

mod event_mapper;
use specs::{Join, WorldExt};

use crate::{
    audio::{
        AudioFrontend,
        channel::UiChannelTag,
    },
    scene::{Camera, FigureMgr, Terrain},
};

use client::Client;
use common::{
    DamageSource,
    assets::{AssetExt, AssetHandle, Ron},
    comp::{
        Body, CharacterAbilityType, Health, InventoryUpdateEvent, Stats, UtteranceKind,
        beam, biped_large,
        biped_small, bird_large, bird_medium, crustacean, humanoid,
        item::{AbilitySpec, ItemDefinitionId, ItemDesc, ItemKind, ToolKind, item_key::ItemKey},
        object,
        poise::PoiseState,
        quadruped_low, quadruped_medium, quadruped_small,
    },
    navy::NavySfxKind,
    outcome::{BossEventKind, Outcome, SurvivalSfxKind},
    fishing::FishingResultView,
    mining::{self, MiningMaterial, MiningSound, ToolClass},
    terrain::{BlockKind, SpriteKind, TerrainChunk},
    uid::Uid,
    vol::ReadVol,
};
use common_state::State;
use event_mapper::SfxEventMapper;
use hashbrown::HashMap;
use rand::prelude::*;
use serde::Deserialize;
use tracing::{debug, error, warn};
use vek::*;

#[derive(Clone, Debug, PartialEq, Deserialize, Hash, Eq)]
pub enum SfxEvent {
    Campfire,
    Embers,
    SeamForge,
    SurvivalPlant,
    SurvivalWater,
    SurvivalHarvest,
    SurvivalCookingLoop,
    SurvivalCookingFinish,
    OceanBossKrakenRoar,
    OceanBossKrakenSplash,
    OceanBossKrakenDeath,
    OceanBossLeviathanRoar,
    OceanBossLeviathanSplash,
    OceanBossLeviathanDeath,
    OceanBossMegalodonRoar,
    OceanBossMegalodonSplash,
    OceanBossMegalodonDeath,
    OceanLifeFishSwim,
    OceanLifeFishFlee,
    OceanLifeFishScatter,
    OceanLifeJellyDrift,
    OceanLifeJellySting,
    OceanLifeWhaleCall,
    OceanLifeWhaleSurface,
    OceanLifeBirdCry,
    OceanLifeKelpSway,
    OceanLifeCoralBubble,
    OceanLifeWorkerWork,
    OceanLifeMarketCoin,
    OceanLifeDockCreak,
    OceanLifeSilverHerringSwim,
    OceanLifeSilverHerringTurn,
    OceanLifeSilverHerringDeath,
    OceanLifeSilverHerringAttack,
    OceanLifeEmeraldPerchSwim,
    OceanLifeEmeraldPerchTurn,
    OceanLifeEmeraldPerchDeath,
    OceanLifeEmeraldPerchAttack,
    OceanLifeClownReefFishSwim,
    OceanLifeClownReefFishTurn,
    OceanLifeClownReefFishDeath,
    OceanLifeClownReefFishAttack,
    OceanLifeParrotWrasseSwim,
    OceanLifeParrotWrasseTurn,
    OceanLifeParrotWrasseDeath,
    OceanLifeParrotWrasseAttack,
    OceanLifeLanternAnglerSwim,
    OceanLifeLanternAnglerTurn,
    OceanLifeLanternAnglerDeath,
    OceanLifeLanternAnglerAttack,
    OceanLifePaleGulperSwim,
    OceanLifePaleGulperTurn,
    OceanLifePaleGulperDeath,
    OceanLifePaleGulperAttack,
    OceanLifeIceCodSwim,
    OceanLifeIceCodTurn,
    OceanLifeIceCodDeath,
    OceanLifeIceCodAttack,
    OceanLifeFrostCapelinSwim,
    OceanLifeFrostCapelinTurn,
    OceanLifeFrostCapelinDeath,
    OceanLifeFrostCapelinAttack,
    OceanLifeGiantKelpSwim,
    OceanLifeGiantKelpTurn,
    OceanLifeGiantKelpDeath,
    OceanLifeBullKelpSwim,
    OceanLifeBullKelpTurn,
    OceanLifeBullKelpDeath,
    OceanLifeSeaGrassSwim,
    OceanLifeSeaGrassTurn,
    OceanLifeSeaGrassDeath,
    OceanLifeBrainCoralSwim,
    OceanLifeBrainCoralTurn,
    OceanLifeBrainCoralDeath,
    OceanLifeTubeCoralSwim,
    OceanLifeTubeCoralTurn,
    OceanLifeTubeCoralDeath,
    OceanLifeFanCoralSwim,
    OceanLifeFanCoralTurn,
    OceanLifeFanCoralDeath,
    OceanLifeSeaAnemoneSwim,
    OceanLifeSeaAnemoneTurn,
    OceanLifeSeaAnemoneDeath,
    OceanLifeBarrelSpongeSwim,
    OceanLifeBarrelSpongeTurn,
    OceanLifeBarrelSpongeDeath,
    OceanLifeSeaUrchinSwim,
    OceanLifeSeaUrchinTurn,
    OceanLifeSeaUrchinDeath,
    OceanLifeStarfishSwim,
    OceanLifeStarfishTurn,
    OceanLifeStarfishDeath,
    OceanLifeMoonJellyfishSwim,
    OceanLifeMoonJellyfishTurn,
    OceanLifeMoonJellyfishDeath,
    OceanLifeMoonJellyfishAttack,
    OceanLifeLanternJellyfishSwim,
    OceanLifeLanternJellyfishTurn,
    OceanLifeLanternJellyfishDeath,
    OceanLifeLanternJellyfishAttack,
    OceanLifeGreyWhaleSwim,
    OceanLifeGreyWhaleTurn,
    OceanLifeGreyWhaleDeath,
    OceanLifeGreyWhaleAttack,
    OceanLifeHumpbackSingerSwim,
    OceanLifeHumpbackSingerTurn,
    OceanLifeHumpbackSingerDeath,
    OceanLifeHumpbackSingerAttack,
    OceanLifeGullSwim,
    OceanLifeGullTurn,
    OceanLifeGullDeath,
    OceanLifeGullAttack,
    OceanLifeTernSwim,
    OceanLifeTernTurn,
    OceanLifeTernDeath,
    OceanLifeTernAttack,
    OceanLifeVentWormSwim,
    OceanLifeVentWormTurn,
    OceanLifeVentWormDeath,
    OceanLifeBlindFishSwim,
    OceanLifeBlindFishTurn,
    OceanLifeBlindFishDeath,
    OceanLifeBlindFishAttack,
    OceanLifeAbyssStalkerSwim,
    OceanLifeAbyssStalkerTurn,
    OceanLifeAbyssStalkerDeath,
    OceanLifeAbyssStalkerAttack,
    OceanLifeEmberKoiSwim,
    OceanLifeEmberKoiTurn,
    OceanLifeEmberKoiDeath,
    OceanLifeEmberKoiAttack,
    OceanLifeFrostWhaleFrySwim,
    OceanLifeFrostWhaleFryTurn,
    OceanLifeFrostWhaleFryDeath,
    OceanLifeFrostWhaleFryAttack,
    OceanLifeAbyssKingSwim,
    OceanLifeAbyssKingTurn,
    OceanLifeAbyssKingDeath,
    OceanLifeAbyssKingAttack,
    OceanLifeTideOracleSwim,
    OceanLifeTideOracleTurn,
    OceanLifeTideOracleDeath,
    OceanLifeTideOracleAttack,
    NavyCreakWood,
    NavySailFlap,
    NavyCannonFire,
    NavyHullHit,
    NavyWaterLapping,
    NavyCrewShout,
    NavySeaSerpentRoar,
    NavyMermaidSong,
    NavyGhostShipBell,
    NavyPirateKingTheme,
    SkyLifeWhaleCall,
    SkyLifeDrifterHum,
    SkyLifeSkylarkFlock,
    SkyLifePredatorCry,
    ThemeAshenColossus,
    ThemeStarfallHerald,
    Birdcall,
    Owl,
    Cricket1,
    Cricket2,
    Cricket3,
    Frog,
    Bees,
    RunningWaterSlow,
    Lavapool,
    /// Themed cave ambient loops, played at cave wall blocks in 3D.
    CaveMoss,
    CaveCrystal,
    CaveFungal,
    CaveIce,
    CaveLava,
    CaveAbyss,
    /// Drip and echo sets for each cave theme, plus the wind on the sky islands.
    CaveMossDrip,
    CaveMossEcho,
    CaveCrystalDrip,
    CaveCrystalEcho,
    CaveFungalDrip,
    CaveFungalEcho,
    CaveIceDrip,
    CaveIceEcho,
    CaveLavaDrip,
    CaveLavaEcho,
    CaveAbyssDrip,
    CaveAbyssEcho,
    SkyWind,
    Idle,
    Swim,
    SplashSmall,
    SplashMedium,
    SplashBig,
    Run(BlockKind),
    QuadRun(BlockKind),
    OctoRun(BlockKind),
    Roll,
    RollCancel,
    Sneak,
    Climb,
    GliderOpen,
    Glide,
    GliderClose,
    CatchAir,
    Jump,
    Fall,
    Attack(CharacterAbilityType, ToolKind),
    Wield(ToolKind),
    Unwield(ToolKind),
    Inventory(SfxInventoryEvent),
    Explosion,
    Damage,
    Death,
    Parry,
    Block,
    BreakBlock,
    PickaxeDamage,
    PickaxeDamageStrong,
    PickaxeBreakBlock,
    MiningStone,
    MiningDirt,
    MiningGrass,
    MiningWood,
    MiningSand,
    SceptreBeam,
    SkillPointGain,
    ArrowHit,
    ArrowMiss,
    ArrowShot,
    FireShot,
    NapalmShot,
    NapalmImpact,
    FireBreathShot,
    FireBreathCharge,
    PyroclasmCharge,
    PyroclasmBolt,
    FlameThrower,
    PoiseChange(PoiseState),
    GroundSlam,
    FlashFreeze,
    GigaRoar,
    IceSpikes,
    IceCrack,
    Utterance(UtteranceKind, VoiceKind),
    Lightning,
    CyclopsCharge,
    TerracottaStatueCharge,
    LaserBeam,
    Steam,
    FuseCharge,
    Music(ToolKind, AbilitySpec),
    Yeet,
    Hiss,
    LongHiss,
    Klonk,
    SmashKlonk,
    FireShockwave,
    DeepLaugh,
    Whoosh,
    Swoosh,
    GroundDig,
    PortalActivated,
    TeleportedByPortal,
    PortalHum,
    FromTheAshes,
    SurpriseEgg,
    Transformation,
    Bleep,
    Charge,
    StrigoiHead,
    BloodmoonHeiressSummon,
    TrainChugg,
    TrainChuggSteam,
    TrainAmbience,
    TrainClack,
    TrainSpeed,
    /// Sea sounds from ships, sea monsters, boarding and the Pirate King.
    Navy(NavySfxKind),
}

#[derive(Copy, Clone, Debug, PartialEq, Deserialize, Hash, Eq)]
pub enum VoiceKind {
    HumanFemale,
    HumanMale,
    BipedLarge,
    Wendigo,
    Reptile,
    Bird,
    Critter,
    Sheep,
    Pig,
    Cow,
    Canine,
    Dagon,
    Lion,
    Mindflayer,
    Marlin,
    Maneater,
    Adlet,
    Antelope,
    Alligator,
    SeaCrocodile,
    Saurok,
    Cat,
    Goat,
    Mandragora,
    Asp,
    Fungome,
    Truffler,
    Wolf,
    Wyvern,
    Phoenix,
    VampireBat,
    Legoom,
    MobBeast,
    MobChitin,
    MobCrab,
    MobCritter,
    MobFish,
    MobGiant,
    MobGoblin,
    MobRaptor,
    MobReptile,
    MobSongbird,
    MobWyvern,
    MobDragon,
    MobWyrm,
    MobElderDragon,
    MobTroll,
    MobGriffin,
    MobHydra,
    MobPhoenix,
    MobTitan,
    MobSkyWhale,
    MobSkyDrifter,
    MobSkySkylark,
    MobSkyPredator,
    MobLeviathan,
    MobAshenColossus,
    MobStarfallHerald,
    MobOceanLife,
    MobHearthwakeBoss,
    MobMossboundColossus,
    MobRimewarden,
    MobMagmaTyrant,
    MobEmberheartTitan,
    MobRegrowthHydra,
    MobAshbornPhoenix,
    MobDuskStormcaller,
    MobSunspireAbyssWarden,
    MobHearthwakeDelveAshbornWarden,
    MobHearthwakeDelveEmberrootMatron,
    MobHearthwakeDelveOldgrowthKeeper,
    MobHearthwakeDelveMillRevenant,
    MobHearthwakeDelveDeepKeepGatekeeper,
    MobHearthwakeDelveHollowWarden,
    MobHearthwakeDelveGranaryBoglight,
    MobHearthwakeDelveBellTowerRavager,
    MobHearthwakeDelveFirstFlameSentinel,
    MobHearthwakeDelveTideglassAbyssWalker,
}

pub(crate) fn voice_for_family(family: &str) -> Option<VoiceKind> {
    Some(match family {
        "beast" => VoiceKind::MobBeast,
        "chitin" => VoiceKind::MobChitin,
        "crab" => VoiceKind::MobCrab,
        "critter" => VoiceKind::MobCritter,
        "fish" => VoiceKind::MobFish,
        "giant" => VoiceKind::MobGiant,
        "goblin" => VoiceKind::MobGoblin,
        "raptor" => VoiceKind::MobRaptor,
        "reptile" => VoiceKind::MobReptile,
        "songbird" => VoiceKind::MobSongbird,
        "wyvern" => VoiceKind::MobWyvern,
        "dragon" => VoiceKind::MobDragon,
        "wyrm" => VoiceKind::MobWyrm,
        "elder_dragon" => VoiceKind::MobElderDragon,
        "troll" => VoiceKind::MobTroll,
        "griffin" => VoiceKind::MobGriffin,
        "hydra" => VoiceKind::MobHydra,
        "phoenix" => VoiceKind::MobPhoenix,
        "titan" => VoiceKind::MobTitan,
        "skywhale" => VoiceKind::MobSkyWhale,
        "skydrifter" => VoiceKind::MobSkyDrifter,
        "skyskylark" => VoiceKind::MobSkySkylark,
        "skypredator" => VoiceKind::MobSkyPredator,
        "leviathan" => VoiceKind::MobLeviathan,
        "ashen_colossus" => VoiceKind::MobAshenColossus,
        "starfall_herald" => VoiceKind::MobStarfallHerald,
        "ocean_life" => VoiceKind::MobOceanLife,
        "hearthwake_boss" => VoiceKind::MobHearthwakeBoss,
        "mossboundcolossus" => VoiceKind::MobMossboundColossus,
        "rimewardenboss" => VoiceKind::MobRimewarden,
        "magmatyrantboss" => VoiceKind::MobMagmaTyrant,
        "emberheart_titan" => VoiceKind::MobEmberheartTitan,
        "regrowth_hydra" => VoiceKind::MobRegrowthHydra,
        "ashborn_phoenix" => VoiceKind::MobAshbornPhoenix,
        "duskstormcaller" => VoiceKind::MobDuskStormcaller,
        "sunspirewarden" => VoiceKind::MobSunspireAbyssWarden,
        "hearthwake_delve_ashborn_warden" => VoiceKind::MobHearthwakeDelveAshbornWarden,
        "hearthwake_delve_emberroot_matron" => VoiceKind::MobHearthwakeDelveEmberrootMatron,
        "hearthwake_delve_oldgrowth_keeper" => VoiceKind::MobHearthwakeDelveOldgrowthKeeper,
        "hearthwake_delve_mill_revenant" => VoiceKind::MobHearthwakeDelveMillRevenant,
        "hearthwake_delve_deep_keep_gatekeeper" => VoiceKind::MobHearthwakeDelveDeepKeepGatekeeper,
        "hearthwake_delve_hollow_warden" => VoiceKind::MobHearthwakeDelveHollowWarden,
        "hearthwake_delve_granary_boglight" => VoiceKind::MobHearthwakeDelveGranaryBoglight,
        "hearthwake_delve_bell_tower_ravager" => VoiceKind::MobHearthwakeDelveBellTowerRavager,
        "hearthwake_delve_first_flame_sentinel" => VoiceKind::MobHearthwakeDelveFirstFlameSentinel,
        "hearthwake_delve_tideglass_abyss_walker" => VoiceKind::MobHearthwakeDelveTideglassAbyssWalker,
        _ => return None,
    })
}

fn overworld_voice(body: &Body) -> Option<VoiceKind> {
    let id = common::overworld_art::mob_id_for_body(body)?;
    let entry = common::overworld_art::resolve_mob_art(id)?;
    voice_for_family(&entry.sound_family)
}

/// Pick the voice for an utterance. The entity art id wins over the body
/// fallback, so mythic beasts that share a body still use their own voice.
fn overworld_voice_for(art: Option<&str>, body: &Body) -> Option<VoiceKind> {
    if let Some(art) = art
        && let Some(entry) = common::overworld_art::resolve_mob_art(art)
        && let Some(voice) = voice_for_family(&entry.sound_family)
    {
        return Some(voice);
    }
    overworld_voice(body)
}

fn body_to_voice_with_art(art: Option<&str>, body: &Body) -> Option<VoiceKind> {
    if let Some(voice) = overworld_voice_for(art, body) {
        return Some(voice);
    }
    body_to_voice_when_no_overworld(body)
}

fn body_to_voice_when_no_overworld(body: &Body) -> Option<VoiceKind> {

    Some(match body {
        Body::Humanoid(body) => match &body.body_type {
            humanoid::BodyType::Female => VoiceKind::HumanFemale,
            humanoid::BodyType::Male => VoiceKind::HumanMale,
        },
        Body::QuadrupedLow(body) => match body.species {
            quadruped_low::Species::Maneater => VoiceKind::Maneater,
            quadruped_low::Species::Alligator | quadruped_low::Species::Snaretongue => {
                VoiceKind::Alligator
            },
            quadruped_low::Species::SeaCrocodile => VoiceKind::SeaCrocodile,
            quadruped_low::Species::Dagon => VoiceKind::Dagon,
            quadruped_low::Species::Asp => VoiceKind::Asp,
            _ => return None,
        },
        Body::QuadrupedSmall(body) => match body.species {
            quadruped_small::Species::Truffler => VoiceKind::Truffler,
            quadruped_small::Species::Fungome => VoiceKind::Fungome,
            quadruped_small::Species::Sheep => VoiceKind::Sheep,
            quadruped_small::Species::Pig | quadruped_small::Species::Boar => VoiceKind::Pig,
            quadruped_small::Species::Cat => VoiceKind::Cat,
            quadruped_small::Species::Goat => VoiceKind::Goat,
            _ => VoiceKind::Critter,
        },
        Body::QuadrupedMedium(body) => match body.species {
            quadruped_medium::Species::Saber
            | quadruped_medium::Species::Tiger
            | quadruped_medium::Species::Lion
            | quadruped_medium::Species::Frostfang
            | quadruped_medium::Species::Snowleopard => VoiceKind::Lion,
            quadruped_medium::Species::Wolf => VoiceKind::Wolf,
            quadruped_medium::Species::Roshwalr
            | quadruped_medium::Species::Tarasque
            | quadruped_medium::Species::Darkhound
            | quadruped_medium::Species::Bonerattler
            | quadruped_medium::Species::Grolgar => VoiceKind::Canine,
            quadruped_medium::Species::Cattle
            | quadruped_medium::Species::Catoblepas
            | quadruped_medium::Species::Highland
            | quadruped_medium::Species::Yak
            | quadruped_medium::Species::Moose
            | quadruped_medium::Species::Dreadhorn => VoiceKind::Cow,
            quadruped_medium::Species::Antelope => VoiceKind::Antelope,
            _ => return None,
        },
        Body::BirdMedium(body) => match body.species {
            bird_medium::Species::BloodmoonBat | bird_medium::Species::VampireBat => {
                VoiceKind::VampireBat
            },
            _ => VoiceKind::Bird,
        },
        Body::BirdLarge(body) => match body.species {
            bird_large::Species::CloudWyvern
            | bird_large::Species::FlameWyvern
            | bird_large::Species::FrostWyvern
            | bird_large::Species::SeaWyvern
            | bird_large::Species::WealdWyvern => VoiceKind::Wyvern,
            bird_large::Species::Phoenix => VoiceKind::Phoenix,
            _ => VoiceKind::Bird,
        },
        Body::BipedSmall(body) => match body.species {
            biped_small::Species::Adlet => VoiceKind::Adlet,
            biped_small::Species::Mandragora => VoiceKind::Mandragora,
            biped_small::Species::Flamekeeper => VoiceKind::BipedLarge,
            biped_small::Species::GreenLegoom
            | biped_small::Species::OchreLegoom
            | biped_small::Species::PurpleLegoom
            | biped_small::Species::RedLegoom
            | biped_small::Species::UmberLegoom => VoiceKind::Legoom,
            _ => return None,
        },
        Body::BipedLarge(body) => match body.species {
            biped_large::Species::Wendigo => VoiceKind::Wendigo,
            biped_large::Species::Occultsaurok
            | biped_large::Species::Mightysaurok
            | biped_large::Species::Slysaurok => VoiceKind::Saurok,
            biped_large::Species::Mindflayer => VoiceKind::Mindflayer,
            _ => VoiceKind::BipedLarge,
        },
        Body::Theropod(_) | Body::Dragon(_) => VoiceKind::Reptile,
        Body::FishSmall(_) | Body::FishMedium(_) => VoiceKind::Marlin,
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Deserialize, Hash, Eq)]
pub enum SfxInventoryEvent {
    Collected,
    CollectedTool(ToolKind),
    CollectedItem(String),
    CollectFailed,
    Consumed(ItemKey),
    Debug,
    Dropped,
    Given,
    Swapped,
    Craft,
}

// TODO Move to a separate event mapper?
impl From<&InventoryUpdateEvent> for SfxEvent {
    fn from(value: &InventoryUpdateEvent) -> Self {
        match value {
            InventoryUpdateEvent::Collected(item) => {
                // Handle sound effects for types of collected items, falling
                // back to the default Collected event
                match &*item.kind() {
                    ItemKind::Tool(tool) => {
                        SfxEvent::Inventory(SfxInventoryEvent::CollectedTool(tool.kind))
                    },
                    ItemKind::Ingredient { .. }
                        if matches!(
                            item.item_definition_id(),
                            ItemDefinitionId::Simple(id) if id.contains("mineral.gem.")
                        ) =>
                    {
                        SfxEvent::Inventory(SfxInventoryEvent::CollectedItem(String::from(
                            "Gemstone",
                        )))
                    },
                    _ => SfxEvent::Inventory(SfxInventoryEvent::Collected),
                }
            },
            InventoryUpdateEvent::BlockCollectFailed { .. }
            | InventoryUpdateEvent::EntityCollectFailed { .. } => {
                SfxEvent::Inventory(SfxInventoryEvent::CollectFailed)
            },
            InventoryUpdateEvent::Consumed(consumable) => {
                SfxEvent::Inventory(SfxInventoryEvent::Consumed(consumable.clone()))
            },
            InventoryUpdateEvent::Debug => SfxEvent::Inventory(SfxInventoryEvent::Debug),
            InventoryUpdateEvent::Dropped => SfxEvent::Inventory(SfxInventoryEvent::Dropped),
            InventoryUpdateEvent::Given => SfxEvent::Inventory(SfxInventoryEvent::Given),
            InventoryUpdateEvent::Swapped => SfxEvent::Inventory(SfxInventoryEvent::Swapped),
            InventoryUpdateEvent::Craft => SfxEvent::Inventory(SfxInventoryEvent::Craft),
            _ => SfxEvent::Inventory(SfxInventoryEvent::Swapped),
        }
    }
}

#[derive(Deserialize, Debug)]
pub struct SfxTriggerItem {
    /// A list of SFX filepaths for this event
    pub files: Vec<String>,
    /// The time to wait before repeating this SfxEvent
    pub threshold: f32,

    #[serde(default)]
    pub subtitle: Option<String>,
}

pub type SfxTriggers = Ron<HashMap<SfxEvent, SfxTriggerItem>>;

/// Tags in descending order of priority
/// Tags lower in the list will be interrupted by tags higher in the list if no
/// channels are available
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SfxTag {
    /// Looping sfx e.g. campfires
    Looping,
    /// Hitsounds, abilities, moves
    Combat,
    /// Items, utility equipment, block interactions
    Interaction,
    /// Trains, airships, etc.
    Vehicle,
    /// NPC utterances
    Utterance,
    /// Sounds emitted by blocks meant to represent in-world entities (e.g.
    /// birds, frogs)
    Blocksound,
    /// All footsteps and some types of movement, but not movement that relates
    /// to combat
    Footstep,
    /// Unimportant sounds emitted by blocks that are meant to add to the
    /// natural soundscape (e.g. bubbling)
    Ambient,
}

pub struct SfxMgr {
    /// This is an `AssetHandle` so it is reloaded automatically
    /// when the manifest is edited.
    pub triggers: AssetHandle<SfxTriggers>,
    event_mapper: SfxEventMapper,
    last_fishing_result: Option<FishingResultView>,
}

impl Default for SfxMgr {
    fn default() -> Self {
        Self {
            triggers: Self::load_sfx_items(),
            event_mapper: SfxEventMapper::new(),
            last_fishing_result: None,
        }
    }
}

impl SfxMgr {
    pub fn maintain(
        &mut self,
        audio: &mut AudioFrontend,
        state: &State,
        player_entity: specs::Entity,
        camera: &Camera,
        terrain: &Terrain<TerrainChunk>,
        client: &Client,
        figure_mgr: &FigureMgr,
    ) {
        // Checks if the SFX volume is set to zero or audio is disabled
        // This prevents us from running all the following code unnecessarily
        if !audio.sfx_enabled() && !audio.subtitles_enabled {
            return;
        }

        let cam_pos = camera.get_pos_with_focus();

        // Sets the listener position to the camera position facing the
        // same direction as the camera
        audio.set_listener_pos(cam_pos, camera.dependents().cam_dir);

        let triggers = self.triggers.read();

        let underwater = state
            .terrain()
            .get(cam_pos.map(|e| e.floor() as i32))
            .map(|b| b.is_liquid())
            .unwrap_or(false);

        if underwater {
            audio.set_sfx_master_filter(888);
        } else {
            audio.set_sfx_master_filter(20000);
        }

        let player_pos = client.position().unwrap_or_default();

        // Fishing splash plays in the world in front of the player, so it is
        // positioned and panned like any other world sound.
        let fishing_result = client.fishing_view().result.clone();
        if fishing_result != self.last_fishing_result {
            self.last_fishing_result = fishing_result.clone();
            if let Some(result) = fishing_result {
                let splash_event = match result {
                    FishingResultView::Caught { .. } => Some(SfxEvent::SplashMedium),
                    FishingResultView::Spooked => Some(SfxEvent::SplashSmall),
                    FishingResultView::Missed => None,
                };
                if let Some(event) = splash_event {
                    let triggers = self.triggers.read();
                    let splash_pos = cam_pos + camera.dependents().cam_dir * 3.0;
                    audio.emit_sfx(
                        triggers.0.get_key_value(&event),
                        splash_pos,
                        Some(0.9),
                        SfxTag::Interaction,
                    );
                }
            }
        }

        // Update continuing sounds with player position
        if let Some(inner) = audio.inner.as_mut() {
            inner.player_pos = player_pos;
            inner.channels.sfx.iter_mut().for_each(|c| {
                if !c.is_done() {
                    c.update(player_pos)
                }
            })
        }

        self.event_mapper.maintain(
            audio,
            state,
            player_entity,
            camera,
            &triggers,
            terrain,
            client,
            figure_mgr,
        );
    }

    #[expect(clippy::single_match)]
    pub fn handle_outcome(
        &mut self,
        outcome: &Outcome,
        audio: &mut AudioFrontend,
        client: &Client,
    ) {
        if !audio.sfx_enabled() && !audio.subtitles_enabled {
            return;
        }
        let triggers = self.triggers.read();
        let uids = client.state().ecs().read_storage::<Uid>();
        if audio.get_listener().is_none() {
            return;
        }
        match outcome {
            Outcome::OverworldSfx { pos, file, volume } => {
                audio.emit_ogg_sfx(file, *pos, *volume, SfxTag::Utterance);
            }
            Outcome::OceanBossSfx { pos, sound } => {
                let event = match sound.rsplit('.').next().unwrap_or("") {
                    "kraken_roar" => Some(SfxEvent::OceanBossKrakenRoar),
                    "kraken_splash" => Some(SfxEvent::OceanBossKrakenSplash),
                    "kraken_death" => Some(SfxEvent::OceanBossKrakenDeath),
                    "leviathan_call" => Some(SfxEvent::OceanBossLeviathanRoar),
                    "leviathan_wake" => Some(SfxEvent::OceanBossLeviathanSplash),
                    "leviathan_death" => Some(SfxEvent::OceanBossLeviathanDeath),
                    "megalodon_roar" => Some(SfxEvent::OceanBossMegalodonRoar),
                    "megalodon_bite" => Some(SfxEvent::OceanBossMegalodonSplash),
                    "megalodon_death" => Some(SfxEvent::OceanBossMegalodonDeath),
                    _ => None,
                };
                if let Some(event) = event {
                    audio.emit_sfx(triggers.0.get_key_value(&event), *pos, Some(2.4), SfxTag::Combat);
                }
            },
            Outcome::NavySfx { pos, kind } => {
                let tag = match kind {
                    NavySfxKind::CannonFire
                    | NavySfxKind::HullHit
                    | NavySfxKind::BoardingClash
                    | NavySfxKind::PirateKingVoice => SfxTag::Combat,
                    NavySfxKind::WaveWash
                    | NavySfxKind::Rigging
                    | NavySfxKind::WaterLapping => SfxTag::Ambient,
                    _ => SfxTag::Utterance,
                };
                let event = SfxEvent::Navy(*kind);
                audio.emit_sfx(triggers.0.get_key_value(&event), *pos, Some(1.0), tag);
            }
            Outcome::SurvivalSfx { pos, kind } => {
                let event = match kind {
                    SurvivalSfxKind::Plant => SfxEvent::SurvivalPlant,
                    SurvivalSfxKind::Water => SfxEvent::SurvivalWater,
                    SurvivalSfxKind::Harvest => SfxEvent::SurvivalHarvest,
                    SurvivalSfxKind::CookingLoop => SfxEvent::SurvivalCookingLoop,
                    SurvivalSfxKind::CookingFinish => SfxEvent::SurvivalCookingFinish,
                };
                let tag = if matches!(kind, SurvivalSfxKind::CookingLoop) {
                    SfxTag::Looping
                } else {
                    SfxTag::Interaction
                };
                audio.emit_sfx(triggers.0.get_key_value(&event), *pos, Some(0.9), tag);
            },
            Outcome::Explosion { pos, power, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Explosion);
                audio.emit_sfx(
                    sfx_trigger_item,
                    *pos,
                    Some((power.abs() / 2.5).min(1.5)),
                    SfxTag::Combat,
                );
            },
            Outcome::Lightning { pos } => {
                let distance = pos.distance(audio.get_listener_pos());
                let power = (1.0 - distance / 6_000.0).max(0.0).powi(7);
                if power > 0.0 {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Lightning);
                    let volume = (power * 3.0).min(2.9);
                    // Delayed based on distance / speed of sound (approxmately 340 m/s)
                    audio.play_ambience_oneshot(
                        super::channel::AmbienceChannelTag::Thunder,
                        sfx_trigger_item,
                        Some(volume),
                        Some(distance / 340.0),
                    );
                }
            },
            Outcome::GroundSlam { pos, .. } | Outcome::ClayGolemDash { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::GroundSlam);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::SurpriseEgg { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::SurpriseEgg);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Interaction);
            },
            Outcome::Transformation { pos, .. } => {
                // TODO: Give this a sound
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Transformation);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Interaction);
            },
            Outcome::LaserBeam { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::LaserBeam);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::CyclopsCharge { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::CyclopsCharge);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::FlamethrowerCharge { pos, .. }
            | Outcome::TerracottaStatueCharge { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::CyclopsCharge);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::PyroclasmCharge { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::PyroclasmCharge);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::FireBreathCharge { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FireBreathCharge);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::FuseCharge { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FuseCharge);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::Charge { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::CyclopsCharge);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::FlashFreeze { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FlashFreeze);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::SummonedCreature { pos, body, .. } => {
                match body {
                    Body::BipedSmall(body) => match body.species {
                        biped_small::Species::IronDwarf => {
                            let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Bleep);
                            audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                        },
                        biped_small::Species::Boreal | biped_small::Species::Ashen => {
                            let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::GigaRoar);
                            audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                        },
                        biped_small::Species::ShamanicSpirit | biped_small::Species::Jiangshi => {
                            let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Klonk);
                            audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                        },
                        _ => {},
                    },
                    Body::BipedLarge(body) => match body.species {
                        biped_large::Species::TerracottaBesieger
                        | biped_large::Species::TerracottaPursuer => {
                            let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Klonk);
                            audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                        },
                        _ => {},
                    },
                    Body::BirdMedium(body) => match body.species {
                        bird_medium::Species::Bat => {
                            let sfx_trigger_item =
                                triggers.0.get_key_value(&SfxEvent::BloodmoonHeiressSummon);
                            audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                        },
                        _ => {},
                    },
                    Body::Crustacean(body) => match body.species {
                        crustacean::Species::SoldierCrab => {
                            let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Hiss);
                            audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                        },
                        _ => {},
                    },
                    Body::Object(object::Body::Lavathrower) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::DeepLaugh);
                        audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                    },
                    Body::Object(object::Body::SeaLantern) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::LongHiss);
                        audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                    },
                    Body::Object(object::Body::Tornado)
                    | Body::Object(object::Body::FieryTornado) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Swoosh);
                        audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                    },
                    _ => { // not mapped to sfx file
                    },
                }
            },
            Outcome::GroundDig { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::GroundDig);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Interaction);
            },
            Outcome::PortalActivated { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::PortalActivated);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Interaction);
            },
            Outcome::TeleportedByPortal { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::TeleportedByPortal);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Interaction);
            },
            Outcome::PortalHum { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::PortalHum);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(0.7), SfxTag::Interaction);
            },
            Outcome::IceSpikes { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::IceSpikes);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::IceCrack { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::IceCrack);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::Steam { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Steam);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::FireShockwave { pos, .. } | Outcome::FireLowShockwave { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FlameThrower);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::FromTheAshes { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FromTheAshes);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::ProjectileShot { pos, body, .. } => {
                match body {
                    Body::Object(
                        object::Body::Arrow
                        | object::Body::MultiArrow
                        | object::Body::ArrowSnake
                        | object::Body::ArrowTurret
                        | object::Body::ArrowClay
                        | object::Body::ArrowHeavy
                        | object::Body::BoltBesieger
                        | object::Body::HarlequinDagger
                        | object::Body::SpectralSwordSmall
                        | object::Body::SpectralSwordLarge,
                    ) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::ArrowShot);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    Body::Object(
                        object::Body::BoltFire
                        | object::Body::BoltFireBig
                        | object::Body::BoltNature
                        | object::Body::BoltIcicle
                        | object::Body::SpearIcicle
                        | object::Body::GrenadeClay
                        | object::Body::SpitPoison,
                    ) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FireShot);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    Body::Object(object::Body::NapalmShot) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::NapalmShot);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    Body::Object(object::Body::FireRing) => {},
                    Body::Object(object::Body::PyroclasmBolt) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::PyroclasmBolt);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    Body::Object(
                        object::Body::IronPikeBomb
                        | object::Body::BubbleBomb
                        | object::Body::MinotaurAxe
                        | object::Body::Pebble,
                    ) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Whoosh);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    Body::Object(
                        object::Body::LaserBeam
                        | object::Body::LaserBeamSmall
                        | object::Body::LightningBolt,
                    ) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::LaserBeam);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    Body::Object(
                        object::Body::AdletTrap | object::Body::BorealTrap | object::Body::Mine,
                    ) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Yeet);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    Body::Object(object::Body::StrigoiHead) => {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::StrigoiHead);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    },
                    _ => {
                        // not mapped to sfx file
                    },
                }
            },
            Outcome::ProjectileHit {
                pos,
                body,
                source,
                target,
                ..
            } => match body {
                Body::Object(
                    object::Body::Arrow
                    | object::Body::MultiArrow
                    | object::Body::ArrowSnake
                    | object::Body::ArrowTurret
                    | object::Body::ArrowClay
                    | object::Body::ArrowHeavy
                    | object::Body::BoltBesieger
                    | object::Body::HarlequinDagger
                    | object::Body::SpectralSwordSmall
                    | object::Body::SpectralSwordLarge
                    | object::Body::Pebble,
                ) => {
                    if target.is_none() {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::ArrowMiss);
                        audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                    } else if *source == client.uid() {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::ArrowHit);
                        audio.emit_sfx(
                            sfx_trigger_item,
                            client.position().unwrap_or(*pos),
                            Some(2.0),
                            SfxTag::Combat,
                        );
                    } else {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::ArrowHit);
                        audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                    }
                },
                Body::Object(
                    object::Body::AdletTrap
                    | object::Body::BorealTrap
                    | object::Body::Mine
                    | object::Body::StrigoiHead,
                ) => {
                    if target.is_none() {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Klonk);
                        audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                    } else if *source == client.uid() {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::SmashKlonk);
                        audio.emit_sfx(
                            sfx_trigger_item,
                            client.position().unwrap_or(*pos),
                            Some(2.0),
                            SfxTag::Combat,
                        );
                    } else {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::SmashKlonk);
                        audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                    }
                },
                Body::Object(object::Body::NapalmShot) => {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::NapalmImpact);
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(2.0), SfxTag::Combat);
                },
                _ => {},
            },
            Outcome::SkillPointGain { uid, .. } => {
                if let Some(client_uid) = uids.get(client.entity())
                    && uid == client_uid
                {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::SkillPointGain);
                    audio.emit_ui_sfx(sfx_trigger_item, Some(0.4), Some(UiChannelTag::LevelUp));
                }
            },
            Outcome::Beam { pos, specifier } => match specifier {
                beam::FrontendSpecifier::LifestealBeam
                | beam::FrontendSpecifier::Steam
                | beam::FrontendSpecifier::Poison
                | beam::FrontendSpecifier::Ink
                | beam::FrontendSpecifier::Lightning
                | beam::FrontendSpecifier::Frost
                | beam::FrontendSpecifier::Bubbles => {
                    if rand::rng().random_bool(0.5) {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::SceptreBeam);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    };
                },
                beam::FrontendSpecifier::Flamethrower
                | beam::FrontendSpecifier::Cultist
                | beam::FrontendSpecifier::PhoenixLaser
                | beam::FrontendSpecifier::FireGigasOverheat
                | beam::FrontendSpecifier::FirePillar => {
                    if rand::rng().random_bool(0.5) {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FlameThrower);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    }
                },
                beam::FrontendSpecifier::FlameWallPillar => {
                    if rand::rng().random_bool(0.02) {
                        let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::FlameThrower);
                        audio.emit_sfx(sfx_trigger_item, *pos, None, SfxTag::Combat);
                    }
                },
                beam::FrontendSpecifier::Gravewarden | beam::FrontendSpecifier::WebStrand => {},
            },
            Outcome::SpriteUnlocked { pos } => {
                // TODO: Dedicated sound effect!
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::GliderOpen);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e as f32 + 0.5),
                    Some(2.0),
                    SfxTag::Interaction,
                );
            },
            Outcome::FailedSpriteUnlock { pos } => {
                // TODO: Dedicated sound effect!
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::BreakBlock);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e as f32 + 0.5),
                    Some(2.0),
                    SfxTag::Interaction,
                );
            },
            Outcome::BreakBlock { pos, tool, color } => {
                let block = client.state().terrain().get(*pos).ok().copied();
                let profile = block
                    .as_ref()
                    .map(mining::profile_for_block)
                    .unwrap_or_else(|| mining::profile_from_color(*color, *tool));
                let sound = mining::sound_for(&profile, *tool, true, true);
                let (event, volume) = mining_sfx_event(sound);
                let sfx_trigger_item = triggers.0.get_key_value(&event);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e as f32 + 0.5),
                    Some(volume),
                    SfxTag::Interaction,
                );
            },
            Outcome::DamagedBlock {
                pos,
                stage_changed,
                tool,
            } => {
                let block = client.state().terrain().get(*pos).ok().copied();
                let profile = block
                    .as_ref()
                    .map(mining::profile_for_block)
                    .unwrap_or_else(|| mining::profile_from_color(None, *tool));
                let sound = mining::sound_for(&profile, *tool, false, *stage_changed);
                let (event, volume) = mining_sfx_event(sound);
                let sfx_trigger_item = triggers.0.get_key_value(&event);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e as f32 + 0.5),
                    Some(volume),
                    SfxTag::Interaction,
                );
            },
            Outcome::HealthChange { pos, info, .. } => {
                // Ignore positive damage (healing) and buffs for now
                if info.amount < Health::HEALTH_EPSILON
                    && !matches!(info.cause, Some(DamageSource::Buff(_)))
                {
                    let boss_hit = Self::is_boss_target(client, info.target);
                    let sfx_trigger_item = if boss_hit {
                        Self::sfx_trigger(&triggers.0, &[
                            SfxEvent::GroundSlam,
                            SfxEvent::Damage,
                            SfxEvent::Explosion,
                            SfxEvent::ArrowHit,
                        ])
                    } else {
                        triggers.0.get_key_value(&SfxEvent::Damage)
                    };
                    audio.emit_sfx(
                        sfx_trigger_item,
                        *pos,
                        Some(if boss_hit { 2.2 } else { 1.5 }),
                        SfxTag::Combat,
                    );
                }
            },
            Outcome::HitFeedback { pos, sound, .. } => {
                let trigger = match sound.as_str() {
                    "hit_blade" => Self::sfx_trigger(&triggers.0, &[SfxEvent::Damage]),
                    "hit_blunt" => Self::sfx_trigger(&triggers.0, &[SfxEvent::Block, SfxEvent::Damage]),
                    "hit_pierce" => Self::sfx_trigger(&triggers.0, &[SfxEvent::ArrowHit, SfxEvent::Damage]),
                    "hit_magic" => Self::sfx_trigger(&triggers.0, &[SfxEvent::Lightning, SfxEvent::Damage]),
                    _ => Self::sfx_trigger(&triggers.0, &[SfxEvent::PickaxeDamage, SfxEvent::Damage]),
                };
                audio.emit_sfx(trigger, *pos, Some(1.6), SfxTag::Combat);
            },
            Outcome::RealmSpecialWindup { pos, sound, .. } => {
                let trigger = if sound == "special_rare" {
                    Self::sfx_trigger(&triggers.0, &[SfxEvent::GigaRoar, SfxEvent::GroundSlam, SfxEvent::Damage])
                } else {
                    Self::sfx_trigger(&triggers.0, &[SfxEvent::GroundSlam, SfxEvent::Damage])
                };
                audio.emit_sfx(trigger, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::RealmSpecialHit { pos, .. } => {
                let trigger = Self::sfx_trigger(&triggers.0, &[SfxEvent::Explosion, SfxEvent::GroundSlam, SfxEvent::Damage]);
                audio.emit_sfx(trigger, *pos, Some(2.0), SfxTag::Combat);
            },
            Outcome::BossEvent { pos, kind } => match kind {
                BossEventKind::Enraged { .. } => {
                    let trigger = Self::sfx_trigger(&triggers.0, &[
                        SfxEvent::GigaRoar,
                        SfxEvent::DeepLaugh,
                        SfxEvent::Damage,
                    ]);
                    audio.emit_sfx(trigger, *pos, Some(2.5), SfxTag::Combat);
                },
                BossEventKind::Defeated { .. } => {
                    let trigger = Self::sfx_trigger(&triggers.0, &[
                        SfxEvent::GigaRoar,
                        SfxEvent::Death,
                        SfxEvent::Explosion,
                    ]);
                    audio.emit_sfx(trigger, *pos, Some(2.5), SfxTag::Combat);
                },
                BossEventKind::PhaseChange { .. } => {
                    let trigger = Self::sfx_trigger(&triggers.0, &[
                        SfxEvent::GigaRoar,
                        SfxEvent::Transformation,
                        SfxEvent::Explosion,
                    ]);
                    audio.emit_sfx(trigger, *pos, Some(2.4), SfxTag::Combat);
                },
                BossEventKind::Scale { .. } => {},
                BossEventKind::PortalOpened { .. } => {
                    let trigger = Self::sfx_trigger(&triggers.0, &[
                        SfxEvent::PortalActivated,
                        SfxEvent::Transformation,
                        SfxEvent::Explosion,
                    ]);
                    audio.emit_sfx(trigger, *pos, Some(2.0), SfxTag::Interaction);
                },
                BossEventKind::PortalSealed { .. } => {
                    let trigger = Self::sfx_trigger(
                        &triggers.0,
                        &[SfxEvent::Klonk, SfxEvent::Bleep, SfxEvent::Damage],
                    );
                    audio.emit_sfx(trigger, *pos, Some(1.2), SfxTag::Interaction);
                },
                BossEventKind::DelveEntered { .. } => {
                    let trigger = Self::sfx_trigger(&triggers.0, &[
                        SfxEvent::PortalActivated,
                        SfxEvent::Transformation,
                    ]);
                    audio.emit_sfx(trigger, *pos, Some(1.8), SfxTag::Interaction);
                },
                BossEventKind::DelveCleared { .. } => {
                    let trigger = Self::sfx_trigger(&triggers.0, &[
                        SfxEvent::PortalActivated,
                        SfxEvent::Explosion,
                    ]);
                    audio.emit_sfx(trigger, *pos, Some(1.8), SfxTag::Interaction);
                },
                BossEventKind::DelveFloor { lift_unlocked, .. } => {
                    let trigger = if *lift_unlocked {
                        Self::sfx_trigger(&triggers.0, &[SfxEvent::PortalActivated, SfxEvent::Transformation])
                    } else {
                        Self::sfx_trigger(&triggers.0, &[SfxEvent::Bleep, SfxEvent::GroundSlam])
                    };
                    audio.emit_sfx(trigger, *pos, Some(1.4), SfxTag::Interaction);
                }
                BossEventKind::DelveLocked { .. } | BossEventKind::DelveReset { .. } => {
                    let trigger = Self::sfx_trigger(
                        &triggers.0,
                        &[SfxEvent::Klonk, SfxEvent::Bleep],
                    );
                    audio.emit_sfx(trigger, *pos, Some(1.2), SfxTag::Interaction);
                },
            },
            Outcome::Death { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Death);
                audio.emit_sfx(sfx_trigger_item, *pos, Some(1.5), SfxTag::Combat);
            },
            Outcome::Block { pos, parry, .. } => {
                if *parry {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Parry);
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.5), SfxTag::Combat);
                } else {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Block);
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.5), SfxTag::Combat);
                }
            },
            Outcome::PoiseChange {
                pos,
                state: poise_state,
                ..
            } => match poise_state {
                PoiseState::Normal => {},
                PoiseState::Interrupted => {
                    let sfx_trigger_item = triggers
                        .0
                        .get_key_value(&SfxEvent::PoiseChange(PoiseState::Interrupted));
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.5), SfxTag::Combat);
                },
                PoiseState::Stunned => {
                    let sfx_trigger_item = triggers
                        .0
                        .get_key_value(&SfxEvent::PoiseChange(PoiseState::Stunned));
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.5), SfxTag::Combat);
                },
                PoiseState::Dazed => {
                    let sfx_trigger_item = triggers
                        .0
                        .get_key_value(&SfxEvent::PoiseChange(PoiseState::Dazed));
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.5), SfxTag::Combat);
                },
                PoiseState::KnockedDown => {
                    let sfx_trigger_item = triggers
                        .0
                        .get_key_value(&SfxEvent::PoiseChange(PoiseState::KnockedDown));
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.5), SfxTag::Combat);
                },
            },
            Outcome::Utterance { pos, kind, body, art } => {
                if let Some(voice) = body_to_voice_with_art(art.as_deref(), body) {
                    let sfx_trigger_item =
                        triggers.0.get_key_value(&SfxEvent::Utterance(*kind, voice));
                    if let Some(sfx_trigger_item) = sfx_trigger_item {
                        let pitch = mob_utterance_pitch(client, *pos, body);
                        // TODO: Dirty hack to turn down the volume of one creature. Need another
                        // way to do this.
                        if matches!(voice, VoiceKind::Wolf) {
                            audio.emit_sfx_with_pitch(
                                Some(sfx_trigger_item),
                                *pos,
                                Some(0.75),
                                SfxTag::Combat,
                                pitch,
                            );
                        } else {
                            audio.emit_sfx_with_pitch(
                                Some(sfx_trigger_item),
                                *pos,
                                Some(1.5),
                                SfxTag::Utterance,
                                pitch,
                            );
                        }
                    } else {
                        debug!(
                            "No utterance sound effect exists for ({:?}, {:?})",
                            kind, voice
                        );
                    }
                }
            },
            Outcome::Glider { pos, wielded } => {
                if *wielded {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::GliderOpen);
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.0), SfxTag::Interaction);
                } else {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::GliderClose);
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(1.0), SfxTag::Interaction);
                }
            },
            Outcome::SpriteDelete {
                pos,
                sprite: SpriteKind::SeaUrchin,
            } => {
                let pos = pos.map(|e| e as f32 + 0.5);
                let power = (0.6 - pos.distance(audio.get_listener_pos()) / 5_000.0)
                    .max(0.0)
                    .powi(7);
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Explosion);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos,
                    Some((power.abs() / 2.5).min(0.3)),
                    SfxTag::Combat,
                );
            },
            Outcome::Whoosh { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Whoosh);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e + 0.5),
                    Some(3.0),
                    SfxTag::Combat,
                );
            },
            Outcome::Swoosh { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Swoosh);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e + 0.5),
                    Some(3.0),
                    SfxTag::Combat,
                );
            },
            Outcome::Slash { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::SmashKlonk);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e + 0.5),
                    Some(3.0),
                    SfxTag::Combat,
                );
            },
            Outcome::Bleep { pos, .. } => {
                let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Bleep);
                audio.emit_sfx(
                    sfx_trigger_item,
                    pos.map(|e| e + 0.5),
                    Some(3.0),
                    SfxTag::Combat,
                );
            },
            Outcome::HeadLost { uid, .. } => {
                let positions = client.state().ecs().read_storage::<common::comp::Pos>();
                if let Some(pos) = client
                    .state()
                    .ecs()
                    .read_resource::<common::uid::IdMaps>()
                    .uid_entity(*uid)
                    .and_then(|entity| positions.get(entity))
                {
                    let sfx_trigger_item = triggers.0.get_key_value(&SfxEvent::Death);
                    audio.emit_sfx(sfx_trigger_item, pos.0, Some(2.0), SfxTag::Combat);
                } else {
                    error!("Couldn't get position of entity that lost head");
                }
            },
            Outcome::Splash { vel, pos, mass, .. } => {
                let magnitude = (-vel.z).max(0.0);
                let energy = mass * magnitude;

                if energy > 0.0 {
                    let (sfx, volume) = if energy < 10.0 {
                        (SfxEvent::SplashSmall, (energy / 20.0).max(0.25))
                    } else if energy < 100.0 {
                        (SfxEvent::SplashMedium, ((energy - 10.0) / 50.0 + 0.9))
                    } else {
                        (
                            SfxEvent::SplashBig,
                            ((energy / 100.0).sqrt() + 0.5).min(2.0),
                        )
                    };
                    let sfx_trigger_item = triggers.0.get_key_value(&sfx);
                    audio.emit_sfx(sfx_trigger_item, *pos, Some(volume), SfxTag::Footstep);
                }
            },
            _ => {},
        }
    }

    fn sfx_clip_exists(asset_id: &str) -> bool {
        let relative = asset_id
            .strip_prefix("voxygen.audio.sfx.")
            .unwrap_or(asset_id);
        let path = common::assets::ASSETS_PATH
            .join("voxygen")
            .join("audio")
            .join("sfx")
            .join(format!("{}.ogg", relative.replace('.', "/")));
        path.is_file()
    }

    /// Pick the first trigger whose audio clip exists, so a missing clip falls
    /// back to the next existing sound instead of failing to play.
    fn sfx_trigger<'a>(
        triggers: &'a HashMap<SfxEvent, SfxTriggerItem>,
        candidates: &[SfxEvent],
    ) -> Option<(&'a SfxEvent, &'a SfxTriggerItem)> {
        candidates.iter().find_map(|event| {
            let (key, item) = triggers.get_key_value(event)?;
            item.files
                .iter()
                .any(|file| Self::sfx_clip_exists(file))
                .then_some((key, item))
        })
    }

    fn is_boss_target(client: &Client, uid: Uid) -> bool {
        let ecs = client.state().ecs();
        let Some(entity) = ecs
            .read_resource::<common::uid::IdMaps>()
            .uid_entity(uid)
        else {
            return false;
        };
        ecs.read_storage::<Stats>()
            .get(entity)
            .is_some_and(|stats| common::bosses::boss_for_content(&stats.name).is_some())
    }

    fn load_sfx_items() -> AssetHandle<SfxTriggers> {
        SfxTriggers::load_or_insert_with("voxygen.audio.sfx", |error| {
            warn!(
                "Error reading sfx config file, sfx will not be available: {:#?}",
                error
            );

            SfxTriggers::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::credits::Credits;

    use super::*;
    use chumsky::container::Seq;
    use common::assets::{self, AssetExt, Ron};
    use std::{fs, path::PathBuf};

    #[test]
    fn test_load_sfx_triggers() { let _ = SfxTriggers::load_expect("voxygen.audio.sfx"); }

    #[test]
    fn new_sfx_credited() {
        let sfx_path = assets::ASSETS_PATH.join(std::path::PathBuf::from("voxygen/audio/sfx/"));
        sfx_path.try_exists().unwrap_or_else(|_| {
            panic!(
                "{}/voxygen/audio/sfx does not exist",
                assets::ASSETS_PATH.display()
            )
        });
        let mut files = Vec::new();
        list_files(sfx_path.clone(), &mut files);

        let credits = Ron::<Credits>::load_expect_cloned("credits").into_inner();
        let mut sounds = Vec::new();
        for credit in &credits.sounds {
            sounds.append(
                &mut credit
                    .files
                    .iter()
                    .map(|f| sfx_path.clone().join(f))
                    .collect::<Vec<PathBuf>>(),
            )
        }
        for file in files.iter() {
            if !sounds.contains(file) {
                panic!(
                    "{} was not found in credits. Credit the authors of the sound in \
                     assets/credits.ron!",
                    file.display(),
                );
            }
        }
    }

    fn list_files(path: PathBuf, buffer: &mut Vec<PathBuf>) {
        for dir in fs::read_dir(path).expect("Could not read directory") {
            if dir
                .as_ref()
                .expect("Could not read file entry")
                .file_type()
                .expect("Could not read filetype")
                .is_dir()
            {
                list_files(dir.unwrap().path(), buffer);
            } else {
                buffer.push(dir.as_ref().unwrap().path());
            }
        }
    }
}

/// Baby overworld mobs use a smaller scale than their adult. Find the entity
/// that made the sound and raise its pitch when it is a baby.
fn mob_utterance_pitch(client: &Client, pos: Vec3<f32>, body: &Body) -> f32 {
    if overworld_voice(body).is_none() {
        return 1.0;
    }
    let ecs = client.state().ecs();
    let positions = ecs.read_storage::<common::comp::Pos>();
    let bodies = ecs.read_storage::<Body>();
    let scales = ecs.read_storage::<common::comp::Scale>();
    let mut best: Option<(f32, f32)> = None;
    for (entity_pos, entity_body, scale) in (&positions, &bodies, &scales).join() {
        if entity_body != body {
            continue;
        }
        let dist_sq = entity_pos.0.distance_squared(pos);
        if dist_sq < 4.0 && best.is_none_or(|(best_dist, _)| dist_sq < best_dist) {
            best = Some((dist_sq, scale.0));
        }
    }
    match best {
        Some((_, scale)) if scale < 0.9 => (1.0 + (1.0 - scale) * 0.85).clamp(1.0, 1.5),
        _ => 1.0,
    }
}

fn mining_sfx_event(sound: MiningSound) -> (SfxEvent, f32) {
    let volume = sound.volume();
    let event = match sound.material {
        MiningMaterial::Stone => match sound.tool {
            ToolClass::Pick => {
                if sound.breaking {
                    SfxEvent::PickaxeBreakBlock
                } else if sound.strong {
                    SfxEvent::PickaxeDamageStrong
                } else {
                    SfxEvent::PickaxeDamage
                }
            },
            _ => SfxEvent::MiningStone,
        },
        MiningMaterial::Metal => match sound.tool {
            ToolClass::Pick => {
                if sound.breaking {
                    SfxEvent::PickaxeBreakBlock
                } else if sound.strong {
                    SfxEvent::PickaxeDamageStrong
                } else {
                    SfxEvent::PickaxeDamage
                }
            },
            _ => SfxEvent::Klonk,
        },
        MiningMaterial::Glass => SfxEvent::IceCrack,
        MiningMaterial::Dirt => match sound.tool {
            ToolClass::Shovel => SfxEvent::GroundDig,
            _ => SfxEvent::MiningDirt,
        },
        MiningMaterial::Grass => SfxEvent::MiningGrass,
        MiningMaterial::Wood => SfxEvent::MiningWood,
        MiningMaterial::Sand => SfxEvent::MiningSand,
    };
    (event, volume)
}
