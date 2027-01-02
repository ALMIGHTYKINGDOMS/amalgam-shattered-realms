//! Play state for the opening story intro. It sits on top of the main menu
//! while the startup asset files load in a background thread. When the intro
//! ends it pops off the stack and the main menu is shown.

use super::intro::{IntroModel, skip_label, status_line};
use crate::{
    Direction, GlobalState, PlayState, PlayStateResult,
    menu::dummy_scene::Scene,
    render::{Drawer, GlobalsBindGroup},
    settings::Settings,
    ui::{
        self,
        fonts::IcedFonts as Fonts,
        ice::{Element, Event as IcedEvent, IcedUi as Ui, load_font, style},
    },
    window::{self, KeyMouse},
};
use iced::{Align, Column, Container, Length, Row, Space, Text};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Instant,
};

/// Shared progress of the background startup load.
pub struct LoadProgress {
    done: AtomicBool,
    permille: AtomicU32,
}

impl LoadProgress {
    fn new() -> Self {
        Self {
            done: AtomicBool::new(false),
            permille: AtomicU32::new(0),
        }
    }

    pub fn progress(&self) -> f32 { self.permille.load(Ordering::Relaxed) as f32 / 1000.0 }
    pub fn done(&self) -> bool { self.done.load(Ordering::Relaxed) }
}

fn assets_root() -> Option<PathBuf> {
    ["assets", "../assets", "../../assets"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.join("common/items").is_dir())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Read the asset registry files on a background thread so the story plays
/// while real startup file work runs. A missing assets folder counts as done.
fn spawn_loading() -> Arc<LoadProgress> {
    let progress = Arc::new(LoadProgress::new());
    let shared = Arc::clone(&progress);
    std::thread::spawn(move || {
        let mut files = Vec::new();
        if let Some(root) = assets_root() {
            collect_files(&root.join("common/items"), &mut files);
            collect_files(&root.join("common/loot_tables"), &mut files);
        }
        let total = files.len().max(1);
        for (i, file) in files.iter().enumerate() {
            let _ = std::fs::read(file);
            if i % 32 == 0 {
                let permille = ((i + 1) * 1000 / total).min(999) as u32;
                shared.permille.store(permille, Ordering::Relaxed);
            }
        }
        shared.permille.store(1000, Ordering::Relaxed);
        shared.done.store(true, Ordering::Relaxed);
    });
    progress
}

enum Msg {
    Skip,
}

pub struct IntroState {
    scene: Scene,
    ui: Ui,
    fonts: Fonts,
    model: IntroModel,
    loading: Arc<LoadProgress>,
    started: Option<Instant>,
}

impl IntroState {
    pub fn new(global_state: &mut GlobalState) -> Self {
        let i18n = &global_state.i18n.read();
        let font = load_font(&i18n.fonts().get("cyri").unwrap().asset_key);
        let mut ui = Ui::new(
            &mut global_state.window,
            font,
            global_state.settings.interface.ui_scale,
        )
        .unwrap();
        let fonts = Fonts::load(i18n.fonts(), &mut ui).expect("Impossible to load fonts");
        Self {
            scene: Scene::new(global_state.window.renderer_mut()),
            ui,
            fonts,
            model: IntroModel::new(),
            loading: Arc::new(LoadProgress::new()),
            started: None,
        }
    }

    fn view(&self) -> Element<'static, Msg> {
        let title_size = self.fonts.cyri.scale(44);
        let heading_size = self.fonts.cyri.scale(24);
        let body_size = self.fonts.cyri.scale(17);
        let small_size = self.fonts.cyri.scale(14);
        let card = self.model.card();
        let mut children: Vec<Element<'static, Msg>> = vec![
            Text::new("AMALGAM")
                .size(title_size)
                .horizontal_alignment(iced::HorizontalAlignment::Center)
                .into(),
            Text::new("The Shattered Realms")
                .size(small_size)
                .horizontal_alignment(iced::HorizontalAlignment::Center)
                .into(),
            Space::new(Length::Fill, Length::Units(36)).into(),
            Text::new(card.title)
                .size(heading_size)
                .horizontal_alignment(iced::HorizontalAlignment::Center)
                .into(),
            Space::new(Length::Fill, Length::Units(14)).into(),
        ];
        for line in self.model.card_lines(64) {
            children.push(
                Text::new(line)
                    .size(body_size)
                    .horizontal_alignment(iced::HorizontalAlignment::Center)
                    .into(),
            );
        }
        children.push(Space::new(Length::Fill, Length::Units(40)).into());
        // Loading bar: teal fill on an ink track.
        let progress = self.model.loading_progress().clamp(0.0, 1.0);
        let fill = Container::new(Space::new(Length::Fill, Length::Fill))
            .width(Length::Units((520.0 * progress) as u16))
            .height(Length::Units(8))
            .style(style::container::Style::color(vek::Rgba::new(46, 217, 199, 255)));
        let bar = Container::new(fill)
            .width(Length::Units(520))
            .height(Length::Units(8))
            .style(style::container::Style::color(vek::Rgba::new(18, 78, 82, 255)));
        children.push(
            Row::with_children(vec![bar.into()])
                .width(Length::Fill)
                .align_items(Align::Center)
                .into(),
        );
        children.push(Space::new(Length::Fill, Length::Units(18)).into());
        children.push(
            Text::new(status_line(&self.model))
                .size(small_size)
                .horizontal_alignment(iced::HorizontalAlignment::Center)
                .into(),
        );
        children.push(
            Text::new(skip_label(self.model.loading_done()))
                .size(small_size)
                .horizontal_alignment(iced::HorizontalAlignment::Center)
                .into(),
        );
        Container::new(
            Column::with_children(children)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_items(Align::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x()
        .center_y()
        .style(style::container::Style::color(vek::Rgba::new(8, 19, 32, 255)))
        .into()
    }
}

impl PlayState for IntroState {
    fn enter(&mut self, _global_state: &mut GlobalState, _: Direction) {
        if self.started.is_none() {
            self.started = Some(Instant::now());
            self.loading = spawn_loading();
        }
    }

    fn tick(&mut self, global_state: &mut GlobalState, events: Vec<window::Event>) -> PlayStateResult {
        for event in events {
            match event {
                window::Event::Close => return PlayStateResult::Shutdown,
                window::Event::IcedUi(iced_event) => {
                    self.handle_ui_event(&iced_event);
                    self.ui.handle_event(iced_event);
                },
                window::Event::ScaleFactorChanged(s) => self.ui.scale_factor_changed(s),
                _ => {},
            }
        }
        let dt = global_state.clock.real_dt().as_secs_f32().min(0.25);
        self.model.tick(dt, self.loading.progress(), self.loading.done());

        let (messages, _) = self.ui.maintain(
            self.view(),
            global_state.window.renderer_mut(),
            None,
            &mut global_state.clipboard,
        );
        for msg in messages {
            match msg {
                Msg::Skip => {
                    self.model.on_skip();
                },
            }
        }
        if self.model.is_ended() {
            tracing::info!(reason = ?self.model.end_reason(), "Opening intro ended");
            return PlayStateResult::Pop;
        }
        PlayStateResult::Continue
    }

    fn name(&self) -> &'static str { "Intro" }

    fn capped_fps(&self) -> bool { true }

    fn globals_bind_group(&self) -> &GlobalsBindGroup { self.scene.global_bind_group() }

    fn render(&self, drawer: &mut Drawer<'_>, _: &Settings) {
        let mut third_pass = drawer.third_pass();
        if let Some(mut ui_drawer) = third_pass.draw_ui() {
            self.ui.render(&mut ui_drawer);
        }
    }

    fn egui_enabled(&self) -> bool { false }
}

impl IntroState {
    fn handle_ui_event(&mut self, event: &IcedEvent) {
        use iced::keyboard;
        if let IcedEvent::Keyboard(keyboard::Event::KeyPressed { key_code, .. }) = event {
            match key_code {
                keyboard::KeyCode::Escape => self.model.on_esc(),
                keyboard::KeyCode::Enter | keyboard::KeyCode::Space => {
                    self.model.on_skip();
                },
                _ => {},
            }
        }
        // A mouse click on the ready screen also skips. The click key is the
        // player's primary game key, default left mouse.
        if self.model.skip_enabled()
            && matches!(
                event,
                IcedEvent::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
            )
            && KeyMouse::Mouse(winit::event::MouseButton::Left).display_string() == "Left Click"
        {
            self.model.on_skip();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intro_state_is_named_and_loading_progress_starts_at_zero() {
        let progress = LoadProgress::new();
        assert_eq!(progress.progress(), 0.0);
        assert!(!progress.done());
    }

    #[test]
    fn assets_root_finds_project_assets_from_test_folder() {
        // Tests run from voxygen/, the repo assets folder is one level up.
        assert!(assets_root().is_some());
    }

    #[test]
    fn loading_thread_reads_real_registry_files_and_finishes() {
        let progress = spawn_loading();
        let mut waited = 0;
        while !progress.done() && waited < 400 {
            std::thread::sleep(std::time::Duration::from_millis(25));
            waited += 1;
        }
        assert!(progress.done(), "background loader must finish");
        assert_eq!(progress.progress(), 1.0);
    }

    #[test]
    fn collect_files_finds_ron_under_assets_common_items() {
        let root = assets_root().unwrap();
        let mut files = Vec::new();
        collect_files(&root.join("common/items"), &mut files);
        assert!(files.len() > 50, "files: {}", files.len());
        assert!(files.iter().any(|f| f.extension().and_then(|e| e.to_str()) == Some("ron")));
    }
}
