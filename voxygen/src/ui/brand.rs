//! Amalgam in-game UI palette: painted wood, carved stone, parchment and warm gold trim.
//!
//! The widget textures in `assets/voxygen/element/ui/generic/` are generated with the same
//! values by `brand/tools/generate_ui_theme.py`.

use vek::Rgba;

/// Dark painted-wood panel fill for menus and dialogs (slightly translucent).
pub const INK_PANEL: Rgba<u8> = Rgba::new(48, 30, 17, 245);
/// Inner ring of a panel frame.
pub const INK_PANEL_INNER: Rgba<u8> = Rgba::new(24, 15, 9, 255);
/// Outer gold-trimmed frame of a panel.
pub const BRONZE_FRAME: Rgba<u8> = Rgba::new(190, 146, 62, 255);
/// Darker painted-wood overlay panel used over the character and world selection screens.
pub const OVERLAY_PANEL: Rgba<u8> = Rgba::new(40, 26, 15, 232);
/// Inner ring of an overlay panel frame.
pub const OVERLAY_PANEL_INNER: Rgba<u8> = Rgba::new(18, 11, 7, 255);
/// Outer gold frame of an overlay panel.
pub const OVERLAY_FRAME: Rgba<u8> = Rgba::new(198, 152, 64, 255);
/// Warm parchment tint for scrolling and selection widgets.
pub const BONE_TINT: Rgba<u8> = Rgba::new(230, 210, 164, 255);

/// Bone text color for iced menus.
pub const TEXT_BONE: iced::Color = iced::Color::from_rgb(0.95, 0.90, 0.80);
/// Gold accent text for iced menus.
pub const TEXT_AMBER: iced::Color = iced::Color::from_rgb(0.96, 0.78, 0.43);

/// Warm bone HUD text (conrod channels).
pub const HUD_TEXT: [f32; 4] = [0.95, 0.90, 0.80, 1.0];
/// Warm parchment panel tint for HUD frames and panels.
pub const HUD_PANEL_TINT: [f32; 4] = [0.90, 0.82, 0.65, 1.0];
/// Dark wood HUD subtle tone.
pub const HUD_SUBTLE: [f32; 4] = [0.16, 0.10, 0.06, 1.0];
/// Gold HUD highlight glow (over-bright, above 1.0).
pub const HUD_HIGHLIGHT: [f32; 4] = [1.08, 0.88, 0.52, 1.0];
/// Dark wood pull-down menu background.
pub const HUD_MENU_BG: [f32; 4] = [0.11, 0.07, 0.04, 1.0];
/// Stamina bar.
pub const HUD_STAMINA: [f32; 4] = [0.42, 0.78, 0.58, 0.9];
/// Gold experience bar.
pub const HUD_XP: [f32; 4] = [0.94, 0.77, 0.41, 1.0];

/// Build a conrod color from a [`f32`; 4] palette entry in const context.
pub const fn conrod_color(color: [f32; 4]) -> conrod_core::Color {
    conrod_core::Color::Rgba(color[0], color[1], color[2], color[3])
}
