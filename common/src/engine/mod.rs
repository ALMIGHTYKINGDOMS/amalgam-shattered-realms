//! Engine-level upgrades that are shared by the client, server and tools.
//!
//! Most of this module is pure logic so it can be tested headless. The client
//! wires the parts it can into settings, audio and the crash handler; the rest
//! is ready to be called by the renderer and network layer.

pub mod asset_budget;
pub mod audio;
pub mod budget;
pub mod content_check;
pub mod crash;
pub mod frame_governor;
pub mod frame_stats;
pub mod hit;
pub mod i18n;
pub mod input;
pub mod input_devices;
pub mod lazy_assets;
pub mod lighting;
pub mod memory;
pub mod memory_profile;
pub mod net;
pub mod occlusion;
pub mod panic_guard;
pub mod parallel;
pub mod platform;
pub mod render_backend;
pub mod run_log;
pub mod perf;
pub mod save_io;
pub mod save_version;
pub mod settings_validate;
pub mod startup;
pub mod startup_load;
pub mod streaming;
pub mod stutter;
pub mod tick_pacing;
pub mod ui_scale;
pub mod world_blend;
