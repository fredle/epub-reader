//! The list of books opened so far, with the place in each, bookmarks and
//! cover thumbnails. Stored as `library.json` plus a `covers` folder inside
//! the directory given to `Library::load`. STUB: the public items below are a
//! frozen contract; the bodies are to be written.

#![allow(dead_code)]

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

impl Library {
    /// Loads `dir/library.json`. A missing or unreadable file gives an empty
    /// library (a corrupt one is first copied to `library.json.bad`).
    pub fn load(dir: &Path) -> Self {
        Self { entries: Vec::new(), dir: Some(dir.to_owned()) }
    }

    /// A library that never reads or writes the disk (screenshot mode, tests).
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Writes `library.json` (atomically: temp file then rename). Does
    /// nothing for an in-memory library.
    pub fn save(&self) {}

    /// Index of the entry for `path` (compared case-insensitively).
    pub fn find(&self, path: &Path) -> Option<usize> {
        let _ = path;
        None
    }

    /// Records that `book` at `path` was opened at time `now`: adds an entry
    /// (writing its cover thumbnail) or refreshes title, author and
    /// `last_opened` on the existing one, keeping its position and bookmarks.
    /// Returns the entry's index. Does not save.
    pub fn opened(&mut self, path: &Path, book: &Book, now: u64) -> usize {
        let _ = (path, book, now);
        0
    }

    /// Stores the reading place for `path`. Does not save.
    pub fn set_position(&mut self, path: &Path, position: Position, progress: f32) {
        let _ = (path, position, progress);
    }

    /// Adds a bookmark at `position`, or removes the one already there.
    /// Returns true when one was added. Bookmarks stay sorted by position.
    pub fn toggle_bookmark(&mut self, path: &Path, position: Position, label: &str, now: u64) -> bool {
        let _ = (path, position, label, now);
        false
    }

    pub fn is_bookmarked(&self, path: &Path, position: Position) -> bool {
        let _ = (path, position);
        false
    }

    /// Removes the book from the list (and its thumbnail); the EPUB file
    /// itself is never touched.
    pub fn remove(&mut self, path: &Path) {
        let _ = path;
    }

    /// Entry indexes, most recently opened first.
    pub fn recent(&self) -> Vec<usize> {
        Vec::new()
    }

    /// Full path of an entry's cover thumbnail, when it has one on disk.
    pub fn cover_path(&self, entry: &Entry) -> Option<PathBuf> {
        let _ = entry;
        None
    }
}

/// Decodes an encoded cover image and returns a PNG no taller than `max_h`
/// pixels (aspect kept). `None` when it cannot be decoded.
pub fn thumbnail(encoded: &[u8], max_h: u32) -> Option<Vec<u8>> {
    let _ = (encoded, max_h);
    None
}

/// A bookmark label for `position`: "Chapter title - first words...".
pub fn bookmark_label(book: &Book, position: Position) -> String {
    book.chapter_title(position)
}

/// "Today", "Yesterday", "3 days ago", "2 weeks ago", "5 months ago",
/// "2 years ago" for a past time `then` seen at `now` (both Unix seconds).
pub fn ago(then: u64, now: u64) -> String {
    let _ = (then, now);
    String::new()
}
