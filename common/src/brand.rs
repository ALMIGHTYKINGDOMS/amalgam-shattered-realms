//! Player-facing product identity for Amalgam: The Shattered Realms.
//!
//! These constants deliberately live on top of the Veloren-derived codebase.
//! Internal crate names, network identifiers, environment variables, plugin
//! namespaces, and on-disk userdata paths are compatibility surfaces and keep
//! their upstream names.

/// Full product title used in titles, dialogs, and formal contexts.
pub const PRODUCT_NAME: &str = "Amalgam: The Shattered Realms";
/// Version of the Amalgam engine (graphics, streaming, world, audio, net and
/// mods layer). Shown on the title screen and written to the log at start.
pub const ENGINE_VERSION: &str = "0.1.1";

/// Short line for the title screen and log: `Amalgam engine 0.1.1`.
pub fn engine_version_line() -> String {
    format!("{} engine {}", PRODUCT_SHORT_NAME, ENGINE_VERSION)
}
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

/// Default Amalgam account and authentication service used by the client and
/// server. Override at build time with `AMALGAM_AUTH_SERVER_URL` (no trailing
/// slash) for a public deployment.
///
/// No trailing slash and no path prefix: the game client appends `/register`,
/// `/generate_token`, `/verify`, `/username_to_uuid`, and `/uuid_to_username`
/// directly to this URL.
pub const AUTH_SERVER_URL: &str = match option_env!("AMALGAM_AUTH_SERVER_URL") {
    Some(url) => url,
    #[cfg(debug_assertions)]
    None => "http://localhost:8081",
    #[cfg(not(debug_assertions))]
    None => "https://amalgam-shattered-realms.amalgam-essentials.workers.dev",
};

/// Default Amalgam game server address shown in the client's server list.
/// Override at build time with `AMALGAM_SERVER_ADDRESS` (`host:port`).
pub const OFFICIAL_SERVER_ADDRESS: &str = match option_env!("AMALGAM_SERVER_ADDRESS") {
    Some(address) => address,
    #[cfg(debug_assertions)]
    None => "localhost:14004",
    #[cfg(not(debug_assertions))]
    None => "amalgam-shattered-realms.amalgam-essentials.workers.dev:14004",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_parts_recompose_the_product_name() {
        assert_eq!(format!("{PRODUCT_SHORT_NAME}: {TAGLINE}"), PRODUCT_NAME);
        assert_eq!(WINDOW_TITLE, PRODUCT_NAME);
    }

    #[test]
    fn engine_version_is_zero_one_one() {
        assert_eq!(ENGINE_VERSION, "0.1.1");
        assert_eq!(engine_version_line(), "Amalgam engine 0.1.1");
    }

    #[test]
    fn desktop_identifiers_are_well_formed() {
        assert_eq!(APP_ID, "com.amalgam.shatteredrealms");
        assert_eq!(WINDOW_CLASS, "amalgam");
        assert!(APP_ID.split('.').count() >= 3);
        assert!(!WINDOW_CLASS.contains('.'));
    }

    #[test]
    fn service_defaults_are_owned_by_amalgam_not_upstream() {
        assert!(AUTH_SERVER_URL.starts_with("http://") || AUTH_SERVER_URL.starts_with("https://"));
        if !cfg!(debug_assertions) {
            assert!(!AUTH_SERVER_URL.contains("localhost"));
            assert!(!OFFICIAL_SERVER_ADDRESS.contains("localhost"));
        }
        assert!(!AUTH_SERVER_URL.ends_with('/'));
        assert!(!AUTH_SERVER_URL.contains("veloren"));
        assert!(!OFFICIAL_SERVER_ADDRESS.contains("veloren"));
        assert!(OFFICIAL_SERVER_ADDRESS.rsplit_once(':').is_some_and(|(host, port)| {
            !host.is_empty() && port.parse::<u16>().is_ok()
        }));
    }
}
