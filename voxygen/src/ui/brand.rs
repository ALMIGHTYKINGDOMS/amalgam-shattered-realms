//! Amalgam in-game UI palette: one owner for the ink, bronze, amber, teal, and bone colors.
//!
//! The widget textures in `assets/voxygen/element/ui/generic/` are generated with the same
//! values by `brand/tools/generate_ui_theme.py`.

use vek::Rgba;

/// Midnight-ink panel fill for menus and dialogs (slightly translucent).
pub const INK_PANEL: Rgba<u8> = Rgba::new(8, 19, 32, 245);
/// Inner ring of a panel frame.
pub const INK_PANEL_INNER: Rgba<u8> = Rgba::new(4, 10, 18, 255);
/// Outer bronze frame of a panel.
pub const BRONZE_FRAME: Rgba<u8> = Rgba::new(110, 82, 46, 255);
/// Darker overlay panel used over the character and world selection screens.
pub const OVERLAY_PANEL: Rgba<u8> = Rgba::new(5, 13, 22, 215);
/// Inner ring of an overlay panel frame.
pub const OVERLAY_PANEL_INNER: Rgba<u8> = Rgba::new(3, 9, 16, 255);
/// Outer frame of an overlay panel.
pub const OVERLAY_FRAME: Rgba<u8> = Rgba::new(92, 70, 40, 255);
/// Warm bone tint for scrolling and selection widgets.
pub const BONE_TINT: Rgba<u8> = Rgba::new(204, 199, 179, 255);

/// Bone text color for iced menus.
pub const TEXT_BONE: iced::Color = iced::Color::from_rgb(0.96, 0.94, 0.89);
/// Amber accent text for iced menus.
pub const TEXT_AMBER: iced::Color = iced::Color::from_rgb(0.95, 0.74, 0.41);

/// Warm bone HUD text (conrod channels).
pub const HUD_TEXT: [f32; 4] = [0.96, 0.94, 0.89, 1.0];
/// Warm bone panel tint for HUD frames and panels.
pub const HUD_PANEL_TINT: [f32; 4] = [0.80, 0.78, 0.70, 1.0];
/// Slate-ink HUD subtle tone.
pub const HUD_SUBTLE: [f32; 4] = [0.10, 0.14, 0.18, 1.0];
/// Amber HUD highlight glow (over-bright, above 1.0).
pub const HUD_HIGHLIGHT: [f32; 4] = [1.10, 0.90, 0.55, 1.0];
/// Midnight-ink pull-down menu background.
pub const HUD_MENU_BG: [f32; 4] = [0.03, 0.07, 0.11, 1.0];
/// Teal stamina bar.
pub const HUD_STAMINA: [f32; 4] = [0.18, 0.85, 0.78, 0.9];
/// Amber-gold experience bar.
pub const HUD_XP: [f32; 4] = [0.95, 0.74, 0.41, 1.0];

/// Build a conrod color from a [`f32`; 4] palette entry in const context.
pub const fn conrod_color(color: [f32; 4]) -> conrod_core::Color {
    conrod_core::Color::Rgba(color[0], color[1], color[2], color[3])
}
