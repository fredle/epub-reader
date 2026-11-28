//! Turns one chapter's XHTML/HTML into flat blocks.
//!
//! A hand-written, never-panicking tokenizer feeds a tree-less streaming
//! converter. Real EPUB chapters carry HTML entities and sloppy markup that a
//! strict XML parser rejects, so nothing here ever fails: malformed input
//! gives the best blocks it can.

#![allow(dead_code)]

use std::borrow::Cow;
use std::collections::HashMap;

use crate::book::{is_external, resolve_path, Align, Block, BlockKind, Span, SpanStyle};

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
    let html = html.strip_prefix('\u{feff}').unwrap_or(html);
    let mut lexer = Lexer::new(html);
    let mut conv = Conv::new(chapter_path);
    while let Some(tok) = lexer.next_token() {
        match tok {
            Token::Text(t) => {
                let d = decode_cow(t);
                conv.text(&d);
            }
            Token::CData(t) => conv.text(t),
            Token::Start { name, attrs, self_closing } => conv.start(&name, &attrs, self_closing),
            Token::End(name) => conv.end(&name),
        }
    }
    conv.finish()
}

/// Decodes HTML character references (`&amp;`, `&nbsp;`, `&#8217;`,
/// `&#x2014;`, the common named ones); unknown ones are left as written.
pub fn decode_entities(text: &str) -> String {
    decode_cow(text).into_owned()
}

/// Strips tags and decodes entities: for metadata such as a description.
pub fn plain_text(html: &str) -> String {
    let html = html.strip_prefix('\u{feff}').unwrap_or(html);
    let mut lexer = Lexer::new(html);
    let mut out = String::new();
    let mut pending = false;
    while let Some(tok) = lexer.next_token() {
        match tok {
            Token::Text(t) => {
                let d = decode_cow(t);
                collapse_push(&mut out, &mut pending, &d);
            }
            Token::CData(t) => collapse_push(&mut out, &mut pending, t),
            Token::Start { name, .. } | Token::End(name) => {
                if is_block(&name) || name == "br" {
                    pending = true;
                }
            }
        }
    }
    out.trim().to_owned()
}

// ---------------------------------------------------------------------------
// Whitespace helpers

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

/// Appends `text` to `out` with whitespace runs collapsed to one space,
/// carrying a pending space across calls. Never leads `out` with a space.
fn collapse_push(out: &mut String, pending: &mut bool, text: &str) {
    let mut rest = text;
    loop {
        let t = rest.trim_start_matches(is_ws);
        if t.len() != rest.len() {
            *pending = true;
        }
        if t.is_empty() {
            break;
        }
        let end = t.find(is_ws).unwrap_or(t.len());
        if *pending && !out.is_empty() {
            out.push(' ');
        }
        *pending = false;
        out.push_str(&t[..end]);
        rest = &t[end..];
    }
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    collapse_push(&mut out, &mut pending, s);
    out
}

// ---------------------------------------------------------------------------
// Entities

fn decode_cow(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match decode_ref(after) {
            Some((used, c)) => {
                if c != '\u{AD}' {
                    out.push(c);
                }
                rest = &after[used..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// `after` is the text following an `&`. Returns the bytes used and the char.
fn decode_ref(after: &str) -> Option<(usize, char)> {
    let b = after.as_bytes();
    if b.first() == Some(&b'#') {
        let (radix, start) = if matches!(b.get(1), Some(b'x') | Some(b'X')) { (16, 2) } else { (10, 1) };
        let mut v: u32 = 0;
        let mut n = 0;
        while let Some(&c) = b.get(start + n) {
            match (c as char).to_digit(radix) {
                Some(d) => {
                    v = v.saturating_mul(radix).saturating_add(d);
                    n += 1;
                }
                None => break,
            }
        }
        if n == 0 {
            return None;
        }
        let mut used = start + n;
        if b.get(used) == Some(&b';') {
            used += 1;
        }
        return Some((used, numeric_char(v)));
    }
    let n = b.iter().take_while(|c| c.is_ascii_alphanumeric()).count();
    if n == 0 || n > 32 || b.get(n) != Some(&b';') {
        return None;
    }
    named_entity(&after[..n]).map(|c| (n + 1, c))
}

const CP1252: [u32; 32] = [
    0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039, 0x152, 0x8D, 0x17D,
    0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0x9D,
    0x17E, 0x178,
];

fn numeric_char(v: u32) -> char {
    if v == 0 {
        return '\u{FFFD}';
    }
    if (128..160).contains(&v) {
        return char::from_u32(CP1252[(v - 128) as usize]).unwrap_or('\u{FFFD}');
    }
    char::from_u32(v).unwrap_or('\u{FFFD}')
}

const LATIN1: [&str; 96] = [
    "nbsp", "iexcl", "cent", "pound", "curren", "yen", "brvbar", "sect", "uml", "copy", "ordf", "laquo", "not", "shy",
    "reg", "macr", "deg", "plusmn", "sup2", "sup3", "acute", "micro", "para", "middot", "cedil", "sup1", "ordm",
    "raquo", "frac14", "frac12", "frac34", "iquest", "Agrave", "Aacute", "Acirc", "Atilde", "Auml", "Aring", "AElig",
    "Ccedil", "Egrave", "Eacute", "Ecirc", "Euml", "Igrave", "Iacute", "Icirc", "Iuml", "ETH", "Ntilde", "Ograve",
    "Oacute", "Ocirc", "Otilde", "Ouml", "times", "Oslash", "Ugrave", "Uacute", "Ucirc", "Uuml", "Yacute", "THORN",
    "szlig", "agrave", "aacute", "acirc", "atilde", "auml", "aring", "aelig", "ccedil", "egrave", "eacute", "ecirc",
    "euml", "igrave", "iacute", "icirc", "iuml", "eth", "ntilde", "ograve", "oacute", "ocirc", "otilde", "ouml",
    "divide", "oslash", "ugrave", "uacute", "ucirc", "uuml", "yacute", "thorn", "yuml",
];

const GREEK_UPPER: [&str; 24] = [
    "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta", "Theta", "Iota", "Kappa", "Lambda", "Mu", "Nu", "Xi",
    "Omicron", "Pi", "Rho", "Sigma", "Tau", "Upsilon", "Phi", "Chi", "Psi", "Omega",
];

const GREEK_LOWER: [&str; 25] = [
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu", "nu", "xi",
    "omicron", "pi", "rho", "sigmaf", "sigma", "tau", "upsilon", "phi", "chi", "psi", "omega",
];

fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "ensp" => '\u{2002}',
        "emsp" => '\u{2003}',
        "thinsp" => '\u{2009}',
        "hairsp" => '\u{200A}',
        "zwnj" => '\u{200C}',
        "zwj" => '\u{200D}',
        "lrm" => '\u{200E}',
        "rlm" => '\u{200F}',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "sbquo" => '\u{201A}',
        "ldquo" => '\u{201C}',
        "rdquo" => '\u{201D}',
        "bdquo" => '\u{201E}',
        "dagger" => '\u{2020}',
        "Dagger" => '\u{2021}',
        "bull" => '\u{2022}',
        "hellip" => '\u{2026}',
        "permil" => '\u{2030}',
        "prime" => '\u{2032}',
        "Prime" => '\u{2033}',
        "lsaquo" => '\u{2039}',
        "rsaquo" => '\u{203A}',
        "oline" => '\u{203E}',
        "frasl" => '\u{2044}',
        "euro" => '\u{20AC}',
        "trade" => '\u{2122}',
        "larr" => '\u{2190}',
        "uarr" => '\u{2191}',
        "rarr" => '\u{2192}',
        "darr" => '\u{2193}',
        "harr" => '\u{2194}',
        "part" => '\u{2202}',
        "empty" => '\u{2205}',
        "sum" => '\u{2211}',
        "minus" => '\u{2212}',
        "radic" => '\u{221A}',
        "infin" => '\u{221E}',
        "asymp" => '\u{2248}',
        "ne" => '\u{2260}',
        "le" => '\u{2264}',
        "ge" => '\u{2265}',
        "loz" => '\u{25CA}',
        "spades" => '\u{2660}',
        "clubs" => '\u{2663}',
        "hearts" => '\u{2665}',
        "diams" => '\u{2666}',
        "OElig" => '\u{152}',
        "oelig" => '\u{153}',
        "Scaron" => '\u{160}',
        "scaron" => '\u{161}',
        "Yuml" => '\u{178}',
        "fnof" => '\u{192}',
        "circ" => '\u{2C6}',
        "tilde" => '\u{2DC}',
        "thetasym" => '\u{3D1}',
        "upsih" => '\u{3D2}',
        "piv" => '\u{3D6}',
        _ => return table_entity(name),
    })
}

fn table_entity(name: &str) -> Option<char> {
    if let Some(i) = LATIN1.iter().position(|n| *n == name) {
        return char::from_u32(0xA0 + i as u32);
    }
    if let Some(i) = GREEK_UPPER.iter().position(|n| *n == name) {
        return char::from_u32(0x391 + i as u32 + u32::from(i >= 17));
    }
    if let Some(i) = GREEK_LOWER.iter().position(|n| *n == name) {
        return char::from_u32(0x3B1 + i as u32);
    }
    None
}

// ---------------------------------------------------------------------------
// Tokenizer

enum Token<'a> {
    /// Raw text; entities not yet decoded.
    Text(&'a str),
    /// CDATA content, literal.
    CData(&'a str),
    Start { name: String, attrs: Vec<(String, String)>, self_closing: bool },
    End(String),
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

fn find_from(b: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    let first = *needle.first()?;
    let mut i = from;
    while i + needle.len() <= b.len() {
        let k = b[i..].iter().position(|&c| c == first)?;
        i += k;
        if i + needle.len() > b.len() {
            return None;
        }
        if &b[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn is_name_end(c: u8) -> bool {
    c.is_ascii_whitespace() || c == b'/' || c == b'>'
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    /// Position just after the next `>` at or after `from`, or the end.
    fn after_gt(&self, from: usize) -> usize {
        let b = self.src.as_bytes();
        let from = from.min(b.len());
        b[from..].iter().position(|&c| c == b'>').map_or(b.len(), |k| from + k + 1)
    }

    fn next_token(&mut self) -> Option<Token<'a>> {
        let b = self.src.as_bytes();
        let len = b.len();
        loop {
            if self.pos >= len {
                return None;
            }
            let pos = self.pos;
            if b[pos] != b'<' {
                let end = b[pos..].iter().position(|&c| c == b'<').map_or(len, |k| pos + k);
                self.pos = end;
                return Some(Token::Text(&self.src[pos..end]));
            }
            let rest = &b[pos..];
            if rest.starts_with(b"<!--") {
                self.pos = find_from(b, pos + 4, b"-->").map_or(len, |k| k + 3);
                continue;
            }
            if rest.starts_with(b"<![CDATA[") {
                let start = pos + 9;
                let (end, next) = match find_from(b, start, b"]]>") {
                    Some(k) => (k, k + 3),
                    None => (len, len),
                };
                self.pos = next;
                if end > start {
                    return Some(Token::CData(&self.src[start..end]));
                }
                continue;
            }
            if rest.starts_with(b"<!") || rest.starts_with(b"<?") {
                self.pos = self.after_gt(pos + 2);
                continue;
            }
            if rest.starts_with(b"</") {
                let ns = pos + 2;
                if ns < len && b[ns].is_ascii_alphabetic() {
                    let mut i = ns;
                    while i < len && !is_name_end(b[i]) {
                        i += 1;
                    }
                    let name = self.src[ns..i].to_ascii_lowercase();
                    self.pos = self.after_gt(i);
                    return Some(Token::End(name));
                }
                self.pos = self.after_gt(pos + 2);
                continue;
            }
            if pos + 1 < len && b[pos + 1].is_ascii_alphabetic() {
                return self.start_tag();
            }
            // A stray `<` is just text.
            self.pos = pos + 1;
            return Some(Token::Text(&self.src[pos..pos + 1]));
        }
    }

    /// `self.pos` is at `<` followed by a letter. `None` when the tag is
    /// truncated by the end of input (the tag is dropped).
    fn start_tag(&mut self) -> Option<Token<'a>> {
        let b = self.src.as_bytes();
        let len = b.len();
        let mut i = self.pos + 1;
        let ns = i;
        while i < len && !is_name_end(b[i]) {
            i += 1;
        }
        let name = self.src[ns..i].to_ascii_lowercase();
        let mut attrs: Vec<(String, String)> = Vec::new();
        let mut self_closing = false;
        loop {
            while i < len && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= len {
                self.pos = len;
                return None;
            }
            match b[i] {
                b'>' => {
                    i += 1;
                    break;
                }
                b'/' => {
                    if i + 1 < len && b[i + 1] == b'>' {
                        self_closing = true;
                        i += 2;
                        break;
                    }
                    i += 1;
                    continue;
                }
                b'=' => {
                    i += 1;
                    continue;
                }
                _ => {}
            }
            let an = i;
            while i < len && !(b[i].is_ascii_whitespace() || matches!(b[i], b'=' | b'/' | b'>')) {
                i += 1;
            }
            let aname = self.src[an..i].to_ascii_lowercase();
            while i < len && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let mut value = String::new();
            if i < len && b[i] == b'=' {
                i += 1;
                while i < len && b[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i < len && (b[i] == b'"' || b[i] == b'\'') {
                    let q = b[i];
                    let vs = i + 1;
                    match b[vs..].iter().position(|&c| c == q) {
                        Some(k) => {
                            value = decode_cow(&self.src[vs..vs + k]).into_owned();
                            i = vs + k + 1;
                        }
                        None => {
                            self.pos = len;
                            return None;
                        }
                    }
                } else {
                    let vs = i;
                    while i < len && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                        i += 1;
                    }
                    value = decode_cow(&self.src[vs..i]).into_owned();
                }
            }
            attrs.push((aname, value));
        }
        self.pos = i;
        if !self_closing && (name == "script" || name == "style") {
            // Raw text: skip to the matching close tag.
            let nb = name.as_bytes();
            let mut p = i;
            loop {
                match b[p..].iter().position(|&c| c == b'<') {
                    None => {
                        self.pos = len;
                        break;
                    }
                    Some(k) => {
                        let q = p + k;
                        if q + 2 + nb.len() <= len && b[q + 1] == b'/' && b[q + 2..q + 2 + nb.len()].eq_ignore_ascii_case(nb) {
                            self.pos = q;
                            break;
                        }
                        p = q + 1;
                    }
                }
            }
        }
        Some(Token::Start { name, attrs, self_closing })
    }
}

// ---------------------------------------------------------------------------
// Element classification

fn is_void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
            | "command"
            | "keygen"
            | "basefont"
            | "frame"
    )
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "section"
            | "article"
            | "aside"
            | "header"
            | "footer"
            | "main"
            | "nav"
            | "figure"
            | "figcaption"
            | "address"
            | "dl"
            | "dt"
            | "dd"
            | "table"
            | "tr"
            | "caption"
            | "thead"
            | "tbody"
            | "tfoot"
            | "center"
            | "body"
            | "blockquote"
            | "ul"
            | "ol"
            | "li"
            | "pre"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "form"
            | "fieldset"
            | "details"
            | "summary"
            | "hgroup"
            | "legend"
            | "menu"
            | "dir"
    )
}

fn parse_align(v: &str) -> Option<Align> {
    match v.trim().to_ascii_lowercase().as_str() {
        "center" | "centre" | "middle" => Some(Align::Center),
        "right" | "end" => Some(Align::Right),
        "left" | "start" => Some(Align::Left),
        "justify" => Some(Align::Default),
        _ => None,
    }
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn has_scheme(h: &str) -> bool {
    match h.find(':') {
        Some(i) => {
            let pre = &h[..i];
            pre.starts_with(|c: char| c.is_ascii_alphabetic())
                && pre.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        }
        None => false,
    }
}

fn is_scene_break(t: &str) -> bool {
    let mut any = false;
    for c in t.chars() {
        match c {
            '*' | '\u{2042}' | '\u{273B}' | '\u{273D}' | '\u{2766}' | '\u{2767}' | '\u{2022}' | '#' => any = true,
            c if c.is_whitespace() => {}
            _ => return false,
        }
    }
    any
}

#[derive(Default)]
struct Hints {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    hidden: bool,
    align: Option<Align>,
}

fn style_hints(style: &str) -> Hints {
    let mut h = Hints::default();
    for decl in style.split(';') {
        let Some((k, v)) = decl.split_once(':') else { continue };
        let k = k.trim().to_ascii_lowercase();
        let v = v.trim().to_ascii_lowercase();
        let v = v.trim_end_matches("!important").trim();
        match k.as_str() {
            "font-style" => h.italic = v.starts_with("italic") || v.starts_with("oblique"),
            "font-weight" => h.bold = v == "bold" || v == "bolder" || v.parse::<u32>().is_ok_and(|n| n >= 600),
            "text-decoration" | "text-decoration-line" => {
                if v.contains("underline") {
                    h.underline = true;
                }
                if v.contains("line-through") {
                    h.strike = true;
                }
            }
            "display" => {
                if v == "none" {
                    h.hidden = true;
                }
            }
            "text-align" => h.align = parse_align(v),
            _ => {}
        }
    }
    h
}

// ---------------------------------------------------------------------------
// Converter

const MAX_DEPTH: usize = 4096;
const SCAN_LIMIT: usize = 256;

#[derive(Clone, Copy)]
struct Ctx {
    style: SpanStyle,
    align: Align,
    heading: Option<u8>,
    quote: u8,
    pre: bool,
}

struct ListState {
    ordered: bool,
    next: i64,
}

struct Frame {
    name: String,
    /// Context to restore when this element closes.
    ctx: Ctx,
    /// Previous link, when this element changed it.
    link: Option<Option<String>>,
    /// Flush the current block when this element closes.
    block: bool,
    /// Ends inline scans when looking for an open element (blocks, cells).
    stop: bool,
    hide: bool,
    svg: bool,
    title: bool,
    head: bool,
    list: bool,
    implicit_list: bool,
    li: bool,
    quote: bool,
}

impl Frame {
    fn new(name: &str, ctx: Ctx, stop: bool) -> Self {
        Self {
            name: name.to_owned(),
            ctx,
            link: None,
            block: false,
            stop,
            hide: false,
            svg: false,
            title: false,
            head: false,
            list: false,
            implicit_list: false,
            li: false,
            quote: false,
        }
    }
}

struct Conv<'a> {
    path: &'a str,
    blocks: Vec<Block>,
    anchors: HashMap<String, usize>,
    pending_ids: Vec<String>,
    // The block being built.
    spans: Vec<Span>,
    has_content: bool,
    pending_space: bool,
    no_space: bool,
    pending_sep: bool,
    pre_fresh: bool,
    // Context.
    ctx: Ctx,
    link: Option<String>,
    lists: Vec<ListState>,
    pending_marker: Option<String>,
    stack: Vec<Frame>,
    hidden: u32,
    svg: u32,
    in_title: bool,
    head_open: bool,
    title_buf: String,
    first_heading: Option<String>,
}

impl<'a> Conv<'a> {
    fn new(path: &'a str) -> Self {
        Self {
            path,
            blocks: Vec::new(),
            anchors: HashMap::new(),
            pending_ids: Vec::new(),
            spans: Vec::new(),
            has_content: false,
            pending_space: false,
            no_space: false,
            pending_sep: false,
            pre_fresh: false,
            ctx: Ctx { style: SpanStyle::default(), align: Align::Default, heading: None, quote: 0, pre: false },
            link: None,
            lists: Vec::new(),
            pending_marker: None,
            stack: Vec::new(),
            hidden: 0,
            svg: 0,
            in_title: false,
            head_open: false,
            title_buf: String::new(),
            first_heading: None,
        }
    }

    fn finish(mut self) -> ParsedChapter {
        while !self.stack.is_empty() {
            self.pop_frame();
        }
        self.flush();
        let last = self.blocks.len().saturating_sub(1);
        for id in self.pending_ids.drain(..) {
            self.anchors.entry(id).or_insert(last);
        }
        let mut title = collapse_ws(&self.title_buf);
        if title.is_empty() {
            title = self.first_heading.take().unwrap_or_default();
        }
        ParsedChapter { title, blocks: self.blocks, anchors: self.anchors }
    }

    // ----- text -----

    fn text(&mut self, t: &str) {
        if self.in_title {
            self.title_buf.push_str(t);
            return;
        }
        if self.hidden > 0 || self.svg > 0 {
            return;
        }
        if self.ctx.pre {
            self.push_pre(t);
        } else {
            self.push_collapsed(t);
        }
    }

    fn push_pre(&mut self, t: &str) {
        let t: Cow<str> = if t.contains('\r') { Cow::Owned(t.replace("\r\n", "\n").replace('\r', "\n")) } else { Cow::Borrowed(t) };
        let mut t: &str = &t;
        if self.pre_fresh {
            self.pre_fresh = false;
            t = t.strip_prefix('\n').unwrap_or(t);
        }
        if t.is_empty() {
            return;
        }
        self.append(t);
        self.has_content = true;
    }

    fn push_collapsed(&mut self, t: &str) {
        let mut rest = t;
        loop {
            let trimmed = rest.trim_start_matches(is_ws);
            if trimmed.len() != rest.len() && self.has_content && !self.no_space {
                self.pending_space = true;
            }
            if trimmed.is_empty() {
                break;
            }
            let end = trimmed.find(is_ws).unwrap_or(trimmed.len());
            self.emit_word(&trimmed[..end]);
            rest = &trimmed[end..];
        }
    }

    /// Adds a run of non-whitespace text, with the pending space or cell
    /// separator in front of it.
    fn emit_word(&mut self, word: &str) {
        let mut space = self.pending_space;
        self.pending_space = false;
        if self.pending_sep {
            self.pending_sep = false;
            if self.has_content {
                self.append(" | ");
                space = false;
            }
        }
        if space && self.has_content && !self.no_space {
            let (same, plain_tail) = match self.spans.last() {
                Some(l) => (
                    l.style == self.ctx.style && l.link == self.link,
                    l.link.is_none() && !l.style.underline && !l.style.strike,
                ),
                None => (false, false),
            };
            if same {
                self.append(" ");
                self.append(word);
            } else if plain_tail {
                if let Some(l) = self.spans.last_mut() {
                    l.text.push(' ');
                }
                self.append(word);
            } else {
                let mut w = String::with_capacity(word.len() + 1);
                w.push(' ');
                w.push_str(word);
                self.append(&w);
            }
        } else {
            self.append(word);
        }
        self.has_content = true;
        self.no_space = false;
    }

    /// Appends text in the current style, merging with the previous span
    /// when style and link are identical.
    fn append(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.spans.last_mut() {
            if last.style == self.ctx.style && last.link == self.link {
                last.text.push_str(text);
                return;
            }
        }
        self.spans.push(Span { text: text.to_owned(), style: self.ctx.style, link: self.link.clone() });
    }

    fn line_break(&mut self) {
        if self.ctx.pre {
            self.append("\n");
            self.has_content = true;
            return;
        }
        if !self.has_content {
            return;
        }
        self.pending_space = false;
        self.append("\n");
        self.no_space = true;
    }

    // ----- blocks -----

    fn push_block(&mut self, block: Block) {
        let idx = self.blocks.len();
        for id in self.pending_ids.drain(..) {
            self.anchors.entry(id).or_insert(idx);
        }
        self.blocks.push(block);
    }

    fn new_block(&mut self, kind: BlockKind) -> Block {
        let mut b = Block::new(kind);
        b.align = self.ctx.align;
        b.quote_depth = self.ctx.quote;
        b.list_depth = self.lists.len().min(255) as u8;
        b
    }

    /// Ends the block being built, emitting it unless it is empty.
    fn flush(&mut self) {
        self.has_content = false;
        self.pending_space = false;
        self.no_space = false;
        self.pending_sep = false;
        if self.spans.is_empty() {
            return;
        }
        let mut spans = std::mem::take(&mut self.spans);
        let pre = self.ctx.pre;
        while let Some(last) = spans.last_mut() {
            let keep = if pre { last.text.trim_end_matches('\n').len() } else { last.text.trim_end_matches(['\n', ' ']).len() };
            last.text.truncate(keep);
            if last.text.is_empty() {
                spans.pop();
            } else {
                break;
            }
        }
        if spans.iter().all(|s| s.text.chars().all(char::is_whitespace)) {
            return;
        }
        let kind = if pre {
            BlockKind::Preformatted
        } else if let Some(n) = self.ctx.heading {
            BlockKind::Heading(n)
        } else {
            BlockKind::Paragraph
        };
        let mut block = self.new_block(kind);
        block.spans = spans;
        block.marker = self.pending_marker.take();
        let total: usize = block.spans.iter().map(|s| s.text.len()).sum();
        if matches!(block.kind, BlockKind::Paragraph) && block.align == Align::Default && total <= 48 && is_scene_break(&block.text()) {
            block.align = Align::Center;
        }
        if matches!(block.kind, BlockKind::Heading(_)) && self.first_heading.is_none() {
            let t = block.text().replace('\n', " ");
            self.first_heading = Some(t.trim().to_owned());
        }
        self.push_block(block);
    }

    fn emit_rule(&mut self) {
        let b = self.new_block(BlockKind::Rule);
        self.push_block(b);
    }

    fn emit_image(&mut self, src: &str, alt: &str) {
        let src = src.trim();
        if src.is_empty() || is_external(src) || src.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("data:")) {
            return;
        }
        let (path, _) = resolve_path(self.path, src);
        if path.is_empty() {
            return;
        }
        self.flush();
        let mut b = self.new_block(BlockKind::Image { src: path, alt: collapse_ws(alt) });
        b.marker = self.pending_marker.take();
        self.push_block(b);
    }

    fn register_ids(&mut self, name: &str, attrs: &[(String, String)]) {
        for (k, v) in attrs {
            if (k == "id" || k == "xml:id" || (k == "name" && name == "a")) && !v.is_empty() {
                self.pending_ids.push(v.clone());
            }
        }
    }

    fn link_for(&self, href: &str) -> Option<String> {
        let h = href.trim();
        if h.is_empty() {
            return None;
        }
        if is_external(h) {
            return Some(h.to_owned());
        }
        if has_scheme(h) {
            return None;
        }
        let (p, frag) = resolve_path(self.path, h);
        Some(match frag {
            Some(f) if !f.is_empty() => format!("{p}#{f}"),
            _ => p,
        })
    }

    // ----- tags -----

    /// An element with no content: void, self-closing, or past the depth cap.
    fn empty_element(&mut self, name: &str, attrs: &[(String, String)]) {
        self.implied_close(name);
        if is_block(name) || name == "img" || name == "image" {
            self.flush();
        }
        self.register_ids(name, attrs);
        if self.hidden > 0 {
            return;
        }
        match name {
            "br" => self.line_break(),
            "hr" => self.emit_rule(),
            "img" => {
                if let Some(src) = attr(attrs, "src") {
                    self.emit_image(src, attr(attrs, "alt").unwrap_or(""));
                }
            }
            "image" if self.svg > 0 => {
                if let Some(src) = attr(attrs, "xlink:href").or_else(|| attr(attrs, "href")) {
                    self.emit_image(src, attr(attrs, "alt").unwrap_or(""));
                }
            }
            "td" | "th" => self.pending_sep = true,
            "tr" => self.pending_sep = false,
            _ => {}
        }
    }

    fn start(&mut self, name: &str, attrs: &[(String, String)], self_closing: bool) {
        if self_closing || is_void(name) || self.stack.len() >= MAX_DEPTH {
            self.empty_element(name, attrs);
            return;
        }
        if name == "image" && self.svg > 0 {
            // `<image ...></image>` inside svg: the picture is the element.
            self.empty_element(name, attrs);
            self.stack.push(Frame::new(name, self.ctx, false));
            return;
        }
        self.implied_close(name);
        if name == "body" && self.head_open {
            self.close_head();
        }
        let block = is_block(name);
        if block {
            self.flush();
        }
        self.register_ids(name, attrs);

        let hints = attr(attrs, "style").map(style_hints).unwrap_or_default();
        let cell = matches!(name, "td" | "th");
        let mut f = Frame::new(name, self.ctx, block || cell);
        f.block = block;
        let hide = hints.hidden || attr(attrs, "hidden").is_some() || matches!(name, "template" | "head" | "rp");
        f.hide = hide;

        match name {
            "b" | "strong" => self.ctx.style.bold = true,
            "i" | "em" | "cite" | "dfn" | "var" => self.ctx.style.italic = true,
            "u" | "ins" => self.ctx.style.underline = true,
            "s" | "strike" | "del" => self.ctx.style.strike = true,
            "code" | "kbd" | "tt" | "samp" => self.ctx.style.code = true,
            "sup" => self.ctx.style.sup = true,
            "sub" => self.ctx.style.sub = true,
            "small" => self.ctx.style.small = true,
            "pre" => {
                self.ctx.pre = true;
                self.ctx.style.code = true;
                self.pre_fresh = true;
            }
            "blockquote" => self.ctx.quote = self.ctx.quote.saturating_add(1),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => self.ctx.heading = Some(name.as_bytes()[1] - b'0'),
            "center" => self.ctx.align = Align::Center,
            "a" => {
                if let Some(href) = attr(attrs, "href") {
                    let new = self.link_for(href);
                    f.link = Some(std::mem::replace(&mut self.link, new));
                }
            }
            "q" => {
                if !hide && self.hidden == 0 && self.svg == 0 {
                    f.quote = true;
                    self.emit_word("\u{201C}");
                }
            }
            "ul" | "ol" => {
                let ordered = name == "ol";
                let start = attr(attrs, "start").and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(1);
                self.lists.push(ListState { ordered, next: start });
                f.list = true;
                self.pending_marker = None;
            }
            "li" => {
                if self.lists.is_empty() {
                    self.lists.push(ListState { ordered: false, next: 1 });
                    f.implicit_list = true;
                }
                f.li = true;
                let value = attr(attrs, "value").and_then(|s| s.trim().parse::<i64>().ok());
                let marker = match self.lists.last_mut() {
                    Some(l) if l.ordered => {
                        let n = value.unwrap_or(l.next);
                        l.next = n.saturating_add(1);
                        format!("{n}.")
                    }
                    _ => "\u{2022}".to_owned(),
                };
                self.pending_marker = Some(marker);
            }
            "td" | "th" => self.pending_sep = true,
            "tr" => self.pending_sep = false,
            "svg" => {
                f.svg = true;
                self.svg += 1;
            }
            "head" => {
                f.head = true;
                self.head_open = true;
            }
            "title" if self.svg == 0 => {
                f.title = true;
                self.in_title = true;
            }
            _ => {}
        }
        if hints.bold {
            self.ctx.style.bold = true;
        }
        if hints.italic {
            self.ctx.style.italic = true;
        }
        if hints.underline {
            self.ctx.style.underline = true;
        }
        if hints.strike {
            self.ctx.style.strike = true;
        }
        if block {
            if let Some(a) = hints.align.or_else(|| attr(attrs, "align").and_then(parse_align)) {
                self.ctx.align = a;
            }
        }
        if hide {
            self.hidden += 1;
        }
        self.stack.push(f);
    }

    fn end(&mut self, name: &str) {
        if name == "br" {
            if self.hidden == 0 {
                self.line_break();
            }
            return;
        }
        let name_stops = is_block(name) || matches!(name, "td" | "th");
        let mut found = None;
        let mut i = self.stack.len();
        let mut scanned = 0;
        while i > 0 && scanned < SCAN_LIMIT {
            i -= 1;
            scanned += 1;
            let f = &self.stack[i];
            if f.name == name {
                found = Some(i);
                break;
            }
            if !name_stops && f.stop {
                break;
            }
        }
        if let Some(i) = found {
            while self.stack.len() > i {
                self.pop_frame();
            }
        }
    }

    fn pop_frame(&mut self) {
        let Some(f) = self.stack.pop() else { return };
        if f.block {
            self.flush();
        }
        if f.quote {
            self.pending_space = false;
            self.append("\u{201D}");
            self.has_content = true;
        }
        if f.li || f.list {
            self.pending_marker = None;
        }
        if f.list || f.implicit_list {
            self.lists.pop();
        }
        self.ctx = f.ctx;
        if let Some(l) = f.link {
            self.link = l;
        }
        if f.hide {
            self.hidden = self.hidden.saturating_sub(1);
        }
        if f.svg {
            self.svg = self.svg.saturating_sub(1);
        }
        if f.title {
            self.in_title = false;
        }
        if f.head {
            self.head_open = false;
        }
    }

    fn close_head(&mut self) {
        if let Some(i) = self.stack.iter().rposition(|f| f.head) {
            while self.stack.len() > i {
                self.pop_frame();
            }
        }
        self.head_open = false;
    }

    /// Closes elements that HTML closes implicitly when `name` starts
    /// (`<p>` before `<p>`, `<li>` before `<li>`, ...).
    fn implied_close(&mut self, name: &str) {
        match name {
            "p" | "address" | "article" | "aside" | "blockquote" | "center" | "div" | "dl" | "fieldset" | "figure"
            | "footer" | "form" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "header" | "hr" | "main" | "nav" | "ol"
            | "pre" | "section" | "table" | "ul" => self.close_nearest(&["p"], &[], true),
            "li" => self.close_nearest(&["li"], &["ul", "ol"], false),
            "dt" | "dd" => self.close_nearest(&["dt", "dd"], &["dl"], false),
            "tr" => self.close_nearest(&["tr"], &["table"], false),
            "td" | "th" => self.close_nearest(&["td", "th"], &["tr", "table"], false),
            "thead" | "tbody" | "tfoot" => self.close_nearest(&["thead", "tbody", "tfoot"], &["table"], false),
            _ => {}
        }
    }

    fn close_nearest(&mut self, targets: &[&str], stops: &[&str], inline_only: bool) {
        let mut i = self.stack.len();
        let mut scanned = 0;
        while i > 0 && scanned < 64 {
            i -= 1;
            scanned += 1;
            let f = &self.stack[i];
            let is_target = targets.contains(&f.name.as_str());
            let is_stop = if inline_only { f.stop } else { stops.contains(&f.name.as_str()) };
            if is_target {
                while self.stack.len() > i {
                    self.pop_frame();
                }
                return;
            }
            if is_stop {
                return;
            }
        }
    }
}

// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "OEBPS/ch1.xhtml";

    fn p(html: &str) -> ParsedChapter {
        parse_chapter(html, PATH)
    }

    fn texts(c: &ParsedChapter) -> Vec<String> {
        c.blocks.iter().map(|b| b.text()).collect()
    }

    #[test]
    fn entities_basic_and_numeric() {
        assert_eq!(decode_entities("&amp;&lt;&gt;&quot;&apos;&nbsp;"), "&<>\"'\u{a0}");
        assert_eq!(decode_entities("&#8217; &#x2014; &#X41;"), "\u{2019} \u{2014} A");
        assert_eq!(decode_entities("&#150;&#128;&#147;"), "\u{2013}\u{20AC}\u{201C}");
        assert_eq!(decode_entities("&#0;&#xD800;&#1114112;&#99999999999;"), "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}");
        assert_eq!(decode_entities("&#65 &#65x &#x41g"), "A Ax Ag");
    }

    #[test]
    fn entities_unknown_and_bare() {
        assert_eq!(decode_entities("AT&T &bogus; &amp &#xZZ; & &;"), "AT&T &bogus; &amp &#xZZ; & &;");
        assert_eq!(decode_entities("no entities"), "no entities");
        assert_eq!(decode_entities("trailing &"), "trailing &");
    }

    #[test]
    fn entities_named_table() {
        assert_eq!(decode_entities("&mdash;&ndash;&hellip;&lsquo;&rsquo;&ldquo;&rdquo;"), "\u{2014}\u{2013}\u{2026}\u{2018}\u{2019}\u{201C}\u{201D}");
        assert_eq!(decode_entities("&laquo;&raquo;&copy;&reg;&trade;&deg;&times;&divide;"), "\u{ab}\u{bb}\u{a9}\u{ae}\u{2122}\u{b0}\u{d7}\u{f7}");
        assert_eq!(decode_entities("&frac12;&frac14;&frac34;&sect;&para;&middot;&bull;"), "\u{bd}\u{bc}\u{be}\u{a7}\u{b6}\u{b7}\u{2022}");
        assert_eq!(decode_entities("&dagger;&Dagger;&prime;&Prime;&euro;&pound;&yen;&cent;"), "\u{2020}\u{2021}\u{2032}\u{2033}\u{20ac}\u{a3}\u{a5}\u{a2}");
        assert_eq!(decode_entities("&eacute;&Eacute;&szlig;&ntilde;&uuml;&yuml;&AElig;"), "\u{e9}\u{c9}\u{df}\u{f1}\u{fc}\u{ff}\u{c6}");
        assert_eq!(decode_entities("&alpha;&beta;&Omega;&Sigma;&sigma;&sigmaf;&Rho;"), "\u{3b1}\u{3b2}\u{3a9}\u{3a3}\u{3c3}\u{3c2}\u{3a1}");
        assert_eq!(decode_entities("a&shy;b&zwj;c&ensp;&emsp;&thinsp;"), "ab\u{200d}c\u{2002}\u{2003}\u{2009}");
    }

    #[test]
    fn plain_text_strips_tags() {
        assert_eq!(plain_text("<p>Hello <b>big</b>\n  world &amp; co</p><p>Next</p>"), "Hello big world & co Next");
        assert_eq!(plain_text("a<br/>b<script>x()</script><!-- c -->"), "a b");
        assert_eq!(plain_text("  <i>x</i>y  "), "xy");
    }

    #[test]
    fn paragraphs_and_whitespace() {
        let c = p("<html><body><p>One \n   two\t three</p>\n<p>  <b>Four</b>  </p></body></html>");
        assert_eq!(texts(&c), vec!["One two three", "Four"]);
        assert!(c.blocks.iter().all(|b| b.kind == BlockKind::Paragraph));
        let c = p("<p>one <b> two</b> <i> three </i> </p>");
        assert_eq!(texts(&c), vec!["one two three"]);
        assert!(c.blocks[0].spans.iter().all(|s| !s.text.is_empty()));
    }

    #[test]
    fn nbsp_is_not_collapsed_and_blank_blocks_drop() {
        let c = p("<p>a&nbsp;&nbsp;b</p><p>&nbsp;</p><p>  </p><p></p><p>x</p>");
        assert_eq!(texts(&c), vec!["a\u{a0}\u{a0}b", "x"]);
    }

    #[test]
    fn headings_and_title() {
        let c = p("<body><h1 id=\"t\">Chap <i>One</i></h1><h3>Sub</h3><p>x</p></body>");
        assert_eq!(c.blocks[0].kind, BlockKind::Heading(1));
        assert_eq!(c.blocks[1].kind, BlockKind::Heading(3));
        assert_eq!(c.title, "Chap One");
        let c = p("<html><head><title>  A &amp;\n B </title></head><body><h1>Other</h1></body></html>");
        assert_eq!(c.title, "A & B");
        let c = p("<head><title> </title></head><body><p>x</p></body>");
        assert_eq!(c.title, "");
    }

    #[test]
    fn head_is_skipped() {
        let c = p("<head><meta charset=\"utf-8\"/><title>T</title><style>p{color:red}</style><link rel=a href=b>stray</head><body><p>x</p></body>");
        assert_eq!(c.title, "T");
        assert_eq!(texts(&c), vec!["x"]);
    }

    #[test]
    fn script_style_comment_cdata_doctype_pi() {
        let c = p("<?xml version=\"1.0\"?><!DOCTYPE html PUBLIC \"x\"><!-- <p>no</p> --><p>a</p><script>if (a<b) { s = \"</p>\"; }</script><style>p > b {}</style><p>b<![CDATA[<i>]]>c</p><template><p>t</p></template>");
        assert_eq!(texts(&c), vec!["a", "b<i>c"]);
    }

    #[test]
    fn rule_and_scene_breaks() {
        let c = p("<p>a</p><hr/><p>* * *</p><p>***</p><p>\u{2042}</p><p>b</p>");
        assert_eq!(c.blocks[1].kind, BlockKind::Rule);
        for i in 2..5 {
            assert_eq!(c.blocks[i].kind, BlockKind::Paragraph);
            assert_eq!(c.blocks[i].align, Align::Center);
        }
        assert_eq!(c.blocks[5].align, Align::Default);
        let c = p("<p>a</p><hr class=x><p>b</p>");
        assert_eq!(c.blocks.len(), 3);
    }

    #[test]
    fn preformatted_keeps_whitespace() {
        let c = p("<pre>\n  line1\n    line2\n\nline4\n</pre><p>after</p>");
        assert_eq!(c.blocks[0].kind, BlockKind::Preformatted);
        assert_eq!(c.blocks[0].text(), "  line1\n    line2\n\nline4");
        assert!(c.blocks[0].spans.iter().all(|s| s.style.code));
        let c = p("<pre><code>a  b</code> c</pre>");
        assert_eq!(c.blocks[0].text(), "a  b c");
        let c = p("<pre>x<br/>y</pre>");
        assert_eq!(c.blocks[0].text(), "x\ny");
    }

    #[test]
    fn blockquote_depth() {
        let c = p("<blockquote><p>A</p><blockquote><p>B</p></blockquote><p>C</p></blockquote><p>D</p>");
        let d: Vec<u8> = c.blocks.iter().map(|b| b.quote_depth).collect();
        assert_eq!(d, vec![1, 2, 1, 0]);
    }

    #[test]
    fn unordered_and_nested_lists() {
        let c = p("<ul><li>One</li><li>Two<ul><li>Sub</li></ul></li><li>Three</li></ul><p>out</p>");
        let got: Vec<(String, u8, Option<String>)> = c.blocks.iter().map(|b| (b.text(), b.list_depth, b.marker.clone())).collect();
        let bullet = Some("\u{2022}".to_owned());
        assert_eq!(
            got,
            vec![
                ("One".to_owned(), 1, bullet.clone()),
                ("Two".to_owned(), 1, bullet.clone()),
                ("Sub".to_owned(), 2, bullet.clone()),
                ("Three".to_owned(), 1, bullet),
                ("out".to_owned(), 0, None),
            ]
        );
    }

    #[test]
    fn ordered_lists_start_and_value() {
        let c = p("<ol start=\"3\"><li>a</li><li value=\"10\">b</li><li>c</li></ol><ol><li>x</li></ol>");
        let m: Vec<_> = c.blocks.iter().map(|b| b.marker.clone().unwrap()).collect();
        assert_eq!(m, vec!["3.", "10.", "11.", "1."]);
    }

    #[test]
    fn list_item_continuation_blocks() {
        let c = p("<ul><li><p>First</p><p>Second</p></li><li>Next<br/>line</li></ul>");
        assert_eq!(c.blocks[0].marker.as_deref(), Some("\u{2022}"));
        assert_eq!(c.blocks[1].marker, None);
        assert_eq!(c.blocks[1].list_depth, 1);
        assert_eq!(c.blocks[2].marker.as_deref(), Some("\u{2022}"));
        assert_eq!(c.blocks[2].text(), "Next\nline");
        // Unclosed list items still work.
        let c = p("<ul><li>a<li>b<li>c</ul>");
        assert_eq!(texts(&c), vec!["a", "b", "c"]);
        assert!(c.blocks.iter().all(|b| b.list_depth == 1 && b.marker.is_some()));
    }

    #[test]
    fn inline_styles_and_merging() {
        let c = p("<p>a <b>b</b> <i>c</i><b>d</b><b>e</b> <u>u</u><s>s</s><code>k</code><sup>p</sup><sub>q</sub><small>m</small></p>");
        let b = &c.blocks[0];
        assert_eq!(b.text(), "a b cde usk" .to_owned() + "pqm");
        let find = |t: &str| b.spans.iter().find(|s| s.text.trim() == t).unwrap().style;
        assert!(find("b").bold && !find("b").italic);
        assert!(find("c").italic);
        assert!(find("de").bold);
        assert_eq!(b.spans.iter().filter(|s| s.text.contains('d')).count(), 1);
        assert!(find("u").underline && find("s").strike && find("k").code);
        assert!(find("p").sup && find("q").sub && find("m").small);
        let c = p("<p><em>a</em><strong>b</strong><cite>c</cite><ins>d</ins><del>e</del><kbd>f</kbd><tt>g</tt><samp>h</samp><var>i</var><dfn>j</dfn></p>");
        let s = &c.blocks[0].spans;
        assert!(s[0].style.italic && s[1].style.bold && s[2].style.italic && s[3].style.underline && s[4].style.strike);
        // kbd, tt and samp merge into one code span; var and dfn into one italic span.
        assert_eq!(s.len(), 7);
        assert!(s[5].style.code && s[5].text == "fgh" && s[6].style.italic && s[6].text == "ij");
    }

    #[test]
    fn line_breaks() {
        let c = p("<p>a<br>b<br/>c<BR />d<br> e <br/></p><p><br/>x</p>");
        assert_eq!(texts(&c), vec!["a\nb\nc\nd\ne", "x"]);
    }

    #[test]
    fn links_are_resolved() {
        let c = p("<p><a href=\"ch2.xhtml#s1\">in</a> <a href=\"../Text/a%20b.xhtml\">up</a> <a href=\"https://example.com/x?y=1\">web</a> <a href=\"mailto:a@b.c\">mail</a> <a href=\"javascript:void(0)\">js</a> <a href=\"data:text/plain,x\">d</a> <a href=\"#top\">self</a></p>");
        let spans = &c.blocks[0].spans;
        let link_of = |t: &str| spans.iter().find(|s| s.text.contains(t)).unwrap().link.clone();
        assert_eq!(link_of("in"), Some("OEBPS/ch2.xhtml#s1".to_owned()));
        assert_eq!(link_of("up"), Some("Text/a b.xhtml".to_owned()));
        assert_eq!(link_of("web"), Some("https://example.com/x?y=1".to_owned()));
        assert_eq!(link_of("mail"), Some("mailto:a@b.c".to_owned()));
        assert_eq!(link_of("js"), None);
        assert_eq!(link_of("self"), Some("OEBPS/ch1.xhtml#top".to_owned()));
        assert_eq!(c.blocks[0].text(), "in up web mail js d self");
    }

    #[test]
    fn adjacent_same_link_merges() {
        let c = p("<p><a href=\"x.xhtml\">one</a><a href=\"x.xhtml\"> two</a></p>");
        assert_eq!(c.blocks[0].spans.len(), 1);
        assert_eq!(c.blocks[0].spans[0].text, "one two");
    }

    #[test]
    fn q_makes_curly_quotes() {
        let c = p("<p>He said <q>go <q>now</q></q>.</p>");
        assert_eq!(c.blocks[0].text(), "He said \u{201C}go \u{201C}now\u{201D}\u{201D}.");
    }

    #[test]
    fn style_hints_and_alignment() {
        let c = p("<p style=\"text-align: right; font-weight: 700\">x</p><p align=\"CENTER\">y</p><center><p>z</p></center><div style=\"text-align:left\"><p>w</p></div>");
        assert_eq!(c.blocks[0].align, Align::Right);
        assert!(c.blocks[0].spans[0].style.bold);
        assert_eq!(c.blocks[1].align, Align::Center);
        assert_eq!(c.blocks[2].align, Align::Center);
        assert_eq!(c.blocks[3].align, Align::Left);
        let c = p("<p><span style=\"font-style: italic\">i</span><span style=\"text-decoration: underline\">u</span><span style=\"text-decoration:line-through\">s</span><span style=\"font-weight:bold\">b</span><span style=\"font-variant: small-caps\">c</span></p>");
        let s = &c.blocks[0].spans;
        assert!(s[0].style.italic && s[1].style.underline && s[2].style.strike && s[3].style.bold);
        assert_eq!(s[4].style, SpanStyle::default());
    }

    #[test]
    fn display_none_is_skipped() {
        let c = p("<p>a<span style=\"display:none\">hidden <b>bold</b></span>b</p><div style=\"display: none\"><p>x</p></div><p hidden>h</p><p>y</p>");
        assert_eq!(texts(&c), vec!["ab", "y"]);
    }

    #[test]
    fn div_and_body_text_become_paragraphs() {
        let c = p("<body>loose <b>text</b><div>in div<p>para</p>tail</div><section><div>deep</div></section></body>");
        assert_eq!(texts(&c), vec!["loose text", "in div", "para", "tail", "deep"]);
    }

    #[test]
    fn table_rows_are_paragraphs() {
        let c = p("<table><thead><tr><th>H1</th><th>H2</th></tr></thead><tbody><tr><td>A</td>\n<td> B </td><td></td></tr><tr><td></td><td>D</td></tr></tbody></table>");
        assert_eq!(texts(&c), vec!["H1 | H2", "A | B", "D"]);
    }

    #[test]
    fn definition_list_and_figure() {
        let c = p("<dl><dt>Term</dt><dd>Def</dd></dl><figure><img src=\"a.png\" alt=\"A\"/><figcaption>Cap</figcaption></figure>");
        assert_eq!(c.blocks[0].text(), "Term");
        assert_eq!(c.blocks[1].text(), "Def");
        assert!(matches!(c.blocks[2].kind, BlockKind::Image { .. }));
        assert_eq!(c.blocks[3].text(), "Cap");
    }

    #[test]
    fn image_splits_paragraph() {
        let c = p("<p>Before <img src=\"../images/a%20b.png\" alt=\" A  pic \"/> after</p>");
        assert_eq!(c.blocks.len(), 3);
        assert_eq!(c.blocks[0].text(), "Before");
        assert_eq!(c.blocks[1].kind, BlockKind::Image { src: "images/a b.png".into(), alt: "A pic".into() });
        assert!(c.blocks[1].spans.is_empty());
        assert_eq!(c.blocks[2].text(), "after");
    }

    #[test]
    fn images_skipped_when_unusable() {
        let c = p("<p><img src=\"data:image/png;base64,AAAA\"/><img src=\"\"/><img alt=\"x\"/><img src=\"http://e.com/a.png\"/>t</p>");
        assert_eq!(texts(&c), vec!["t"]);
        assert_eq!(c.blocks.len(), 1);
    }

    #[test]
    fn svg_cover_image() {
        let c = p("<body><div><svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 1 1\"><title>Cover</title><text>nope</text><image width=\"1\" height=\"1\" xlink:href=\"cover.jpg\"/></svg></div></body>");
        assert_eq!(c.blocks.len(), 1);
        assert_eq!(c.blocks[0].kind, BlockKind::Image { src: "OEBPS/cover.jpg".into(), alt: String::new() });
        assert_eq!(c.title, "");
        let c = p("<svg><image href=\"x/y.png\"></image></svg>");
        assert_eq!(c.blocks[0].kind, BlockKind::Image { src: "OEBPS/x/y.png".into(), alt: String::new() });
    }

    #[test]
    fn math_text_passes_through() {
        let c = p("<p>x <math><mi>a</mi><mo>+</mo><mn>1</mn></math> y</p>");
        assert_eq!(texts(&c), vec!["x a+1 y"]);
    }

    #[test]
    fn malformed_markup() {
        assert_eq!(texts(&p("<p>one<p>two<p>three")), vec!["one", "two", "three"]);
        assert_eq!(texts(&p("<div><p>a</div></div></p>text")), vec!["a", "text"]);
        assert_eq!(texts(&p("<p>hello</p><a href=\"x")), vec!["hello"]);
        assert_eq!(texts(&p("<p>hi <b")), vec!["hi"]);
        assert_eq!(texts(&p("<p>hi <b>bold")), vec!["hi bold"]);
        assert_eq!(texts(&p("<p>a < b and 3<4 <</p>")), vec!["a < b and 3<4 <"]);
        assert_eq!(texts(&p("<p>fish & chips &amp; more &unknown;</p>")), vec!["fish & chips & more &unknown;"]);
        assert_eq!(texts(&p("<b><i>x</b>y</i><p>z</p>")), vec!["xy", "z"]);
        assert_eq!(texts(&p("")), Vec::<String>::new());
        assert_eq!(texts(&p("</p></div><p>ok</p>")), vec!["ok"]);
    }

    #[test]
    fn uppercase_and_unquoted_attributes() {
        let c = p("<P CLASS=\"x\" ALIGN=CENTER>Hi <B>there</B> <A HREF=ch2.xhtml#a>go</A></P>");
        assert_eq!(c.blocks[0].align, Align::Center);
        assert_eq!(c.blocks[0].text(), "Hi there go");
        assert!(c.blocks[0].spans.iter().any(|s| s.style.bold && s.text.trim() == "there"));
        assert_eq!(c.blocks[0].spans.last().unwrap().link.as_deref(), Some("OEBPS/ch2.xhtml#a"));
        let c = p("<IMG SRC=pic.png ALT=hello>");
        assert_eq!(c.blocks[0].kind, BlockKind::Image { src: "OEBPS/pic.png".into(), alt: "hello".into() });
    }

    #[test]
    fn anchors_basic_and_wrappers() {
        let c = p("<div id=\"w\"><p id=\"a\">x</p><p>y <span id=\"in\">z</span></p></div><a id=\"top\"/><p><a name=\"nm\"></a>q</p><a id=\"end\"></a>");
        assert_eq!(c.anchors["w"], 0);
        assert_eq!(c.anchors["a"], 0);
        assert_eq!(c.anchors["in"], 1);
        assert_eq!(c.anchors["top"], 2);
        assert_eq!(c.anchors["nm"], 2);
        assert_eq!(c.anchors["end"], 2);
        let c = p("<p id=\"d\">1</p><p id=\"d\">2</p>");
        assert_eq!(c.anchors["d"], 0);
    }

    #[test]
    fn footnote_pattern() {
        let c = p("<p>Text<a href=\"#fn1\" id=\"r1\"><sup>1</sup></a> more.</p><aside id=\"fn1\" epub:type=\"footnote\"><p>1. The note. <a href=\"#r1\">back</a></p></aside>");
        assert_eq!(c.blocks.len(), 2);
        let s = &c.blocks[0].spans;
        assert_eq!(s[0].text, "Text");
        assert_eq!(s[1].text, "1");
        assert!(s[1].style.sup);
        assert_eq!(s[1].link.as_deref(), Some("OEBPS/ch1.xhtml#fn1"));
        assert_eq!(s[2].text, " more.");
        assert_eq!(c.blocks[0].text(), "Text1 more.");
        assert_eq!(c.anchors["r1"], 0);
        assert_eq!(c.anchors["fn1"], 1);
        assert_eq!(c.blocks[1].spans.last().unwrap().link.as_deref(), Some("OEBPS/ch1.xhtml#r1"));
    }

    #[test]
    fn paragraph_with_image_keeps_ids() {
        let c = p("<p id=\"pp\">See <img id=\"im\" src=\"i.png\"/> here</p>");
        assert_eq!(c.blocks.len(), 3);
        assert_eq!(c.anchors["pp"], 0);
        assert_eq!(c.anchors["im"], 1);
    }

    #[test]
    fn big_input_is_linear_and_pathological_nesting_is_safe() {
        let unit = "<p class=\"x\">word &amp; <b>bold</b> text, more &mdash; words here.</p>\n";
        let n = 1_000_000 / unit.len() + 1;
        let html = unit.repeat(n);
        let start = std::time::Instant::now();
        let c = p(&html);
        assert_eq!(c.blocks.len(), n);
        assert!(start.elapsed().as_secs() < 10);

        let deep = format!("{}x{}", "<div>".repeat(20_000), "</i>".repeat(20_000));
        assert_eq!(texts(&p(&deep)), vec!["x"]);
        let spans = format!("<p>{}x{}</p>", "<span>".repeat(20_000), "</b>".repeat(20_000));
        assert_eq!(texts(&p(&spans)), vec!["x"]);
        let lt = "<".repeat(100_000);
        assert_eq!(p(&lt).blocks.len(), 1);
    }

    #[test]
    fn never_panics_on_truncation() {
        let doc = "\u{feff}<?xml version=\"1.0\"?><!DOCTYPE html><html xmlns=\"x\"><head><title>T\u{e9}</title></head><body><h1 id=\"h\">H\u{4e2d}\u{6587}</h1><p style=\"text-align:center\">a&amp;b &#x2014; <a href='x#y'>l\u{1f600}</a><img src=\"a.png\"/><br/></p><!-- c --><![CDATA[x]]><ul><li>a</li></ul><svg><image xlink:href=\"c.jpg\"/></svg><script>1<2</script></body></html>";
        for (i, _) in doc.char_indices().chain(std::iter::once((doc.len(), ' '))) {
            let part = &doc[..i];
            let _ = p(part);
            let _ = plain_text(part);
            let _ = decode_entities(part);
        }
    }
}
