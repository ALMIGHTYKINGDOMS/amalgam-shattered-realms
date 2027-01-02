//! Round 6 readable book/note panel.
//!
//! Shows one of the 24 overworld books or notes in a real HUD page with the
//! game font, wrapped body text, a page indicator and page turning controls.
//! The layout works at 1280x720 landscape and 720x1600 portrait.
//!
//! Wiring contract for `hud/mod.rs`:
//! - keep one `BookReader` in HUD state; call `reader.set_viewport(ui.win_w, ui.win_h)`
//!   every frame (or before keys) and `reader.open_book(id)` / `reader.close()` on open/close.
//! - feed page keys with `reader.handle_key(key)` for `Key::Left`, `Key::Right`,
//!   `Key::PageUp`, `Key::PageDown` and `Key::Escape`.
//! - when `reader.is_open()`, draw `BookReaderWidget::new(&self.fonts, &reader)` as a
//!   full-window widget and apply its returned `Event`s with
//!   `reader.apply_event(event)`.

use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN};
use crate::ui::fonts::Fonts;
use common::overworld_round6_books::{
    ReaderBook, book_pages, paginate_text, reader_book, reader_metrics,
};
use conrod_core::{
    Borderable, Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    input::Key,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};

widget_ids! {
    struct Ids {
        dim,
        panel,
        panel_border,
        title,
        meta,
        separator,
        body_lines[],
        footer_line,
        page_label,
        prev_btn,
        next_btn,
        close_btn,
        hint,
    }
}

/// Screen rectangle in top-left pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReaderRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl ReaderRect {
    pub fn right(&self) -> f64 { self.x + self.w }
    pub fn bottom(&self) -> f64 { self.y + self.h }
    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
    fn inside(&self, win_w: f64, win_h: f64) -> bool {
        self.x >= 0.0
            && self.y >= 0.0
            && self.w > 0.0
            && self.h > 0.0
            && self.right() <= win_w
            && self.bottom() <= win_h
    }
}

/// Responsive book reader layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BookReaderLayout {
    pub win_w: f64,
    pub win_h: f64,
    pub portrait: bool,
    pub panel: ReaderRect,
    pub header: ReaderRect,
    pub body: ReaderRect,
    pub footer: ReaderRect,
    pub prev_btn: ReaderRect,
    pub next_btn: ReaderRect,
    pub close_btn: ReaderRect,
    pub chars_per_line: usize,
    pub lines_per_page: usize,
    pub font_size: f64,
    pub line_height: f64,
}

/// Compute the reader panel layout for a window size.
pub fn compute_layout(win_w: f64, win_h: f64) -> BookReaderLayout {
    let metrics = reader_metrics(win_w as f32, win_h as f32);
    let portrait = metrics.portrait;
    if portrait {
        let margin = 12.0;
        let panel = ReaderRect {
            x: margin,
            y: margin,
            w: (win_w - margin * 2.0).max(320.0),
            h: (win_h - margin * 2.0).max(480.0),
        };
        let pad = 24.0;
        let header = ReaderRect {
            x: panel.x + pad,
            y: panel.y + pad,
            w: panel.w - pad * 2.0,
            h: 146.0,
        };
        let footer = ReaderRect {
            x: panel.x + pad,
            y: panel.bottom() - pad - 72.0,
            w: panel.w - pad * 2.0,
            h: 72.0,
        };
        let body = ReaderRect {
            x: panel.x + pad,
            y: header.bottom() + 14.0,
            w: panel.w - pad * 2.0,
            h: (footer.y - 14.0 - (header.bottom() + 14.0)).max(120.0),
        };
        let btn_h = 48.0;
        let btn_w = 116.0;
        let btn_y = footer.y + 6.0;
        let prev_btn = ReaderRect { x: footer.x, y: btn_y, w: btn_w, h: btn_h };
        let next_btn = ReaderRect {
            x: prev_btn.right() + 10.0,
            y: btn_y,
            w: btn_w,
            h: btn_h,
        };
        let close_btn = ReaderRect {
            x: footer.right() - 116.0,
            y: btn_y,
            w: 116.0,
            h: btn_h,
        };
        BookReaderLayout {
            win_w,
            win_h,
            portrait,
            panel,
            header,
            body,
            footer,
            prev_btn,
            next_btn,
            close_btn,
            chars_per_line: metrics.chars_per_line,
            lines_per_page: metrics.lines_per_page,
            font_size: metrics.font_size as f64,
            line_height: metrics.line_height as f64,
        }
    } else {
        let panel_w = (win_w - 96.0).min(1152.0).max(480.0);
        let panel_h = (win_h - 56.0).min(664.0).max(360.0);
        let panel = ReaderRect {
            x: ((win_w - panel_w) / 2.0).max(8.0),
            y: ((win_h - panel_h) / 2.0).max(8.0),
            w: panel_w,
            h: panel_h,
        };
        let pad = 36.0;
        let header = ReaderRect {
            x: panel.x + pad,
            y: panel.y + 22.0,
            w: panel.w - pad * 2.0,
            h: 88.0,
        };
        let footer = ReaderRect {
            x: panel.x + pad,
            y: panel.bottom() - 62.0,
            w: panel.w - pad * 2.0,
            h: 40.0,
        };
        let body = ReaderRect {
            x: panel.x + pad,
            y: header.bottom() + 12.0,
            w: panel.w - pad * 2.0,
            h: (footer.y - 12.0 - (header.bottom() + 12.0)).max(120.0),
        };
        let btn_h = 34.0;
        let btn_w = 108.0;
        let btn_y = footer.y + 3.0;
        let prev_btn = ReaderRect { x: footer.x, y: btn_y, w: btn_w, h: btn_h };
        let next_btn = ReaderRect {
            x: prev_btn.right() + 10.0,
            y: btn_y,
            w: btn_w,
            h: btn_h,
        };
        let close_btn = ReaderRect {
            x: footer.right() - 108.0,
            y: btn_y,
            w: 108.0,
            h: btn_h,
        };
        BookReaderLayout {
            win_w,
            win_h,
            portrait,
            panel,
            header,
            body,
            footer,
            prev_btn,
            next_btn,
            close_btn,
            chars_per_line: metrics.chars_per_line,
            lines_per_page: metrics.lines_per_page,
            font_size: metrics.font_size as f64,
            line_height: metrics.line_height as f64,
        }
    }
}

/// Reader panel events; the HUD applies these to its `BookReader` state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    PrevPage,
    NextPage,
    Close,
}

/// Reader state: open flag, current book and page index.
#[derive(Clone, Debug)]
pub struct BookReader {
    open: bool,
    book_id: Option<String>,
    page: usize,
    viewport: (f64, f64),
}

impl Default for BookReader {
    fn default() -> Self { Self::new() }
}

impl BookReader {
    pub fn new() -> Self {
        Self {
            open: false,
            book_id: None,
            page: 0,
            viewport: (1280.0, 720.0),
        }
    }

    /// Keep the viewport current so page counts and key handling match the
    /// actual window size. Call every frame before drawing.
    pub fn set_viewport(&mut self, win_w: f64, win_h: f64) {
        if win_w > 0.0 && win_h > 0.0 {
            self.viewport = (win_w, win_h);
            let count = self.page_count().max(1);
            if self.page >= count {
                self.page = count - 1;
            }
        }
    }

    pub fn viewport(&self) -> (f64, f64) { self.viewport }

    /// Open a book by reader id. Returns false for unknown ids.
    pub fn open_book(&mut self, book_id: &str) -> bool {
        if reader_book(book_id).is_none() {
            return false;
        }
        self.book_id = Some(book_id.to_string());
        self.page = 0;
        self.open = true;
        true
    }

    pub fn close(&mut self) {
        self.open = false;
        self.page = 0;
    }

    pub fn is_open(&self) -> bool { self.open }

    pub fn book(&self) -> Option<&'static ReaderBook> {
        self.book_id
            .as_deref()
            .and_then(reader_book)
            .filter(|_| self.open)
    }

    pub fn book_id(&self) -> Option<&str> {
        self.book_id.as_deref().filter(|_| self.open)
    }

    pub fn current_page(&self) -> usize { self.page }

    /// Pages for the open book at the current viewport.
    pub fn pages(&self) -> Vec<common::overworld_round6_books::BookPage> {
        let Some(book) = self.book() else {
            return Vec::new();
        };
        let (w, h) = self.viewport;
        book_pages(&book.id, w as f32, h as f32).unwrap_or_else(|| {
            let layout = compute_layout(w, h);
            paginate_text(&book.body, layout.chars_per_line, layout.lines_per_page)
        })
    }

    pub fn page_count(&self) -> usize { self.pages().len() }

    pub fn current_page_text(&self) -> String {
        self.pages()
            .get(self.page)
            .map(|p| p.text())
            .unwrap_or_default()
    }

    pub fn next_page(&mut self) -> bool {
        let count = self.page_count();
        if count > 0 && self.page + 1 < count {
            self.page += 1;
            true
        } else {
            false
        }
    }

    pub fn prev_page(&mut self) -> bool {
        if self.page > 0 {
            self.page -= 1;
            true
        } else {
            false
        }
    }

    /// Apply a page turning key. Returns an event only when the key is handled.
    pub fn handle_key(&mut self, key: Key) -> Option<Event> {
        if !self.open {
            return None;
        }
        match key {
            Key::Left | Key::PageUp => {
                self.prev_page();
                Some(Event::PrevPage)
            },
            Key::Right | Key::PageDown => {
                self.next_page();
                Some(Event::NextPage)
            },
            Key::Escape => {
                self.close();
                Some(Event::Close)
            },
            _ => None,
        }
    }

    pub fn apply_event(&mut self, event: Event) {
        match event {
            Event::PrevPage => {
                self.prev_page();
            },
            Event::NextPage => {
                self.next_page();
            },
            Event::Close => self.close(),
        }
    }
}

#[derive(WidgetCommon)]
pub struct BookReaderWidget<'a> {
    fonts: &'a Fonts,
    reader: &'a BookReader,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> BookReaderWidget<'a> {
    pub fn new(fonts: &'a Fonts, reader: &'a BookReader) -> Self {
        Self {
            fonts,
            reader,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

impl Widget for BookReaderWidget<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State { ids: Ids::new(id_gen) }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        if !self.reader.is_open() {
            return events;
        }
        let Some(book) = self.reader.book() else {
            return events;
        };
        let layout = compute_layout(ui.win_w, ui.win_h);
        let win = ui.window;
        let pages = paginate_text(
            &book.body,
            layout.chars_per_line,
            layout.lines_per_page,
        );
        let page_count = pages.len().max(1);
        let page_idx = self.reader.current_page().min(page_count - 1);
        let page = pages.get(page_idx);

        Rectangle::fill_with(
            [ui.win_w, ui.win_h],
            Color::Rgba(0.02, 0.04, 0.05, 0.55),
        )
        .middle_of(win)
        .set(state.ids.dim, ui);
        Rectangle::fill_with(
            [layout.panel.w, layout.panel.h],
            Color::Rgba(0.05, 0.09, 0.09, 0.97),
        )
        .top_left_with_margins_on(win, layout.panel.y, layout.panel.x)
        .set(state.ids.panel, ui);
        Rectangle::outline([layout.panel.w, layout.panel.h])
            .color(Color::Rgba(0.92, 0.62, 0.24, 0.90))
            .top_left_with_margins_on(win, layout.panel.y, layout.panel.x)
            .set(state.ids.panel_border, ui);

        Text::new(&book.title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(layout.font_size as u32 + 10))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(win, layout.header.y, layout.header.x)
            .set(state.ids.title, ui);
        let meta = format!("{}  |  by {}", book.kind, book.author);
        Text::new(&meta)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale((layout.font_size as u32).saturating_sub(4).max(12)))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(win, layout.header.y + layout.font_size + 14.0, layout.header.x)
            .set(state.ids.meta, ui);
        Rectangle::fill_with(
            [layout.header.w, 1.0],
            Color::Rgba(0.92, 0.62, 0.24, 0.45),
        )
        .top_left_with_margins_on(win, layout.header.bottom() - 2.0, layout.header.x)
        .set(state.ids.separator, ui);

        let lines: &[String] = page.map(|p| p.lines.as_slice()).unwrap_or(&[]);
        let body_font_size = self.fonts.cyri.scale(layout.font_size as u32);
        if state.ids.body_lines.len() < layout.lines_per_page {
            state.update(|s| {
                s.ids
                    .body_lines
                    .resize(layout.lines_per_page, &mut ui.widget_id_generator());
            });
        }
        for (i, line) in lines.iter().enumerate() {
            let y = layout.body.y + i as f64 * layout.line_height;
            Text::new(line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(body_font_size)
                .color(TEXT_COLOR)
                .top_left_with_margins_on(win, y, layout.body.x)
                .set(state.ids.body_lines[i], ui);
        }

        Rectangle::fill_with(
            [layout.footer.w, 1.0],
            Color::Rgba(0.92, 0.62, 0.24, 0.35),
        )
        .top_left_with_margins_on(win, layout.footer.y - 10.0, layout.footer.x)
        .set(state.ids.footer_line, ui);

        let page_label = format!("Page {} / {}", page_idx + 1, page_count);
        Text::new(&page_label)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale((layout.font_size as u32).saturating_sub(4).max(12)))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(
                win,
                layout.footer.y + if layout.portrait { 58.0 } else { 10.0 },
                layout.footer.x + layout.next_btn.w + layout.prev_btn.w + 26.0,
            )
            .set(state.ids.page_label, ui);

        let btn_font = self.fonts.cyri.scale(14);
        if Button::new()
            .w_h(layout.prev_btn.w, layout.prev_btn.h)
            .color(UI_MAIN)
            .hover_color(Color::Rgba(0.18, 0.26, 0.24, 1.0))
            .press_color(Color::Rgba(0.92, 0.62, 0.24, 0.85))
            .border_color(Color::Rgba(0.92, 0.62, 0.24, 0.65))
            .label("Prev")
            .label_font_id(self.fonts.cyri.conrod_id)
            .label_font_size(btn_font)
            .top_left_with_margins_on(win, layout.prev_btn.y, layout.prev_btn.x)
            .set(state.ids.prev_btn, ui)
            .was_clicked()
        {
            events.push(Event::PrevPage);
        }
        if Button::new()
            .w_h(layout.next_btn.w, layout.next_btn.h)
            .color(UI_MAIN)
            .hover_color(Color::Rgba(0.18, 0.26, 0.24, 1.0))
            .press_color(Color::Rgba(0.92, 0.62, 0.24, 0.85))
            .border_color(Color::Rgba(0.92, 0.62, 0.24, 0.65))
            .label("Next")
            .label_font_id(self.fonts.cyri.conrod_id)
            .label_font_size(btn_font)
            .top_left_with_margins_on(win, layout.next_btn.y, layout.next_btn.x)
            .set(state.ids.next_btn, ui)
            .was_clicked()
        {
            events.push(Event::NextPage);
        }
        if Button::new()
            .w_h(layout.close_btn.w, layout.close_btn.h)
            .color(UI_MAIN)
            .hover_color(Color::Rgba(0.18, 0.26, 0.24, 1.0))
            .press_color(Color::Rgba(0.92, 0.62, 0.24, 0.85))
            .border_color(Color::Rgba(0.92, 0.62, 0.24, 0.65))
            .label("Close")
            .label_font_id(self.fonts.cyri.conrod_id)
            .label_font_size(btn_font)
            .top_left_with_margins_on(win, layout.close_btn.y, layout.close_btn.x)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        Text::new("Left / PageUp: previous page   Right / PageDown: next page   Esc: close")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(12))
            .color(Color::Rgba(0.72, 0.76, 0.72, 1.0))
            .top_left_with_margins_on(
                win,
                layout.footer.y + if layout.portrait { 60.0 } else { 20.0 },
                layout.footer.x + layout.next_btn.w + layout.prev_btn.w + 190.0,
            )
            .set(state.ids.hint, ui);

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_layout_fits(w: f64, h: f64, portrait: bool) {
        let l = compute_layout(w, h);
        assert_eq!(l.portrait, portrait, "{w}x{h}");
        for rect in [
            l.panel,
            l.header,
            l.body,
            l.footer,
            l.prev_btn,
            l.next_btn,
            l.close_btn,
        ] {
            assert!(rect.inside(w, h), "rect {rect:?} escapes {w}x{h}");
        }
        assert!(l.header.x >= l.panel.x && l.header.right() <= l.panel.right());
        assert!(l.body.x >= l.panel.x && l.body.right() <= l.panel.right());
        assert!(l.body.y >= l.header.bottom());
        assert!(l.body.bottom() <= l.footer.y);
        // Text area can hold a full page of wrapped lines at the game font size.
        let text_h = l.lines_per_page as f64 * l.line_height;
        assert!(text_h <= l.body.h, "text {text_h} > body {}", l.body.h);
        // Conservative character width estimate for the wrapped lines.
        let text_w = l.chars_per_line as f64 * l.font_size * 0.6;
        assert!(text_w <= l.body.w, "text width {text_w} > body {}", l.body.w);
        assert!(l.prev_btn.right() < l.close_btn.x);
        assert!(l.next_btn.right() < l.close_btn.x);
        assert!(l.font_size >= 18.0);
    }

    #[test]
    fn layout_fits_1280x720_and_720x1600() {
        assert_layout_fits(1280.0, 720.0, false);
        assert_layout_fits(720.0, 1600.0, true);
    }

    #[test]
    fn reader_turns_pages_at_both_sizes() {
        for (w, h) in [(1280.0, 720.0), (720.0, 1600.0)] {
            let mut reader = BookReader::new();
            assert!(!reader.is_open());
            assert!(!reader.open_book("no_such_book"));
            assert!(reader.open_book("book_roads_of_the_reach"));
            reader.set_viewport(w, h);
            assert!(reader.is_open());
            let count = reader.page_count();
            assert!(count >= 2, "book should turn pages at {w}x{h}, got {count}");
            assert_eq!(reader.current_page(), 0);
            let first = reader.current_page_text();
            assert!(!first.is_empty());
            assert_eq!(reader.handle_key(Key::PageDown), Some(Event::NextPage));
            assert_eq!(reader.current_page(), 1);
            let second = reader.current_page_text();
            assert_ne!(first, second);
            assert_eq!(reader.handle_key(Key::PageUp), Some(Event::PrevPage));
            assert_eq!(reader.current_page(), 0);
            // Page turning clamps at the ends.
            assert!(!reader.prev_page());
            for _ in 0..20 {
                reader.next_page();
            }
            assert_eq!(reader.current_page(), count - 1);
            assert!(!reader.next_page());
            reader.apply_event(Event::PrevPage);
            assert_eq!(reader.current_page(), count.saturating_sub(2));
            reader.apply_event(Event::NextPage);
            assert_eq!(reader.current_page(), count - 1);
            assert_eq!(reader.handle_key(Key::Escape), Some(Event::Close));
            assert!(!reader.is_open());
            assert!(reader.handle_key(Key::Right).is_none());
        }
    }

    #[test]
    fn every_reader_book_has_text_on_first_page() {
        for book in common::overworld_round6_books::reader_books() {
            for (w, h) in [(1280.0, 720.0), (720.0, 1600.0)] {
                let mut reader = BookReader::new();
                reader.set_viewport(w, h);
                assert!(reader.open_book(&book.id));
                assert!(reader.page_count() >= 1);
                let text = reader.current_page_text();
                assert!(!text.is_empty(), "{} empty at {w}x{h}", book.id);
                let layout = compute_layout(w, h);
                for line in text.lines() {
                    assert!(line.chars().count() <= layout.chars_per_line);
                }
            }
        }
    }
}
