//! Turns one chapter's XHTML/HTML into flat blocks. STUB: the public items
//! below are a frozen contract; the bodies are to be written.

#![allow(dead_code)]

use std::collections::HashMap;

use crate::book::Block;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedChapter {
    /// `<title>` if it has text, else the first heading's text, else empty.
    pub title: String,
    pub blocks: Vec<Block>,
    /// Element `id` (and `<a name>`) -> index of the block it is in, or of
    /// the next block when the element produced none.
    pub anchors: HashMap<String, usize>,
}

/// Parses a chapter. Never fails: malformed markup gives the best blocks it
/// can. `chapter_path` is the chapter's zip path, used with
/// `book::resolve_path` to resolve image sources and link targets.
pub fn parse_chapter(html: &str, chapter_path: &str) -> ParsedChapter {
    let _ = (html, chapter_path);
    ParsedChapter::default()
}

/// Decodes HTML character references (`&amp;`, `&nbsp;`, `&#8217;`,
/// `&#x2014;`, the common named ones); unknown ones are left as written.
pub fn decode_entities(text: &str) -> String {
    text.to_owned()
}

/// Strips tags and decodes entities: for metadata such as a description.
pub fn plain_text(html: &str) -> String {
    html.to_owned()
}
