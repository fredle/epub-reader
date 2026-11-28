//! Opens an EPUB file into a `Book`: the zip container, the package (OPF),
//! the spine's chapters, the table of contents and the cover.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;

use roxmltree::{Document, Node, ParsingOptions};

use crate::book::{Book, Chapter, ImageSource, Meta, TocEntry, resolve_path};
use crate::html::ParsedChapter;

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
        match self {
            EpubError::Io(why) => write!(f, "The file could not be read: {why}"),
            EpubError::NotEpub(_) => write!(
                f,
                "This file is not a readable EPUB book. It may be damaged, or it may be a different kind of file."
            ),
            EpubError::Drm => write!(
                f,
                "This book is copy-protected (DRM), so it can only be opened in the shop's own app."
            ),
            EpubError::Empty => write!(f, "This book opened, but it has no text to read."),
        }
    }
}

/// Reads and parses the whole book (all chapters). Safe to call off the UI
/// thread. `meta.title` falls back to the file name without extension.
pub fn open(path: &Path) -> Result<Book, EpubError> {
    let bytes = std::fs::read(path).map_err(|e| {
        let why = match e.kind() {
            std::io::ErrorKind::NotFound => "the file was not found; it may have been moved or deleted".to_owned(),
            std::io::ErrorKind::PermissionDenied => "Windows would not let this app open it".to_owned(),
            _ => e.to_string(),
        };
        EpubError::Io(why)
    })?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    open_bytes(bytes, &stem)
}

/// Same, from bytes already in memory. `fallback_title` is used when the
/// package has no title.
pub fn open_bytes(bytes: Vec<u8>, fallback_title: &str) -> Result<Book, EpubError> {
    open_with(bytes, fallback_title, &|text, path| crate::html::parse_chapter(text, path))
}

// ---------------------------------------------------------------- zip access

type Names = HashMap<String, usize>;

fn norm_name(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches('/').to_lowercase()
}

fn build_names(ar: &zip::ZipArchive<Cursor<&[u8]>>) -> Names {
    let mut names = Names::new();
    for i in 0..ar.len() {
        if let Some(n) = ar.name_for_index(i) {
            if n.ends_with('/') {
                continue;
            }
            let key = norm_name(n);
            let decoded = norm_name(&crate::book::percent_decode(n));
            names.entry(key.clone()).or_insert(i);
            if decoded != key {
                names.entry(decoded).or_insert(i);
            }
        }
    }
    names
}

fn lookup(names: &Names, path: &str) -> Option<usize> {
    let key = norm_name(path);
    if let Some(&i) = names.get(&key) {
        return Some(i);
    }
    names.get(&norm_name(&crate::book::percent_decode(path))).copied()
}

fn read_index(ar: &mut zip::ZipArchive<Cursor<&[u8]>>, index: usize) -> Option<Vec<u8>> {
    let mut file = ar.by_index(index).ok()?;
    let mut out = Vec::with_capacity(file.size().min(64 << 20) as usize);
    file.read_to_end(&mut out).ok()?;
    Some(out)
}

struct Package<'a> {
    ar: zip::ZipArchive<Cursor<&'a [u8]>>,
    names: Names,
}

impl Package<'_> {
    fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let i = lookup(&self.names, path)?;
        read_index(&mut self.ar, i)
    }

    fn read_text(&mut self, path: &str) -> Option<String> {
        self.read(path).map(|b| decode_text(&b))
    }

    fn has(&self, path: &str) -> bool {
        lookup(&self.names, path).is_some()
    }
}

// ------------------------------------------------------------------ decoding

/// UTF-8 (BOM stripped), UTF-16 with a BOM, else lossy UTF-8, else Latin-1.
fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    let utf16 = |rest: &[u8], le: bool| {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => {
            // Mostly-UTF-8 with a few stray bytes reads best lossily; a file
            // with many invalid bytes is almost certainly Latin-1.
            let lossy = String::from_utf8_lossy(bytes);
            let bad = lossy.matches('\u{FFFD}').count();
            if bad * 50 < bytes.len().max(1) {
                lossy.into_owned()
            } else {
                bytes.iter().map(|&b| b as char).collect()
            }
        }
    }
}

fn parse_xml(text: &str) -> Option<Document<'_>> {
    let text = text.trim_start_matches('\u{feff}');
    Document::parse_with_options(text, ParsingOptions { allow_dtd: true, ..Default::default() }).ok()
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is(n: &Node, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name
}

fn node_text(n: Node) -> String {
    collapse(&n.descendants().filter(|d| d.is_text()).map(|d| d.text().unwrap_or("")).collect::<String>())
}

fn child<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| is(c, name))
}

fn attr<'a>(n: &Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}

// --------------------------------------------------------------- the package

struct Item {
    id: String,
    href: String,
    media: String,
    props: String,
}

impl Item {
    fn has_prop(&self, p: &str) -> bool {
        self.props.split_whitespace().any(|x| x == p)
    }

    fn is_html(&self) -> bool {
        let m = self.media.to_ascii_lowercase();
        if m.is_empty() {
            let h = self.href.to_ascii_lowercase();
            return h.ends_with(".xhtml") || h.ends_with(".html") || h.ends_with(".htm") || h.ends_with(".xml");
        }
        m == "application/xhtml+xml" || m == "text/html" || m == "application/xml" || m == "text/xml"
    }

    fn is_image(&self) -> bool {
        self.media.to_ascii_lowercase().starts_with("image/")
    }
}

fn container_rootfile(pkg: &mut Package) -> Option<String> {
    if let Some(text) = pkg.read_text("META-INF/container.xml") {
        if let Some(doc) = parse_xml(&text) {
            let path = doc
                .descendants()
                .find(|n| is(n, "rootfile") && attr(n, "full-path").is_some_and(|p| !p.trim().is_empty()))
                .and_then(|n| attr(&n, "full-path").map(|p| p.trim().to_owned()));
            if let Some(p) = path {
                if pkg.has(&p) {
                    return Some(p);
                }
            }
        }
    }
    let mut opfs: Vec<&String> = pkg.names.keys().filter(|n| n.ends_with(".opf")).collect();
    opfs.sort();
    let key = opfs.first().map(|s| (*s).clone())?;
    // The map holds lowercase names; recover the real name through the index.
    let idx = pkg.names[&key];
    pkg.ar.name_for_index(idx).map(|s| s.to_owned())
}

/// Err(Drm) when something other than a font is encrypted.
fn check_drm(pkg: &mut Package) -> Result<(), EpubError> {
    const FONT_ALGORITHMS: [&str; 2] = ["http://www.idpf.org/2008/embedding", "http://ns.adobe.com/pdf/enc#RC"];
    if pkg.has("META-INF/sinf.xml") {
        return Err(EpubError::Drm);
    }
    if let Some(text) = pkg.read_text("META-INF/encryption.xml") {
        if let Some(doc) = parse_xml(&text) {
            for data in doc.descendants().filter(|n| is(n, "EncryptedData")) {
                let alg = data
                    .descendants()
                    .find(|n| is(n, "EncryptionMethod"))
                    .and_then(|n| attr(&n, "Algorithm"))
                    .unwrap_or("")
                    .trim();
                if !FONT_ALGORITHMS.contains(&alg) {
                    return Err(EpubError::Drm);
                }
            }
        }
    }
    Ok(())
}

struct Opf {
    meta: Meta,
    manifest: Vec<Item>,
    /// (idref, linear) in order.
    spine: Vec<String>,
    spine_toc: Option<String>,
    cover_meta: Option<String>,
}

fn parse_opf(text: &str, opf_path: &str, fallback: &str) -> Option<Opf> {
    let doc = parse_xml(text)?;
    let package = doc.descendants().find(|n| is(n, "package"))?;

    let mut meta = Meta::default();
    let mut authors: Vec<String> = Vec::new();
    let mut cover_meta = None;
    if let Some(md) = child(package, "metadata") {
        for n in md.children().filter(|n| n.is_element()) {
            let text = node_text(n);
            match n.tag_name().name() {
                "title" if meta.title.is_empty() => meta.title = text,
                "creator" if !text.is_empty() => authors.push(text),
                "language" if meta.language.is_empty() => meta.language = text,
                "publisher" if meta.publisher.is_empty() => meta.publisher = text,
                "identifier" if meta.identifier.is_empty() => meta.identifier = text,
                "description" if meta.description.is_empty() => {
                    let raw: String = n.descendants().filter(|d| d.is_text()).map(|d| d.text().unwrap_or("")).collect();
                    meta.description = collapse(&crate::html::plain_text(&raw));
                }
                "meta" if attr(&n, "name") == Some("cover") => {
                    cover_meta = attr(&n, "content").map(|s| s.trim().to_owned());
                }
                _ => {}
            }
        }
    }
    meta.author = authors.join(", ");
    if meta.title.is_empty() {
        let f = collapse(fallback);
        meta.title = if f.is_empty() { "Untitled book".to_owned() } else { f };
    }

    let mut manifest = Vec::new();
    if let Some(m) = child(package, "manifest") {
        for it in m.children().filter(|n| is(n, "item")) {
            let (Some(id), Some(href)) = (attr(&it, "id"), attr(&it, "href")) else { continue };
            if href.trim().is_empty() {
                continue;
            }
            manifest.push(Item {
                id: id.to_owned(),
                href: resolve_path(opf_path, href.trim()).0,
                media: attr(&it, "media-type").unwrap_or("").trim().to_owned(),
                props: attr(&it, "properties").unwrap_or("").to_owned(),
            });
        }
    }

    let mut spine = Vec::new();
    let mut spine_toc = None;
    if let Some(s) = child(package, "spine") {
        spine_toc = attr(&s, "toc").map(|t| t.trim().to_owned());
        for r in s.children().filter(|n| is(n, "itemref")) {
            if let Some(id) = attr(&r, "idref") {
                spine.push(id.trim().to_owned());
            }
        }
    }
    Some(Opf { meta, manifest, spine, spine_toc, cover_meta })
}

// ----------------------------------------------------------------- the build

fn open_with(
    bytes: Vec<u8>,
    fallback_title: &str,
    parse: &dyn Fn(&str, &str) -> ParsedChapter,
) -> Result<Book, EpubError> {
    let data = Arc::new(bytes);
    let ar = zip::ZipArchive::new(Cursor::new(data.as_slice()))
        .map_err(|_| EpubError::NotEpub("not a zip file".into()))?;
    let names = build_names(&ar);
    let names_shared = Arc::new(names.clone());
    let mut pkg = Package { ar, names };

    check_drm(&mut pkg)?;

    let opf_path = container_rootfile(&mut pkg).ok_or_else(|| EpubError::NotEpub("no package file".into()))?;
    let opf_text = pkg.read_text(&opf_path).ok_or_else(|| EpubError::NotEpub("package file unreadable".into()))?;
    let opf = parse_opf(&opf_text, &opf_path, fallback_title)
        .ok_or_else(|| EpubError::NotEpub("package file is not valid".into()))?;

    // Chapters.
    let mut chapters: Vec<Chapter> = Vec::new();
    for idref in &opf.spine {
        let Some(item) = opf.manifest.iter().find(|i| &i.id == idref) else { continue };
        if !item.is_html() {
            continue;
        }
        let Some(raw) = pkg.read(&item.href) else { continue };
        // Use the real entry name so links and images resolve consistently.
        let zip_path = lookup(&pkg.names, &item.href)
            .and_then(|i| pkg.ar.name_for_index(i).map(|s| s.to_owned()))
            .unwrap_or_else(|| item.href.clone());
        let parsed = parse(&decode_text(&raw), &zip_path);
        chapters.push(Chapter {
            href: zip_path,
            title: collapse(&parsed.title),
            blocks: parsed.blocks,
            anchors: parsed.anchors,
        });
    }
    if chapters.is_empty() {
        return Err(EpubError::NotEpub("the book lists no readable chapters".into()));
    }
    if chapters.iter().all(|c| c.blocks.is_empty()) {
        return Err(EpubError::Empty);
    }

    let toc = build_toc(&mut pkg, &opf, &chapters);
    let cover = find_cover(&mut pkg, &opf, &chapters);

    let shared = Arc::clone(&data);
    let images = ImageSource::new(move |path| {
        let mut ar = zip::ZipArchive::new(Cursor::new(shared.as_slice())).ok()?;
        let i = lookup(&names_shared, path)?;
        read_index(&mut ar, i)
    });

    Ok(Book { meta: opf.meta, chapters, toc, cover, images })
}

// ---------------------------------------------------------------------- TOC

/// (title, depth, href as written) before it is tied to a chapter.
type RawEntry = (String, u8, String);

fn build_toc(pkg: &mut Package, opf: &Opf, chapters: &[Chapter]) -> Vec<TocEntry> {
    let mut raw: Option<(String, Vec<RawEntry>)> = None;

    if let Some(nav) = opf.manifest.iter().find(|i| i.has_prop("nav")) {
        if let Some(text) = pkg.read_text(&nav.href) {
            let entries = nav_entries(&text);
            if !entries.is_empty() {
                raw = Some((nav.href.clone(), entries));
            }
        }
    }
    if raw.is_none() {
        let ncx = opf
            .spine_toc
            .as_ref()
            .and_then(|id| opf.manifest.iter().find(|i| &i.id == id))
            .or_else(|| opf.manifest.iter().find(|i| i.media == "application/x-dtbncx+xml"));
        if let Some(ncx) = ncx {
            if let Some(text) = pkg.read_text(&ncx.href) {
                let entries = ncx_entries(&text);
                if !entries.is_empty() {
                    raw = Some((ncx.href.clone(), entries));
                }
            }
        }
    }
    let Some((base, entries)) = raw else { return Vec::new() };

    let by_path: HashMap<String, usize> = chapters
        .iter()
        .enumerate()
        .rev()
        .map(|(i, c)| (norm_name(&c.href), i))
        .collect();
    let mut out = Vec::new();
    for (title, depth, href) in entries {
        let title = collapse(&title);
        if title.is_empty() {
            continue;
        }
        let (path, frag) = resolve_path(&base, &href);
        let Some(&chapter) = by_path.get(&norm_name(&path)) else { continue };
        let block = frag.and_then(|f| chapters[chapter].anchors.get(&f).copied()).unwrap_or(0);
        out.push(TocEntry { title, depth, chapter, block });
    }
    out
}

fn nav_entries(text: &str) -> Vec<RawEntry> {
    if let Some(doc) = parse_xml(text) {
        let navs: Vec<Node> = doc.descendants().filter(|n| is(n, "nav")).collect();
        let nav = navs
            .iter()
            .find(|n| attr(n, "type").is_some_and(|t| t.split_whitespace().any(|x| x == "toc")))
            .or_else(|| navs.first());
        if let Some(nav) = nav {
            let mut out = Vec::new();
            for ol in nav.children().filter(|n| is(n, "ol")) {
                walk_ol(ol, 0, &mut out);
            }
            return out;
        }
        return Vec::new();
    }
    scan_nav(text)
}

fn walk_ol(ol: Node, depth: u8, out: &mut Vec<RawEntry>) {
    for li in ol.children().filter(|n| is(n, "li")) {
        // The item's own link, possibly wrapped in a span, but not one that
        // belongs to a nested list.
        let link = li.descendants().find(|c| {
            is(c, "a") && attr(c, "href").is_some() && !c.ancestors().take_while(|x| *x != li).any(|x| is(&x, "ol"))
        });
        if let Some(a) = link {
            out.push((node_text(a), depth, attr(&a, "href").unwrap_or("").to_owned()));
        }
        for nested in li.children().filter(|n| is(n, "ol")) {
            walk_ol(nested, depth.saturating_add(1), out);
        }
    }
}

/// Tolerant fallback for a nav document roxmltree rejects (HTML entities,
/// stray markup): walks the tags by hand, tracking `<ol>` depth.
fn scan_nav(text: &str) -> Vec<RawEntry> {
    let lower = text.to_ascii_lowercase();
    // Pick the toc nav, else the first.
    let mut start = 0;
    let mut end = text.len();
    let mut found = false;
    let mut from = 0;
    while let Some(p) = lower[from..].find("<nav") {
        let s = from + p;
        let tag_end = lower[s..].find('>').map(|e| s + e).unwrap_or(lower.len());
        let tag = &lower[s..tag_end];
        let e = lower[s..].find("</nav").map(|e| s + e).unwrap_or(lower.len());
        if !found {
            start = s;
            end = e;
            found = true;
        }
        if tag.contains("toc") {
            start = s;
            end = e;
            break;
        }
        from = tag_end.min(lower.len());
        if from >= lower.len() {
            break;
        }
    }
    let region = &text[start..end];
    let lregion = &lower[start..end];
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut i = 0;
    while let Some(p) = lregion[i..].find('<') {
        let s = i + p;
        let Some(e) = lregion[s..].find('>') else { break };
        let tag = &lregion[s + 1..s + e];
        i = s + e + 1;
        if tag.starts_with("ol") && (tag.len() == 2 || tag.as_bytes()[2].is_ascii_whitespace()) {
            depth += 1;
        } else if tag.starts_with("/ol") {
            depth -= 1;
        } else if tag.starts_with('a') && tag.len() > 1 && tag.as_bytes()[1].is_ascii_whitespace() {
            let real_tag = &region[s + 1..s + e];
            let Some(href) = attr_value(real_tag, "href") else { continue };
            let close = lregion[i..].find("</a").map(|c| i + c).unwrap_or(lregion.len());
            let inner = &region[i..close];
            let mut plain = String::new();
            let mut in_tag = false;
            for ch in inner.chars() {
                match ch {
                    '<' => in_tag = true,
                    '>' => in_tag = false,
                    c if !in_tag => plain.push(c),
                    _ => {}
                }
            }
            out.push((crate::html::decode_entities(&plain), (depth - 1).clamp(0, 250) as u8, crate::html::decode_entities(&href)));
            i = close;
        }
    }
    out
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = lower[from..].find(name) {
        let s = from + p;
        let before_ok = s == 0 || lower.as_bytes()[s - 1].is_ascii_whitespace();
        let rest = tag[s + name.len()..].trim_start();
        if before_ok {
            if let Some(rest) = rest.strip_prefix('=') {
                let rest = rest.trim_start();
                let q = rest.chars().next()?;
                if q == '"' || q == '\'' {
                    let inner = &rest[1..];
                    return inner.find(q).map(|e| inner[..e].to_owned());
                }
                let e = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
                return Some(rest[..e].to_owned());
            }
        }
        from = s + name.len();
    }
    None
}

fn ncx_entries(text: &str) -> Vec<RawEntry> {
    let Some(doc) = parse_xml(text) else { return Vec::new() };
    let Some(map) = doc.descendants().find(|n| is(n, "navMap")) else { return Vec::new() };
    let mut out = Vec::new();
    fn walk(parent: Node, depth: u8, out: &mut Vec<RawEntry>) {
        for p in parent.children().filter(|n| is(n, "navPoint")) {
            let title = child(p, "navLabel").and_then(|l| child(l, "text")).map(node_text).unwrap_or_default();
            let src = child(p, "content").and_then(|c| attr(&c, "src")).unwrap_or("");
            if !src.is_empty() {
                out.push((title, depth, src.to_owned()));
            }
            walk(p, depth.saturating_add(1), out);
        }
    }
    walk(map, 0, &mut out);
    out
}

// -------------------------------------------------------------------- cover

fn find_cover(pkg: &mut Package, opf: &Opf, chapters: &[Chapter]) -> Option<Vec<u8>> {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(i) = opf.manifest.iter().find(|i| i.has_prop("cover-image")) {
        candidates.push(i.href.clone());
    }
    if let Some(id) = &opf.cover_meta {
        if let Some(i) = opf.manifest.iter().find(|i| &i.id == id && i.is_image()) {
            candidates.push(i.href.clone());
        }
    }
    for i in opf.manifest.iter().filter(|i| i.is_image()) {
        if i.id.to_lowercase().contains("cover") || i.href.to_lowercase().contains("cover") {
            candidates.push(i.href.clone());
        }
    }
    if let Some(first) = chapters.first() {
        for b in &first.blocks {
            if let crate::book::BlockKind::Image { src, .. } = &b.kind {
                candidates.push(src.clone());
                break;
            }
        }
    }
    candidates.into_iter().find_map(|p| pkg.read(&p).filter(|b| !b.is_empty()))
}

// -------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Block, BlockKind};
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    /// A tiny stand-in for the real HTML parser: each `<p>` is a paragraph,
    /// `<p id="x">` records an anchor, `<img src>` is an image block.
    fn fake(text: &str, path: &str) -> ParsedChapter {
        let mut p = ParsedChapter::default();
        if let (Some(a), Some(b)) = (text.find("<title>"), text.find("</title>")) {
            p.title = text[a + 7..b].to_owned();
        }
        for part in text.split("<p").skip(1) {
            let Some(gt) = part.find('>') else { continue };
            let tag = &part[..gt];
            let body = part[gt + 1..].split("</p>").next().unwrap_or("");
            if let Some(src) = body.split("<img src=\"").nth(1).and_then(|s| s.split('"').next()) {
                p.blocks.push(Block::new(BlockKind::Image { src: resolve_path(path, src).0, alt: String::new() }));
            } else {
                p.blocks.push(Block::paragraph(body));
            }
            if let Some(id) = tag.split("id=\"").nth(1).and_then(|s| s.split('"').next()) {
                p.anchors.insert(id.to_owned(), p.blocks.len() - 1);
            }
        }
        p
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    const CONTAINER: &str = r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;

    fn chapter(title: &str, paras: &[&str]) -> String {
        let body: String = paras.iter().map(|p| format!("<p>{p}</p>")).collect();
        format!("<html><head><title>{title}</title></head><body>{body}</body></html>")
    }

    fn opf(manifest: &str, spine_attrs: &str, spine: &str, extra_meta: &str) -> String {
        format!(
            r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>The Book</dc:title><dc:creator>A. One</dc:creator><dc:creator>B. Two</dc:creator>
<dc:language>en</dc:language><dc:identifier id="id">urn:x</dc:identifier>{extra_meta}</metadata>
<manifest>{manifest}</manifest><spine {spine_attrs}>{spine}</spine></package>"#
        )
    }

    fn basic_files(opf_text: &str) -> Vec<(String, Vec<u8>)> {
        vec![
            ("mimetype".into(), b"application/epub+zip".to_vec()),
            ("META-INF/container.xml".into(), CONTAINER.as_bytes().to_vec()),
            ("OEBPS/content.opf".into(), opf_text.as_bytes().to_vec()),
            ("OEBPS/ch1.xhtml".into(), chapter("One", &["Hello", "World"]).into_bytes()),
            ("OEBPS/ch2.xhtml".into(), chapter("Two", &["<b>x</b>"]).into_bytes()),
        ]
    }

    fn build(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let refs: Vec<(&str, &[u8])> = files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
        zip_of(&refs)
    }

    fn open_fake(files: &[(String, Vec<u8>)]) -> Result<Book, EpubError> {
        open_with(build(files), "fallback", &fake)
    }

    const M2: &str = r#"<item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
<item id="ch2" href="ch2.xhtml" media-type="application/xhtml+xml"/>"#;
    const S2: &str = r#"<itemref idref="ch1"/><itemref idref="ch2"/>"#;

    #[test]
    fn epub2_with_nested_ncx() {
        let manifest = format!(r#"{M2}<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>"#);
        let mut files = basic_files(&opf(&manifest, r#"toc="ncx""#, S2, ""));
        files.push((
            "OEBPS/toc.ncx".into(),
            br##"<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap>
<navPoint id="a"><navLabel><text>  Part
 One </text></navLabel><content src="ch1.xhtml"/>
  <navPoint id="b"><navLabel><text>Inner</text></navLabel><content src="ch2.xhtml#x"/></navPoint>
</navPoint>
<navPoint id="c"><navLabel><text>Gone</text></navLabel><content src="missing.xhtml"/></navPoint>
</navMap></ncx>"##
                .to_vec(),
        ));
        files[4].1 = b"<html><title>Two</title><p>a</p><p id=\"x\">b</p></html>".to_vec();
        let book = open_fake(&files).unwrap();
        assert_eq!(book.meta.title, "The Book");
        assert_eq!(book.meta.author, "A. One, B. Two");
        assert_eq!(book.chapters.len(), 2);
        assert_eq!(book.chapters[0].href, "OEBPS/ch1.xhtml");
        assert_eq!(book.chapters[0].title, "One");
        assert_eq!(
            book.toc,
            vec![
                TocEntry { title: "Part One".into(), depth: 0, chapter: 0, block: 0 },
                TocEntry { title: "Inner".into(), depth: 1, chapter: 1, block: 1 },
            ]
        );
    }

    #[test]
    fn epub3_nav_nested() {
        let manifest = format!(r#"{M2}<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#);
        let mut files = basic_files(&opf(&manifest, "", S2, ""));
        files.push((
            "OEBPS/nav.xhtml".into(),
            br##"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>
<nav epub:type="landmarks"><ol><li><a href="ch2.xhtml">Landmark</a></li></ol></nav>
<nav epub:type="toc"><ol>
<li><a href="ch1.xhtml">One</a><ol><li><a href="ch1.xhtml#m">Deep</a></li></ol></li>
<li><span>Two</span></li>
<li><a href="ch2.xhtml">Two</a></li></ol></nav></body></html>"##
                .to_vec(),
        ));
        files[3].1 = b"<html><title>One</title><p>a</p><p id=\"m\">b</p></html>".to_vec();
        let book = open_fake(&files).unwrap();
        let t: Vec<_> = book.toc.iter().map(|e| (e.title.as_str(), e.depth, e.chapter, e.block)).collect();
        assert_eq!(t, vec![("One", 0, 0, 0), ("Deep", 1, 0, 1), ("Two", 0, 1, 0)]);
    }

    #[test]
    fn nav_with_html_entities_falls_back_to_scan() {
        let manifest = format!(r#"{M2}<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#);
        let mut files = basic_files(&opf(&manifest, "", S2, ""));
        files.push((
            "OEBPS/nav.xhtml".into(),
            b"<html><body><nav epub:type=\"toc\"><ol><li><a href=\"ch1.xhtml\">One&nbsp;</a><ol>\
<li><a href=\"ch2.xhtml\">Two</a></li></ol></li></ol></nav></body></html>"
                .to_vec(),
        ));
        let book = open_fake(&files).unwrap();
        assert_eq!(book.toc.len(), 2);
        assert_eq!((book.toc[0].depth, book.toc[1].depth), (0, 1));
        assert_eq!(book.toc[1].chapter, 1);
    }

    #[test]
    fn cover_image_property_and_meta() {
        let manifest = format!(
            r#"{M2}<item id="pic" href="img/front.png" media-type="image/png" properties="cover-image"/>"#
        );
        let mut files = basic_files(&opf(&manifest, "", S2, ""));
        files.push(("OEBPS/img/front.png".into(), vec![1, 2, 3]));
        assert_eq!(open_fake(&files).unwrap().cover, Some(vec![1, 2, 3]));

        let manifest = format!(r#"{M2}<item id="pic" href="img/front.png" media-type="image/png"/>"#);
        let mut files = basic_files(&opf(&manifest, "", S2, r#"<meta name="cover" content="pic"/>"#));
        files.push(("OEBPS/img/front.png".into(), vec![4, 5]));
        assert_eq!(open_fake(&files).unwrap().cover, Some(vec![4, 5]));

        // By name, then by the first chapter's first image.
        let manifest = format!(r#"{M2}<item id="x" href="img/mycover.jpg" media-type="image/jpeg"/>"#);
        let mut files = basic_files(&opf(&manifest, "", S2, ""));
        files.push(("OEBPS/img/mycover.jpg".into(), vec![9]));
        assert_eq!(open_fake(&files).unwrap().cover, Some(vec![9]));

        let manifest = format!(r#"{M2}<item id="x" href="img/a.jpg" media-type="image/jpeg"/>"#);
        let mut files = basic_files(&opf(&manifest, "", S2, ""));
        files[3].1 = b"<html><p><img src=\"img/a.jpg\"/></p></html>".to_vec();
        files.push(("OEBPS/img/a.jpg".into(), vec![7, 7]));
        let book = open_fake(&files).unwrap();
        assert_eq!(book.cover, Some(vec![7, 7]));
        assert_eq!(book.images.get("OEBPS/img/a.jpg"), Some(vec![7, 7]));
        assert_eq!(book.images.get("oebps/IMG/A.jpg"), Some(vec![7, 7]));
        assert_eq!(book.images.get("OEBPS/img/none.jpg"), None);
    }

    #[test]
    fn odd_case_and_percent_encoded_hrefs() {
        let manifest = r#"<item id="ch1" href="Text/Chapter%201.xhtml" media-type="application/xhtml+xml"/>
<item id="ch2" href="ch2.xhtml" media-type="application/xhtml+xml"/>"#;
        let mut files = basic_files(&opf(manifest, "", S2, ""));
        files.push(("oebps/text/chapter 1.XHTML".into(), chapter("Odd", &["Hi"]).into_bytes()));
        let book = open_fake(&files).unwrap();
        assert_eq!(book.chapters.len(), 2);
        assert_eq!(book.chapters[0].title, "Odd");
    }

    #[test]
    fn font_obfuscation_opens_but_content_encryption_is_drm() {
        let enc = |alg: &str, uri: &str| {
            format!(
                r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
<enc:EncryptedData><enc:EncryptionMethod Algorithm="{alg}"/><enc:CipherData><enc:CipherReference URI="{uri}"/></enc:CipherData></enc:EncryptedData></encryption>"#
            )
        };
        let mut files = basic_files(&opf(M2, "", S2, ""));
        files.push(("META-INF/encryption.xml".into(), enc("http://www.idpf.org/2008/embedding", "OEBPS/f.otf").into_bytes()));
        assert!(open_fake(&files).is_ok());

        let mut files = basic_files(&opf(M2, "", S2, ""));
        files.push((
            "META-INF/encryption.xml".into(),
            enc("http://www.w3.org/2001/04/xmlenc#aes128-cbc", "OEBPS/ch1.xhtml").into_bytes(),
        ));
        assert_eq!(open_fake(&files).unwrap_err(), EpubError::Drm);
    }

    #[test]
    fn not_a_zip_and_no_package() {
        assert!(matches!(open_with(b"hello".to_vec(), "t", &fake), Err(EpubError::NotEpub(_))));
        let bytes = zip_of(&[("a.txt", b"hi")]);
        assert!(matches!(open_with(bytes, "t", &fake), Err(EpubError::NotEpub(_))));
    }

    #[test]
    fn missing_spine_item_and_linear_no_tolerated() {
        let spine = r#"<itemref idref="ch1"/><itemref idref="ghost"/><itemref idref="ch2" linear="no"/>"#;
        let files = basic_files(&opf(M2, "", spine, ""));
        let book = open_fake(&files).unwrap();
        assert_eq!(book.chapters.len(), 2);
        assert_eq!(book.chapters[1].href, "OEBPS/ch2.xhtml");
    }

    #[test]
    fn empty_book_and_container_fallback_and_bom() {
        // No container.xml: first .opf is used; the OPF has a BOM.
        let mut files = basic_files(&opf(M2, "", S2, ""));
        files.remove(1);
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(&files[1].1);
        files[1].1 = bom;
        assert!(open_fake(&files).is_ok());

        let blank = |_: &str, _: &str| ParsedChapter::default();
        let files = basic_files(&opf(M2, "", S2, ""));
        assert_eq!(open_with(build(&files), "t", &blank).unwrap_err(), EpubError::Empty);
    }

    #[test]
    fn title_falls_back_and_utf16_decodes() {
        let text = r#"<package xmlns="http://www.idpf.org/2007/opf"><metadata/><manifest>
<item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest>
<spine><itemref idref="ch1"/></spine></package>"#;
        let mut files = basic_files(text);
        let mut u16: Vec<u8> = vec![0xFF, 0xFE];
        for u in chapter("U", &["caf\u{e9}"]).encode_utf16() {
            u16.extend_from_slice(&u.to_le_bytes());
        }
        files[3].1 = u16;
        let book = open_fake(&files).unwrap();
        assert_eq!(book.meta.title, "fallback");
        assert_eq!(book.chapters[0].blocks[0].text(), "caf\u{e9}");
        assert_eq!(decode_text(&[0x63, 0x61, 0x66, 0xE9, 0x20, 0x61, 0x62]), "caf\u{e9} ab");
    }

    #[test]
    fn errors_read_in_plain_words() {
        assert!(EpubError::Drm.to_string().contains("copy-protected"));
        assert!(!EpubError::NotEpub("x".into()).to_string().contains("NotEpub"));
    }

    #[test]
    fn open_reports_missing_file() {
        let err = open(Path::new("C:/definitely/not/here.epub")).unwrap_err();
        assert!(matches!(err, EpubError::Io(_)));
    }
}
