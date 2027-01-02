//! Character creation page model: race choice, class choice, body sliders,
//! name, then a summary with a Start button.
//!
//! The finished draft is the same payload the game server accepts from the
//! normal character screen: alias, main hand item, off hand item, a real
//! `comp::Body::Humanoid`, hardcore flag and optional start site.

use common::{
    comp::{
        self,
        humanoid::{Body, BodyType, Species, ALL_BODY_TYPES, ALL_SPECIES},
    },
    character::MAX_NAME_LENGTH,
};

/// The five pages of the creation flow plus the final summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreationStep {
    Race,
    Class,
    Body,
    Name,
    Summary,
}

impl CreationStep {
    pub const ALL: [CreationStep; 5] = [
        CreationStep::Race,
        CreationStep::Class,
        CreationStep::Body,
        CreationStep::Name,
        CreationStep::Summary,
    ];

    pub fn title(self) -> &'static str {
        match self {
            CreationStep::Race => "Choose a Race",
            CreationStep::Class => "Choose a Class",
            CreationStep::Body => "Body and Look",
            CreationStep::Name => "Choose a Name",
            CreationStep::Summary => "Summary",
        }
    }

    pub fn index(self) -> usize { Self::ALL.iter().position(|s| *s == self).unwrap_or(0) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaceInfo {
    pub species: Species,
    pub name: &'static str,
    pub description: &'static str,
    /// Portrait asset key for the preview image in the menu.
    pub preview_asset: &'static str,
}

const RACE_INFO: [RaceInfo; 6] = [
    RaceInfo {
        species: Species::Human,
        name: "Human",
        description: "Balanced and adaptable. Humans settle in every land of the Shattered Realms.",
        preview_asset: "voxygen.element.ui.char_select.portraits.human_m",
    },
    RaceInfo {
        species: Species::Orc,
        name: "Orc",
        description: "Strong and bold. Orcs value honour in battle and loyalty to their clan.",
        preview_asset: "voxygen.element.ui.char_select.portraits.orc_m",
    },
    RaceInfo {
        species: Species::Elf,
        name: "Elf",
        description: "Swift and keen-eyed. Elves keep old lore in the deep forests.",
        preview_asset: "voxygen.element.ui.char_select.portraits.elf_m",
    },
    RaceInfo {
        species: Species::Dwarf,
        name: "Dwarf",
        description: "Stout and sturdy. Dwarves carve great halls beneath the mountains.",
        preview_asset: "voxygen.element.ui.char_select.portraits.dwarf_m",
    },
    RaceInfo {
        species: Species::Danari,
        name: "Danari",
        description: "Curious and nimble. Danari travel far and learn fast.",
        preview_asset: "voxygen.element.ui.char_select.portraits.danari_m",
    },
    RaceInfo {
        species: Species::Draugr,
        name: "Draugr",
        description: "Undying and grim. Draugr walk again with cold purpose.",
        preview_asset: "voxygen.element.ui.char_select.portraits.ud_m",
    },
];

pub fn all_races() -> &'static [RaceInfo] { &RACE_INFO }

pub fn race_info(species: Species) -> &'static RaceInfo {
    RACE_INFO
        .iter()
        .find(|r| r.species == species)
        .unwrap_or(&RACE_INFO[0])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarterClass {
    Warrior,
    Knight,
    AxeWarrior,
    HammerWarrior,
    Archer,
    Mage,
}

impl StarterClass {
    pub const ALL: [StarterClass; 6] = [
        StarterClass::Warrior,
        StarterClass::Knight,
        StarterClass::AxeWarrior,
        StarterClass::HammerWarrior,
        StarterClass::Archer,
        StarterClass::Mage,
    ];

    pub fn name(self) -> &'static str {
        match self {
            StarterClass::Warrior => "Warrior",
            StarterClass::Knight => "Knight",
            StarterClass::AxeWarrior => "Axe Warrior",
            StarterClass::HammerWarrior => "Hammer Warrior",
            StarterClass::Archer => "Archer",
            StarterClass::Mage => "Mage",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            StarterClass::Warrior => "Sword and shield. A steady first weapon for any fight.",
            StarterClass::Knight => "Twin blades. Fast strikes and quick feet.",
            StarterClass::AxeWarrior => "Axe. Heavy cuts that break a foe's guard.",
            StarterClass::HammerWarrior => "Hammer. Slow swings with strong blows.",
            StarterClass::Archer => "Bow. Fight from afar and keep your distance.",
            StarterClass::Mage => "Staff. Call fire and frost from a safe spot.",
        }
    }

    pub fn mainhand(self) -> &'static str {
        match self {
            StarterClass::Warrior => "common.items.weapons.sword.starter",
            StarterClass::Knight => "common.items.weapons.sword_1h.starter",
            StarterClass::AxeWarrior => "common.items.weapons.axe.starter_axe",
            StarterClass::HammerWarrior => "common.items.weapons.hammer.starter_hammer",
            StarterClass::Archer => "common.items.weapons.bow.starter",
            StarterClass::Mage => "common.items.weapons.staff.starter_staff",
        }
    }

    pub fn offhand(self) -> Option<&'static str> {
        match self {
            StarterClass::Knight => Some("common.items.weapons.sword_1h.starter"),
            _ => None,
        }
    }
}

/// A finished creation draft, ready to send through `Client::create_character`.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingCharacter {
    pub alias: String,
    pub mainhand: Option<String>,
    pub offhand: Option<String>,
    pub body: comp::Body,
    pub hardcore: bool,
}

/// Creation draft in page order.
#[derive(Clone, Debug)]
pub struct CharacterDraft {
    pub step: CreationStep,
    pub species_index: usize,
    pub body_type_index: usize,
    pub class_index: usize,
    pub hair_style: u8,
    pub beard: u8,
    pub eyes: u8,
    pub accessory: u8,
    pub hair_color: u8,
    pub skin: u8,
    pub eye_color: u8,
    pub height_scale: u8,
    pub name: String,
    pub hardcore: bool,
    pub error: Option<String>,
}

impl Default for CharacterDraft {
    fn default() -> Self { Self::new() }
}

impl CharacterDraft {
    pub fn new() -> Self {
        Self {
            step: CreationStep::Race,
            species_index: RACE_INFO.iter().position(|r| r.species == Species::Human).unwrap_or(0),
            body_type_index: 0,
            class_index: 0,
            hair_style: 0,
            beard: 0,
            eyes: 0,
            accessory: 0,
            hair_color: 0,
            skin: 128,
            eye_color: 0,
            height_scale: 128,
            name: String::new(),
            hardcore: false,
            error: None,
        }
    }

    pub fn race(&self) -> &'static RaceInfo {
        RACE_INFO
            .get(self.species_index)
            .unwrap_or(&RACE_INFO[0])
    }

    pub fn body_type(&self) -> BodyType {
        ALL_BODY_TYPES
            .get(self.body_type_index)
            .copied()
            .unwrap_or(BodyType::Male)
    }

    pub fn class(&self) -> StarterClass {
        StarterClass::ALL[self.class_index.min(StarterClass::ALL.len() - 1)]
    }

    pub fn set_race(&mut self, index: usize) {
        self.species_index = index.min(RACE_INFO.len() - 1);
        self.clamp_body_sliders();
    }

    pub fn set_class(&mut self, index: usize) {
        self.class_index = index.min(StarterClass::ALL.len() - 1);
    }

    pub fn set_body_type(&mut self, index: usize) {
        self.body_type_index = index.min(ALL_BODY_TYPES.len() - 1);
        self.clamp_body_sliders();
    }

    fn clamp_body_sliders(&mut self) {
        let species = self.race().species;
        let body_type = self.body_type();
        let cap = |v: &mut u8, max: u8| {
            if *v > max {
                *v = max;
            }
        };
        cap(&mut self.hair_style, species.num_hair_styles(body_type).saturating_sub(1) as u8);
        cap(&mut self.eyes, species.num_eyes(body_type).saturating_sub(1) as u8);
        cap(&mut self.accessory, species.num_accessories(body_type).saturating_sub(1) as u8);
        cap(&mut self.beard, species.num_beards(body_type).saturating_sub(1) as u8);
        self.hair_color = self.hair_color.min(63);
        self.eye_color = self.eye_color.min(7);
    }

    /// Build a real humanoid body from the sliders.
    pub fn body(&self) -> Body {
        Body {
            species: self.race().species,
            body_type: self.body_type(),
            hair_style: self.hair_style,
            beard: self.beard,
            eyes: self.eyes,
            accessory: self.accessory,
            hair_color: self.hair_color,
            skin: self.skin,
            eye_color: self.eye_color,
            height_scale: self.height_scale,
        }
    }

    /// Check the name: not empty, at most 20 characters, and allowed by the
    /// same rule the game server uses for player aliases.
    pub fn name_error(&self) -> Option<String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Some("Enter a name before you continue.".to_string());
        }
        if name.chars().count() > MAX_NAME_LENGTH {
            return Some(format!("Names can have at most {MAX_NAME_LENGTH} characters."));
        }
        if !common::character::verify_character_name(name) {
            return Some(format!("Names can have at most {MAX_NAME_LENGTH} characters."));
        }
        if let Err(err) = common::comp::Player::alias_validate(name) {
            return Some(match err {
                common::comp::AliasError::ForbiddenCharacters => {
                    "That name has a character that is not allowed. Use letters and numbers.".to_string()
                }
                common::comp::AliasError::TooLong => {
                    format!("Names can have at most {MAX_NAME_LENGTH} characters.")
                }
            });
        }
        None
    }

    /// Change the name as the player types.
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into().chars().take(MAX_NAME_LENGTH).collect();
        self.error = None;
    }

    /// Go to the next page. On Summary this returns true after validating.
    pub fn next(&mut self) -> bool {
        match self.step {
            CreationStep::Race => self.step = CreationStep::Class,
            CreationStep::Class => self.step = CreationStep::Body,
            CreationStep::Body => self.step = CreationStep::Name,
            CreationStep::Name => {
                if let Some(err) = self.name_error() {
                    self.error = Some(err);
                    return false;
                }
                self.error = None;
                self.step = CreationStep::Summary;
            }
            CreationStep::Summary => return self.can_start(),
        }
        true
    }

    /// Go back one page. Returns false on the first page.
    pub fn back(&mut self) -> bool {
        let idx = self.step.index();
        if idx == 0 {
            return false;
        }
        self.step = CreationStep::ALL[idx - 1];
        true
    }

    pub fn can_start(&self) -> bool {
        self.step == CreationStep::Summary && self.name_error().is_none()
    }

    /// Move one body slider by a small step. Returns true when it changed.
    pub fn adjust_slider(&mut self, key: &str, delta: i32) -> bool {
        let step = |v: u8, d: i32, max: u8| -> u8 {
            let next = (v as i32 + d).clamp(0, max as i32) as u8;
            next
        };
        let before = (
            self.hair_style,
            self.beard,
            self.eyes,
            self.accessory,
            self.hair_color,
            self.skin,
            self.eye_color,
            self.height_scale,
        );
        match key {
            "hair_style" => self.hair_style = step(self.hair_style, delta, 31),
            "beard" => self.beard = step(self.beard, delta, 15),
            "eyes" => self.eyes = step(self.eyes, delta, 7),
            "accessory" => self.accessory = step(self.accessory, delta, 15),
            "hair_color" => self.hair_color = step(self.hair_color, delta, 63),
            "skin" => self.skin = step(self.skin, delta.saturating_mul(4), 255),
            "eye_color" => self.eye_color = step(self.eye_color, delta, 7),
            "height_scale" => self.height_scale = step(self.height_scale, delta.saturating_mul(4), 255),
            _ => return false,
        }
        self.clamp_body_sliders();
        before
            != (
                self.hair_style,
                self.beard,
                self.eyes,
                self.accessory,
                self.hair_color,
                self.skin,
                self.eye_color,
                self.height_scale,
            )
    }

    /// Summary lines shown on the last page.
    pub fn summary_lines(&self) -> Vec<String> {
        let body = self.body();
        vec![
            format!("Name: {}", self.name.trim()),
            format!("Race: {}", self.race().name),
            format!("Body type: {:?}", body.body_type),
            format!("Class: {}", self.class().name()),
            format!("Weapon: {}", self.class().mainhand()),
            format!("Height scale: {}", self.height_scale),
            format!("Hardcore: {}", if self.hardcore { "yes" } else { "no" }),
        ]
    }

    /// Build the real character payload. Returns None until the Summary page
    /// and a valid name are ready.
    pub fn finish(&self) -> Option<PendingCharacter> {
        if !self.can_start() {
            return None;
        }
        Some(PendingCharacter {
            alias: self.name.trim().to_string(),
            mainhand: Some(self.class().mainhand().to_string()),
            offhand: self.class().offhand().map(str::to_string),
            body: comp::Body::Humanoid(self.body()),
            hardcore: self.hardcore,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn race_list_has_all_six_real_races_with_descriptions_and_previews() {
        let races = all_races();
        assert_eq!(races.len(), 6);
        for species in ALL_SPECIES {
            let info = race_info(species);
            assert_eq!(info.species, species);
            assert!(!info.name.is_empty());
            assert!(info.description.len() > 20);
            assert!(info.preview_asset.starts_with("voxygen.element.ui.char_select.portraits."));
        }
        let names: Vec<&str> = races.iter().map(|r| r.name).collect();
        for expected in ["Human", "Orc", "Elf", "Dwarf", "Danari", "Draugr"] {
            assert!(names.contains(&expected), "missing race {expected}");
        }
    }

    #[test]
    fn full_flow_ends_in_a_real_playable_character() {
        let mut draft = CharacterDraft::new();
        assert_eq!(draft.step, CreationStep::Race);
        assert!(!draft.back());
        assert!(draft.finish().is_none());

        // Page 1: race. Pick Orc.
        let orc = all_races().iter().position(|r| r.name == "Orc").unwrap();
        draft.set_race(orc);
        assert!(draft.next());
        assert_eq!(draft.step, CreationStep::Class);

        // Page 2: class. Pick Archer (bow).
        let archer = StarterClass::ALL.iter().position(|c| *c == StarterClass::Archer).unwrap();
        draft.set_class(archer);
        assert!(draft.next());
        assert_eq!(draft.step, CreationStep::Body);

        // Page 3: body sliders.
        draft.set_body_type(1);
        draft.hair_style = 1;
        draft.height_scale = 200;
        draft.skin = 99;
        assert!(draft.next());
        assert_eq!(draft.step, CreationStep::Name);

        // Page 4: name validation blocks an empty or overlong name.
        draft.set_name("   ");
        assert!(draft.name_error().is_some());
        assert!(!draft.next());
        assert_eq!(draft.step, CreationStep::Name);
        draft.set_name("x".repeat(30));
        assert_eq!(draft.name.chars().count(), MAX_NAME_LENGTH);
        draft.set_name("Grishnak");
        assert!(draft.next());
        assert_eq!(draft.step, CreationStep::Summary);

        // Page 5: summary lists the choices, then Start makes the payload.
        let summary = draft.summary_lines().join("\n");
        assert!(summary.contains("Grishnak"));
        assert!(summary.contains("Orc"));
        assert!(summary.contains("Archer"));
        assert!(draft.can_start());
        let pending = draft.finish().expect("summary must produce a character");
        assert_eq!(pending.alias, "Grishnak");
        assert_eq!(pending.mainhand.as_deref(), Some("common.items.weapons.bow.starter"));
        assert_eq!(pending.offhand, None);
        match pending.body {
            comp::Body::Humanoid(body) => {
                assert_eq!(body.species, Species::Orc);
                assert_eq!(body.height_scale, 200);
                assert_eq!(body.skin, 99);
                assert_eq!(body.hair_style, 1);
            }
            _ => panic!("character body must be humanoid"),
        }
        // A body can be copied like the game does when it sends the character.
        let copied = pending.body;
        assert!(matches!(copied, comp::Body::Humanoid(_)));
        assert!(draft.next());
        assert_eq!(draft.finish().unwrap().alias, "Grishnak");

        // Back paging walks through the pages again.
        draft.step = CreationStep::Summary;
        assert!(draft.back());
        assert_eq!(draft.step, CreationStep::Name);
        assert!(draft.back());
        assert!(draft.back());
        assert!(draft.back());
        assert_eq!(draft.step, CreationStep::Race);
    }

    #[test]
    fn bad_names_are_rejected() {
        let mut draft = CharacterDraft::new();
        draft.step = CreationStep::Name;
        draft.set_name("");
        assert!(draft.name_error().is_some());
        draft.set_name("bad name");
        assert!(draft.name_error().is_some());
        draft.set_name("GoodName");
        assert!(draft.name_error().is_none());
    }

    #[test]
    fn every_class_has_a_real_starter_weapon() {
        for class in StarterClass::ALL {
            assert!(class.mainhand().starts_with("common.items.weapons."));
            assert!(!class.name().is_empty());
            assert!(!class.description().is_empty());
            if let Some(offhand) = class.offhand() {
                assert!(offhand.starts_with("common.items.weapons."));
            }
        }
    }
}
