//! On-screen touch controls for Android.
//!
//! Only compiled for Android. Desktop input is unchanged.

use crate::{
    game_input::GameInput,
    render::{
        DynamicModel, Mesh, Renderer, UiBoundLocals, UiDrawer, UiLocals, UiMode, UiTextureBindGroup,
        UiVertex, create_ui_quad,
    },
    window::{AnalogGameInput, Event},
};
use hashbrown::HashMap;
use vek::*;
use winit::event::{Touch, TouchPhase};

pub const BUTTON_COUNT: usize = 5;
pub const BTN_ATTACK: usize = 0;
pub const BTN_JUMP: usize = 1;
pub const BTN_USE: usize = 2;
pub const BTN_HOTBAR: usize = 3;
pub const BTN_MENU: usize = 4;

const BUTTON_COLORS: [[f32; 3]; BUTTON_COUNT] = [
    [0.55, 0.18, 0.16], // Attack
    [0.18, 0.50, 0.20], // Jump
    [0.16, 0.32, 0.58], // Use
    [0.55, 0.45, 0.14], // Hotbar
    [0.36, 0.36, 0.40], // Menu / Escape
];

const BUTTON_LABELS: [&str; BUTTON_COUNT] = ["ATK", "JMP", "USE", "SLOT", "MENU"];

// Tiny 5x7 pixel font for the touch labels (rows are 5-bit masks).
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        _ => [0; 7],
    }
}

/// Screen-space layout and state of the touch overlay, in physical pixels.
#[derive(Clone, Debug)]
pub struct TouchVisual {
    pub size: Vec2<f32>,
    pub stick_center: Vec2<f32>,
    pub stick_radius: f32,
    pub stick_offset: Vec2<f32>,
    pub button_centers: [Vec2<f32>; BUTTON_COUNT],
    pub button_radii: [f32; BUTTON_COUNT],
    pub pressed: [bool; BUTTON_COUNT],
}

impl TouchVisual {
    pub fn new(size: Vec2<f32>) -> Self {
        let m = size.x.min(size.y).max(1.0);
        let stick_radius = m * 0.15;
        let stick_center = Vec2::new(m * 0.24, size.y - m * 0.24);
        let button_centers = [
            Vec2::new(size.x - m * 0.21, size.y - m * 0.21), // Attack (large)
            Vec2::new(size.x - m * 0.21, size.y - m * 0.48), // Jump
            Vec2::new(size.x - m * 0.46, size.y - m * 0.22), // Use
            Vec2::new(size.x - m * 0.46, size.y - m * 0.48), // Hotbar next slot
            Vec2::new(size.x - m * 0.09, m * 0.11),          // Menu
        ];
        let button_radii = [m * 0.10, m * 0.07, m * 0.07, m * 0.07, m * 0.055];
        Self {
            size,
            stick_center,
            stick_radius,
            stick_offset: Vec2::zero(),
            button_centers,
            button_radii,
            pressed: [false; BUTTON_COUNT],
        }
    }

    fn button_at(&self, pos: Vec2<f32>) -> Option<usize> {
        (0..BUTTON_COUNT).find(|&i| {
            pos.distance(self.button_centers[i]) <= self.button_radii[i] * 1.15
        })
    }

    fn is_stick_area(&self, pos: Vec2<f32>) -> bool {
        pos.x < self.size.x * 0.40 && pos.y > self.size.y * 0.30
    }

    fn is_hotbar_area(&self, pos: Vec2<f32>) -> bool {
        pos.x > self.size.x * 0.28
            && pos.x < self.size.x * 0.72
            && pos.y > self.size.y * 0.80
    }
}

/// Synthetic mouse event for UI taps (menus and HUD buttons).
#[derive(Clone, Debug)]
pub enum SynthMouse {
    Move(Vec2<f64>),
    Press,
    Release,
}

pub struct TouchResult {
    pub events: Vec<Event>,
    pub synth_mouse: Vec<SynthMouse>,
}

pub struct TouchInput {
    visual: TouchVisual,
    move_id: Option<u64>,
    move_origin: Vec2<f32>,
    look_id: Option<u64>,
    look_last: Vec2<f32>,
    button_touches: HashMap<u64, usize>,
    ui_touches: HashMap<u64, Vec2<f32>>,
    hotbar_slot: usize,
}

impl TouchInput {
    pub fn new(window_size: Vec2<u32>) -> Self {
        Self {
            visual: TouchVisual::new(Vec2::new(window_size.x as f32, window_size.y as f32)),
            move_id: None,
            move_origin: Vec2::zero(),
            look_id: None,
            look_last: Vec2::zero(),
            button_touches: HashMap::new(),
            ui_touches: HashMap::new(),
            hotbar_slot: 0,
        }
    }

    pub fn visual(&self) -> &TouchVisual { &self.visual }

    pub fn handle_touch(
        &mut self,
        touch: Touch,
        window_size: Vec2<u32>,
        ingame: bool,
        pan_sensitivity: u32,
    ) -> TouchResult {
        let size = Vec2::new(window_size.x as f32, window_size.y as f32);
        if self.visual.size != size && size.x > 1.0 && size.y > 1.0 {
            let mut fresh = TouchVisual::new(size);
            fresh.pressed = self.visual.pressed;
            fresh.stick_offset = self.visual.stick_offset;
            self.visual = fresh;
        }
        let layout = self.visual.clone();
        let pos = Vec2::new(touch.location.x as f32, touch.location.y as f32);
        let mut result = TouchResult {
            events: Vec::new(),
            synth_mouse: Vec::new(),
        };

        match touch.phase {
            TouchPhase::Started => {
                if ingame {
                    if let Some(idx) = layout.button_at(pos) {
                        self.button_touches.insert(touch.id, idx);
                        self.press_button(idx, true, &mut result.events);
                        self.visual.pressed[idx] = true;
                    } else if layout.is_stick_area(pos) {
                        self.move_id = Some(touch.id);
                        self.move_origin = pos;
                        self.visual.stick_offset = Vec2::zero();
                        result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementX(0.0)));
                        result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementY(0.0)));
                    } else if layout.is_hotbar_area(pos) {
                        self.ui_touches.insert(touch.id, pos);
                        result.synth_mouse.push(SynthMouse::Move(Vec2::new(
                            pos.x as f64,
                            pos.y as f64,
                        )));
                        result.synth_mouse.push(SynthMouse::Press);
                    } else {
                        self.look_id = Some(touch.id);
                        self.look_last = pos;
                    }
                } else {
                    self.ui_touches.insert(touch.id, pos);
                    result
                        .synth_mouse
                        .push(SynthMouse::Move(Vec2::new(pos.x as f64, pos.y as f64)));
                    result.synth_mouse.push(SynthMouse::Press);
                }
            },
            TouchPhase::Moved => {
                if self.move_id == Some(touch.id) {
                    let mut offset = pos - self.move_origin;
                    let len = offset.magnitude();
                    if len > layout.stick_radius {
                        offset *= layout.stick_radius / len;
                    }
                    self.visual.stick_offset = offset;
                    let mut norm = offset / layout.stick_radius;
                    if norm.magnitude() < 0.15 {
                        norm = Vec2::zero();
                    }
                    // Screen y points down; game forward is positive y.
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementX(norm.x)));
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementY(-norm.y)));
                } else if self.look_id == Some(touch.id) {
                    let delta = pos - self.look_last;
                    self.look_last = pos;
                    let sensitivity = pan_sensitivity as f32 / 100.0 * 0.5;
                    result
                        .events
                        .push(Event::CursorPan(Vec2::new(delta.x, delta.y) * sensitivity));
                } else if let Some(last) = self.ui_touches.get_mut(&touch.id) {
                    *last = pos;
                    result
                        .synth_mouse
                        .push(SynthMouse::Move(Vec2::new(pos.x as f64, pos.y as f64)));
                }
            },
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.move_id == Some(touch.id) {
                    self.move_id = None;
                    self.visual.stick_offset = Vec2::zero();
                    result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementX(0.0)));
                    result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementY(0.0)));
                }
                if self.look_id == Some(touch.id) {
                    self.look_id = None;
                }
                if let Some(idx) = self.button_touches.remove(&touch.id) {
                    self.visual.pressed[idx] = false;
                    self.press_button(idx, false, &mut result.events);
                }
                if self.ui_touches.remove(&touch.id).is_some() {
                    result
                        .synth_mouse
                        .push(SynthMouse::Move(Vec2::new(pos.x as f64, pos.y as f64)));
                    result.synth_mouse.push(SynthMouse::Release);
                }
            },
        }

        // Keep the overlay in sync with state changes.
        result.events.push(Event::TouchState(self.visual.clone()));
        result
    }

    fn press_button(&mut self, idx: usize, state: bool, events: &mut Vec<Event>) {
        match idx {
            BTN_ATTACK => events.push(Event::InputUpdate(GameInput::Primary, state)),
            BTN_JUMP => events.push(Event::InputUpdate(GameInput::Jump, state)),
            BTN_USE => events.push(Event::InputUpdate(GameInput::Interact, state)),
            BTN_HOTBAR if state => {
                self.hotbar_slot = (self.hotbar_slot + 1) % 10;
                events.push(Event::InputUpdate(GameInput::Slot1, false));
                let slot = match self.hotbar_slot {
                    0 => GameInput::Slot1,
                    1 => GameInput::Slot2,
                    2 => GameInput::Slot3,
                    3 => GameInput::Slot4,
                    4 => GameInput::Slot5,
                    5 => GameInput::Slot6,
                    6 => GameInput::Slot7,
                    7 => GameInput::Slot8,
                    8 => GameInput::Slot9,
                    _ => GameInput::Slot10,
                };
                events.push(Event::InputUpdate(slot, true));
                events.push(Event::InputUpdate(slot, false));
            },
            BTN_MENU if state => {
                events.push(Event::InputUpdate(GameInput::Escape, true));
                events.push(Event::InputUpdate(GameInput::Escape, false));
            },
            _ => {},
        }
    }
}

fn push_pixel_rect(mesh: &mut Mesh<UiVertex>, size: Vec2<f32>, min: Vec2<f32>, max: Vec2<f32>, color: Rgba<f32>) {
    let w = size.x.max(1.0);
    let h = size.y.max(1.0);
    let rect = Aabr {
        min: Vec2::new(min.x / w * 2.0 - 1.0, 1.0 - max.y / h * 2.0),
        max: Vec2::new(max.x / w * 2.0 - 1.0, 1.0 - min.y / h * 2.0),
    };
    mesh.push_quad(create_ui_quad(
        rect,
        Aabr {
            min: Vec2::zero(),
            max: Vec2::zero(),
        },
        color,
        UiMode::Geometry,
    ));
}

/// Draws the on-screen controls into the existing HUD UI pass.
pub struct TouchOverlay {
    model: DynamicModel<UiVertex>,
    locals: UiBoundLocals,
    texture: UiTextureBindGroup,
    scissor: Aabr<u16>,
    mesh: Mesh<UiVertex>,
}

impl TouchOverlay {
    pub fn new(renderer: &mut Renderer, visual: &TouchVisual) -> Self {
        let resolution = renderer.resolution();
        let texture = {
            let tex = renderer.create_dynamic_texture(Vec2::new(1, 1));
            renderer.ui_bind_texture(&tex)
        };
        let mut overlay = Self {
            model: renderer.create_dynamic_model(256),
            locals: renderer.create_ui_bound_locals(&[UiLocals::default()]),
            texture,
            scissor: Aabr {
                min: Vec2::zero(),
                max: Vec2::new(resolution.x as u16, resolution.y as u16),
            },
            mesh: Mesh::new(),
        };
        overlay.update(renderer, visual);
        overlay
    }

    pub fn update(&mut self, renderer: &mut Renderer, visual: &TouchVisual) {
        let resolution = renderer.resolution();
        self.scissor = Aabr {
            min: Vec2::zero(),
            max: Vec2::new(resolution.x as u16, resolution.y as u16),
        };
        let size = Vec2::new(resolution.x as f32, resolution.y as f32);
        let mut mesh = Mesh::new();
        if visual.size.x < 1.0 || visual.size.y < 1.0 {
            self.mesh = mesh;
            return;
        }

        // Joystick base and knob.
        let base_half = Vec2::broadcast(visual.stick_radius);
        let c = visual.stick_center;
        push_pixel_rect(
            &mut mesh,
            size,
            c - base_half,
            c + base_half,
            Rgba::new(0.45, 0.55, 0.75, 0.22),
        );
        let knob_c = c + visual.stick_offset;
        let knob_half = Vec2::broadcast(visual.stick_radius * 0.42);
        push_pixel_rect(
            &mut mesh,
            size,
            knob_c - knob_half,
            knob_c + knob_half,
            Rgba::new(0.75, 0.85, 1.0, 0.55),
        );

        // On-screen buttons.
        for i in 0..BUTTON_COUNT {
            let r = visual.button_radii[i];
            let center = visual.button_centers[i];
            let rgb = BUTTON_COLORS[i];
            let alpha = if visual.pressed[i] { 0.72 } else { 0.42 };
            push_pixel_rect(
                &mut mesh,
                size,
                center - Vec2::broadcast(r),
                center + Vec2::broadcast(r),
                Rgba::new(rgb[0], rgb[1], rgb[2], alpha),
            );
            // Text label (white pixel glyphs) centred on the button.
            let label = BUTTON_LABELS[i];
            let cols = (label.len() as f32 * 6.0 - 1.0).max(1.0);
            let px = (r * 1.45 / cols).min(r * 0.16).max(1.0);
            let width = cols * px;
            let height = 7.0 * px;
            let origin = Vec2::new(center.x - width * 0.5, center.y - height * 0.5);
            for (ci, ch) in label.chars().enumerate() {
                let g = glyph(ch);
                for (row, bits) in g.iter().enumerate() {
                    for col in 0..5 {
                        if bits & (1 << (4 - col)) != 0 {
                            let p = origin
                                + Vec2::new((ci as f32 * 6.0 + col as f32) * px, row as f32 * px);
                            push_pixel_rect(
                                &mut mesh,
                                size,
                                p,
                                p + Vec2::broadcast(px),
                                Rgba::new(1.0, 0.98, 0.92, 0.90),
                            );
                        }
                    }
                }
            }
        }

        if self.model.len() < mesh.vertices().len() {
            self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
        }
        renderer.update_model(&self.model, &mesh, 0);
        self.mesh = mesh;
    }

    pub fn render<'pass, 'data: 'pass>(&'data self, drawer: &mut UiDrawer<'_, 'pass>) {
        if self.mesh.vertices().is_empty() {
            return;
        }
        let mut drawer = drawer.prepare(&self.locals, &self.model, self.scissor);
        drawer.draw(&self.texture, 0..self.mesh.vertices().len() as u32);
    }
}

