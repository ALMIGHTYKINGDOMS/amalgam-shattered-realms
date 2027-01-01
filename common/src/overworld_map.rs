//! Small data helpers for the overworld map screen.
//!
//! The map widget uses these helpers for the realm list and for the player's
//! heading. Keeping them here makes the labels testable without a window.

use crate::bosses::{ALL_REALMS, REALM_HEARTHWAKE};
use vek::Vec2;

/// How a realm appears in the map's realm list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RealmStatus {
    /// The realm has a working portal link and can be visited.
    Open,
    /// The realm is known but has no playable content yet.
    ComingSoon,
    /// Hearthwake Reach is known, but no portal link has been made yet.
    Unlinked,
}

impl RealmStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::ComingSoon => "Coming soon",
            Self::Unlinked => "No portal link",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealmRow {
    pub name: &'static str,
    pub status: RealmStatus,
}

/// All realms shown on the map, in story order.
///
/// Only Hearthwake Reach has playable content. It shows as open after a portal
/// link is made. Every other realm stays "Coming soon".
pub fn realm_list(portal_link: bool) -> Vec<RealmRow> {
    ALL_REALMS
        .iter()
        .map(|&name| RealmRow {
            name,
            status: if name == REALM_HEARTHWAKE {
                if portal_link {
                    RealmStatus::Open
                } else {
                    RealmStatus::Unlinked
                }
            } else {
                RealmStatus::ComingSoon
            },
        })
        .collect()
}

/// Eight-point compass label for a horizontal look direction.
///
/// +Y is north and +X is east on the map.
pub fn compass_heading(look: Vec2<f32>) -> &'static str {
    const DIRECTIONS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    if !look.x.is_finite() || !look.y.is_finite() || look.magnitude_squared() < 0.0001 {
        return DIRECTIONS[0];
    }
    let degrees = look.x.atan2(look.y).to_degrees().rem_euclid(360.0);
    DIRECTIONS[((degrees + 22.5) / 45.0).floor() as usize % DIRECTIONS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realm_list_opens_hearthwake_after_portal_link() {
        let unlinked = realm_list(false);
        assert_eq!(unlinked.len(), ALL_REALMS.len());
        assert_eq!(unlinked[0].name, REALM_HEARTHWAKE);
        assert_eq!(unlinked[0].status, RealmStatus::Unlinked);
        assert!(
            unlinked
                .iter()
                .all(|row| row.name == REALM_HEARTHWAKE
                    || row.status == RealmStatus::ComingSoon),
            "only Hearthwake Reach may differ from Coming soon"
        );
        assert_eq!(RealmStatus::ComingSoon.label(), "Coming soon");

        let linked = realm_list(true);
        assert_eq!(linked[0].status, RealmStatus::Open);
        assert_eq!(RealmStatus::Open.label(), "Open");
        assert!(linked[1..]
            .iter()
            .all(|row| row.status == RealmStatus::ComingSoon));
        assert_eq!(
            linked
                .iter()
                .filter(|row| row.status == RealmStatus::Open)
                .count(),
            1
        );
    }

    #[test]
    fn compass_heading_names_all_eight_directions() {
        assert_eq!(compass_heading(Vec2::new(0.0, 1.0)), "N");
        assert_eq!(compass_heading(Vec2::new(1.0, 1.0)), "NE");
        assert_eq!(compass_heading(Vec2::new(1.0, 0.0)), "E");
        assert_eq!(compass_heading(Vec2::new(1.0, -1.0)), "SE");
        assert_eq!(compass_heading(Vec2::new(0.0, -1.0)), "S");
        assert_eq!(compass_heading(Vec2::new(-1.0, -1.0)), "SW");
        assert_eq!(compass_heading(Vec2::new(-1.0, 0.0)), "W");
        assert_eq!(compass_heading(Vec2::new(-1.0, 1.0)), "NW");
        assert_eq!(compass_heading(Vec2::zero()), "N");
    }
}
