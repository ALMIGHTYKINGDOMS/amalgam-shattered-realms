//! Shared page frame for every overworld page: one title style, one dimmed
//! background art choice with a dark fill fallback, and one back button.
//!
//! The geometry is plain data so the same rules can be checked at 1280x720
//! and 720x1600 without opening a window.

use super::art::{self, BackgroundChoice, PageArt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    MainMenu,
    WorldSelect,
    CharacterCreation,
    ServerJoin,
    Settings,
    Mods,
    QuitConfirm,
    Map,
}

impl PageKind {
    pub const ALL: [PageKind; 8] = [
        PageKind::MainMenu,
        PageKind::WorldSelect,
        PageKind::CharacterCreation,
        PageKind::ServerJoin,
        PageKind::Settings,
        PageKind::Mods,
        PageKind::QuitConfirm,
        PageKind::Map,
    ];

    pub fn title(self) -> &'static str {
        match self {
            PageKind::MainMenu => "AMALGAM",
            PageKind::WorldSelect => "Worlds",
            PageKind::CharacterCreation => "Create Character",
            PageKind::ServerJoin => "Join Server",
            PageKind::Settings => "Settings",
            PageKind::Mods => "Mods",
            PageKind::QuitConfirm => "Quit Game",
            PageKind::Map => "World Map",
        }
    }

    /// Every page uses one of the five dimmed page art pictures.
    pub fn art(self) -> PageArt {
        match self {
            PageKind::Settings | PageKind::Mods | PageKind::QuitConfirm => PageArt::Settings,
            PageKind::ServerJoin | PageKind::WorldSelect => PageArt::Inventory,
            PageKind::CharacterCreation | PageKind::MainMenu => PageArt::Quests,
            PageKind::Map => PageArt::Map,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self { Self { x, y, w, h } }

    pub fn right(self) -> f32 { self.x + self.w }
    pub fn bottom(self) -> f32 { self.y + self.h }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn overlaps(self, other: Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// Shared geometry of one page at a given window size.
#[derive(Clone, Debug, PartialEq)]
pub struct PageFrame {
    pub kind: PageKind,
    pub width: f32,
    pub height: f32,
    pub narrow: bool,
    pub frame: Rect,
    /// Title anchor: centre x, top y, and font size.
    pub title_x: f32,
    pub title_y: f32,
    pub title_size: f32,
    /// Back button at the top left of the frame.
    pub back: Rect,
    pub content: Rect,
    pub background: BackgroundChoice,
}

pub const TITLE_SCALE: f32 = 0.045;

pub fn is_narrow(width: f32, height: f32) -> bool { width < 900.0 || height > width * 1.5 }

impl PageFrame {
    /// Lay out one page inside the window. `art_available` says whether the
    /// chosen page art file loaded; a missing file falls back to dark fill.
    pub fn layout(kind: PageKind, width: f32, height: f32, art_available: bool) -> Self {
        let narrow = is_narrow(width, height);
        let (margin_x, margin_y) = if narrow { (16.0, 24.0) } else { (40.0, 20.0) };
        let frame = Rect::new(
            margin_x,
            margin_y,
            (width - margin_x * 2.0).max(280.0),
            (height - margin_y * 2.0).max(420.0),
        );
        let pad = if narrow { 14.0 } else { 20.0 };
        let button_w = if narrow { 104.0 } else { 120.0 };
        let button_h = 36.0;
        let top_row_h = 48.0;
        let title_size = (width.min(height) * TITLE_SCALE).clamp(24.0, 36.0);
        let back = Rect::new(
            frame.x + pad,
            frame.y + (top_row_h - button_h) * 0.5,
            button_w,
            button_h,
        );
        let content = Rect::new(
            frame.x + pad,
            frame.y + top_row_h + 8.0,
            frame.w - pad * 2.0,
            frame.h - top_row_h - 8.0 - pad,
        );
        Self {
            kind,
            width,
            height,
            narrow,
            frame,
            title_x: frame.x + frame.w * 0.5,
            title_y: frame.y + 4.0,
            title_size,
            back,
            content,
            background: art::choose_background(kind.art(), art_available),
        }
    }

    pub fn back_hit(&self, x: f32, y: f32) -> bool { self.back.contains(x, y) }

    /// True when the title, back button and content area are all inside the
    /// window and do not overlap each other.
    pub fn is_valid(&self) -> bool {
        let title_rect = Rect::new(
            self.title_x - 160.0,
            self.title_y,
            320.0,
            self.title_size + 4.0,
        );
        let window = Rect::new(0.0, 0.0, self.width, self.height);
        let inside = |r: Rect| {
            r.x >= window.x - 0.01
                && r.y >= window.y - 0.01
                && r.right() <= window.right() + 0.01
                && r.bottom() <= window.bottom() + 0.01
        };
        inside(self.frame)
            && inside(self.back)
            && inside(self.content)
            && self.content.x >= self.frame.x
            && self.content.bottom() <= self.frame.bottom() + 0.01
            && !self.back.overlaps(self.content)
            && self.back.overlaps(title_rect) == false
            && self.title_x > self.back.right()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> [(f32, f32); 2] { [(1280.0, 720.0), (720.0, 1600.0)] }

    #[test]
    fn page_frame_fits_both_sizes() {
        for (w, h) in sizes() {
            for kind in PageKind::ALL {
                let frame = PageFrame::layout(kind, w, h, true);
                assert!(frame.is_valid(), "{kind:?} frame invalid at {w}x{h}: {frame:?}");
                assert!(frame.back_hit(frame.back.x + 2.0, frame.back.y + 2.0));
                assert!(!frame.back_hit(frame.content.x + 2.0, frame.content.y + 2.0));
                assert_eq!(frame.title_size >= 24.0, true);
            }
        }
        assert!(!PageFrame::layout(PageKind::MainMenu, 1280.0, 720.0, true).narrow);
        assert!(PageFrame::layout(PageKind::MainMenu, 720.0, 1600.0, true).narrow);
    }

    #[test]
    fn missing_art_falls_back_to_dark_fill() {
        for kind in PageKind::ALL {
            let frame = PageFrame::layout(kind, 1280.0, 720.0, false);
            match frame.background {
                BackgroundChoice::Fallback { color } => {
                    assert_eq!(color, kind.art().fallback_with_dim());
                    assert!(color[0] + color[1] + color[2] < 0.25);
                }
                BackgroundChoice::Art { .. } => panic!("missing art must fall back"),
            }
            let art = PageFrame::layout(kind, 1280.0, 720.0, true);
            assert!(matches!(art.background, BackgroundChoice::Art { .. }));
        }
    }

    #[test]
    fn every_page_has_title_and_shared_art() {
        for kind in PageKind::ALL {
            assert!(!kind.title().is_empty());
            assert!(PageArt::ALL.contains(&kind.art()));
        }
    }
}
