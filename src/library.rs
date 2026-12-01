//! The list of books opened so far, with the place in each, bookmarks and
//! cover thumbnails. Stored as `library.json` plus a `covers` folder inside
//! the directory given to `Library::load`.

#![allow(dead_code)]

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::book::{Book, Position};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub position: Position,
    /// Chapter title and the first words at that place.
    pub label: String,
    /// Unix seconds.
    pub created: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub title: String,
    pub author: String,
    #[serde(default)]
    pub position: Position,
    /// 0.0 to 1.0 through the book.
    #[serde(default)]
    pub progress: f32,
    /// Unix seconds.
    #[serde(default)]
    pub added: u64,
    #[serde(default)]
    pub last_opened: u64,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    /// File name of the cover thumbnail (a PNG) inside the covers folder.
    #[serde(default)]
    pub cover: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Library {
    pub entries: Vec<Entry>,
    /// `None` for an in-memory library that never touches the disk.
    dir: Option<PathBuf>,
}

#[derive(Serialize)]
struct FileOut<'a> {
    version: u32,
    entries: &'a [Entry],
}

#[derive(Deserialize)]
struct FileIn {
    #[serde(default)]
    entries: Vec<Entry>,
}

/// Lowercase path with one kind of slash: the identity of a book file.
fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

/// FNV-1a 64 (stable across Rust releases, unlike `DefaultHasher`).
fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn cover_name(path: &Path) -> String {
    format!("{:016x}.png", fnv1a(path_key(path).as_bytes()))
}

impl Library {
    /// Loads `dir/library.json`. A missing or unreadable file gives an empty
    /// library (a corrupt one is first copied to `library.json.bad`).
    pub fn load(dir: &Path) -> Self {
        let mut lib = Self { entries: Vec::new(), dir: Some(dir.to_owned()) };
        let file = dir.join("library.json");
        let Ok(bytes) = fs::read(&file) else {
            return lib;
        };
        match serde_json::from_slice::<FileIn>(&bytes) {
            Ok(f) => lib.entries = f.entries,
            Err(_) => {
                let _ = fs::copy(&file, dir.join("library.json.bad"));
            }
        }
        lib
    }

    /// A library that never reads or writes the disk (screenshot mode, tests).
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Writes `library.json` (atomically: temp file then rename). Does
    /// nothing for an in-memory library.
    pub fn save(&self) {
        let Some(dir) = &self.dir else { return };
        if fs::create_dir_all(dir).is_err() {
            return;
        }
        let out = FileOut { version: 1, entries: &self.entries };
        let Ok(json) = serde_json::to_string_pretty(&out) else { return };
        let tmp = dir.join("library.json.tmp");
        let dest = dir.join("library.json");
        if fs::write(&tmp, json).is_err() {
            return;
        }
        if fs::rename(&tmp, &dest).is_err() {
            let _ = fs::remove_file(&dest);
            if fs::rename(&tmp, &dest).is_err() {
                let _ = fs::remove_file(&tmp);
            }
        }
    }

    /// Index of the entry for `path` (compared case-insensitively).
    pub fn find(&self, path: &Path) -> Option<usize> {
        let key = path_key(path);
        self.entries.iter().position(|e| path_key(&e.path) == key)
    }

    fn write_cover(&self, path: &Path, book: &Book) -> Option<String> {
        let dir = self.dir.as_ref()?;
        let bytes = book.cover.as_ref()?;
        let png = thumbnail(bytes, 360)?;
        let name = cover_name(path);
        let covers = dir.join("covers");
        fs::create_dir_all(&covers).ok()?;
        fs::write(covers.join(&name), png).ok()?;
        Some(name)
    }

    /// Records that `book` at `path` was opened at time `now`: adds an entry
    /// (writing its cover thumbnail) or refreshes title, author and
    /// `last_opened` on the existing one, keeping its position and bookmarks.
    /// Returns the entry's index. Does not save.
    pub fn opened(&mut self, path: &Path, book: &Book, now: u64) -> usize {
        match self.find(path) {
            Some(i) => {
                let needs_cover = match (&self.entries[i].cover, &self.dir) {
                    (None, _) => true,
                    (Some(name), Some(dir)) => !dir.join("covers").join(name).exists(),
                    (Some(_), None) => false,
                };
                let cover = if needs_cover { self.write_cover(path, book) } else { None };
                let e = &mut self.entries[i];
                e.title = book.meta.title.clone();
                e.author = book.meta.author.clone();
                e.last_opened = now;
                if cover.is_some() {
                    e.cover = cover;
                }
                i
            }
            None => {
                let cover = self.write_cover(path, book);
                self.entries.push(Entry {
                    path: path.to_owned(),
                    title: book.meta.title.clone(),
                    author: book.meta.author.clone(),
                    position: Position::default(),
                    progress: 0.0,
                    added: now,
                    last_opened: now,
                    bookmarks: Vec::new(),
                    cover,
                });
                self.entries.len() - 1
            }
        }
    }

    /// Stores the reading place for `path`. Does not save.
    pub fn set_position(&mut self, path: &Path, position: Position, progress: f32) {
        if let Some(i) = self.find(path) {
            let progress = if progress.is_nan() { 0.0 } else { progress.clamp(0.0, 1.0) };
            self.entries[i].position = position;
            self.entries[i].progress = progress;
        }
    }

    /// Adds a bookmark at `position`, or removes the one already there.
    /// Returns true when one was added. Bookmarks stay sorted by position.
    pub fn toggle_bookmark(&mut self, path: &Path, position: Position, label: &str, now: u64) -> bool {
        let Some(i) = self.find(path) else { return false };
        let marks = &mut self.entries[i].bookmarks;
        if let Some(j) = marks.iter().position(|b| b.position == position) {
            marks.remove(j);
            return false;
        }
        marks.push(Bookmark { position, label: label.to_owned(), created: now });
        marks.sort_by_key(|b| b.position);
        true
    }

    pub fn is_bookmarked(&self, path: &Path, position: Position) -> bool {
        self.find(path).is_some_and(|i| self.entries[i].bookmarks.iter().any(|b| b.position == position))
    }

    /// Removes the book from the list (and its thumbnail); the EPUB file
    /// itself is never touched.
    pub fn remove(&mut self, path: &Path) {
        if let Some(i) = self.find(path) {
            let e = self.entries.remove(i);
            if let (Some(dir), Some(name)) = (&self.dir, &e.cover) {
                let _ = fs::remove_file(dir.join("covers").join(name));
            }
        }
    }

    /// Entry indexes, most recently opened first.
    pub fn recent(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.entries.len()).collect();
        idx.sort_by(|&a, &b| {
            let (x, y) = (&self.entries[a], &self.entries[b]);
            y.last_opened.cmp(&x.last_opened).then_with(|| x.title.cmp(&y.title))
        });
        idx
    }

    /// Full path of an entry's cover thumbnail, when it has one on disk.
    pub fn cover_path(&self, entry: &Entry) -> Option<PathBuf> {
        let name = entry.cover.as_ref()?;
        let p = self.dir.as_ref()?.join("covers").join(name);
        p.exists().then_some(p)
    }
}

/// Decodes an encoded cover image and returns a PNG no taller than `max_h`
/// pixels (aspect kept). `None` when it cannot be decoded.
pub fn thumbnail(encoded: &[u8], max_h: u32) -> Option<Vec<u8>> {
    if max_h == 0 || encoded.is_empty() {
        return None;
    }
    let img = image::load_from_memory(encoded).ok()?;
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 || w > 12000 || h > 12000 {
        return None;
    }
    let img = if h > max_h {
        let nw = ((w as u64 * max_h as u64 + h as u64 / 2) / h as u64).max(1) as u32;
        img.resize_exact(nw, max_h, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img.to_rgba8())
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .ok()?;
    Some(out)
}

/// A bookmark label for `position`: "Chapter title - first words...".
pub fn bookmark_label(book: &Book, position: Position) -> String {
    let title = book.chapter_title(position);
    let text = book.chapters.get(position.chapter).and_then(|c| {
        c.blocks
            .iter()
            .skip(position.block)
            .map(|b| b.text())
            .find(|t| !t.trim().is_empty())
    });
    let Some(text) = text else { return title };
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut snippet = words.iter().take(8).copied().collect::<Vec<_>>().join(" ");
    if words.len() > 8 {
        snippet.push('\u{2026}');
    }
    format!("{title} - {snippet}")
}

/// "Today", "Yesterday", "3 days ago", "2 weeks ago", "5 months ago",
/// "2 years ago" for a past time `then` seen at `now` (both Unix seconds).
pub fn ago(then: u64, now: u64) -> String {
    const DAY: u64 = 86_400;
    let t = crate::i18n::t();
    let elapsed = now.saturating_sub(then);
    let days = elapsed / DAY;
    let fill_n = |text: &str, count: u64| crate::i18n::fill(text, &[("n", &count.to_string())]);
    if elapsed < DAY {
        t.today.to_owned()
    } else if elapsed < 2 * DAY {
        t.yesterday.to_owned()
    } else if days < 14 {
        fill_n(t.days_ago, days)
    } else if days < 60 {
        fill_n(t.weeks_ago, days / 7)
    } else if days < 365 {
        fill_n(t.months_ago, days / 30)
    } else if days / 365 == 1 {
        t.year_ago.to_owned()
    } else {
        fill_n(t.years_ago, days / 365)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Block, Chapter, ImageSource, Meta, TocEntry};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static N: AtomicUsize = AtomicUsize::new(0);

    struct Tmp(PathBuf);
    impl Tmp {
        fn new() -> Self {
            let n = N.fetch_add(1, Ordering::SeqCst);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            Tmp(std::env::temp_dir().join(format!("epub-reader-lib-test-{}-{n}-{nanos}", std::process::id())))
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    fn book(title: &str, cover: Option<Vec<u8>>) -> Book {
        Book {
            meta: Meta { title: title.into(), author: "An Author".into(), ..Default::default() },
            chapters: vec![Chapter {
                href: "a.xhtml".into(),
                title: "Opening".into(),
                blocks: vec![
                    Block::heading(1, "Opening"),
                    Block::paragraph("one two three four five six seven eight nine ten"),
                    Block::new(crate::book::BlockKind::Rule),
                    Block::paragraph("short text"),
                ],
                anchors: Default::default(),
            }],
            toc: vec![TocEntry { title: "Start".into(), depth: 0, chapter: 0, block: 0 }],
            cover,
            images: ImageSource::none(),
        }
    }

    fn pos(chapter: usize, block: usize) -> Position {
        Position { chapter, block }
    }

    #[test]
    fn round_trip() {
        let t = Tmp::new();
        let p = Path::new("C:\\Books\\a.epub");
        let mut lib = Library::load(&t.0);
        assert!(lib.entries.is_empty());
        lib.opened(p, &book("A", Some(png(100, 200))), 100);
        lib.set_position(p, pos(0, 2), 0.4);
        lib.toggle_bookmark(p, pos(0, 1), "x", 5);
        lib.save();
        assert!(!t.0.join("library.json.tmp").exists());
        let text = fs::read_to_string(t.0.join("library.json")).unwrap();
        assert!(text.contains("\"version\": 1"));
        let back = Library::load(&t.0);
        assert_eq!(back.entries, lib.entries);
        assert!(back.cover_path(&back.entries[0]).is_some());
        lib.save(); // overwrite existing
    }

    #[test]
    fn corrupt_file() {
        let t = Tmp::new();
        fs::create_dir_all(&t.0).unwrap();
        fs::write(t.0.join("library.json"), "{ not json").unwrap();
        let lib = Library::load(&t.0);
        assert!(lib.entries.is_empty());
        assert_eq!(fs::read_to_string(t.0.join("library.json.bad")).unwrap(), "{ not json");
    }

    #[test]
    fn unknown_and_missing_fields() {
        let t = Tmp::new();
        fs::create_dir_all(&t.0).unwrap();
        fs::write(
            t.0.join("library.json"),
            r#"{"version":1,"extra":3,"entries":[{"path":"a.epub","title":"T","author":"","zzz":1}]}"#,
        )
        .unwrap();
        let lib = Library::load(&t.0);
        assert_eq!(lib.entries.len(), 1);
        assert_eq!(lib.entries[0].progress, 0.0);
    }

    #[test]
    fn opened_twice_keeps_state() {
        let mut lib = Library::in_memory();
        let p = Path::new("/b/a.epub");
        let i = lib.opened(p, &book("Old", None), 10);
        lib.set_position(p, pos(0, 3), 0.5);
        lib.toggle_bookmark(p, pos(0, 1), "m", 11);
        let j = lib.opened(p, &book("New", None), 99);
        assert_eq!(i, j);
        assert_eq!(lib.entries.len(), 1);
        let e = &lib.entries[0];
        assert_eq!((e.title.as_str(), e.added, e.last_opened), ("New", 10, 99));
        assert_eq!(e.position, pos(0, 3));
        assert_eq!(e.progress, 0.5);
        assert_eq!(e.bookmarks.len(), 1);
    }

    #[test]
    fn bookmarks_toggle_and_order() {
        let mut lib = Library::in_memory();
        let p = Path::new("a.epub");
        lib.opened(p, &book("A", None), 1);
        assert!(lib.toggle_bookmark(p, pos(1, 0), "c", 1));
        assert!(lib.toggle_bookmark(p, pos(0, 5), "b", 2));
        assert!(lib.toggle_bookmark(p, pos(0, 2), "a", 3));
        let order: Vec<_> = lib.entries[0].bookmarks.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(order, ["a", "b", "c"]);
        assert!(lib.is_bookmarked(p, pos(0, 5)));
        assert!(!lib.toggle_bookmark(p, pos(0, 5), "b", 4));
        assert!(!lib.is_bookmarked(p, pos(0, 5)));
        assert!(!lib.toggle_bookmark(Path::new("zzz"), pos(0, 0), "q", 1));
    }

    #[test]
    fn set_position_clamps_and_ignores_unknown() {
        let mut lib = Library::in_memory();
        let p = Path::new("a.epub");
        lib.opened(p, &book("A", None), 1);
        lib.set_position(p, pos(0, 1), 7.0);
        assert_eq!(lib.entries[0].progress, 1.0);
        lib.set_position(p, pos(0, 1), -3.0);
        assert_eq!(lib.entries[0].progress, 0.0);
        lib.set_position(Path::new("nope"), pos(9, 9), 0.5);
        assert_eq!(lib.entries[0].position, pos(0, 1));
    }

    #[test]
    fn recent_order() {
        let mut lib = Library::in_memory();
        lib.opened(Path::new("1"), &book("Zed", None), 5);
        lib.opened(Path::new("2"), &book("Amy", None), 5);
        lib.opened(Path::new("3"), &book("Mid", None), 50);
        lib.opened(Path::new("4"), &book("Old", None), 1);
        assert_eq!(lib.recent(), vec![2, 1, 0, 3]);
    }

    #[test]
    fn find_ignores_case_and_slashes() {
        let mut lib = Library::in_memory();
        lib.opened(Path::new("C:\\Books\\Dune.EPUB"), &book("D", None), 1);
        assert_eq!(lib.find(Path::new("c:/books/dune.epub")), Some(0));
        assert_eq!(lib.find(Path::new("c:/books/other.epub")), None);
        assert_eq!(lib.opened(Path::new("C:/BOOKS/dune.epub"), &book("D", None), 2), 0);
    }

    #[test]
    fn remove_deletes_thumbnail() {
        let t = Tmp::new();
        let p = Path::new("a.epub");
        let mut lib = Library::load(&t.0);
        lib.opened(p, &book("A", Some(png(50, 80))), 1);
        let cover = lib.cover_path(&lib.entries[0]).expect("cover written");
        assert!(cover.exists());
        lib.remove(p);
        assert!(!cover.exists());
        assert!(lib.entries.is_empty());
        lib.remove(p); // no-op
    }

    #[test]
    fn cover_is_rewritten_when_missing() {
        let t = Tmp::new();
        let p = Path::new("a.epub");
        let mut lib = Library::load(&t.0);
        let b = book("A", Some(png(50, 80)));
        lib.opened(p, &b, 1);
        let cover = lib.cover_path(&lib.entries[0]).unwrap();
        fs::remove_file(&cover).unwrap();
        assert!(lib.cover_path(&lib.entries[0]).is_none());
        lib.opened(p, &b, 2);
        assert!(cover.exists());
    }

    #[test]
    fn thumbnail_keeps_aspect_and_never_upscales() {
        let small = thumbnail(&png(40, 60), 360).unwrap();
        let img = image::load_from_memory(&small).unwrap();
        assert_eq!((img.width(), img.height()), (40, 60));
        let big = thumbnail(&png(500, 1000), 360).unwrap();
        let img = image::load_from_memory(&big).unwrap();
        assert_eq!((img.width(), img.height()), (180, 360));
        let thin = thumbnail(&png(1, 2000), 360).unwrap();
        let img = image::load_from_memory(&thin).unwrap();
        assert_eq!((img.width(), img.height()), (1, 360));
        assert!(thumbnail(b"not an image", 360).is_none());
        assert!(thumbnail(&png(4, 4), 0).is_none());
    }

    #[test]
    fn in_memory_touches_no_disk() {
        let mut lib = Library::in_memory();
        let p = Path::new("a.epub");
        lib.opened(p, &book("A", Some(png(10, 10))), 1);
        assert_eq!(lib.entries[0].cover, None);
        lib.save();
        assert!(lib.cover_path(&lib.entries[0]).is_none());
    }

    #[test]
    fn ago_boundaries() {
        let d = 86_400;
        let now = 100 * 365 * d;
        assert_eq!(ago(now + 5, now), "Today");
        assert_eq!(ago(now, now), "Today");
        assert_eq!(ago(now - (d - 1), now), "Today");
        assert_eq!(ago(now - d, now), "Yesterday");
        assert_eq!(ago(now - (2 * d - 1), now), "Yesterday");
        assert_eq!(ago(now - 2 * d, now), "2 days ago");
        assert_eq!(ago(now - 13 * d, now), "13 days ago");
        assert_eq!(ago(now - 14 * d, now), "2 weeks ago");
        assert_eq!(ago(now - 59 * d, now), "8 weeks ago");
        assert_eq!(ago(now - 60 * d, now), "2 months ago");
        assert_eq!(ago(now - 364 * d, now), "12 months ago");
        assert_eq!(ago(now - 365 * d, now), "1 year ago");
        assert_eq!(ago(now - 800 * d, now), "2 years ago");
    }

    #[test]
    fn bookmark_labels() {
        let b = book("A", None);
        assert_eq!(bookmark_label(&b, pos(0, 1)), "Start - one two three four five six seven eight\u{2026}");
        assert_eq!(bookmark_label(&b, pos(0, 3)), "Start - short text");
        // The rule has no text: the next block with text is used.
        assert_eq!(bookmark_label(&b, pos(0, 2)), "Start - short text");
        let mut empty = book("A", None);
        empty.chapters[0].blocks.truncate(0);
        assert_eq!(bookmark_label(&empty, pos(0, 0)), "Start");
    }
}
