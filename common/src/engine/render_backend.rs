//! Graphics backend plan per OS, behind one interface.
//!
//! - Windows and Linux: Vulkan.
//! - macOS and iOS: Metal.
//! - Android: Vulkan first, then OpenGL ES.
//! - Other OS: Vulkan first, then OpenGL ES.
//!
//! The renderer asks `select` with the plan for its OS and which APIs the
//! device reports as usable. If none is usable it gets a clear
//! `RenderBackendError` that names the APIs that were tried.
//!
//! This module is plain Rust and compiles on every host. What is compiled
//! into the game is decided by the graphics crate features; `compiled_in`
//! mirrors that plan for the report.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphicsApi {
    Vulkan,
    Metal,
    OpenGlEs,
}

impl GraphicsApi {
    pub fn name(self) -> &'static str {
        match self {
            Self::Vulkan => "Vulkan",
            Self::Metal => "Metal",
            Self::OpenGlEs => "OpenGL ES",
        }
    }
}

/// APIs to try for an OS name as `std::env::consts::OS` gives it
/// (`windows`, `linux`, `macos`, `ios`, `android`, `freebsd`, ...).
pub fn default_plan(target_os: &str) -> &'static [GraphicsApi] {
    match target_os {
        "windows" | "linux" => &[GraphicsApi::Vulkan],
        "macos" | "ios" => &[GraphicsApi::Metal],
        "android" => &[GraphicsApi::Vulkan, GraphicsApi::OpenGlEs],
        _ => &[GraphicsApi::Vulkan, GraphicsApi::OpenGlEs],
    }
}

/// Plan for the OS this binary was built for.
pub fn current_plan() -> &'static [GraphicsApi] {
    default_plan(std::env::consts::OS)
}

/// Why no backend could be picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderBackendError {
    pub tried: Vec<GraphicsApi>,
}

impl fmt::Display for RenderBackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.tried.iter().map(|api| api.name()).collect();
        write!(
            f,
            "no usable graphics backend: this device has none of {}; update the graphics driver or use a device that supports one of these",
            names.join(", ")
        )
    }
}

impl std::error::Error for RenderBackendError {}

/// Pick the first API in `plan` that `available` says the device can use.
pub fn select(
    plan: &[GraphicsApi],
    available: impl Fn(GraphicsApi) -> bool,
) -> Result<GraphicsApi, RenderBackendError> {
    for api in plan {
        if available(*api) {
            return Ok(*api);
        }
    }
    Err(RenderBackendError {
        tried: plan.to_vec(),
    })
}

/// True when this API is compiled into a build for `target_os`.
pub fn compiled_in(api: GraphicsApi, target_os: &str) -> bool {
    match api {
        GraphicsApi::Vulkan => matches!(target_os, "windows" | "linux" | "android" | "freebsd" | "openbsd" | "netbsd"),
        GraphicsApi::Metal => matches!(target_os, "macos" | "ios"),
        GraphicsApi::OpenGlEs => matches!(target_os, "android" | "linux" | "windows" | "macos" | "ios"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_keeps_vulkan_on_windows_and_linux_and_metal_on_apple() {
        assert_eq!(default_plan("windows"), &[GraphicsApi::Vulkan]);
        assert_eq!(default_plan("linux"), &[GraphicsApi::Vulkan]);
        assert_eq!(default_plan("macos"), &[GraphicsApi::Metal]);
        assert_eq!(default_plan("ios"), &[GraphicsApi::Metal]);
        assert_eq!(
            default_plan("android"),
            &[GraphicsApi::Vulkan, GraphicsApi::OpenGlEs]
        );
        assert_eq!(
            default_plan("some-new-os"),
            &[GraphicsApi::Vulkan, GraphicsApi::OpenGlEs]
        );
        assert!(!current_plan().is_empty());
    }

    #[test]
    fn select_uses_the_first_usable_api_and_falls_back() {
        // Android with Vulkan works.
        let android = default_plan("android");
        assert_eq!(select(android, |api| api == GraphicsApi::Vulkan), Ok(GraphicsApi::Vulkan));
        // Android without Vulkan falls back to OpenGL ES.
        assert_eq!(
            select(android, |api| api == GraphicsApi::OpenGlEs),
            Ok(GraphicsApi::OpenGlEs)
        );
        // Apple picks Metal.
        assert_eq!(
            select(default_plan("ios"), |api| api == GraphicsApi::Metal),
            Ok(GraphicsApi::Metal)
        );
        // Windows and Linux pick Vulkan.
        assert_eq!(
            select(default_plan("linux"), |api| api == GraphicsApi::Vulkan),
            Ok(GraphicsApi::Vulkan)
        );
    }

    #[test]
    fn no_usable_backend_gives_a_clear_error() {
        let error = select(default_plan("android"), |_| false).unwrap_err();
        assert_eq!(error.tried, vec![GraphicsApi::Vulkan, GraphicsApi::OpenGlEs]);
        let text = error.to_string();
        assert!(text.contains("no usable graphics backend"));
        assert!(text.contains("Vulkan"));
        assert!(text.contains("OpenGL ES"));
        let error = select(default_plan("macos"), |_| false).unwrap_err();
        assert!(error.to_string().contains("Metal"));
        // Empty plan also errors clearly.
        assert!(select(&[], |_| true).is_err());
    }

    #[test]
    fn compiled_in_matches_the_plan() {
        for os in ["windows", "linux", "macos", "ios", "android"] {
            for api in default_plan(os) {
                assert!(
                    compiled_in(*api, os),
                    "{} plan lists {} but compiled_in says no",
                    os,
                    api.name()
                );
            }
            assert!(!compiled_in(GraphicsApi::Metal, "windows"));
            assert!(!compiled_in(GraphicsApi::Metal, "android"));
            assert!(!compiled_in(GraphicsApi::Vulkan, "ios"));
            assert!(!compiled_in(GraphicsApi::Vulkan, "macos"));
        }
    }
}
