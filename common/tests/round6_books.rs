//! Round 6 book reader checks: 24 readable books and notes, wrapping and
//! pagination at 1280x720 and 720x1600, item assets, and loot placement.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use veloren_common::overworld_round6_books::{
    READER_BOOK_COUNT, TOME_ITEM_PREFIX, book_pages, item_id_for, paginate_text, read_book_entry,
    reader_book, reader_book_by_item, reader_books, reader_count, reader_metrics, short_id,
    wrap_text,
};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn item_path(item_id: &str) -> PathBuf {
    let rel = item_id
        .strip_prefix("common.items.")
        .expect("common item id");
    repo()
        .join("assets/common/items")
        .join(format!("{}.ron", rel.replace('.', "/")))
}

fn all_loot_text() -> String {
    let root = repo().join("assets/common/loot_tables");
    let mut out = String::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("ron")
                && let Ok(text) = fs::read_to_string(&path)
            {
                out.push_str(&text);
                out.push('\n');
            }
        }
    }
    out
}

#[test]
fn reader_opens_all_24_books_and_notes() {
    let books = reader_books();
    assert_eq!(books.len(), READER_BOOK_COUNT);
    assert_eq!(reader_count(), 24);

    let mut ids = HashSet::new();
    let mut item_ids = HashSet::new();
    let mut titles = HashSet::new();
    let mut bodies = HashSet::new();
    for book in books {
        assert!(ids.insert(book.id.clone()), "duplicate book id {}", book.id);
        assert!(
            item_ids.insert(book.item_id.clone()),
            "duplicate item id {}",
            book.item_id
        );
        assert!(titles.insert(book.title.clone()), "duplicate title {}", book.title);
        assert!(bodies.insert(book.body.clone()), "duplicate body {}", book.id);
        assert_eq!(book.item_id, item_id_for(&book.id));
        assert!(book.item_id.starts_with(TOME_ITEM_PREFIX));
        assert_eq!(short_id(&book.id), &book.item_id[TOME_ITEM_PREFIX.len()..]);
        assert!(!book.title.trim().is_empty());
        assert!(!book.author.trim().is_empty());
        assert!(book.body.split_whitespace().count() >= 25, "{}", book.id);
        let read = read_book_entry(&book.id).expect("readable entry");
        assert_eq!(read.id, book.id);
        assert!(read.full_text().contains(&book.title));
        assert!(read.full_text().contains(&book.body));
        assert_eq!(
            reader_book_by_item(&book.item_id).map(|b| b.id.as_str()),
            Some(book.id.as_str())
        );
    }

    // All 20 Round 5 books are present, plus the 4 new notes.
    for old in veloren_common::overworld_round5::books() {
        assert!(reader_book(&old.id).is_some(), "missing Round 5 book {}", old.id);
        assert_eq!(reader_book(&old.id).unwrap().body, old.body);
    }
    for note in [
        "note_starfall_cache",
        "note_ruin_warning",
        "note_old_road",
        "note_harbour_tide",
    ] {
        let entry = reader_book(note).unwrap_or_else(|| panic!("missing note {note}"));
        assert_eq!(entry.kind, "Note");
        assert!(reader_book_by_item(&item_id_for(note)).is_some());
    }
    assert!(reader_book("does_not_exist").is_none());
}

#[test]
fn every_book_wraps_and_paginates_at_both_screen_sizes() {
    let sizes = [(1280.0_f32, 720.0_f32, false), (720.0_f32, 1600.0_f32, true)];
    for (w, h, portrait) in sizes {
        let metrics = reader_metrics(w, h);
        assert_eq!(metrics.portrait, portrait, "portrait flag for {w}x{h}");
        assert!(metrics.chars_per_line >= 24);
        assert!(metrics.lines_per_page >= 4);
        assert!(metrics.line_height >= metrics.font_size * 1.2);

        let mut multi_page_books = 0usize;
        for book in reader_books() {
            let pages = book_pages(&book.id, w, h).expect("book pages");
            assert!(!pages.is_empty(), "{} at {w}x{h}", book.id);
            if pages.len() >= 2 {
                multi_page_books += 1;
            }
            let mut words = Vec::new();
            for (index, page) in pages.iter().enumerate() {
                assert!(
                    page.lines.len() <= metrics.lines_per_page,
                    "{} page {} has {} lines at {w}x{h}",
                    book.id,
                    index,
                    page.lines.len()
                );
                for line in &page.lines {
                    assert!(
                        line.chars().count() <= metrics.chars_per_line,
                        "{} line too wide at {w}x{h}: {line:?}",
                        book.id
                    );
                    assert!(!line.starts_with(' ') && !line.ends_with(' '));
                    words.extend(line.split_whitespace().map(str::to_string));
                }
            }
            let expected: Vec<&str> = book.body.split_whitespace().collect();
            let actual: Vec<&str> = words.iter().map(String::as_str).collect();
            assert_eq!(actual, expected, "text lost while paginating {} at {w}x{h}", book.id);
        }
        assert!(
            multi_page_books >= 12,
            "expected most books to turn pages at {w}x{h}, got {multi_page_books}"
        );
    }
}

#[test]
fn page_turning_walks_every_page() {
    let long = "The road goes on and on through fields and hills and woods and rivers until it \
                reaches the far coast where the harbour bell rings at dusk and the lanterns are \
                lit along the pier and every traveller finds a warm bed and a hot meal before the \
                next morning sun rises over the water and calls them onward again. The second \
                morning brings fresh bread from the bakery, a cart of apples for the market, and \
                a guard on the south gate who knows every farmer by name. Children run beside the \
                mill race while the wheel turns and the miller counts the sacks of flour before \
                noon. In the evening the villagers gather at the hall to share news from the road, \
                mend nets and tools, and plan the work of the coming season under the lantern \
                light. When the harvest carts arrive, the whole town comes out to help, and the \
                old milestones along the way stand witness to another year of safe travel.";
    for (chars, lines) in [(40usize, 7usize), (68, 4)] {
        let pages = paginate_text(long, chars, lines);
        assert!(pages.len() >= 3);
        let mut joined = Vec::new();
        for page in &pages {
            joined.extend(page.words().map(str::to_string));
            assert!(page.lines.len() <= lines);
            assert!(page.lines.iter().all(|l| l.chars().count() <= chars));
        }
        assert_eq!(joined.join(" "), long.split_whitespace().collect::<Vec<_>>().join(" "));
        let chunked = paginate_text(long, chars, lines);
        assert_eq!(chunked, pages);
    }
    let words = wrap_text("alpha beta gamma delta epsilon zeta eta theta", 10);
    assert_eq!(words.join(" "), "alpha beta gamma delta epsilon zeta eta theta");
    assert!(words.iter().all(|l| l.chars().count() <= 10));
}

#[test]
fn book_items_and_loot_tables_exist_for_all_24_entries() {
    let loot = all_loot_text();
    for book in reader_books() {
        // Item asset exists and carries the readable title.
        let path = item_path(&book.item_id);
        assert!(path.is_file(), "missing book item {}", path.display());
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("ItemDef("), "{} is not an item def", path.display());
        assert!(
            text.contains(&format!("legacy_name: \"{}\"", book.title)),
            "{} item has wrong name",
            book.id
        );
        assert!(text.contains("kind: Ingredient("), "{} item kind", book.id);

        // Dedicated tome loot table exists and drops this item.
        let short = short_id(&book.id);
        let table = repo().join(format!(
            "assets/common/loot_tables/overworld_tomes/{short}.ron"
        ));
        assert!(table.is_file(), "missing tome loot table {}", table.display());
        let table_text = fs::read_to_string(&table).unwrap();
        assert!(
            table_text.contains(&book.item_id),
            "tome loot table for {} does not drop {}",
            book.id,
            book.item_id
        );
        assert!(loot.contains(&book.item_id), "book {} is in no loot table", book.id);
    }

    // Each of the four bookshelf block tables carries tome drops so books are
    // found in the world.
    let shelf_loot: String = ["bookshelf_oak", "bookshelf_dark", "bookshelf_light", "bookshelf_cherry"]
        .iter()
        .map(|s| {
            fs::read_to_string(repo().join(format!("assets/common/loot_tables/blocks/{s}.ron")))
                .unwrap_or_else(|_| panic!("missing bookshelf loot table {s}"))
        })
        .collect::<Vec<_>>()
        .join("\n");
    for book in reader_books() {
        assert!(
            shelf_loot.contains(&book.item_id),
            "book {} is not found in any bookshelf",
            book.id
        );
    }
}
