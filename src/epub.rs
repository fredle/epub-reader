//! Opens an EPUB file into a `Book`. STUB: the public items below are a
//! frozen contract; the bodies are to be written.

#![allow(dead_code)]

use std::path::Path;

use crate::book::Book;

#[derive(Clone, Debug, PartialEq)]
pub enum EpubError {
    /// The file could not be read (message says why, in plain words).
    Io(String),
    /// Not a zip, or no usable container/package/spine inside.
    NotEpub(String),
    /// The content is encrypted (DRM); fonts-only obfuscation does not count.
    Drm,
    /// Opened, but no chapter has any content.
    Empty,
}

impl std::fmt::Display for EpubError {
    /// One or two plain sentences a reader can act on.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// Reads and parses the whole book (all chapters). Safe to call off the UI
/// thread. `meta.title` falls back to the file name without extension.
pub fn open(path: &Path) -> Result<Book, EpubError> {
    let _ = path;
    Err(EpubError::NotEpub("not written yet".into()))
}

/// Same, from bytes already in memory. `fallback_title` is used when the
/// package has no title.
pub fn open_bytes(bytes: Vec<u8>, fallback_title: &str) -> Result<Book, EpubError> {
    let _ = (bytes, fallback_title);
    Err(EpubError::NotEpub("not written yet".into()))
}
