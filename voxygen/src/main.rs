#![deny(unsafe_code)]
#![recursion_limit = "2048"]

#[cfg(all(
    target_os = "windows",
    not(feature = "tracy-memory"),
    not(feature = "hot-egui"),
    not(feature = "hot-anim"),
))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

// Allow profiling allocations with Tracy
#[cfg_attr(feature = "tracy-memory", global_allocator)]
#[cfg(feature = "tracy-memory")]
static GLOBAL: common_base::tracy_client::ProfiledAllocator<std::alloc::System> =
    common_base::tracy_client::ProfiledAllocator::new(std::alloc::System, 128);

use i18n::{self, LocalizationHandle};
#[cfg(feature = "singleplayer")]
use veloren_voxygen::singleplayer::SingleplayerState;
use veloren_voxygen::{
    GlobalState,
    audio::AudioFrontend,
    cli, panic_handler,
    profile::Profile,
    run,
    scene::terrain::SpriteRenderContext,
    settings::{AudioOutput, Settings, get_fps},
    window::Window,
};

use chrono::Utc;
use common::clock::Clock;
use std::{panic, path::PathBuf};
use tracing::{info, warn};
#[cfg(feature = "egui-ui")]
use veloren_voxygen::ui::egui::EguiState;
use wgpu::{Backends, Instance};

fn main() {
    // Process CLI arguments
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

    // Plain run log with the build, device, steps and startup breakdown.
    let mut startup = common::engine::startup::StartupBreakdown::new();
    let mut run_log = common::engine::run_log::RunLog::start(
        &logs_dir,
        &common::engine::run_log::RunMeta::detect(format!(
            "{} {}",
            common::brand::PRODUCT_NAME,
            common::brand::ENGINE_VERSION
        )),
    );
    let memory_budgets = common::engine::memory_profile::MemoryBudgets::detect();
    run_log.line(memory_budgets.summary());
    let platform_backend = common::engine::platform::current();
    let device_budget = common::engine::platform::budget_for(
        common::engine::platform::DeviceClass::detect_default(),
        platform_backend.cores(),
    );
    run_log.line(format!("platform backend: {}", platform_backend.name()));
    run_log.line(device_budget.summary());
    run_log.line(format!(
        "graphics backend plan: {}",
        common::engine::render_backend::current_plan()
            .iter()
            .map(|api| api.name())
            .collect::<Vec<_>>()
            .join(", ")
    ));
    startup.begin("startup log and config");

    // Init logging and hold the guards.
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

    // Load the settings
    startup.begin("settings");
    let mut settings = Settings::load(&config_dir);
    settings.display_warnings();
    startup.end("settings");
    startup.end("startup log and config");

    panic_handler::set_panic_hook(log_filename, logs_dir);

    // Setup tokio runtime
    startup.begin("tokio runtime");
    use common::consts::MIN_RECOMMENDED_TOKIO_THREADS;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::runtime::Builder;

    // TODO: evaluate std::thread::available_concurrency as a num_cpus replacement
    let cores = platform_backend.cores();
    let tokio_runtime = Arc::new(
        Builder::new_multi_thread()
            .enable_all()
            .worker_threads(
                common::engine::platform::worker_threads(cores, 2, 8)
                    .max(MIN_RECOMMENDED_TOKIO_THREADS),
            )
            .thread_name_fn(|| {
                static ATOMIC_ID: AtomicUsize = AtomicUsize::new(0);
                let id = ATOMIC_ID.fetch_add(1, Ordering::SeqCst);
                format!("tokio-amalgam-{}", id)
            })
            .build()
            .unwrap(),
    );

    startup.end("tokio runtime");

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

    // Setup audio
    startup.begin("audio");
    let mut audio = match settings.audio.output {
        AudioOutput::Off => AudioFrontend::no_audio(),
        AudioOutput::Automatic => AudioFrontend::new(
            settings.audio.num_sfx_channels,
            settings.audio.num_ui_channels,
            settings.audio.subtitles,
            // settings.audio.combat_music_enabled,
            false, // We're disabling combat music for now
            settings.audio.buffer_size.samples,
            settings.audio.sample_rate,
        ),
    };

    audio.set_master_volume(settings.audio.master_volume.get_checked());
    audio.set_music_volume(settings.audio.music_volume.get_checked());
    audio.set_sfx_volume(settings.audio.sfx_volume.get_checked());
    audio.set_instrument_volume(settings.audio.instrument_volume.get_checked());
    audio.set_ambience_volume(settings.audio.ambience_volume.get_checked());
    audio.set_mob_volume(settings.audio.mob_volume.get_checked());
    audio.set_sound_carry_distance(settings.audio.sound_carry_distance);
    audio.set_music_spacing(settings.audio.music_spacing);
    startup.end("audio");

    // Load the profile.
    startup.begin("profile");
    let profile = Profile::load(&config_dir);
    startup.end("profile");

    // Asset registry load through the engine parallel loader (file read + RON
    // parse) and chosen-language locale file load.
    startup.begin("asset registry (parallel loader)");
    if let Some((registry, locale, parsed)) =
        common::engine::startup_load::load_registry_for_startup(
            &settings.language.selected_language,
            device_budget.worker_threads,
        )
    {
        run_log.line(registry.summary("registry files (parallel loader)"));
        run_log.line(format!(
            "registry parsed: {parsed} of {} RON files",
            registry.files
        ));
        run_log.line(locale.summary("locale files (chosen language)"));
    }
    startup.end("asset registry (parallel loader)");
    startup.begin("i18n");
    let mut i18n =
        LocalizationHandle::load(&settings.language.selected_language).unwrap_or_else(|error| {
            let selected_language = &settings.language.selected_language;
            warn!(
                ?error,
                ?selected_language,
                "Impossible to load language: change to the default language (English) instead.",
            );
            i18n::REFERENCE_LANG.clone_into(&mut settings.language.selected_language);
            LocalizationHandle::load_expect(&settings.language.selected_language)
        });
    i18n.set_english_fallback(settings.language.use_english_fallback);
    startup.end("i18n");

    // Create window
    startup.begin("window");
    use veloren_voxygen::{error::Error, render::RenderError};
    let (mut window, event_loop) = match Window::new(&settings, &tokio_runtime) {
        Ok(ok) => ok,
        // Custom panic message when a graphics backend could not be found
        Err(Error::RenderError(RenderError::CouldNotFindAdapter)) => {
            #[cfg(target_os = "windows")]
            const POTENTIAL_FIX: &str =
                " Updating the graphics drivers on this system may resolve this issue.";
            #[cfg(target_os = "macos")]
            const POTENTIAL_FIX: &str = "";
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            const POTENTIAL_FIX: &str =
                " Installing or updating vulkan drivers may resolve this issue.";

            panic!(
                "Failed to select a rendering backend! No compatible backends were found. We \
                 currently support vulkan, metal, dx12, and opengl.{} If the issue persists, \
                 please include the operating system and GPU details in your bug report to help \
                 us identify the cause.",
                POTENTIAL_FIX
            );
        },
        Err(error) => panic!("Failed to create window!: {:?}", error),
    };

    startup.end("window");
    let clipboard = veloren_voxygen::ui::ice::Clipboard::connect(window.window());

    startup.begin("sprite render context");
    let lazy_init = SpriteRenderContext::new(window.renderer_mut());
    startup.end("sprite render context");

    #[cfg(feature = "egui-ui")]
    let egui_state = EguiState::new(&window);

    #[cfg(feature = "discord")]
    let discord = if settings.networking.enable_discord_integration {
        veloren_voxygen::discord::Discord::start(&tokio_runtime)
    } else {
        veloren_voxygen::discord::Discord::Inactive
    };

    let global_state = GlobalState {
        userdata_dir,
        config_dir,
        audio,
        profile,
        window,
        tokio_runtime,
        #[cfg(feature = "egui-ui")]
        egui_state,
        lazy_init,
        clock: Clock::new(std::time::Duration::from_secs_f64(
            1.0 / get_fps(settings.graphics.max_fps) as f64,
        )),
        settings,
        info_message: None,
        #[cfg(feature = "singleplayer")]
        singleplayer: SingleplayerState::None,
        i18n,
        clipboard,
        clear_shadows_next_frame: false,
        #[cfg(feature = "discord")]
        discord,
        args: args.clone(),
        frame_stats: common::engine::frame_stats::FrameTimeStats::new(120),
        memory_sampler: common::engine::memory::MemorySampler::new(30),
        frame_budget: common::engine::budget::BudgetMonitor::new(
            "frame",
            common::engine::frame_governor::DEFAULT_BUDGET_MS,
            300,
        ),
        frame_governor: common::engine::frame_governor::FrameGovernor::new(
            common::engine::frame_governor::DEFAULT_BUDGET_MS,
        ),
        run_log,
        memory_budgets,
    };
    // Setup is done: write the startup breakdown into the run log.
    {
        let mut global_state = global_state;
        startup.write_to(&mut global_state.run_log);
        global_state.run_log.line("step finished: main setup; entering event loop");
        global_state.run_log.flush();
        run::run(global_state, event_loop).unwrap();
    }
}
