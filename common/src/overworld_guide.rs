//! Shared helpers for the overworld starter guide:
//! - plain-language death lines,
//! - the nearest delve or nest marker for the map and compass,
//! - the three Survival starter goals.

use crate::map::{Marker, MarkerKind};
use vek::Vec2;

/// Cause of a player's death, in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeathCause {
    Falling,
    Attack { kind: Option<String> },
    Buff { name: String },
    Other,
}

impl DeathCause {
    pub fn from_parts(source: &str, attack_kind: Option<&str>, buff: Option<&str>) -> Self {
        match source {
            "falling" => DeathCause::Falling,
            "buff" => DeathCause::Buff {
                name: buff.unwrap_or("an effect").to_owned(),
            },
            "attack" => DeathCause::Attack {
                kind: attack_kind.map(str::to_owned),
            },
            _ => DeathCause::Other,
        }
    }
}

/// Build the plain-language death line. Examples:
/// - `Killed by a wolf (melee)`
/// - `Fell from a height`
/// - `Killed by a creature (projectile)`
pub fn death_line(killer: Option<&str>, cause: &DeathCause) -> String {
    let killer = killer.map(str::trim).filter(|name| !name.is_empty());
    match cause {
        DeathCause::Falling => "Fell from a height".to_owned(),
        DeathCause::Buff { name } => match killer {
            Some(killer) => format!("Killed by {killer} ({name})"),
            None => format!("Killed by {name}"),
        },
        DeathCause::Attack { kind } => match (killer, kind) {
            (Some(killer), Some(kind)) => format!("Killed by {killer} ({kind})"),
            (Some(killer), None) => format!("Killed by {killer}"),
            (None, Some(kind)) => format!("Killed by a trap ({kind})"),
            (None, None) => "Killed by a trap".to_owned(),
        },
        DeathCause::Other => match killer {
            Some(killer) => format!("Killed by {killer}"),
            None => "Died".to_owned(),
        },
    }
}

/// True for delve and nest markers: a new player can walk toward these.
pub fn is_delve_or_nest(kind: &MarkerKind) -> bool {
    matches!(
        kind,
        MarkerKind::Delve
            | MarkerKind::Cave
            | MarkerKind::Gnarling
            | MarkerKind::Adlet
            | MarkerKind::Haniwa
            | MarkerKind::ChapelSite
            | MarkerKind::Terracotta
            | MarkerKind::DwarvenMine
            | MarkerKind::Cultist
            | MarkerKind::Sahagin
            | MarkerKind::VampireCastle
            | MarkerKind::Myrmidon
    )
}

/// Fallback display name for a marker kind.
pub fn marker_kind_name(kind: &MarkerKind) -> &'static str {
    match kind {
        MarkerKind::Delve => "Delve",
        MarkerKind::Cave => "Nest",
        MarkerKind::Gnarling => "Gnarling nest",
        MarkerKind::Adlet => "Adlet nest",
        MarkerKind::Haniwa => "Haniwa delve",
        MarkerKind::ChapelSite => "Sea chapel",
        MarkerKind::Terracotta => "Terracotta delve",
        MarkerKind::DwarvenMine => "Dwarven mine",
        MarkerKind::Cultist => "Cultist hideout",
        MarkerKind::Sahagin => "Sahagin nest",
        MarkerKind::VampireCastle => "Vampire castle",
        MarkerKind::Myrmidon => "Myrmidon temple",
        MarkerKind::Town => "Town",
        MarkerKind::Castle => "Castle",
        _ => "Unknown place",
    }
}

/// Nearest delve or nest to `from` in world map coordinates.
pub fn nearest_delve_or_nest<'a>(
    markers: impl Iterator<Item = &'a Marker>,
    from: Vec2<f32>,
) -> Option<(&'a Marker, f32)> {
    let mut best: Option<(&Marker, f32)> = None;
    for marker in markers {
        if !is_delve_or_nest(&marker.kind) {
            continue;
        }
        let dist = marker.wpos.distance(from);
        if best.is_none_or(|(_, best_dist)| dist < best_dist) {
            best = Some((marker, dist));
        }
    }
    best
}

/// Compass direction in plain words from one world map point to another.
pub fn compass_direction(from: Vec2<f32>, to: Vec2<f32>) -> &'static str {
    let delta = to - from;
    if delta.magnitude_squared() < f32::EPSILON {
        return "here";
    }
    // World map: +X is east, +Y is north.
    let angle = delta.x.atan2(delta.y).to_degrees();
    let sector = (((angle + 360.0 + 22.5) / 45.0).floor() as i32) % 8;
    match sector {
        0 => "north",
        1 => "north-east",
        2 => "east",
        3 => "south-east",
        4 => "south",
        5 => "south-west",
        6 => "west",
        _ => "north-west",
    }
}

/// The three Survival starter goals, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarterGoal {
    GetWood,
    MakeTool,
    FindTown,
}

impl StarterGoal {
    pub const ALL: [StarterGoal; 3] = [
        StarterGoal::GetWood,
        StarterGoal::MakeTool,
        StarterGoal::FindTown,
    ];

    pub fn index(self) -> usize {
        match self {
            StarterGoal::GetWood => 0,
            StarterGoal::MakeTool => 1,
            StarterGoal::FindTown => 2,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            StarterGoal::GetWood => "Get wood (pick up or chop a log)",
            StarterGoal::MakeTool => "Make a tool (craft or hold a tool)",
            StarterGoal::FindTown => "Find a town",
        }
    }
}

/// True when an item definition id counts as wood for the first goal.
pub fn is_wood_item(item_def_id: &str) -> bool {
    let id = item_def_id.to_ascii_lowercase();
    id.contains("log")
        || id.contains("wood")
        || id.ends_with(".twigs")
        || id.ends_with("/twigs")
        || id.contains("branch")
        || id.contains("stick")
}

/// Distance in meters and compass direction from spawn to nearest delve/nest.
pub fn guide_marker_line<'a>(
    markers: impl Iterator<Item = &'a Marker>,
    spawn: Vec2<f32>,
) -> Option<(String, f32, &'static str)> {
    nearest_delve_or_nest(markers, spawn).map(|(marker, dist)| {
        let name = marker
            .label
            .as_ref()
            .and_then(|label| label.as_plain())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| marker_kind_name(&marker.kind).to_owned());
        (name, dist, compass_direction(spawn, marker.wpos))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn death_line_names_killer_and_type() {
        let attack = DeathCause::from_parts("attack", Some("melee"), None);
        assert_eq!(death_line(Some("a wolf"), &attack), "Killed by a wolf (melee)");
        assert_eq!(death_line(None, &attack), "Killed by a trap (melee)");
        let falling = DeathCause::from_parts("falling", None, None);
        assert_eq!(death_line(Some("the ground"), &falling), "Fell from a height");
        let buff = DeathCause::from_parts("buff", None, Some("burning"));
        assert_eq!(death_line(None, &buff), "Killed by burning");
        assert_eq!(death_line(Some("a wolf"), &DeathCause::Other), "Killed by a wolf");
        assert_eq!(death_line(None, &DeathCause::Other), "Died");
    }

    #[test]
    fn starter_goals_are_three_and_ordered() {
        assert_eq!(StarterGoal::ALL.len(), 3);
        assert_eq!(StarterGoal::GetWood.index(), 0);
        assert_eq!(StarterGoal::MakeTool.index(), 1);
        assert_eq!(StarterGoal::FindTown.index(), 2);
        assert!(is_wood_item("common.items.log.hardwood"));
        assert!(!is_wood_item("common.items.tool.pickaxe_steel"));
    }

    #[test]
    fn nearest_delve_is_found_and_direction_named() {
        let mut near = Marker::at(Vec2::new(10.0, 20.0));
        near.kind = MarkerKind::Delve;
        near.label = Some(crate::comp::Content::Plain("Test delve".to_owned()));
        let mut town = Marker::at(Vec2::new(1.0, 1.0));
        town.kind = MarkerKind::Town;
        let markers = vec![town, near];
        let (name, dist, dir) = guide_marker_line(markers.iter(), Vec2::zero()).unwrap();
        assert_eq!(name, "Test delve");
        assert!((dist - 22.36).abs() < 0.1);
        assert_eq!(dir, "north-east");
        assert_eq!(compass_direction(Vec2::zero(), Vec2::new(0.0, 1.0)), "north");
    }
}
