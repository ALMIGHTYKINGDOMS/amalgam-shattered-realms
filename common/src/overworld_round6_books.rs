//! Round 6 book reader model: 24 readable books and notes, word wrap and
//! pagination helpers, and layout metrics for 1280x720 and 720x1600.
//!
//! The 20 Round 5 texts come from `assets/common/overworld_content/books.ron`.
//! Four short overworld notes are added here so the reader opens 24 texts in
//! total.

use crate::overworld_round5;
use std::sync::OnceLock;

pub const READER_BOOK_COUNT: usize = 24;
pub const TOME_ITEM_PREFIX: &str = "common.items.overworld_tomes.";

/// One readable entry in the client book reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderBook {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub author: String,
    pub body: String,
    /// Inventory item id (`common.items.overworld_tomes.<short>`).
    pub item_id: String,
}

impl ReaderBook {
    /// Full text shown by the reader, including title, kind and author.
    pub fn full_text(&self) -> String {
        format!(
            "{}\n{}\nby {}\n\n{}",
            self.title, self.kind, self.author, self.body
        )
    }
}

/// One page of wrapped text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookPage {
    pub lines: Vec<String>,
}

impl BookPage {
    /// Page text with hard line breaks between wrapped lines.
    pub fn text(&self) -> String { self.lines.join("\n") }

    /// Words on this page in reading order.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().flat_map(|line| line.split_whitespace())
    }
}

/// Pure pagination and font metrics for a reader panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReaderMetrics {
    pub width: f32,
    pub height: f32,
    pub portrait: bool,
    pub chars_per_line: usize,
    pub lines_per_page: usize,
    pub font_size: f32,
    pub line_height: f32,
}

const EXTRA_NOTES: [(&str, &str, &str, &str, &str); 4] = [
    (
        "note_starfall_cache",
        "Starfall Cache",
        "Note",
        "Surveyor Pell",
        "The cache under the fallen star is reached by the old watchpost stair. Take the clue \
         book and a bright lantern. Mark the door stones before you enter, for the lower passage \
         floods after rain. Leave the sealed chests untouched until the arena is quiet.",
    ),
    (
        "note_ruin_warning",
        "Ruin Warning",
        "Note",
        "Captain Brann",
        "Floor stones in the eastern ruins are loose and some store rooms have collapsed. Keep to \
         the west doorway and test every slab with a pole. Do not chase lights into the lower \
         vault. Report any open chest to the guard post before dusk.",
    ),
    (
        "note_old_road",
        "The Old Road",
        "Note",
        "Archivist Selka of the Green Road",
        "The old road ran from the sea cliffs to the high meadow, marked by a stone every day of \
         walking. Shepherds kept the cairns in repair and travellers added a pebble at each safe \
         ford. Where a marker has fallen, the next cairn still shows the true line of the road.",
    ),
    (
        "note_harbour_tide",
        "Harbour Tide Table",
        "Note",
        "Harbourmaster Elia Crane",
        "High water comes at dawn and again at dusk during the calm season. Move the small boats \
         before the evening ebb and check the mooring ropes twice. When the north wind rises, \
         close the sea gate and keep the lantern lit on the west pier.",
    ),
];

/// Convert a reader book or note id to its short item filename stem.
/// `book_roads_of_the_reach` -> `roads_of_the_reach`,
/// `note_starfall_cache` -> `starfall_cache`.
pub fn short_id(book_id: &str) -> &str {
    book_id
        .strip_prefix("book_")
        .or_else(|| book_id.strip_prefix("note_"))
        .unwrap_or(book_id)
}

/// Inventory item id for a reader entry.
pub fn item_id_for(book_id: &str) -> String {
    format!("{TOME_ITEM_PREFIX}{}", short_id(book_id))
}

fn build_books() -> Vec<ReaderBook> {
    let mut books: Vec<ReaderBook> = overworld_round5::books()
        .iter()
        .map(|b| ReaderBook {
            id: b.id.clone(),
            title: b.title.clone(),
            kind: b.kind.clone(),
            author: b.author.clone(),
            body: b.body.clone(),
            item_id: item_id_for(&b.id),
        })
        .collect();
    for (id, title, kind, author, body) in EXTRA_NOTES {
        books.push(ReaderBook {
            id: id.to_string(),
            title: title.to_string(),
            kind: kind.to_string(),
            author: author.to_string(),
            body: body.split_whitespace().collect::<Vec<_>>().join(" "),
            item_id: item_id_for(id),
        });
    }
    books
}

/// All 24 readable books and notes.
pub fn reader_books() -> &'static [ReaderBook] {
    static CELL: OnceLock<Vec<ReaderBook>> = OnceLock::new();
    CELL.get_or_init(build_books)
}

pub fn reader_count() -> usize { reader_books().len() }

pub fn reader_book(id: &str) -> Option<&'static ReaderBook> {
    reader_books().iter().find(|b| b.id == id)
}

pub fn reader_book_by_item(item_id: &str) -> Option<&'static ReaderBook> {
    reader_books().iter().find(|b| b.item_id == item_id)
}

/// Readable body text for an entry (title, kind and author are shown in the
/// reader header, the body is wrapped into pages).
pub fn read_book_entry(id: &str) -> Option<&'static ReaderBook> {
    reader_book(id)
}

/// Reader layout metrics for a window size. Tablet landscape (1280x720) uses
/// wider lines and a larger page count than phone portrait (720x1600). Pages
/// are deliberately short so every book turns at least one page.
pub fn reader_metrics(width: f32, height: f32) -> ReaderMetrics {
    let portrait = width < 820.0 || height > width * 1.25;
    if portrait {
        ReaderMetrics {
            width,
            height,
            portrait,
            chars_per_line: 40,
            lines_per_page: 7,
            font_size: 22.0,
            line_height: 32.0,
        }
    } else {
        ReaderMetrics {
            width,
            height,
            portrait,
            chars_per_line: 68,
            lines_per_page: 4,
            font_size: 20.0,
            line_height: 28.0,
        }
    }
}

/// Wrap text on word boundaries. No word is lost or split unless a single word
/// is longer than `max_chars`, in which case it is hard-split. Newlines and
/// repeated spaces are treated as word separators.
pub fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_len = 0usize;

    let flush = |lines: &mut Vec<String>, current: &mut String, current_len: &mut usize| {
        if !current.is_empty() {
            lines.push(std::mem::take(current));
            *current_len = 0;
        }
    };

    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if word_len > max_chars {
            flush(&mut lines, &mut current, &mut current_len);
            let mut chunk = String::new();
            let mut chunk_len = 0usize;
            for ch in word.chars() {
                chunk.push(ch);
                chunk_len += 1;
                if chunk_len == max_chars {
                    lines.push(std::mem::take(&mut chunk));
                    chunk_len = 0;
                }
            }
            current = chunk;
            current_len = chunk_len;
        } else if current.is_empty() {
            current.push_str(word);
            current_len = word_len;
        } else if current_len + 1 + word_len <= max_chars {
            current.push(' ');
            current.push_str(word);
            current_len += 1 + word_len;
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
            current_len = word_len;
        }
    }
    flush(&mut lines, &mut current, &mut current_len);
    lines
}

/// Wrap and split text into pages. Always returns at least one page.
pub fn paginate_text(text: &str, chars_per_line: usize, lines_per_page: usize) -> Vec<BookPage> {
    let chars_per_line = chars_per_line.max(1);
    let lines_per_page = lines_per_page.max(1);
    let lines = wrap_text(text, chars_per_line);
    if lines.is_empty() {
        return vec![BookPage::default()];
    }
    lines
        .chunks(lines_per_page)
        .map(|chunk| BookPage {
            lines: chunk.to_vec(),
        })
        .collect()
}

/// Paginate one reader entry for a window size.
pub fn book_pages(book_id: &str, width: f32, height: f32) -> Option<Vec<BookPage>> {
    let book = reader_book(book_id)?;
    let metrics = reader_metrics(width, height);
    Some(paginate_text(
        &book.body,
        metrics.chars_per_line,
        metrics.lines_per_page,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_text_keeps_words_and_fits_width() {
        let long_word = "antidisestablishmentarianism";
        let lines = wrap_text(
            "The quick brown fox jumps over the lazy dog antidisestablishmentarianism",
            12,
        );
        assert!(lines.iter().all(|l| l.chars().count() <= 12));
        let joined = lines.join(" ").replace(" ", "");
        let source = "The quick brown fox jumps over the lazy dog antidisestablishmentarianism"
            .replace(" ", "");
        assert_eq!(joined, source);
        let chunks: Vec<&str> = lines.iter().filter(|l| l.chars().count() == 12).map(String::as_str).collect();
        assert!(chunks.iter().any(|c| long_word.contains(c)));
    }

    #[test]
    fn wrap_and_paginate_empty_or_whitespace() {
        assert!(wrap_text("   \n\t ", 10).is_empty());
        let pages = paginate_text("", 10, 3);
        assert_eq!(pages.len(), 1);
        assert!(pages[0].lines.is_empty());
    }
}
