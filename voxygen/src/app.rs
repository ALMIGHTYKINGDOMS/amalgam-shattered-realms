//! Application startup for the desktop binary and the Android native library.
//!
//! The startup code that used to live in `main.rs` is here so both desktop and
//! Android share it. The window and game state are created in
//! `run::App::resumed`, because Android needs the winit `ApplicationHandler`
//! lifecycle (the window and GPU surface can only be created while resumed).

use crate::{cli, panic_handler, run};
use chrono::Utc;
use std::{path::PathBuf, sync::Arc};
use tracing::{info, warn};
use wgpu::{Backends, Instance};

/// Entry point for the `amalgam` desktop binary.
pub fn run_desktop() {
    use clap::Parser;
    let args = cli::Args::parse();

    if let Some(command) = args.command {
        match command {
            cli::Commands::ListWgpuBackends => {
                #[cfg(target_os = "windows")]
                let backends = &["opengl", "dx12", "vulkan"];
                #[cfg(not(any(target_os = "windows", target_os = "macos")))]
                let backends = &["opengl", "vulkan"];
                #[cfg(target_os = "macos")]
                let backends = &["metal"];

                for backend in backends {
                    println!("{backend}");
                }
                return;
            },
            cli::Commands::ListWgpuDevices => {
                let adapters = Instance::new(&wgpu::InstanceDescriptor::from_env_or_default())
                    .enumerate_adapters(Backends::default());
                for adapter in adapters {
                    println!("{}", adapter.get_info().name);
                }
                return;
            },
        }
    }

    let event_loop = winit::event_loop::EventLoop::new().expect("Failed to create event loop");
    prepare_and_run(args, event_loop);
}

/// Entry point called by the Android native library (`android_main`).
///
/// The caller has already set the app-private userdata folder and the extracted
/// assets folder through `common_base::set_userdata_dir` and
/// `common::assets::set_assets_path`.
#[cfg(target_os = "android")]
pub fn android_entry(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    let args = cli::Args {
        server: None,
        client_type: Default::default(),
        command: None,
    };

    let mut builder = winit::event_loop::EventLoop::builder();
    builder.with_android_app(app);
    let event_loop = builder.build().expect("Failed to create Android event loop");
    prepare_and_run(args, event_loop);
}

fn prepare_and_run(args: cli::Args, event_loop: winit::event_loop::EventLoop<()>) {
    #[cfg(target_os = "android")]
    crate::android::startup_log("voxygen prepare_and_run");
    #[cfg(feature = "tracy")]
    common_base::tracy_client::Client::start();

    let userdata_dir = common_base::userdata_dir();
    let config_base = userdata_dir.join("amalgam");
    common_base::migrate_legacy_dir(&userdata_dir.join("voxygen"), &config_base);

    // Determine where the Amalgam engine logs should go
    // Choose a path to store the logs by the following order:
    //  - The AMALGAM_LOGS environment variable (legacy VOXYGEN_LOGS)
    //  - The <userdata>/amalgam/logs
    let logs_dir = std::env::var_os("AMALGAM_LOGS")
        .or_else(|| std::env::var_os("VOXYGEN_LOGS"))
        .map(PathBuf::from)
        .unwrap_or_else(|| config_base.join("logs"));

    // Init logging and hold the guards until the event loop exits.
    let now = Utc::now();
    let log_filename = format!("{}_amalgam.log", now.format("%Y-%m-%d"));
    let _guards = common_frontend::init_stdout(Some((&logs_dir, &log_filename)));
    info!(
        "{} {} ({} {})",
        common::brand::PRODUCT_NAME,
        *common::util::DISPLAY_VERSION,
        common::brand::engine_version_line(),
        common::brand::ENGINE_VERSION,
    );

    // Re-run userdata selection so any warnings will be logged
    common_base::userdata_dir();

    info!("Using userdata dir at: {}", userdata_dir.display());

    // Determine the Amalgam engine config directory either by env var or placed in the
    // userdata folder
    let config_dir = std::env::var_os("AMALGAM_CONFIG")
        .or_else(|| std::env::var_os("VOXYGEN_CONFIG"))
        .map(PathBuf::from)
        .and_then(|path| {
            if path.exists() {
                Some(path)
            } else {
                warn!(?path, "AMALGAM_CONFIG points to invalid path.");
                None
            }
        })
        .unwrap_or(config_base);
    info!("Using config dir at: {}", config_dir.display());

    panic_handler::set_panic_hook(log_filename, logs_dir);

    // Setup tokio runtime
    use common::consts::MIN_RECOMMENDED_TOKIO_THREADS;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::runtime::Builder;

    let cores = num_cpus::get();
    #[cfg(target_os = "android")]
    crate::android::startup_log("startup: build tokio runtime");
    let tokio_threads = (cores / 4)
        .max(MIN_RECOMMENDED_TOKIO_THREADS)
        .min(crate::quality::current_thread_cap().unwrap_or(cores));
    let tokio_runtime = Arc::new(
        Builder::new_multi_thread()
            .enable_all()
            .worker_threads(tokio_threads.max(MIN_RECOMMENDED_TOKIO_THREADS))
            .thread_name_fn(|| {
                static ATOMIC_ID: AtomicUsize = AtomicUsize::new(0);
                let id = ATOMIC_ID.fetch_add(1, Ordering::SeqCst);
                format!("tokio-amalgam-{}", id)
            })
            .build()
            .unwrap(),
    );

    // Initialise watcher for animation hot-reloading
    #[cfg(feature = "hot-anim")]
    {
        anim::init();
    }

    // Initialise watcher for egui hot-reloading
    #[cfg(feature = "hot-egui")]
    {
        voxygen_egui::init();
    }

    #[cfg(target_os = "android")]
    crate::android::startup_log(
        "startup: event loop built; waiting for Android resume (window is created on resume)",
    );
    let mut app = run::App::new(args, config_dir, userdata_dir, tokio_runtime);
    event_loop
        .run_app(&mut app)
        .expect("Failed to run event loop");
}
