//! The shared book model every other module speaks. FROZEN CONTRACT: do not
//! change a public name, field or signature here; other modules are being
//! written against it at the same time.
//!
//! A book is a list of chapters (the EPUB spine, in reading order). A chapter
//! is a flat list of blocks; nesting (quotes, lists) is carried as depth
//! numbers on the block so the renderer never recurses.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    /// Never empty: falls back to the file name.
    pub title: String,
    /// Authors joined with ", ". May be empty.
    pub author: String,
    pub language: String,
    pub publisher: String,
    /// Plain text (tags stripped). May be empty.
    pub description: String,
    pub identifier: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanStyle {
    pub bold: bool,
    pub italic: bool,
    /// Monospace (`code`, `kbd`, `tt`, `samp`).
    pub code: bool,
    pub underline: bool,
    pub strike: bool,
    pub sup: bool,
    pub sub: bool,
    /// `small` and footnote-sized text.
    pub small: bool,
}

/// A run of text in one style. Whitespace is already collapsed (except in
/// `BlockKind::Preformatted`, where `\n` is kept); a forced line break
/// (`<br>`) is a `\n` in the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: SpanStyle,
    /// Link target. Internal: a zip path with optional fragment, already
    /// resolved against the chapter (`OEBPS/ch2.xhtml#note3`), to pass to
    /// `Book::resolve_href`. External: starts with `http://`, `https://` or
    /// `mailto:`.
    pub link: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// The reader's own choice (left or justified).
    #[default]
    Default,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BlockKind {
    Paragraph,
    /// 1 to 6.
    Heading(u8),
    Preformatted,
    /// `src` is a zip path to give to `Book::images`. `spans` is empty.
    Image { src: String, alt: String },
    /// A horizontal rule / scene break. `spans` is empty.
    Rule,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    pub spans: Vec<Span>,
    pub align: Align,
    /// How many block quotes this sits inside.
    pub quote_depth: u8,
    /// How many lists this sits inside (0 = not in a list).
    pub list_depth: u8,
    /// On the first block of a list item: its marker, "\u{2022}" for
    /// unordered or "3." for ordered. `None` on continuation blocks.
    pub marker: Option<String>,
}

impl Block {
    pub fn new(kind: BlockKind) -> Self {
        Self { kind, spans: Vec::new(), align: Align::Default, quote_depth: 0, list_depth: 0, marker: None }
    }

    pub fn paragraph(text: &str) -> Self {
        let mut b = Self::new(BlockKind::Paragraph);
        b.spans.push(Span { text: text.to_owned(), ..Default::default() });
        b
    }

    pub fn heading(level: u8, text: &str) -> Self {
        let mut b = Self::new(BlockKind::Heading(level.clamp(1, 6)));
        b.spans.push(Span { text: text.to_owned(), ..Default::default() });
        b
    }

    /// All span text joined.
    pub fn text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }

    /// Length used for progress: characters of text, or a nominal amount for
    /// an image so picture pages still count.
    pub fn weight(&self) -> usize {
        match self.kind {
            BlockKind::Image { .. } => 200,
            BlockKind::Rule => 1,
            _ => self.spans.iter().map(|s| s.text.chars().count()).sum::<usize>() + 1,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chapter {
    /// Zip path of the chapter file (`OEBPS/ch2.xhtml`), no fragment.
    pub href: String,
    /// From the document's `<title>` or first heading. May be empty.
    pub title: String,
    pub blocks: Vec<Block>,
    /// Element `id` -> index of the block it is in (or that follows it).
    pub anchors: HashMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TocEntry {
    pub title: String,
    /// 0 for top level.
    pub depth: u8,
    /// Index into `Book::chapters`.
    pub chapter: usize,
    /// Block within that chapter (0 when the entry has no fragment).
    pub block: usize,
}

/// Where the reader is: the block at the top of the page.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub chapter: usize,
    pub block: usize,
}

/// Fetches the encoded bytes (PNG, JPEG, ...) of an image by zip path.
/// Cheap to clone; safe to call from any thread.
#[derive(Clone)]
pub struct ImageSource(Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>);

impl ImageSource {
    pub fn new(f: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    pub fn none() -> Self {
        Self::new(|_| None)
    }

    pub fn get(&self, path: &str) -> Option<Vec<u8>> {
        (self.0)(path)
    }
}

impl std::fmt::Debug for ImageSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImageSource")
    }
}

#[derive(Clone, Debug)]
pub struct Book {
    pub meta: Meta,
    /// Reading order. Never empty for a book that opened.
    pub chapters: Vec<Chapter>,
    /// Flattened table of contents, in order. May be empty.
    pub toc: Vec<TocEntry>,
    /// Encoded bytes of the cover image, if the book names one.
    pub cover: Option<Vec<u8>>,
    pub images: ImageSource,
}

impl Book {
    /// Puts `pos` inside the book.
    pub fn clamp(&self, pos: Position) -> Position {
        if self.chapters.is_empty() {
            return Position::default();
        }
        let chapter = pos.chapter.min(self.chapters.len() - 1);
        let blocks = self.chapters[chapter].blocks.len();
        let block = if pos.chapter > chapter { 0 } else { pos.block.min(blocks.saturating_sub(1)) };
        Position { chapter, block }
    }

    fn chapter_weight(&self, chapter: usize) -> usize {
        self.chapters[chapter].blocks.iter().map(Block::weight).sum::<usize>().max(1)
    }

    pub fn total_weight(&self) -> usize {
        (0..self.chapters.len()).map(|c| self.chapter_weight(c)).sum::<usize>().max(1)
    }

    /// How far through the book `pos` is, 0.0 to 1.0.
    pub fn fraction(&self, pos: Position) -> f32 {
        if self.chapters.is_empty() {
            return 0.0;
        }
        let pos = self.clamp(pos);
        let before: usize = (0..pos.chapter).map(|c| self.chapter_weight(c)).sum::<usize>()
            + self.chapters[pos.chapter].blocks[..pos.block].iter().map(Block::weight).sum::<usize>();
        (before as f32 / self.total_weight() as f32).clamp(0.0, 1.0)
    }

    /// The position nearest to `fraction` (0.0 to 1.0) through the book.
    pub fn position_at(&self, fraction: f32) -> Position {
        let target = (fraction.clamp(0.0, 1.0) as f64 * self.total_weight() as f64) as usize;
        let mut seen = 0;
        for (c, chapter) in self.chapters.iter().enumerate() {
            let w = self.chapter_weight(c);
            if seen + w > target {
                for (b, block) in chapter.blocks.iter().enumerate() {
                    seen += block.weight();
                    if seen > target {
                        return Position { chapter: c, block: b };
                    }
                }
                return Position { chapter: c, block: chapter.blocks.len().saturating_sub(1) };
            }
            seen += w;
        }
        let last = self.chapters.len().saturating_sub(1);
        self.clamp(Position { chapter: last, block: usize::MAX })
    }

    /// Finds an internal link target (`path` or `path#fragment`, as stored in
    /// `Span::link`). `None` for external links and unknown files.
    pub fn resolve_href(&self, href: &str) -> Option<Position> {
        let (path, fragment) = match href.split_once('#') {
            Some((p, f)) => (p, Some(f)),
            None => (href, None),
        };
        let chapter = self.chapters.iter().position(|c| c.href.eq_ignore_ascii_case(path))?;
        let block = fragment.and_then(|f| self.chapters[chapter].anchors.get(f).copied()).unwrap_or(0);
        Some(self.clamp(Position { chapter, block }))
    }

    /// Index of the table-of-contents entry `pos` falls under.
    pub fn toc_index(&self, pos: Position) -> Option<usize> {
        self.toc.iter().rposition(|e| (e.chapter, e.block) <= (pos.chapter, pos.block))
    }

    /// A name for where `pos` is: the contents entry it falls under, else the
    /// chapter's own title, else "Chapter N".
    pub fn chapter_title(&self, pos: Position) -> String {
        if let Some(i) = self.toc_index(pos) {
            return self.toc[i].title.clone();
        }
        match self.chapters.get(pos.chapter) {
            Some(c) if !c.title.trim().is_empty() => c.title.clone(),
            _ => crate::i18n::fill(crate::i18n::t().chapter_n, &[("n", &(pos.chapter + 1).to_string())]),
        }
    }
}

/// True for links that leave the book.
pub fn is_external(href: &str) -> bool {
    let h = href.trim_start().to_ascii_lowercase();
    h.starts_with("http://") || h.starts_with("https://") || h.starts_with("mailto:")
}

/// Resolves `href` (as written in a file at zip path `base_file`) to a zip
/// path plus optional fragment: percent-decodes, joins with the base file's
/// folder, and folds `.` and `..`. `resolve_path("OEBPS/text/ch1.xhtml",
/// "../img/a%20b.png#x")` is `("OEBPS/img/a b.png", Some("x"))`. An href that
/// is only a fragment resolves to the base file itself.
pub fn resolve_path(base_file: &str, href: &str) -> (String, Option<String>) {
    let (raw_path, fragment) = match href.split_once('#') {
        Some((p, f)) => (p, Some(percent_decode(f))),
        None => (href, None),
    };
    let raw_path = raw_path.split('?').next().unwrap_or("");
    if raw_path.is_empty() {
        return (base_file.to_owned(), fragment);
    }
    let decoded = percent_decode(raw_path).replace('\\', "/");
    let mut parts: Vec<&str> = if decoded.starts_with('/') {
        Vec::new()
    } else {
        let mut p: Vec<&str> = base_file.split('/').collect();
        p.pop();
        p
    };
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    (parts.join("/"), fragment)
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        let chapter = |href: &str, n: usize| Chapter {
            href: href.to_owned(),
            title: String::new(),
            blocks: (0..n).map(|_| Block::paragraph("123456789")).collect(),
            anchors: HashMap::from([("mid".to_owned(), n / 2)]),
        };
        Book {
            meta: Meta::default(),
            chapters: vec![chapter("OEBPS/a.xhtml", 10), chapter("OEBPS/b.xhtml", 10)],
            toc: vec![
                TocEntry { title: "One".into(), depth: 0, chapter: 0, block: 0 },
                TocEntry { title: "Two".into(), depth: 0, chapter: 1, block: 0 },
            ],
            cover: None,
            images: ImageSource::none(),
        }
    }

    #[test]
    fn resolves_relative_paths() {
        assert_eq!(
            resolve_path("OEBPS/text/ch1.xhtml", "../img/a%20b.png#x"),
            ("OEBPS/img/a b.png".to_owned(), Some("x".to_owned()))
        );
        assert_eq!(resolve_path("OEBPS/ch1.xhtml", "#n1"), ("OEBPS/ch1.xhtml".to_owned(), Some("n1".to_owned())));
        assert_eq!(resolve_path("ch1.xhtml", "ch2.xhtml"), ("ch2.xhtml".to_owned(), None));
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn fraction_and_back() {
        let b = book();
        assert_eq!(b.fraction(Position { chapter: 0, block: 0 }), 0.0);
        assert!((b.fraction(Position { chapter: 1, block: 0 }) - 0.5).abs() < 0.001);
        assert_eq!(b.position_at(0.5), Position { chapter: 1, block: 0 });
        assert_eq!(b.position_at(1.0), Position { chapter: 1, block: 9 });
        assert_eq!(b.clamp(Position { chapter: 9, block: 9 }), Position { chapter: 1, block: 0 });
    }

    #[test]
    fn hrefs_and_titles() {
        let b = book();
        assert_eq!(b.resolve_href("OEBPS/b.xhtml#mid"), Some(Position { chapter: 1, block: 5 }));
        assert_eq!(b.resolve_href("OEBPS/zzz.xhtml"), None);
        assert_eq!(b.chapter_title(Position { chapter: 1, block: 3 }), "Two");
    }
}
