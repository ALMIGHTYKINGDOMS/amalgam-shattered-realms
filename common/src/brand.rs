//! Player-facing product identity for Amalgam: The Shattered Realms.
//!
//! These constants deliberately live on top of the Veloren-derived codebase.
//! Internal crate names, network identifiers, environment variables, plugin
//! namespaces, and on-disk userdata paths are compatibility surfaces and keep
//! their upstream names.

/// Full product title used in titles, dialogs, and formal contexts.
pub const PRODUCT_NAME: &str = "Amalgam: The Shattered Realms";
/// Short product name used in version labels and compact lockups.
pub const PRODUCT_SHORT_NAME: &str = "Amalgam";
/// Subtitle that disambiguates the short product name.
pub const TAGLINE: &str = "The Shattered Realms";
/// Reverse-DNS application identifier for Wayland and desktop packaging.
pub const APP_ID: &str = "com.amalgam.shatteredrealms";
/// X11/Wayland window class.
pub const WINDOW_CLASS: &str = "amalgam";
/// Window title. Kept as its own constant so platform code has one source.
pub const WINDOW_TITLE: &str = "Amalgam: The Shattered Realms";
/// Name of the upstream project this fork is derived from.
pub const UPSTREAM_NAME: &str = "Veloren";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_parts_recompose_the_product_name() {
        assert_eq!(format!("{PRODUCT_SHORT_NAME}: {TAGLINE}"), PRODUCT_NAME);
        assert_eq!(WINDOW_TITLE, PRODUCT_NAME);
    }

    #[test]
    fn desktop_identifiers_are_well_formed() {
        assert_eq!(APP_ID, "com.amalgam.shatteredrealms");
        assert_eq!(WINDOW_CLASS, "amalgam");
        assert!(APP_ID.split('.').count() >= 3);
        assert!(!WINDOW_CLASS.contains('.'));
    }
}
