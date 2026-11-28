//! Full-text search over a book. STUB: the public items below are a frozen
//! contract; the bodies are to be written.

#![allow(dead_code)]

use crate::book::{Book, Position};

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The block the match is in.
    pub position: Position,
    /// Up to about 40 characters before the match, cut at a word boundary,
    /// with a leading ellipsis when cut.
    pub before: String,
    /// The matched text as it appears in the book.
    pub matched: String,
    /// Up to about 60 characters after, cut the same way.
    pub after: String,
    /// `Book::chapter_title` of the position.
    pub chapter_title: String,
}

/// Case-insensitive search for `query` (trimmed; whitespace runs match any
/// whitespace) in reading order, at most `limit` hits, at most one hit per
/// block. An empty query gives no hits.
pub fn search(book: &Book, query: &str, limit: usize) -> Vec<Hit> {
    let _ = (book, query, limit);
    Vec::new()
}
