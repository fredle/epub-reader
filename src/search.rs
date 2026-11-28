//! Full-text search over a book.

#![allow(dead_code)]

use crate::book::{Book, BlockKind, Position};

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

const BEFORE: usize = 40;
const AFTER: usize = 60;

/// One lowercase char per char, so indexes line up with the original text.
fn fold(c: char) -> char {
    let mut it = c.to_lowercase();
    match (it.next(), it.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// Query as chars; `None` stands for a run of whitespace.
fn compile(query: &str) -> Vec<Option<char>> {
    let mut out = Vec::new();
    for c in query.trim().chars() {
        if c.is_whitespace() {
            if out.last() != Some(&None) {
                out.push(None);
            }
        } else {
            out.push(Some(fold(c)));
        }
    }
    out
}

/// End index of a match of `pat` starting at `start`, if any.
fn match_at(text: &[char], start: usize, pat: &[Option<char>]) -> Option<usize> {
    let mut i = start;
    for p in pat {
        match p {
            Some(c) => {
                if i >= text.len() || fold(text[i]) != *c {
                    return None;
                }
                i += 1;
            }
            None => {
                if i >= text.len() || !text[i].is_whitespace() {
                    return None;
                }
                while i < text.len() && text[i].is_whitespace() {
                    i += 1;
                }
            }
        }
    }
    Some(i)
}

fn flat(chars: &[char]) -> String {
    chars.iter().map(|&c| if c == '\n' || c == '\r' { ' ' } else { c }).collect()
}

fn context(chars: &[char], start: usize, end: usize) -> (String, String) {
    // Before.
    let mut b = start.saturating_sub(BEFORE);
    if b > 0 && !chars[b - 1].is_whitespace() && !chars[b].is_whitespace() {
        if let Some(off) = chars[b..start].iter().position(|c| c.is_whitespace()) {
            b += off;
        }
    }
    while b < start && chars[b].is_whitespace() {
        b += 1;
    }
    let mut before = flat(&chars[b..start]);
    if b > 0 {
        before.insert(0, '\u{2026}');
    }

    // After.
    let mut a = (end + AFTER).min(chars.len());
    if a < chars.len() && !chars[a].is_whitespace() && !chars[a - 1].is_whitespace() {
        if let Some(off) = chars[end..a].iter().rposition(|c| c.is_whitespace()) {
            a = end + off;
        }
    }
    while a > end && chars[a - 1].is_whitespace() {
        a -= 1;
    }
    let mut after = flat(&chars[end..a]);
    if a < chars.len() {
        after.push('\u{2026}');
    }
    (before, after)
}

/// Case-insensitive search for `query` (trimmed; whitespace runs match any
/// whitespace) in reading order, at most `limit` hits, at most one hit per
/// block. An empty query gives no hits.
pub fn search(book: &Book, query: &str, limit: usize) -> Vec<Hit> {
    let pat = compile(query);
    let mut hits = Vec::new();
    if pat.is_empty() || limit == 0 {
        return hits;
    }
    for (ci, chapter) in book.chapters.iter().enumerate() {
        for (bi, block) in chapter.blocks.iter().enumerate() {
            if matches!(block.kind, BlockKind::Image { .. } | BlockKind::Rule) {
                continue;
            }
            let chars: Vec<char> = block.text().chars().collect();
            let found = (0..chars.len()).find_map(|s| match_at(&chars, s, &pat).map(|e| (s, e)));
            if let Some((s, e)) = found {
                let position = Position { chapter: ci, block: bi };
                let (before, after) = context(&chars, s, e);
                hits.push(Hit {
                    position,
                    before,
                    matched: chars[s..e].iter().collect(),
                    after,
                    chapter_title: book.chapter_title(position),
                });
                if hits.len() >= limit {
                    return hits;
                }
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Block, Chapter, ImageSource, Meta};

    fn book(blocks: Vec<Vec<Block>>) -> Book {
        Book {
            meta: Meta::default(),
            chapters: blocks
                .into_iter()
                .enumerate()
                .map(|(i, b)| Chapter { href: format!("{i}.xhtml"), title: format!("Ch{i}"), blocks: b, anchors: Default::default() })
                .collect(),
            toc: vec![],
            cover: None,
            images: ImageSource::none(),
        }
    }

    fn one(texts: &[&str]) -> Book {
        book(vec![texts.iter().map(|t| Block::paragraph(t)).collect()])
    }

    #[test]
    fn case_insensitive_and_matched_is_original() {
        let b = one(&["The Quick Brown Fox"]);
        let h = search(&b, "  quick BROWN ", 10);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].matched, "Quick Brown");
        assert_eq!(h[0].before, "The ");
        assert_eq!(h[0].after, " Fox");
        assert_eq!(h[0].chapter_title, "Ch0");
        assert_eq!(h[0].position, Position { chapter: 0, block: 0 });
    }

    #[test]
    fn non_ascii_does_not_panic() {
        let b = one(&["Eine \u{dc}berraschung", "\u{1c5}ungla", "\u{130}stanbul ve ISTANBUL", "stra\u{df}e"]);
        assert_eq!(search(&b, "\u{fc}ber", 10)[0].matched, "\u{dc}ber");
        assert_eq!(search(&b, "\u{1c6}ungla", 10).len(), 1);
        let _ = search(&b, "i", 10);
        let _ = search(&b, "\u{130}", 10);
        let _ = search(&b, "i\u{307}stanbul", 10);
        assert_eq!(search(&b, "istanbul", 10).len(), 1);
        let _ = search(&b, "STRASSE", 10);
        assert_eq!(search(&b, "STRA\u{df}E", 10).len(), 1);
    }

    #[test]
    fn whitespace_flexible() {
        let mut p = Block::paragraph("hello");
        p.spans.push(crate::book::Span { text: "\nworld again".into(), ..Default::default() });
        let b = book(vec![vec![p]]);
        let h = search(&b, "hello   world", 5);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].matched, "hello\nworld");
        assert_eq!(h[0].after, " again");
        let h = search(&b, "o w", 5);
        assert_eq!(h[0].before, "hell");
        assert!(!h[0].before.contains('\n'));
    }

    #[test]
    fn limit_and_one_per_block() {
        let b = book(vec![
            vec![Block::paragraph("cat cat cat"), Block::paragraph("a cat"), Block::paragraph("dog")],
            vec![Block::paragraph("Cat")],
        ]);
        let all = search(&b, "cat", 100);
        assert_eq!(all.len(), 3);
        assert_eq!(all[2].position, Position { chapter: 1, block: 0 });
        assert_eq!(all[2].chapter_title, "Ch1");
        assert_eq!(search(&b, "cat", 2).len(), 2);
        assert!(search(&b, "cat", 0).is_empty());
    }

    #[test]
    fn skips_images_and_rules() {
        let img = Block::new(BlockKind::Image { src: "x.png".into(), alt: "cat".into() });
        let b = book(vec![vec![img, Block::new(BlockKind::Rule), Block::paragraph("cat")]]);
        let h = search(&b, "cat", 5);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].position.block, 2);
    }

    #[test]
    fn context_is_cut_at_words() {
        let before: String = (0..30).map(|i| format!("word{i} ")).collect();
        let after: String = (0..30).map(|i| format!(" tail{i}")).collect();
        let b = one(&[&format!("{before}NEEDLE{after}")]);
        let h = &search(&b, "needle", 1)[0];
        assert!(h.before.starts_with('\u{2026}'));
        assert!(h.before.chars().count() <= BEFORE + 2, "{:?}", h.before);
        assert!(h.before.chars().nth(1).unwrap() == 'w', "{:?}", h.before);
        assert!(h.before.ends_with(' '));
        assert!(h.after.ends_with('\u{2026}'));
        assert!(h.after.chars().count() <= AFTER + 2, "{:?}", h.after);
        assert!(h.after.starts_with(" tail0"));
        assert!(h.after.trim_end_matches('\u{2026}').ends_with(|c: char| c.is_ascii_digit()));
        // Not cut: no ellipsis.
        let b = one(&["short needle here"]);
        let h = &search(&b, "needle", 1)[0];
        assert_eq!((h.before.as_str(), h.after.as_str()), ("short ", " here"));
    }

    #[test]
    fn empty_query() {
        let b = one(&["text"]);
        assert!(search(&b, "", 5).is_empty());
        assert!(search(&b, "   \n ", 5).is_empty());
        assert!(search(&book(vec![]), "x", 5).is_empty());
    }
}
