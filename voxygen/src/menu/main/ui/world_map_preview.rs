use crate::{
    singleplayer::SingleplayerWorld,
    ui::{
        fonts::IcedFonts as Fonts,
        ice::{Element, style},
    },
};
use common::map::{MarkerKind, Marker};
use common_i18n::Content;
use iced::{Column, Container, Length, Row, Space, Text};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use vek::Rgba;

const GRID: usize = 36;
const CELL: u16 = 6;

pub struct MapPreview {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 3]>,
    pub towns: Vec<String>,
    pub marker_count: usize,
}

fn plain_label(label: &Option<Content>) -> Option<String> {
    match label {
        Some(Content::Plain(text)) if !text.trim().is_empty() => Some(text.clone()),
        Some(Content::Key(text)) => Some(text.clone()),
        _ => None,
    }
}

/// Build a small terrain map, town names and marker dots from the real world
/// file of a singleplayer world. Runs on a worker thread.
pub fn spawn(world: &SingleplayerWorld) -> Receiver<Result<MapPreview, String>> {
    let (tx, rx) = mpsc::channel();
    let seed = world.seed;
    let map_path = world.map_path.clone();
    std::thread::spawn(move || {
        let result = (|| -> Result<MapPreview, String> {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(2)
                .build()
                .map_err(|e| e.to_string())?;
            let opts = server::WorldOpts {
                seed_elements: true,
                world_file: server::FileOpts::Load(map_path),
                calendar: None,
            };
            let (world, index) = server::World::generate(seed, opts, &pool, &|_| {});
            let map = world.get_map_data(index.as_index_ref(), &pool);
            let size = map.rgba.size();
            if size.x <= 0 || size.y <= 0 {
                return Err("world map has no terrain".to_string());
            }
            let mut pixels = vec![[0u8; 3]; GRID * GRID];
            for gy in 0..GRID {
                for gx in 0..GRID {
                    let wx = (gx as i32 * size.x / GRID as i32).min(size.x - 1);
                    let wy = (gy as i32 * size.y / GRID as i32).min(size.y - 1);
                    let rgba = map.rgba.get(vek::Vec2::new(wx, wy)).copied().unwrap_or(0);
                    let bytes = rgba.to_le_bytes();
                    pixels[gy * GRID + gx] = [bytes[0], bytes[1], bytes[2]];
                }
            }
            let world_w = (size.x as f32) * 32.0;
            let world_h = (size.y as f32) * 32.0;
            let mut towns = Vec::new();
            let mut marker_count = 0usize;
            for marker in &map.sites {
                let mx = ((marker.wpos.x / world_w) * GRID as f32)
                    .clamp(0.0, (GRID - 1) as f32) as usize;
                let my = ((marker.wpos.y / world_h) * GRID as f32)
                    .clamp(0.0, (GRID - 1) as f32) as usize;
                let color = match marker.kind {
                    MarkerKind::Town | MarkerKind::Castle => [255, 215, 70],
                    MarkerKind::Cave | MarkerKind::DwarvenMine => [190, 190, 210],
                    _ => [230, 120, 70],
                };
                pixels[my * GRID + mx] = color;
                marker_count += 1;
                if matches!(marker.kind, MarkerKind::Town | MarkerKind::Castle)
                    && let Some(name) = plain_label(&marker.label)
                    && !towns.contains(&name)
                {
                    towns.push(name);
                }
            }
            // Keep the list short enough for the menu panel.
            towns.truncate(16);
            Ok(MapPreview {
                width: GRID,
                height: GRID,
                pixels,
                towns,
                marker_count,
            })
        })();
        let _ = tx.send(result);
    });
    rx
}

pub fn poll(
    rx: &Receiver<Result<MapPreview, String>>,
) -> Option<Result<MapPreview, String>> {
    match rx.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("map worker stopped".to_string())),
    }
}

pub fn view<'a>(map: &MapPreview, fonts: &Fonts) -> Element<'a, super::Message> {
    let mut grid_rows: Column<'a, super::Message, crate::ui::ice::IcedRenderer> =
        Column::new().spacing(0);
    for y in 0..map.height {
        let mut row: Row<'a, super::Message, crate::ui::ice::IcedRenderer> =
            Row::new().spacing(0);
        for x in 0..map.width {
            let color = map.pixels[y * map.width + x];
            let cell = Container::new(Space::new(
                Length::Units(CELL),
                Length::Units(CELL),
            ))
            .style(style::container::Style::color(Rgba::new(
                color[0], color[1], color[2], 255,
            )))
            .padding(0);
            row = row.push(cell);
        }
        grid_rows = grid_rows.push(row);
    }

    let mut content = Column::new()
        .spacing(6)
        .align_items(iced::Align::Center)
        .push(
            Container::new(grid_rows)
                .style(style::container::Style::color_with_double_cornerless_border(
                    crate::ui::brand::INK_PANEL,
                    crate::ui::brand::INK_PANEL_INNER,
                    crate::ui::brand::OVERLAY_FRAME,
                ))
                .padding(4),
        )
        .push(
            Text::new(format!("Towns and markers: {}", map.marker_count))
                .font(fonts.cyri.id)
                .size(fonts.cyri.scale(15)),
        );
    if map.towns.is_empty() {
        content = content.push(
            Text::new("No towns found on this map")
                .font(fonts.cyri.id)
                .size(fonts.cyri.scale(14)),
        );
    } else {
        for town in &map.towns {
            content = content.push(
                Text::new(format!("* {town}"))
                    .font(fonts.cyri.id)
                    .size(fonts.cyri.scale(14)),
            );
        }
    }
    Container::new(content)
        .width(Length::Units(230))
        .padding(8)
        .into()
}
