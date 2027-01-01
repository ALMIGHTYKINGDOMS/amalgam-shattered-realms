use crate::trade::SiteId;
use common_i18n::Content;
use serde::{Deserialize, Serialize};
use std::{any::Any, hash::Hash};
use vek::*;

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
    pub struct MarkerFlags: u8 {
        const IS_QUEST = 0b0000_0001;
        /// Show on the map even when the normal filter for this marker kind is off.
        const ALWAYS_SHOW = 0b0000_0010;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Marker {
    id: Option<u64>, /* Arbitrary value that identifies the thing the marker is pointing to.
                      * Usually a hash. */
    pub site: Option<SiteId>,
    pub kind: MarkerKind,
    pub wpos: Vec2<f32>,
    pub label: Option<Content>,
    /// Optional localized description shown in the map tooltip.
    #[serde(default)]
    pub desc: Option<Content>,
    pub flags: MarkerFlags,
}

impl Marker {
    pub fn at(wpos: Vec2<f32>) -> Self {
        Self {
            id: None,
            site: None,
            kind: MarkerKind::Unknown,
            wpos,
            label: None,
            desc: None,
            flags: MarkerFlags::empty(),
        }
    }

    /// Generate a deterministic marker ID from the given identifying data.
    ///
    /// IDs are used to correlate marker identities by frontends (i.e: to
    /// deduplicate them). They are not, in themselves, meaningful.
    pub fn with_id<T: Any + Hash>(mut self, id: T) -> Self {
        self.id = Some(ahash::RandomState::with_seed(0).hash_one((id.type_id(), id)));
        self
    }

    pub fn with_kind(mut self, kind: MarkerKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn with_label(mut self, label: impl Into<Option<Content>>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_desc(mut self, desc: impl Into<Option<Content>>) -> Self {
        self.desc = desc.into();
        self
    }

    pub fn with_site_id(mut self, site: impl Into<Option<SiteId>>) -> Self {
        self.site = site.into();
        self
    }

    pub fn with_quest_flag(mut self, is: bool) -> Self {
        self.flags.set(MarkerFlags::IS_QUEST, is);
        self
    }

    /// Keep this marker visible even if its kind's map filter is off.
    pub fn with_always_show(mut self) -> Self {
        self.flags.insert(MarkerFlags::ALWAYS_SHOW);
        self
    }

    pub fn is_same(&self, other: &Self) -> bool { self.id.is_some_and(|id| Some(id) == other.id) }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[repr(u8)]
pub enum MarkerKind {
    Town,
    Castle,
    Cave,
    Tree,
    Gnarling,
    GliderCourse,
    ChapelSite,
    Terracotta,
    Bridge,
    Adlet,
    Haniwa,
    DwarvenMine,
    Cultist,
    Sahagin,
    VampireCastle,
    Myrmidon,
    Character,
    Unknown,
    BossMini,
    BossStory,
    BossWorld,
    Delve,
}
