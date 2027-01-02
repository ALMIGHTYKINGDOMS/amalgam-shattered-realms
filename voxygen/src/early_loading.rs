//! Very small loading screen that works before the world renderer exists.
//!
//! It only needs a configured wgpu surface, device and queue. It draws flat
//! colour rectangles with one tiny shader (no asset files, no game shaders,
//! no text atlas) so it can put a visible, moving loading screen on the
//! display right after device creation, before the heavy start-up work
//! (shader compilation, block texture atlas, menu creation). That stops the
//! screen from staying black while start-up is busy.
//!
//! Android only.

use std::time::Instant;

/// 3x5 pixel font, just enough for step names and numbers. Each glyph is five
/// rows of three bits ('1' = lit pixel).
fn glyph(c: char) -> [&'static str; 5] {
    match c.to_ascii_uppercase() {
        'A' => ["010", "101", "111", "101", "101"],
        'B' => ["110", "101", "110", "101", "110"],
        'C' => ["011", "100", "100", "100", "011"],
        'D' => ["110", "101", "101", "101", "110"],
        'E' => ["111", "100", "110", "100", "111"],
        'F' => ["111", "100", "110", "100", "100"],
        'G' => ["011", "100", "101", "101", "011"],
        'H' => ["101", "101", "111", "101", "101"],
        'I' => ["111", "010", "010", "010", "111"],
        'J' => ["001", "001", "001", "101", "010"],
        'K' => ["101", "101", "110", "101", "101"],
        'L' => ["100", "100", "100", "100", "111"],
        'M' => ["101", "111", "101", "101", "101"],
        'N' => ["110", "101", "101", "101", "101"],
        'O' => ["010", "101", "101", "101", "010"],
        'P' => ["110", "101", "110", "100", "100"],
        'Q' => ["010", "101", "101", "110", "011"],
        'R' => ["110", "101", "110", "101", "101"],
        'S' => ["011", "100", "010", "001", "110"],
        'T' => ["111", "010", "010", "010", "010"],
        'U' => ["101", "101", "101", "101", "111"],
        'V' => ["101", "101", "101", "101", "010"],
        'W' => ["101", "101", "101", "111", "101"],
        'X' => ["101", "101", "010", "101", "101"],
        'Y' => ["101", "101", "010", "010", "010"],
        'Z' => ["111", "001", "010", "100", "111"],
        '0' => ["111", "101", "101", "101", "111"],
        '1' => ["010", "110", "010", "010", "111"],
        '2' => ["110", "001", "010", "100", "111"],
        '3' => ["110", "001", "010", "001", "110"],
        '4' => ["101", "101", "111", "001", "001"],
        '5' => ["111", "100", "110", "001", "110"],
        '6' => ["011", "100", "111", "101", "111"],
        '7' => ["111", "001", "010", "010", "010"],
        '8' => ["010", "101", "010", "101", "010"],
        '9' => ["111", "101", "111", "001", "110"],
        '-' => ["000", "000", "111", "000", "000"],
        ':' => ["000", "010", "000", "010", "000"],
        '.' => ["000", "000", "000", "000", "010"],
        '/' => ["001", "001", "010", "100", "100"],
        '%' => ["101", "001", "010", "100", "101"],
        '!' => ["010", "010", "010", "000", "010"],
        '_' => ["000", "000", "000", "000", "111"],
        '(' => ["001", "010", "010", "010", "001"],
        ')' => ["100", "010", "010", "010", "100"],
        '?' => ["110", "001", "010", "000", "010"],
        '=' => ["000", "111", "000", "111", "000"],
        '>' => ["100", "010", "001", "010", "100"],
        '<' => ["001", "010", "100", "010", "001"],
        _ => ["000", "000", "000", "000", "000"],
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    color: [f32; 4],
}

const SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec2<f32>, @location(1) color: vec4<f32>) -> VsOut {
    var out: VsOut;
    out.pos = vec4<f32>(pos, 0.0, 1.0);
    out.color = color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

pub struct EarlyScreen<'a> {
    surface: &'a wgpu::Surface<'static>,
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    frames: u32,
    consecutive_failures: u32,
    last_frame: Option<Instant>,
}

impl<'a> EarlyScreen<'a> {
    /// Build the small loading-screen pipeline on an already configured
    /// surface. Returns `None` if the pipeline cannot be built; the caller
    /// then simply skips early frames and the app still starts.
    pub fn new(
        surface: &'a wgpu::Surface<'static>,
        device: &'a wgpu::Device,
        queue: &'a wgpu::Queue,
        config: &wgpu::SurfaceConfiguration,
    ) -> Option<Self> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("early loading shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("early loading layout"),
            push_constant_ranges: &[],
            bind_group_layouts: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("early loading pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 8,
                            shader_location: 1,
                        },
                    ],
                }],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });
        let vertex_capacity = 16384;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("early loading vertices"),
            size: (vertex_capacity * std::mem::size_of::<Vertex>()) as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Some(Self {
            surface,
            device,
            queue,
            config: config.clone(),
            pipeline,
            vertex_buffer,
            vertex_capacity,
            frames: 0,
            consecutive_failures: 0,
            last_frame: None,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.config.width != width || self.config.height != height {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(self.device, &self.config);
        }
    }

    /// Draw one loading frame and present it. Never blocks on the GPU and
    /// never panics: any error is logged once and `false` is returned. The
    /// previous frame stays on screen because the display keeps the last
    /// presented buffer.
    pub fn draw(
        &mut self,
        step: &str,
        elapsed_secs: u64,
        over_30s: bool,
        progress: Option<f32>,
        spinner_phase: f32,
    ) -> bool {
        let w = self.config.width.max(1) as f32;
        let h = self.config.height.max(1) as f32;
        let mut verts: Vec<Vertex> = Vec::with_capacity(2048);

        // Background: dark navy, never black in a way that looks dead and
        // never the plain white Android splash.
        push_rect(&mut verts, w, h, 0.0, 0.0, w, h, [0.045, 0.06, 0.10, 1.0]);

        // Title.
        let title_scale = ((h * 0.09) / 5.0).clamp(4.0, 20.0);
        let title = "AMALGAM";
        let title_w = title.chars().count() as f32 * 4.0 * title_scale - title_scale;
        draw_text(
            &mut verts,
            w,
            h,
            title,
            (w - title_w) * 0.5,
            h * 0.12,
            title_scale,
            [0.95, 0.90, 0.75, 1.0],
        );

        // Spinner: eight dots around a circle, the leading ones brighter.
        let cx = w * 0.5;
        let cy = h * 0.33;
        let radius = (w.min(h) * 0.045).max(18.0);
        let dot = (radius * 0.38).max(7.0);
        for i in 0..8 {
            let angle = spinner_phase + i as f32 * std::f32::consts::TAU / 8.0;
            let brightness = 0.25 + 0.75 * (i as f32 / 7.0);
            let x = cx + angle.cos() * radius;
            let y = cy + angle.sin() * radius;
            push_rect(
                &mut verts,
                w,
                h,
                x - dot * 0.5,
                y - dot * 0.5,
                x + dot * 0.5,
                y + dot * 0.5,
                [0.75, 0.82, 0.95, brightness],
            );
        }

        // Step text: wrap to the width, biggest readable size.
        let step = if step.trim().is_empty() { "STARTING" } else { step.trim() };
        let max_chars = 24usize;
        let lines = wrap_text(step, max_chars);
        // Large enough to read at 720p: 8+ px per font dot on a 720 px high screen.
        let body_scale = ((w * 0.9) / (max_chars as f32 * 4.0))
            .min((h * 0.062) / 5.0)
            .clamp(3.5, 16.0);
        let mut y = h * 0.42;
        for line in &lines {
            let lw = line.chars().count() as f32 * 4.0 * body_scale - body_scale;
            draw_text(
                &mut verts,
                w,
                h,
                line,
                (w - lw) * 0.5,
                y,
                body_scale,
                [0.92, 0.95, 1.0, 1.0],
            );
            y += body_scale * 7.0;
        }

        // Elapsed time and, after 30 s, the plain "still working" line.
        let time_line = format!("TIME: {elapsed_secs} S");
        let time_w = time_line.chars().count() as f32 * 4.0 * body_scale - body_scale;
        draw_text(
            &mut verts,
            w,
            h,
            &time_line,
            (w - time_w) * 0.5,
            y + body_scale * 2.0,
            body_scale,
            [0.70, 0.75, 0.85, 0.95],
        );
        if over_30s {
            let msg = "STILL WORKING - PLEASE WAIT";
            let mw = msg.chars().count() as f32 * 4.0 * body_scale - body_scale;
            draw_text(
                &mut verts,
                w,
                h,
                msg,
                (w - mw) * 0.5,
                y + body_scale * 10.0,
                body_scale,
                [1.0, 0.72, 0.35, 1.0],
            );
        }

        // Progress bar. Some steps have no known total: then show a moving
        // block instead of a bar.
        let bar_w = w * 0.80;
        let bar_h = (h * 0.032).max(16.0);
        let bar_x = (w - bar_w) * 0.5;
        let bar_y = h * 0.78;
        push_rect(
            &mut verts,
            w,
            h,
            bar_x - 2.0,
            bar_y - 2.0,
            bar_x + bar_w + 2.0,
            bar_y + bar_h + 2.0,
            [0.20, 0.24, 0.32, 1.0],
        );
        match progress {
            Some(p) => {
                let p = p.clamp(0.0, 1.0);
                push_rect(
                    &mut verts,
                    w,
                    h,
                    bar_x,
                    bar_y,
                    bar_x + bar_w * p,
                    bar_y + bar_h,
                    [0.95, 0.80, 0.35, 1.0],
                );
            }
            None => {
                let seg = bar_w * 0.25;
                let t = (spinner_phase / std::f32::consts::TAU).fract().clamp(0.0, 1.0);
                let sx = bar_x + (bar_w - seg) * t;
                push_rect(
                    &mut verts,
                    w,
                    h,
                    sx,
                    bar_y,
                    sx + seg,
                    bar_y + bar_h,
                    [0.95, 0.80, 0.35, 1.0],
                );
            }
        }

        if verts.len() > self.vertex_capacity {
            verts.truncate(self.vertex_capacity);
        }
        self.queue
            .write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&verts));

        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Outdated) | Err(wgpu::SurfaceError::Lost) => {
                self.surface.configure(self.device, &self.config);
                match self.surface.get_current_texture() {
                    Ok(frame) => frame,
                    Err(err) => {
                        self.log_failure(&format!("early screen: surface retry failed: {err:?}"));
                        return false;
                    }
                }
            }
            Err(err) => {
                self.log_failure(&format!("early screen: no surface texture: {err:?}"));
                return false;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("early loading encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("early loading pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.045,
                            g: 0.06,
                            b: 0.10,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    resolve_target: None,
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.draw(0..verts.len() as u32, 0..1);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
        // Non-blocking poll only; never wait on the GPU here.
        let _ = self.device.poll(wgpu::PollType::Poll);
        self.frames += 1;
        self.consecutive_failures = 0;
        self.last_frame = Some(Instant::now());
        true
    }

    fn log_failure(&mut self, msg: &str) {
        self.consecutive_failures += 1;
        // Log the first failure and then at most one per ~120 tries.
        if self.consecutive_failures == 1 || self.consecutive_failures % 120 == 0 {
            crate::android::startup_log(msg);
        }
    }

    pub fn frames(&self) -> u32 { self.frames }
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
        while current.chars().count() > max_chars {
            let rest: String = current.chars().skip(max_chars).collect();
            let head: String = current.chars().take(max_chars).collect();
            lines.push(head);
            current = rest;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Add a filled rectangle in pixel coordinates (origin top-left).
#[allow(clippy::too_many_arguments)]
fn push_rect(
    verts: &mut Vec<Vertex>,
    w: f32,
    h: f32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: [f32; 4],
) {
    let nx0 = x0 / w * 2.0 - 1.0;
    let nx1 = x1 / w * 2.0 - 1.0;
    let ny0 = 1.0 - y0 / h * 2.0;
    let ny1 = 1.0 - y1 / h * 2.0;
    let a = Vertex {
        pos: [nx0, ny0],
        color,
    };
    let b = Vertex {
        pos: [nx1, ny0],
        color,
    };
    let c = Vertex {
        pos: [nx1, ny1],
        color,
    };
    let d = Vertex {
        pos: [nx0, ny1],
        color,
    };
    verts.extend_from_slice(&[a, b, c, a, c, d]);
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    verts: &mut Vec<Vertex>,
    w: f32,
    h: f32,
    text: &str,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
) {
    let mut cursor = x;
    for ch in text.chars() {
        let rows = glyph(ch);
        for (row, bits) in rows.iter().enumerate() {
            for (col, bit) in bits.chars().enumerate() {
                if bit == '1' {
                    let px = cursor + col as f32 * scale;
                    let py = y + row as f32 * scale;
                    // Slight overlap (+0.5) hides seams between blocks.
                    push_rect(verts, w, h, px, py, px + scale + 0.5, py + scale + 0.5, color);
                }
            }
        }
        cursor += 4.0 * scale;
    }
}
