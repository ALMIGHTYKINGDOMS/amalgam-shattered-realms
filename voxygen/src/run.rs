use crate::{
    Direction, GlobalState, PlayState, PlayStateResult,
    audio::AudioFrontend,
    menu::main::MainMenuState,
    profile::Profile,
    scene::terrain::SpriteRenderContext,
    settings::{AudioOutput, Settings, get_fps},
    ui,
    window::{Event, Window},
};
use common::clock::Clock;
use common_base::span;
use i18n::{self, LocalizationHandle};
use std::{
    mem,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::runtime::Runtime;
use tracing::{debug, info, warn};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    window::WindowId,
};

fn st_begin(name: &str) -> std::time::Instant {
    #[cfg(target_os = "android")]
    {
        crate::android::step_begin(name)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = name;
        std::time::Instant::now()
    }
}

fn st_end(name: &str, started: std::time::Instant) {
    #[cfg(target_os = "android")]
    crate::android::step_end(name, started);
    #[cfg(not(target_os = "android"))]
    {
        let _ = (name, started);
    }
}

/// Running game state. Dropped on Android suspend (the render surface must be
/// released) and recreated on resume.
struct Running {
    global_state: GlobalState,
    states: Vec<Box<dyn PlayState>>,
    memory: crate::memory_report::RunMemoryTracker,
    // Used to ignore every other `about_to_wait`.
    // This is a workaround for a bug on macos in which mouse motion events are only
    // reported every other cycle of the event loop.
    // See: https://github.com/rust-windowing/winit/issues/1418
    polled_twice: bool,
    /// Frames presented since the game state was created (Android loading
    /// screen is dismissed after the first menu frames).
    startup_frames: u32,
    /// Android: audio focus was lost (call, navigation, another app).
    #[cfg(target_os = "android")]
    audio_focus_lost: bool,
    /// Android: we paused singleplayer for audio focus loss and must resume it.
    #[cfg(target_os = "android")]
    paused_by_focus: bool,
    /// Android: FLAG_KEEP_SCREEN_ON is set.
    #[cfg(target_os = "android")]
    keep_screen_on: bool,
    /// Android: the failed screen was already shown for a renderer error.
    #[allow(dead_code)]
    gpu_failed: bool,
    /// Android: consecutive failed frames.
    #[allow(dead_code)]
    frame_errors: u32,
}

/// The winit application handler shared by desktop and Android.
pub struct App {
    config_dir: PathBuf,
    userdata_dir: PathBuf,
    args: crate::cli::Args,
    tokio_runtime: Arc<Runtime>,
    running: Option<Running>,
    /// Android: the app was suspended in a singleplayer session; restart it on resume.
    #[cfg(target_os = "android")]
    resume_singleplayer: bool,
}

impl App {
    pub fn new(
        args: crate::cli::Args,
        config_dir: PathBuf,
        userdata_dir: PathBuf,
        tokio_runtime: Arc<Runtime>,
    ) -> Self {
        Self {
            config_dir,
            userdata_dir,
            args,
            tokio_runtime,
            running: None,
            #[cfg(target_os = "android")]
            resume_singleplayer: false,
        }
    }

    fn create_running(&mut self, event_loop: &ActiveEventLoop) -> Option<Running> {
        // Android: a panic during startup must not abort the whole process
        // silently. Catch it, leave the crash files behind and stay alive; the
        // next launch shows the "last run crashed" share screen.
        #[cfg(target_os = "android")]
        {
            return match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.create_running_inner(event_loop)
            })) {
                Ok(running) => running,
                Err(_) => {
                    crate::android::startup_log(
                        "startup panicked; see crash-panic.txt and the log file",
                    );
                    None
                },
            };
        }
        #[cfg(not(target_os = "android"))]
        self.create_running_inner(event_loop)
    }

    fn create_running_inner(&mut self, event_loop: &ActiveEventLoop) -> Option<Running> {
        info!("Window resumed, creating window and game state");
        #[cfg(target_os = "android")]
        crate::android::startup_log("voxygen create_running: loading settings");

        // Load the settings
        let t_settings = st_begin("startup: load settings");
        let mut settings = Settings::load(&self.config_dir);
        settings.display_warnings();
        st_end("startup: load settings", t_settings);
        #[cfg(target_os = "android")]
        crate::android::startup_log("settings loaded; creating window and graphics");

        // Device report: model, Android version, RAM, cores, GPU and quality.
        // It goes to the log and to <userdata>/amalgam/device-report.txt.
        let t_device = st_begin("startup: detect device");
        let device_report = crate::device_report::DeviceReport::detect();
        st_end("startup: detect device", t_device);
        #[cfg(target_os = "android")]
        {
            if !settings.graphics.quality_chosen {
                let quality = device_report.recommended_quality();
                settings.graphics.apply_quality_preset(quality);
                settings.graphics.quality_chosen = true;
                settings.save_to_file_warn(&self.config_dir);
                info!(
                    "First start: picked quality {} from device profile",
                    quality.label()
                );
            }
            // Saved preset: apply the thread cap for this run too.
            crate::quality::set_thread_cap(
                settings.graphics.quality_level,
                std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(1),
            );
        }
        // Phone textures: ETC2 compression and the Full/Half/Low size setting
        // (a 4 GB phone picks Low with the Low quality preset above).
        crate::render::texture_compress::set_active_quality(settings.graphics.texture_quality);
        info!(
            "Texture quality: {}",
            settings.graphics.texture_quality.label()
        );
        for line in device_report.lines(Some(settings.graphics.quality_level)) {
            info!("{line}");
        }
        device_report.write_to(
            &self.userdata_dir.join("amalgam").join("device-report.txt"),
            Some(settings.graphics.quality_level),
        );

        // Optional asset packs: register installed packs as asset override
        // folders before any language, font or audio asset is loaded.
        let packs = crate::asset_packs::PackManager::open(crate::asset_packs::default_packs_dir());
        packs.fetch_manifest_async();
        info!(
            "Asset packs: {} installed, {} used",
            packs.installed_packs().len(),
            crate::asset_packs::format_mb(packs.used_bytes())
        );

        // Setup audio
        let t_audio = st_begin("startup: start audio");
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
        st_end("startup: start audio", t_audio);

        // Load the profile.
        let t_profile = st_begin("startup: load profile");
        let profile = Profile::load(&self.config_dir);
        st_end("startup: load profile", t_profile);

        let t_i18n = st_begin("startup: load language");
        let (mut i18n, selected_loaded) =
            LocalizationHandle::load_or_english(&settings.language.selected_language);
        if !selected_loaded {
            warn!(
                selected_language = %settings.language.selected_language,
                "Selected language is not installed; using English instead."
            );
            i18n::REFERENCE_LANG.clone_into(&mut settings.language.selected_language);
        }
        i18n.set_english_fallback(settings.language.use_english_fallback);
        st_end("startup: load language", t_i18n);

        // Create window (and GPU surface)
        use crate::{error::Error, render::RenderError};
        let t_window = st_begin("startup: create window and renderer");
        let mut window = match Window::new(event_loop, &settings, &self.tokio_runtime) {
            Ok(ok) => ok,
            #[cfg(target_os = "android")]
            Err(error) => {
                // Fail soft: write the reason where the next launch can show
                // it, then stop trying for this run instead of aborting.
                let reason = match &error {
                    Error::RenderError(RenderError::CouldNotFindAdapter) => {
                        "No compatible graphics backend was found (tried GLES and Vulkan)."
                            .to_owned()
                    },
                    other => format!("Window/graphics creation failed: {other:?}"),
                };
                crate::android::startup_log(&reason);
                crate::android::write_panic_file(&reason);
                return None;
            }
            // Custom panic message when a graphics backend could not be found
            #[cfg(not(target_os = "android"))]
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
                    "Failed to select a rendering backend! No compatible backends were found. We                      currently support vulkan, metal, dx12, and opengl.{} If the issue persists,                      please include the operating system and GPU details in your bug report to                      help us identify the cause.",
                    POTENTIAL_FIX
                );
            },
            #[cfg(not(target_os = "android"))]
            Err(error) => panic!("Failed to create window!: {:?}", error),
        };
        st_end("startup: create window and renderer", t_window);
        #[cfg(target_os = "android")]
        {
            crate::android::startup_log("window and graphics device created");
            // Show the live loading screen from the very first frame until the
            // main menu has drawn.
            window.set_touch_splash(true);
            crate::android::loading_progress(94);
            // Start-up readiness checks: settings, graphics, assets, save folder.
            let assets_ok = self
                .userdata_dir
                .parent()
                .map(|p| {
                    let assets = p.join("assets");
                    assets.is_dir()
                        && std::fs::read_dir(&assets)
                            .map(|mut it| it.next().is_some())
                            .unwrap_or(false)
                })
                .unwrap_or(false);
            let save_ok = {
                let _ = std::fs::create_dir_all(&self.userdata_dir);
                let probe = self.userdata_dir.join(".save-check");
                let ok = std::fs::write(&probe, b"ok").is_ok();
                let _ = std::fs::remove_file(&probe);
                ok
            };
            use crate::touch::{CheckState, StartupChecks};
            let checks = StartupChecks {
                settings: CheckState::Ok,
                graphics: CheckState::Ok,
                assets: if assets_ok { CheckState::Ok } else { CheckState::Failed },
                save: if save_ok { CheckState::Ok } else { CheckState::Failed },
            };
            window.set_startup_checks(checks);
            for (name, state) in StartupChecks::NAMES.iter().zip(checks.states()) {
                crate::android::startup_log(&format!(
                    "startup check {name}: {}",
                    match state {
                        CheckState::Ok => "ok",
                        CheckState::Failed => "FAILED",
                        CheckState::Pending => "pending",
                    }
                ));
            }
            if !checks.all_ok() {
                // Do not enter or resume a world when a check failed.
                self.resume_singleplayer = false;
            }
            let crash_path = crate::android::crash_pending_path();
            if let Ok(text) = std::fs::read_to_string(&crash_path)
                && !text.trim().is_empty()
            {
                let short: String = text.chars().take(6000).collect();
                window.set_crash_screen(Some(short));
                crate::android::startup_log("showing last-run crash screen");
            }
        }

        let t_sprite = st_begin("startup: prepare sprite context");
        let clipboard = ui::ice::Clipboard::connect(window.window());

        let lazy_init = SpriteRenderContext::new(window.renderer_mut());
        st_end("startup: prepare sprite context", t_sprite);

        #[cfg(feature = "egui-ui")]
        let egui_state = crate::ui::egui::EguiState::new(&window);

        #[cfg(feature = "discord")]
        let discord = if settings.networking.enable_discord_integration {
            crate::discord::Discord::start(&self.tokio_runtime)
        } else {
            crate::discord::Discord::Inactive
        };

        let clock = Clock::new(Duration::from_secs_f64(
            1.0 / get_fps(settings.graphics.max_fps) as f64,
        ));

        let global_state = GlobalState {
            userdata_dir: self.userdata_dir.clone(),
            config_dir: self.config_dir.clone(),
            audio,
            profile,
            window,
            tokio_runtime: Arc::clone(&self.tokio_runtime),
            #[cfg(feature = "egui-ui")]
            egui_state,
            lazy_init,
            clock,
            settings,
            packs,
            info_message: None,
            #[cfg(feature = "singleplayer")]
            singleplayer: crate::singleplayer::SingleplayerState::None,
            i18n,
            clipboard,
            clear_shadows_next_frame: false,
            #[cfg(feature = "discord")]
            discord,
            args: self.args.clone(),
            frame_stats: common::engine::frame_stats::FrameTimeStats::new(120),
            #[cfg(target_os = "android")]
            android_resume_pending: false,
            #[cfg(target_os = "android")]
            android_auto_character: false,
            device_report,
        };

        let mut running = Running {
            global_state,
            states: Vec::new(),
            memory: crate::memory_report::RunMemoryTracker::new(),
            polled_twice: false,
            startup_frames: 0,
            #[cfg(target_os = "android")]
            audio_focus_lost: false,
            #[cfg(target_os = "android")]
            paused_by_focus: false,
            #[cfg(target_os = "android")]
            keep_screen_on: false,
            gpu_failed: false,
            frame_errors: 0,
        };

        #[cfg(target_os = "android")]
        {
            // Always show the live loading screen from the first frame until the
            // main menu has drawn, so start-up never shows a black screen.
            running.global_state.window.set_touch_splash(true);
            if self.resume_singleplayer {
                running.global_state.android_resume_pending = true;
                info!("Resuming singleplayer world after suspend");
            }
        }

        // Set up the initial play state.
        let t_menu = st_begin("startup: create main menu");
        let initial_state: Box<dyn PlayState> =
            Box::new(MainMenuState::new(&mut running.global_state));
        st_end("startup: create main menu", t_menu);
        #[cfg(target_os = "android")]
        {
            crate::android::loading_progress(100);
            crate::android::startup_log("menu reached");
        }
        running.states.push(initial_state);
        if let Some(current_state) = running.states.last_mut() {
            current_state.enter(&mut running.global_state, Direction::Forwards);
            let current_state = current_state.name();
            debug!(?current_state, "Started game with state");
        }

        // Android: reload the saved singleplayer world after a pause.
        #[cfg(target_os = "android")]
        if self.resume_singleplayer {
            self.resume_singleplayer = false;
            let GlobalState {
                singleplayer,
                tokio_runtime,
                settings,
                i18n,
                ..
            } = &mut running.global_state;
            *singleplayer = crate::singleplayer::SingleplayerState::init();
            singleplayer.run(tokio_runtime, &settings.language.selected_language, i18n);
        }

        Some(running)
    }

    fn save_state(&mut self) {
        if let Some(running) = self.running.as_ref() {
            running
                .global_state
                .settings
                .save_to_file_warn(&self.config_dir);
            running
                .global_state
                .profile
                .save_to_file_warn(&self.config_dir);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Continuously run loop since we handle sleeping
        event_loop.set_control_flow(ControlFlow::Poll);

        // Back-to-back Resumed events are allowed; keep the running state.
        if self.running.is_some() {
            info!("Resumed event with existing window, ignoring");
            return;
        }

        self.running = self.create_running(event_loop);
        #[cfg(target_os = "android")]
        if self.running.is_some() {
            crate::android::on_resume();
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        info!("Suspended event, saving state and releasing the render surface");
        self.save_state();
        // Android: a normal background/OS kill must not look like a crash on
        // the next launch.
        #[cfg(target_os = "android")]
        {
            let _ = std::fs::write(crate::android::log_dir().join("suspended.ok"), "ok");
        }
        // Drop states first, then GlobalState (which drops the window and the
        // wgpu surface). On Android the render surface must be released before
        // this callback returns.
        if let Some(running) = self.running.take() {
            #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
            let Running {
                mut global_state,
                mut states,
                ..
            } = running;
            // World unload: drop decoded sound effects and reset stream stats.
            let _ = crate::audio::soundcache::unload_world_cache();
            #[cfg(target_os = "android")]
            {
                // Save the singleplayer world/character and note if we should
                // reload it on resume.
                let resume = states
                    .last_mut()
                    .is_some_and(|state| state.android_suspend(&mut global_state));
                self.resume_singleplayer = resume;
                // Mute everything before audio is released on suspend.
                global_state.audio.set_master_volume(0.0);
                crate::android::on_pause();
            }
            #[cfg(not(target_os = "android"))]
            let _ = &mut states;
            drop(states);
            drop(global_state);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        if running.global_state.window.window().id() != window_id {
            return;
        }

        span!(guard, "Handle WindowEvent");

        #[cfg(feature = "egui-ui")]
        {
            let enabled_for_current_state = running
                .states
                .last()
                .is_some_and(|state| state.egui_enabled());

            // Only send events to the egui UI when it is being displayed.
            if enabled_for_current_state && running.global_state.settings.interface.egui_enabled() {
                let response = running
                    .global_state
                    .egui_state
                    .winit_state
                    .on_window_event(running.global_state.window.window(), &event);
                if response.consumed {
                    return;
                }
            }
        }

        // Don't pass resize events to the ui, `Window` is responsible for:
        // - deduplicating them
        // - generating resize events for the ui
        // - ensuring consistent sizes are passed to the ui and to the renderer
        if !matches!(&event, WindowEvent::Resized(_)) {
            let window = &mut running.global_state.window;
            // Get events for the ui.
            if let Some(event) =
                ui::Event::try_from_window_event(&event, window.window(), window.modifiers())
            {
                window.send_event(Event::Ui(event));
            }
            // iced ui events
            if let Some(event) = ui::ice::window_event(&event, window.scale_factor(), window.modifiers())
            {
                window.send_event(Event::IcedUi(event));
            }
        }

        if let WindowEvent::Focused(focused) = &event {
            set_audio_active(&mut running.global_state, *focused);
        }
        #[cfg(target_os = "android")]
        if let WindowEvent::Occluded(occluded) = &event {
            // Screen off or covered by another activity: mute until visible again.
            set_audio_active(&mut running.global_state, !*occluded);
        }

        let global_state = &mut running.global_state;
        global_state
            .window
            .handle_window_event(event, &mut global_state.settings);

        // The state system may request an exit (or push/pop states) from the
        // next tick in `about_to_wait`; nothing else to do here.
        let _ = event_loop;
        drop(guard);
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        span!(_guard, "Handle DeviceEvent");
        running.global_state.window.handle_device_event(event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(running) = self.running.as_mut() else {
            return;
        };

        #[cfg(target_os = "android")]
        android_poll_lifecycle(running);

        // Ignore every other `about_to_wait` (macOS mouse motion workaround).
        if running.polled_twice {
            handle_main_events_cleared(running, event_loop);
        }
        running.polled_twice = !running.polled_twice;
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        info!("Event loop exiting, saving settings and profile");
        let _ = crate::audio::soundcache::unload_world_cache();
        // Android: clean exit, so the next launch does not show a crash report.
        #[cfg(target_os = "android")]
        {
            let _ = std::fs::remove_file(crate::android::log_dir().join("run.marker"));
        }
        self.save_state();
        self.running = None;
    }
}

/// Handle Android events that arrive outside winit: predictive Back and audio
/// focus changes, plus keep-screen-on while in a game session.
#[cfg(target_os = "android")]
fn android_poll_lifecycle(running: &mut Running) {
    use crate::game_input::GameInput;
    {
        let global_state = &mut running.global_state;
        if crate::android::consume_back_pressed() {
            global_state
                .window
                .send_event(Event::InputUpdate(GameInput::Escape, true));
            global_state
                .window
                .send_event(Event::InputUpdate(GameInput::Escape, false));
        }
        let lost = crate::android::audio_focus_lost();
        if lost != running.audio_focus_lost {
            running.audio_focus_lost = lost;
            if lost {
                // Pause audio completely and pause the singleplayer world.
                global_state.audio.set_master_volume(0.0);
                running.paused_by_focus = !global_state.paused();
                if running.paused_by_focus {
                    global_state.pause();
                }
                crate::android::startup_log("audio focus lost: audio muted, game paused");
            } else {
                set_audio_active(global_state, true);
                if running.paused_by_focus {
                    global_state.unpause();
                }
                running.paused_by_focus = false;
                crate::android::startup_log("audio focus gained: audio and game resumed");
            }
        }
    }
    let playing = running
        .states
        .last()
        .is_some_and(|state| state.name() == "Session");
    if playing != running.keep_screen_on {
        running.keep_screen_on = playing;
        crate::android::set_keep_screen_on(playing);
    }
}

/// Set the master volume for the focused/visible or interrupted state.
fn set_audio_active(global_state: &mut GlobalState, active: bool) {
    let audio = &global_state.settings.audio;
    let master = audio.master_volume.get_checked();
    let volume = if active {
        master
    } else {
        audio.inactive_master_volume_perc.get_checked() * master
    };
    global_state.audio.set_master_volume(volume);
}

fn handle_main_events_cleared(running: &mut Running, event_loop: &ActiveEventLoop) {
    span!(guard, "Handle MainEventsCleared");
    let Running {
        global_state,
        states,
        memory,
        startup_frames,
        gpu_failed,
        frame_errors,
        ..
    } = running;
    #[cfg(not(target_os = "android"))]
    let _ = &startup_frames;

    // Screenshot / Fullscreen toggle
    global_state
        .window
        .resolve_deduplicated_events(&mut global_state.settings, &global_state.config_dir);
    // Run tick here

    // What's going on here?
    // ---------------------
    // The state system used by Voxygen allows for the easy development of a
    // stack-based menus. For example, you may want a "title" state
    // that can push a "main menu" state on top of it, which can in
    // turn push a "settings" state or a "game session" state on top of it.
    // The code below manages the state transfer logic automatically so that we
    // don't have to re-engineer it for each menu we decide to add
    // to the game.
    let mut exit = true;
    while let Some(state_result) = states.last_mut().map(|last| {
        let events = global_state.window.fetch_events(&mut global_state.settings);
        last.tick(global_state, events)
    }) {
        // Implement state transfer logic.
        match state_result {
            PlayStateResult::Continue => {
                exit = false;
                break;
            },
            PlayStateResult::Shutdown => {
                // Clear the Discord activity before shutting down
                #[cfg(feature = "discord")]
                global_state.discord.clear_activity();

                debug!("Shutting down all states...");
                while states.last().is_some() {
                    states.pop().map(|old_state| {
                        debug!("Popped state '{}'.", old_state.name());
                        global_state.on_play_state_changed();
                    });
                }
            },
            PlayStateResult::Pop => {
                states.pop().map(|old_state| {
                    debug!("Popped state '{}'.", old_state.name());
                    global_state.on_play_state_changed();
                });
                states.last_mut().map(|new_state| {
                    new_state.enter(global_state, Direction::Backwards);
                });
            },
            PlayStateResult::Push(mut new_state) => {
                new_state.enter(global_state, Direction::Forwards);
                debug!("Pushed state '{}'.", new_state.name());
                states.push(new_state);
                global_state.on_play_state_changed();
            },
            PlayStateResult::Switch(mut new_state) => {
                new_state.enter(global_state, Direction::Forwards);
                states.last_mut().map(|old_state| {
                    debug!(
                        "Switching to state '{}' from state '{}'.",
                        new_state.name(),
                        old_state.name()
                    );
                    mem::swap(old_state, &mut new_state);
                    global_state.on_play_state_changed();
                });
            },
        }
    }

    if exit {
        event_loop.exit();
    }

    let mut capped_fps = false;

    drop(guard);

    #[cfg(feature = "egui-ui")]
    let scale_factor = global_state.window.scale_factor() as f32;

    if let Some(last) = states.last_mut() {
        capped_fps = last.capped_fps();

        span!(guard, "Render");

        #[cfg(feature = "egui-ui")]
        let mut platform_output = None;

        // Render the screen using the global renderer. On Android a failed frame
        // must not panic or blank the screen: log it, keep the last presented
        // frame, and try again next frame.
        let mut frame_drawn = false;
        let frame_error = {
            let mut error = None;
            match global_state
                .window
                .renderer_mut()
                .start_recording_frame(last.globals_bind_group())
            {
                Ok(Some(mut drawer)) => {
                    if global_state.clear_shadows_next_frame {
                        drawer.clear_shadows();
                    }

                    last.render(&mut drawer, &global_state.settings);

                    #[cfg(feature = "egui-ui")]
                    if last.egui_enabled() && global_state.settings.interface.egui_enabled() {
                        platform_output = Some(
                            drawer.draw_egui(&mut global_state.egui_state.winit_state, scale_factor),
                        );
                    }
                    #[cfg(target_os = "android")]
                    {
                        *frame_errors = 0;
                    }
                    frame_drawn = true;
                },
                Ok(None) => {},
                Err(err) => error = Some(err),
            }
            error
        };
        if let Some(err) = frame_error {
            #[cfg(target_os = "android")]
            {
                *frame_errors = frame_errors.saturating_add(1);
                let device_err = global_state.window.renderer().device_error();
                // Show a readable failed screen on a fatal GPU error or after
                // 60 failed frames in a row (about one second). Never panic.
                if (device_err.is_some() || *frame_errors >= 60) && !*gpu_failed {
                    *gpu_failed = true;
                    let reason = device_err
                        .unwrap_or_else(|| format!("frame could not be drawn: {err:?}"));
                    let msg = format!(
                        "GRAPHICS ERROR\n\n{reason}\n\nThe game could not draw. Log: {}",
                        crate::android::startup_log_path().display()
                    );
                    crate::android::startup_log(&format!("renderer failed screen: {reason}"));
                    let _ = std::fs::create_dir_all(crate::android::log_dir());
                    let _ = std::fs::write(crate::android::crash_pending_path(), &msg);
                    global_state.window.set_touch_splash(false);
                    global_state.window.set_crash_screen(Some(msg));
                }
                if *startup_frames < 5 || *startup_frames % 600 == 0 {
                    crate::android::startup_log(&format!(
                        "frame error (frame skipped, last frame stays): {err:?}"
                    ));
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = err;
        }
        #[cfg(target_os = "android")]
        if frame_drawn {
            *startup_frames += 1;
            if *startup_frames == 1 {
                crate::android::startup_log("first frame presented");
            }
            if *startup_frames >= 2
                && !global_state.android_resume_pending
                && global_state.window.touch_visual().splash
            {
                global_state.window.set_touch_splash(false);
            }
        }
        #[cfg(not(target_os = "android"))]
        let _ = frame_drawn;

        #[cfg(feature = "egui-ui")]
        if let Some(output) = platform_output {
            global_state
                .egui_state
                .winit_state
                .handle_platform_output(global_state.window.window(), output);
        }

        if global_state.clear_shadows_next_frame {
            global_state.clear_shadows_next_frame = false;
        }

        drop(guard);
    }

    if !exit {
        // Wait for the next tick.
        span!(guard, "Main thread sleep");

        // Enforce an FPS cap for the non-game session play states to prevent them
        // running at hundreds/thousands of FPS resulting in high GPU usage for
        // effectively doing nothing.
        let max_fps = get_fps(global_state.settings.graphics.effective_fps());
        let max_background_fps = u32::min(
            max_fps,
            get_fps(global_state.settings.graphics.max_background_fps),
        );
        let max_fps_focus_adjusted = if global_state.window.focused {
            max_fps
        } else {
            max_background_fps
        };

        const TITLE_SCREEN_FPS_CAP: u32 = 60;

        let target_fps = if capped_fps {
            u32::min(TITLE_SCREEN_FPS_CAP, max_fps_focus_adjusted)
        } else {
            max_fps_focus_adjusted
        };

        global_state
            .clock
            .set_target_dt(Duration::from_secs_f64(1.0 / target_fps as f64));
        global_state.clock.tick();
        drop(guard);
        #[cfg(feature = "tracy")]
        common_base::tracy_client::frame_mark();

        // Log resident memory at the menu, at world load, and after 10 minutes
        // in a world.
        memory.tick(states.last().map(|state| state.name()));

        // Maintain global state.
        global_state.maintain();
    }

}
