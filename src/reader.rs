//! The page: lays a book's blocks out as text and images in a reading
//! column, paged or scrolling, on its own paper colour, and handles reading
//! input.
//!
//! This module owns its own colours (the paper) and fonts (the reading
//! faces); the rest of the window uses `theme.rs`.
//!
//! How it works: the current chapter's blocks become one laid-out item each
//! (a galley, an image box, a rule). Items are measured as a list of row
//! heights, which the pure `paginate` splits into pages (rows are never cut
//! or repeated) and `stack` piles into one scrolling column. The reader's
//! place is an anchor (block, character within the block), so a re-layout
//! after a resize keeps the same text in view.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2,
    text::{Galley, LayoutJob, TextFormat, TextWrapping},
    vec2,
};
use serde::{Deserialize, Serialize};

use crate::book::{Align, Block, BlockKind, Book, Position};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    #[default]
    Serif,
    Sans,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paper {
    /// White in Windows' light mode, Dark in dark mode.
    #[default]
    Auto,
    White,
    Sepia,
    Dark,
}

/// Limits for the settings controls.
pub const FONT_SIZE_RANGE: std::ops::RangeInclusive<f32> = 12.0..=32.0;
pub const LINE_SPACING_RANGE: std::ops::RangeInclusive<f32> = 1.1..=2.0;
pub const PAGE_WIDTH_RANGE: std::ops::RangeInclusive<f32> = 420.0..=960.0;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ReaderPrefs {
    /// Body text size in points.
    pub font_size: f32,
    /// Line height as a multiple of the text size.
    pub line_spacing: f32,
    /// Widest the text column gets, in points.
    pub page_width: f32,
    pub face: Face,
    pub paper: Paper,
    pub justify: bool,
    /// Paged (true) or continuous scrolling (false).
    pub paged: bool,
}

impl Default for ReaderPrefs {
    fn default() -> Self {
        Self {
            font_size: 18.0,
            line_spacing: 1.5,
            page_width: 680.0,
            face: Face::Serif,
            paper: Paper::Auto,
            justify: false,
            paged: true,
        }
    }
}

/// The colours of a paper, for chrome drawn over or next to the page.
#[derive(Clone, Copy, Debug)]
pub struct PaperColors {
    pub bg: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub link: Color32,
    pub rule: Color32,
}

/// A paper with `Auto` resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sheet {
    White,
    Sepia,
    Dark,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn sheet_of(paper: Paper, ctx: &egui::Context) -> Sheet {
    match paper {
        Paper::Auto if ctx.theme() == egui::Theme::Dark => Sheet::Dark,
        Paper::Auto | Paper::White => Sheet::White,
        Paper::Sepia => Sheet::Sepia,
        Paper::Dark => Sheet::Dark,
    }
}

fn sheet_colors(sheet: Sheet) -> PaperColors {
    match sheet {
        Sheet::White => PaperColors {
            bg: hex(0xFFFFFF),
            text: hex(0x1E1F24),
            muted: hex(0x5F6471),
            link: hex(0xA44822),
            rule: hex(0xDDDFE5),
        },
        Sheet::Sepia => PaperColors {
            bg: hex(0xF4ECD8),
            text: hex(0x3B2F23),
            muted: hex(0x63503C),
            link: hex(0x97401C),
            rule: hex(0xD8C9A8),
        },
        Sheet::Dark => PaperColors {
            bg: hex(0x17181C),
            text: hex(0xD9DBE1),
            muted: hex(0xA0A5B1),
            link: hex(0xF0A078),
            rule: hex(0x363943),
        },
    }
}

/// (search highlight fill, preformatted background) for a sheet.
fn sheet_extras(sheet: Sheet) -> (Color32, Color32) {
    match sheet {
        Sheet::White => (hex(0xFBE3A4), hex(0xF3F4F6)),
        Sheet::Sepia => (hex(0xEBCF8A), hex(0xEBE1C8)),
        Sheet::Dark => (hex(0x3E3119), hex(0x212328)),
    }
}

/// Resolves `Paper::Auto` against the current egui theme.
pub fn paper_colors(paper: Paper, ctx: &egui::Context) -> PaperColors {
    sheet_colors(sheet_of(paper, ctx))
}

// ---------------------------------------------------------------------------
// Fonts

/// (family stem, candidate files for regular, italic, bold, bold italic).
const FACES: [(&str, [&[&str]; 4]); 3] = [
    (
        "serif",
        [
            &["georgia.ttf", "cambria.ttc", "times.ttf"],
            &["georgiai.ttf", "cambriai.ttf", "timesi.ttf"],
            &["georgiab.ttf", "cambriab.ttf", "timesbd.ttf"],
            &["georgiaz.ttf", "cambriaz.ttf", "timesbi.ttf"],
        ],
    ),
    ("sans", [&["segoeui.ttf"], &["segoeuii.ttf"], &["segoeuib.ttf"], &["segoeuiz.ttf"]]),
    ("mono", [&["consola.ttf"], &["consolai.ttf"], &["consolab.ttf"], &["consolaz.ttf"]]),
];
const STYLE_SUFFIX: [&str; 4] = ["", "-italic", "-bold", "-bold-italic"];
const FACE_MONO: usize = 2;

/// Which face files were found, so a missing italic can be slanted instead.
static LOADED: Mutex<[[bool; 4]; 3]> = Mutex::new([[false; 4]; 3]);

fn family_name(face: usize, style: usize) -> FontFamily {
    FontFamily::Name(format!("read-{}{}", FACES[face].0, STYLE_SUFFIX[style]).into())
}

fn style_index(bold: bool, italic: bool) -> usize {
    italic as usize + 2 * bold as usize
}

/// Adds the reading faces (regular, italic, bold, bold italic for serif and
/// sans, and a monospace) to `fonts` under this module's own family names.
/// Called once from `theme::install_fonts` before `ctx.set_fonts`.
pub fn add_reading_fonts(fonts: &mut egui::FontDefinitions) {
    let dir = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
    let proportional = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let monospace = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mut loaded = [[false; 4]; 3];
    for (fi, (_, styles)) in FACES.iter().enumerate() {
        let mut keys: [Option<String>; 4] = Default::default();
        for (si, files) in styles.iter().enumerate() {
            keys[si] = files.iter().find_map(|file| load_font(fonts, &dir, file));
            loaded[fi][si] = keys[si].is_some();
        }
        for si in 0..4 {
            let mut list: Vec<String> = Vec::new();
            // The style itself, else the nearest style of the same face so a
            // missing bold still looks like the chosen face.
            let order: &[usize] = match si {
                0 => &[0],
                1 => &[1, 0],
                2 => &[2, 0],
                _ => &[3, 2, 1, 0],
            };
            if let Some(key) = order.iter().find_map(|&s| keys[s].clone()) {
                list.push(key);
            }
            let base: Vec<&String> = if fi == FACE_MONO {
                monospace.iter().chain(proportional.iter()).collect()
            } else {
                proportional.iter().collect()
            };
            for name in base {
                if !list.contains(name) {
                    list.push(name.clone());
                }
            }
            if list.is_empty()
                && let Some(any) = fonts.font_data.keys().next()
            {
                list.push(any.clone());
            }
            fonts.families.insert(family_name(fi, si), list);
        }
    }
    if let Ok(mut l) = LOADED.lock() {
        *l = loaded;
    }
}

fn load_font(fonts: &mut egui::FontDefinitions, dir: &std::path::Path, file: &str) -> Option<String> {
    if fonts.font_data.contains_key(file) {
        return Some(file.to_owned());
    }
    let bytes = std::fs::read(dir.join(file)).ok()?;
    fonts.font_data.insert(file.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
    Some(file.to_owned())
}

// ---------------------------------------------------------------------------
// Public output and view

/// What happened in the page this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReaderOutput {
    /// The place changed (page turn, scroll, link): persist it.
    pub moved: bool,
    /// A web link was clicked: open it in the browser.
    pub open_url: Option<String>,
    /// The middle of the page was clicked (not a link, not an edge): the
    /// shell uses it to show or hide chrome in full screen.
    pub tapped: bool,
}

/// A place finer than a block: the character within the block.
type Anchor = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Nav {
    NextPage,
    PrevPage,
    /// Scroll by points (positive = further into the book).
    ScrollBy(f32),
    ChapterStart,
    ChapterEnd,
    BookStart,
    BookEnd,
    NextChapter,
    PrevChapter,
}

pub struct ReaderView {
    book: Arc<Book>,
    /// Reported place: chapter, and the first block on the page / at the top.
    position: Position,
    /// The exact place within `position.chapter`.
    anchor: Anchor,
    /// Show the end of the chapter once it is laid out.
    at_end: bool,
    history: History<(usize, Anchor)>,
    highlight: Option<(Position, String)>,
    highlight_pending: bool,
    layout: Option<ChapterLayout>,
    images: ImageCache,
    wheel: WheelTurns,
    /// Scrolling mode: content y at the top reading line.
    scroll_y: f32,
    /// Recompute `scroll_y` from the anchor before the next paint.
    scroll_sync: bool,
    overscroll: f32,
    dragging_bar: bool,
    paged: bool,
    geo: Option<Geo>,
    pending: VecDeque<Nav>,
    last_reported: Position,
    hits: Vec<Hit>,
    next_hit: Option<Rect>,
    hits_key: Option<LayoutKey>,
    frame: u64,
}

impl ReaderView {
    pub fn new(book: Arc<Book>, position: Position) -> Self {
        let position = book.clamp(position);
        Self {
            book,
            position,
            anchor: (position.block, 0),
            at_end: false,
            history: History::new(50),
            highlight: None,
            highlight_pending: false,
            layout: None,
            images: ImageCache::default(),
            wheel: WheelTurns::default(),
            scroll_y: 0.0,
            scroll_sync: true,
            overscroll: 0.0,
            dragging_bar: false,
            paged: true,
            geo: None,
            pending: VecDeque::new(),
            last_reported: position,
            hits: Vec::new(),
            next_hit: None,
            hits_key: None,
            frame: 0,
        }
    }

    /// Paints the page into all of `ui`'s available rect (paper background
    /// included) and handles input over it: wheel, clicks on the page edges
    /// and on links, and, when `keys` is true, the reading keys (Left/Right,
    /// PageUp/PageDown, Space/Shift+Space, Home/End, and Up/Down in
    /// scrolling mode). Pass `keys: false` while a text field has focus or a
    /// panel is open.
    pub fn ui(&mut self, ui: &mut egui::Ui, prefs: &ReaderPrefs, keys: bool) -> ReaderOutput {
        let mut out = ReaderOutput::default();
        self.frame += 1;
        self.images.frame = self.frame;
        let rect = ui.available_rect_before_wrap();
        let ctx = ui.ctx().clone();
        let sheet = sheet_of(prefs.paper, &ctx);
        let colors = sheet_colors(sheet);
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, colors.bg);

        if self.paged != prefs.paged {
            self.paged = prefs.paged;
            self.scroll_sync = true;
            self.pending.clear();
        }
        if !rect.is_finite() || rect.width() < 80.0 || rect.height() < 60.0 || self.book.chapters.is_empty() {
            self.geo = None;
            self.hits.clear();
            self.next_hit = None;
            return self.finish(out);
        }
        let geo = Geo::new(rect, prefs);
        self.geo = Some(geo);

        self.settle(&ctx, prefs, sheet);
        self.handle_input(&ctx, &response, prefs, keys, &mut out);
        self.settle(&ctx, prefs, sheet);
        self.paint(&ctx, &painter, sheet);
        self.update_position();
        self.finish(out)
    }

    fn finish(&mut self, mut out: ReaderOutput) -> ReaderOutput {
        out.moved = self.position != self.last_reported;
        self.last_reported = self.position;
        out
    }

    pub fn book(&self) -> &Arc<Book> {
        &self.book
    }

    /// The block at the top of the page.
    pub fn position(&self) -> Position {
        self.position
    }

    /// 0.0 to 1.0 through the book.
    pub fn progress(&self) -> f32 {
        self.book.fraction(self.position)
    }

    /// Jumps so `position` is at the top of the page, remembering where the
    /// reader was so `back` can return.
    pub fn jump(&mut self, position: Position) {
        let target = self.book.clamp(position);
        let here = (self.position.chapter, self.anchor);
        if here != (target.chapter, (target.block, 0)) {
            self.history.push(here);
        }
        self.set_position(target);
    }

    /// Moves without recording history (restoring a saved place, dragging
    /// the progress bar).
    pub fn set_position(&mut self, position: Position) {
        let p = self.book.clamp(position);
        self.goto(p.chapter, (p.block, 0));
    }

    fn goto(&mut self, chapter: usize, anchor: Anchor) {
        let p = self.book.clamp(Position { chapter, block: anchor.0 });
        self.position = p;
        self.anchor = (p.block, if p.block == anchor.0 { anchor.1 } else { 0 });
        self.at_end = false;
        self.scroll_sync = true;
        self.overscroll = 0.0;
        self.pending.clear();
    }

    /// True when a jump (link, contents, search, bookmark) can be undone.
    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    /// Returns to where the last jump was made from.
    pub fn back(&mut self) {
        if let Some((chapter, anchor)) = self.history.pop() {
            self.goto(chapter, anchor);
        }
    }

    pub fn next_page(&mut self) {
        self.command(Nav::NextPage);
    }
    pub fn prev_page(&mut self) {
        self.command(Nav::PrevPage);
    }
    pub fn next_chapter(&mut self) {
        self.command(Nav::NextChapter);
    }
    pub fn prev_chapter(&mut self) {
        self.command(Nav::PrevChapter);
    }

    /// In paged mode, once laid out: (page within the chapter, 1-based;
    /// pages in the chapter). `None` in scrolling mode or before layout.
    pub fn page_in_chapter(&self) -> Option<(usize, usize)> {
        if !self.paged || self.at_end {
            return None;
        }
        let lay = self.layout.as_ref().filter(|l| l.key.chapter == self.position.chapter && l.has_metrics())?;
        Some((lay.page_index(self.anchor) + 1, lay.pages.len()))
    }

    /// Marks every occurrence of `text` (case-insensitive) in the block at
    /// `position` until cleared with `None`: for a search result.
    pub fn set_highlight(&mut self, highlight: Option<(Position, String)>) {
        self.highlight_pending = highlight.as_ref().is_some_and(|(_, t)| !t.trim().is_empty());
        self.highlight = highlight.map(|(p, t)| (self.book.clamp(p), t));
    }

    // -- navigation ---------------------------------------------------------

    fn ready(&self) -> bool {
        !self.at_end
            && self.geo.is_some()
            && self.layout.as_ref().is_some_and(|l| l.key.chapter == self.position.chapter && l.has_metrics())
            && (self.paged || !self.scroll_sync)
    }

    /// Applies a move now when the chapter is laid out, else queues it for
    /// the next frame.
    fn command(&mut self, nav: Nav) {
        let needs_layout = matches!(nav, Nav::NextPage | Nav::PrevPage | Nav::ScrollBy(_));
        if needs_layout && (!self.ready() || !self.pending.is_empty()) {
            if self.pending.len() < 16 {
                self.pending.push_back(nav);
            }
            return;
        }
        self.apply(nav);
    }

    fn next_nonempty(&self, from: usize) -> Option<usize> {
        (from + 1..self.book.chapters.len()).find(|&c| !self.book.chapters[c].blocks.is_empty())
    }

    fn prev_nonempty(&self, from: usize) -> Option<usize> {
        (0..from.min(self.book.chapters.len())).rev().find(|&c| !self.book.chapters[c].blocks.is_empty())
    }

    fn to_chapter_end(&mut self, chapter: usize) {
        self.goto(chapter, (usize::MAX, 0));
        self.at_end = true;
    }

    fn apply(&mut self, nav: Nav) {
        let chapter = self.position.chapter;
        match nav {
            Nav::ChapterStart => self.goto(chapter, (0, 0)),
            Nav::ChapterEnd => self.to_chapter_end(chapter),
            Nav::BookStart => self.goto(0, (0, 0)),
            Nav::BookEnd => self.to_chapter_end(self.book.chapters.len().saturating_sub(1)),
            Nav::NextChapter => {
                if let Some(c) = self.next_nonempty(chapter) {
                    self.goto(c, (0, 0));
                }
            }
            Nav::PrevChapter => {
                if let Some(c) = self.prev_nonempty(chapter) {
                    self.goto(c, (0, 0));
                }
            }
            Nav::NextPage | Nav::PrevPage | Nav::ScrollBy(_) => {
                if !self.ready() {
                    return;
                }
                let forward = match nav {
                    Nav::PrevPage => false,
                    Nav::ScrollBy(d) => d > 0.0,
                    _ => true,
                };
                let Some(geo) = self.geo else { return };
                let lay = self.layout.as_ref().expect("ready");
                if self.paged {
                    let p = lay.page_index(self.anchor);
                    if forward {
                        if p + 1 < lay.pages.len() {
                            self.anchor = lay.page_start(p + 1);
                            self.position.block = self.anchor.0;
                        } else if let Some(c) = self.next_nonempty(chapter) {
                            self.goto(c, (0, 0));
                        }
                    } else if p > 0 {
                        self.anchor = lay.page_start(p - 1);
                        self.position.block = self.anchor.0;
                    } else if let Some(c) = self.prev_nonempty(chapter) {
                        self.to_chapter_end(c);
                    }
                } else {
                    let max = lay.max_scroll(&geo);
                    let step = match nav {
                        Nav::ScrollBy(d) => d,
                        Nav::NextPage => geo.view_step(),
                        _ => -geo.view_step(),
                    };
                    let is_page = !matches!(nav, Nav::ScrollBy(_));
                    if forward && self.scroll_y >= max - 0.5 {
                        if is_page && let Some(c) = self.next_nonempty(chapter) {
                            self.goto(c, (0, 0));
                        }
                    } else if !forward && self.scroll_y <= 0.5 {
                        if is_page && let Some(c) = self.prev_nonempty(chapter) {
                            self.to_chapter_end(c);
                        }
                    } else {
                        self.scroll_y = (self.scroll_y + step).clamp(0.0, max);
                        self.anchor = lay.anchor_at(self.scroll_y);
                        self.position.block = self.anchor.0;
                    }
                }
            }
        }
    }

    /// Lays out the current chapter and resolves everything that waits on a
    /// layout: the chapter end, a highlight to show, the scroll offset and
    /// queued moves.
    fn settle(&mut self, ctx: &egui::Context, prefs: &ReaderPrefs, sheet: Sheet) {
        let Some(geo) = self.geo else { return };
        for _ in 0..24 {
            self.ensure_layout(ctx, prefs, sheet, &geo);
            let Some(lay) = self.layout.as_ref() else { return };
            if self.at_end {
                if self.paged {
                    self.anchor = lay.page_start(lay.pages.len().saturating_sub(1));
                } else {
                    self.scroll_y = lay.max_scroll(&geo);
                    self.anchor = lay.anchor_at(self.scroll_y);
                    self.scroll_sync = false;
                }
                self.position.block = self.anchor.0;
                self.at_end = false;
                continue;
            }
            if self.highlight_pending {
                self.highlight_pending = false;
                let Some((hp, text)) = self.highlight.clone() else { continue };
                if hp.chapter != self.position.chapter {
                    self.goto(hp.chapter, (hp.block, 0));
                    self.highlight_pending = true;
                    continue;
                }
                let needle: Vec<char> = lower_chars(&text);
                let first = match lay.items.get(hp.block).map(|i| &i.kind) {
                    Some(ItemKind::Text(t)) => find_matches(&t.lower, &needle).first().map_or(0, |r| r.start),
                    _ => 0,
                };
                let target = (hp.block, first);
                if self.paged {
                    let want = lay.page_index(target);
                    if lay.page_index(self.anchor) != want {
                        self.anchor = lay.page_start(want);
                    }
                } else {
                    let y = lay.y_of(target);
                    let view = geo.rect.height() - geo.pad_top - geo.pad_bottom;
                    if self.scroll_sync || y < self.scroll_y || y > self.scroll_y + view - lay.blh {
                        self.scroll_y = (y - view * 0.3).clamp(0.0, lay.max_scroll(&geo));
                        self.scroll_sync = false;
                        self.anchor = lay.anchor_at(self.scroll_y);
                    }
                }
                self.position.block = self.anchor.0;
                continue;
            }
            if !self.paged && self.scroll_sync {
                self.scroll_y = lay.y_of(self.anchor).clamp(0.0, lay.max_scroll(&geo));
                self.scroll_sync = false;
            }
            if !self.paged {
                // Keep the offset inside a column that may have shrunk.
                self.scroll_y = self.scroll_y.clamp(0.0, lay.max_scroll(&geo));
            }
            match self.pending.pop_front() {
                Some(nav) => self.apply(nav),
                None => break,
            }
        }
        if !self.pending.is_empty() || self.at_end {
            ctx.request_repaint();
        }
    }

    fn update_position(&mut self) {
        if !self.ready() {
            return;
        }
        let lay = self.layout.as_ref().expect("ready");
        let block = if self.paged {
            lay.page_start(lay.page_index(self.anchor)).0
        } else {
            self.anchor.0
        };
        self.position = self.book.clamp(Position { chapter: self.position.chapter, block });
    }

    // -- layout --------------------------------------------------------------

    fn ensure_layout(&mut self, ctx: &egui::Context, prefs: &ReaderPrefs, sheet: Sheet, geo: &Geo) {
        let chapter = self.position.chapter.min(self.book.chapters.len().saturating_sub(1));
        let have_reading = ctx.fonts(|f| f.families().contains(&family_name(0, 0)));
        let key = LayoutKey {
            chapter,
            col_w: (geo.col_w * 2.0).round() / 2.0,
            ppp: ctx.pixels_per_point(),
            font_size: sane(prefs.font_size, FONT_SIZE_RANGE, 18.0),
            line_spacing: sane(prefs.line_spacing, LINE_SPACING_RANGE, 1.5),
            face: prefs.face,
            justify: prefs.justify,
            sheet,
            have_reading,
        };
        if self.layout.as_ref().is_none_or(|l| l.key != key) {
            let loaded = LOADED.lock().map(|l| *l).unwrap_or([[false; 4]; 3]);
            let build = Build { key: &key, colors: sheet_colors(sheet), loaded };
            let blocks = &self.book.chapters[chapter].blocks;
            let items: Vec<Item> = ctx.fonts_mut(|fonts| {
                blocks.iter().map(|b| build.item(fonts, b, &mut self.images, &self.book)).collect()
            });
            self.layout = Some(ChapterLayout::new(key, items));
            if !self.paged {
                self.scroll_sync = true;
            }
        }
        let lay = self.layout.as_mut().expect("just built");
        if lay.ensure_metrics(geo.page_h) && !self.paged {
            self.scroll_sync = true;
        }
        let n = lay.items.len();
        if self.anchor.0 >= n.max(1) {
            self.anchor = (n.saturating_sub(1), 0);
        }
    }

    // -- input ---------------------------------------------------------------

    fn handle_input(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        prefs: &ReaderPrefs,
        keys: bool,
        out: &mut ReaderOutput,
    ) {
        let Some(geo) = self.geo else { return };
        let blh = sane(prefs.font_size, FONT_SIZE_RANGE, 18.0) * sane(prefs.line_spacing, LINE_SPACING_RANGE, 1.5);
        let (events, now) = ctx.input(|i| (i.events.clone(), i.time));
        let hovered = response.hovered() || response.contains_pointer();

        // Wheel.
        if hovered {
            for event in &events {
                let egui::Event::MouseWheel { unit, delta, modifiers, .. } = event else { continue };
                if modifiers.ctrl || modifiers.command || delta.y == 0.0 {
                    continue;
                }
                if self.paged {
                    let (notches, smooth) = match unit {
                        egui::MouseWheelUnit::Line => (delta.y, false),
                        egui::MouseWheelUnit::Page => (delta.y, false),
                        egui::MouseWheelUnit::Point => (delta.y / 60.0, true),
                    };
                    let turns = self.wheel.feed(notches, smooth, now).clamp(-3, 3);
                    for _ in 0..turns.unsigned_abs() {
                        self.command(if turns > 0 { Nav::NextPage } else { Nav::PrevPage });
                    }
                } else {
                    let points = match unit {
                        egui::MouseWheelUnit::Line => delta.y * blh * 2.0,
                        egui::MouseWheelUnit::Page => delta.y * geo.view_step(),
                        egui::MouseWheelUnit::Point => delta.y,
                    };
                    self.scroll_wheel(-points);
                }
            }
        }

        // Keys.
        let focused = ctx.memory(|m| m.focused().is_some());
        if keys && !focused {
            use egui::Key;
            let (pressed, mods): (Vec<Key>, egui::Modifiers) = ctx.input(|i| {
                let list = [
                    Key::ArrowRight,
                    Key::ArrowLeft,
                    Key::ArrowUp,
                    Key::ArrowDown,
                    Key::PageDown,
                    Key::PageUp,
                    Key::Space,
                    Key::Home,
                    Key::End,
                ];
                (list.into_iter().filter(|k| i.key_pressed(*k)).collect(), i.modifiers)
            });
            let ctrl = mods.ctrl || mods.command;
            for key in pressed {
                let nav = match key {
                    Key::ArrowRight | Key::PageDown => Some(Nav::NextPage),
                    Key::ArrowLeft | Key::PageUp => Some(Nav::PrevPage),
                    Key::Space if mods.shift => Some(Nav::PrevPage),
                    Key::Space => Some(Nav::NextPage),
                    Key::Home if ctrl => Some(Nav::BookStart),
                    Key::End if ctrl => Some(Nav::BookEnd),
                    Key::Home => Some(Nav::ChapterStart),
                    Key::End => Some(Nav::ChapterEnd),
                    Key::ArrowDown if !self.paged => Some(Nav::ScrollBy(blh * 3.0)),
                    Key::ArrowUp if !self.paged => Some(Nav::ScrollBy(-blh * 3.0)),
                    _ => None,
                };
                if let Some(nav) = nav {
                    self.command(nav);
                }
            }
        }

        // Scrollbar drag.
        let bar = geo.bar_hit_rect();
        if !self.paged {
            if response.drag_started() && response.interact_pointer_pos().is_some_and(|p| bar.contains(p)) {
                self.dragging_bar = true;
            }
            if self.dragging_bar && response.dragged() && self.ready() {
                let lay = self.layout.as_ref().expect("ready");
                let max = lay.max_scroll(&geo);
                let (track, thumb) = geo.bar_geometry(lay, self.scroll_y);
                let room = (track.height() - thumb.height()).max(1.0);
                self.scroll_y = (self.scroll_y + response.drag_delta().y * max / room).clamp(0.0, max);
                self.anchor = lay.anchor_at(self.scroll_y);
                self.position.block = self.anchor.0;
            }
        }
        if !response.dragged() {
            self.dragging_bar = false;
        }

        // Hover and clicks, against what was painted last frame.
        let hits_valid = self.hits_key.is_some() && self.layout.as_ref().map(|l| &l.key) == self.hits_key.as_ref();
        let link_under = |view: &Self, pos: Pos2| -> Option<String> {
            if !hits_valid {
                return None;
            }
            let lay = view.layout.as_ref()?;
            view.hits.iter().filter(|h| h.rect.contains(pos)).find_map(|h| {
                let ItemKind::Text(t) = &lay.items.get(h.item)?.kind else { return None };
                let c = char_at(&t.galley, h.rows.clone(), pos - h.origin)?;
                t.links.iter().find(|(r, _)| r.contains(&c)).map(|(_, l)| l.clone())
            })
        };
        let on_next = |view: &Self, pos: Pos2| view.next_hit.is_some_and(|r| r.contains(pos));
        if let Some(pos) = response.hover_pos()
            && (link_under(self, pos).is_some() || on_next(self, pos))
        {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            if let Some(link) = link_under(self, pos) {
                if crate::book::is_external(&link) {
                    out.open_url = Some(link);
                } else if let Some(target) = self.book.resolve_href(&link) {
                    self.jump(target);
                }
            } else if !self.paged && on_next(self, pos) {
                self.apply(Nav::NextChapter);
            } else if self.paged && pos.x < geo.rect.left() + geo.rect.width() * 0.18 {
                self.command(Nav::PrevPage);
            } else if self.paged && pos.x > geo.rect.right() - geo.rect.width() * 0.18 {
                self.command(Nav::NextPage);
            } else if !(!self.paged && bar.contains(pos)) {
                out.tapped = true;
            }
        }
        if !self.pending.is_empty() {
            ctx.request_repaint();
        }
    }

    /// Scrolling mode wheel: scrolls, and past either end of the chapter
    /// (after a little extra push) moves to the neighbouring chapter.
    fn scroll_wheel(&mut self, dy: f32) {
        if !self.ready() {
            self.command(Nav::ScrollBy(dy));
            return;
        }
        let Some(geo) = self.geo else { return };
        let lay = self.layout.as_ref().expect("ready");
        let max = lay.max_scroll(&geo);
        let chapter = self.position.chapter;
        if dy > 0.0 && self.scroll_y >= max - 0.5 {
            self.overscroll = self.overscroll.max(0.0) + dy;
            if self.overscroll > 160.0
                && let Some(c) = self.next_nonempty(chapter)
            {
                self.goto(c, (0, 0));
            }
        } else if dy < 0.0 && self.scroll_y <= 0.5 {
            self.overscroll = self.overscroll.min(0.0) + dy;
            if self.overscroll < -160.0
                && let Some(c) = self.prev_nonempty(chapter)
            {
                self.to_chapter_end(c);
            }
        } else {
            self.overscroll = 0.0;
            self.scroll_y = (self.scroll_y + dy).clamp(0.0, max);
            self.anchor = lay.anchor_at(self.scroll_y);
            self.position.block = self.anchor.0;
        }
    }

    // -- painting ------------------------------------------------------------

    fn paint(&mut self, ctx: &egui::Context, painter: &egui::Painter, sheet: Sheet) {
        self.hits.clear();
        self.next_hit = None;
        self.hits_key = None;
        let Some(geo) = self.geo else { return };
        if !self.ready() {
            return;
        }
        let Some(lay) = self.layout.take() else { return };
        let colors = sheet_colors(sheet);
        let (highlight_fill, pre_bg) = sheet_extras(sheet);
        let needle: Option<(usize, Vec<char>)> = self
            .highlight
            .as_ref()
            .filter(|(p, _)| p.chapter == lay.key.chapter)
            .map(|(p, t)| (p.block, lower_chars(t)));
        let style = PaintStyle { colors, highlight_fill, pre_bg, needle: needle.as_ref() };
        let mut budget = 2u32;

        if self.paged {
            let p = lay.page_index(self.anchor);
            if let Some(page) = lay.pages.get(p) {
                for frag in &page.frags {
                    let y = geo.top() + frag.y;
                    self.paint_item(ctx, painter, &lay, &geo, &style, frag.item, frag.rows.clone(), y, &mut budget);
                }
            }
        } else {
            let top = geo.top() - self.scroll_y;
            let view_top = self.scroll_y - geo.pad_top;
            let view_bottom = view_top + geo.rect.height();
            let first = lay.tops.partition_point(|&t| t <= view_top).saturating_sub(1);
            for i in first..lay.items.len() {
                let y0 = lay.tops[i];
                if y0 > view_bottom {
                    break;
                }
                if y0 + lay.heights[i] < view_top {
                    continue;
                }
                let rows = 0..lay.measures[i].rows.len();
                self.paint_item(ctx, painter, &lay, &geo, &style, i, rows, top + y0, &mut budget);
            }
            // The way on to the next chapter.
            let next_top = top + lay.content_h + lay.blh * 1.5;
            if let Some(next) = self.next_nonempty(lay.key.chapter)
                && next_top < geo.rect.bottom()
            {
                let title = self.book.chapter_title(Position { chapter: next, block: 0 });
                let font = FontId::new(lay.key.font_size * 0.9, reading_family(&lay.key, false, false, false).0);
                let mut job = LayoutJob::simple_singleline(crate::i18n::fill(crate::i18n::t().next_chapter, &[("title", &title)]), font, colors.link);
                job.wrap = TextWrapping::truncate_at_width(geo.col_w);
                let galley = painter.layout_job(job);
                let pos = pos2(geo.rect.center().x - galley.size().x / 2.0, next_top + lay.blh * 0.5);
                let r = Rect::from_min_size(pos, galley.size());
                let hot = self.hits_hover(ctx, r);
                painter.hline(geo.col_x..=geo.col_x + geo.col_w, next_top, Stroke::new(1.0, colors.rule));
                if hot {
                    painter.hline(r.x_range(), r.bottom(), Stroke::new(1.0, colors.link));
                }
                painter.galley(pos, galley, colors.link);
                self.next_hit = Some(r.expand(6.0));
            }
            // Slim scrollbar.
            let max = lay.max_scroll(&geo);
            if max > 0.5 {
                let (track, thumb) = geo.bar_geometry(&lay, self.scroll_y);
                let _ = track;
                let hot = self.dragging_bar || ctx.pointer_hover_pos().is_some_and(|p| geo.bar_hit_rect().contains(p));
                painter.rect_filled(thumb, 3.0, if hot { colors.muted } else { colors.rule });
            }
        }
        self.hits_key = Some(lay.key.clone());
        self.layout = Some(lay);
        self.images.evict(24);
    }

    fn hits_hover(&self, ctx: &egui::Context, r: Rect) -> bool {
        ctx.pointer_hover_pos().is_some_and(|p| r.expand(6.0).contains(p))
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_item(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        lay: &ChapterLayout,
        geo: &Geo,
        style: &PaintStyle,
        index: usize,
        rows: Range<usize>,
        y: f32,
        budget: &mut u32,
    ) {
        let Some(item) = lay.items.get(index) else { return };
        let measure = &lay.measures[index];
        let height: f32 = measure.rows.get(rows.clone()).map_or(0.0, |r| r.iter().sum());
        let colors = style.colors;
        match &item.kind {
            ItemKind::Empty => {}
            ItemKind::Rule => {
                let w = (geo.col_w * 0.25).min(120.0);
                let cy = y + height / 2.0;
                painter.hline(geo.col_x + (geo.col_w - w) / 2.0..=geo.col_x + (geo.col_w + w) / 2.0, cy, Stroke::new(1.0, colors.rule));
            }
            ItemKind::Image { src, alt, dims } => {
                let size = image_display_size(*dims, geo.col_w, geo.page_h, lay.blh);
                let r = Rect::from_min_size(pos2(geo.col_x + (geo.col_w - size.x) / 2.0, y), size);
                match self.images.texture(ctx, &self.book, src, budget) {
                    TexState::Ready(id) => {
                        painter.image(id, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    state => {
                        if state == TexState::Pending {
                            ctx.request_repaint();
                        }
                        painter.rect_stroke(r, 2.0, Stroke::new(1.0, colors.rule), StrokeKind::Inside);
                        let text = if alt.trim().is_empty() { crate::i18n::t().picture } else { alt.as_str() };
                        let font = FontId::new(lay.key.font_size * 0.85, reading_family(&lay.key, false, true, false).0);
                        let mut job = LayoutJob::simple(text.to_owned(), font, colors.muted, (r.width() - 16.0).max(10.0));
                        job.halign = egui::Align::Center;
                        job.wrap.max_rows = ((r.height() - 8.0) / (lay.key.font_size * 1.2)).floor().max(1.0) as usize;
                        let galley = painter.layout_job(job);
                        let pos = pos2(r.center().x, r.center().y - galley.size().y / 2.0);
                        painter.with_clip_rect(r.intersect(painter.clip_rect())).galley(pos, galley, colors.muted);
                    }
                }
            }
            ItemKind::Text(t) => {
                let g = &t.galley;
                if g.rows.is_empty() || rows.start >= g.rows.len() {
                    return;
                }
                let rows = rows.start..rows.end.min(g.rows.len());
                let text_left = geo.col_x + t.inset + t.pad;
                let origin = pos2(text_left + t.halign_off, y - g.rows[rows.start].pos.y);
                let frag_rect = Rect::from_min_max(pos2(geo.col_x + t.inset, y), pos2(geo.col_x + geo.col_w, y + height));
                if t.pre {
                    painter.rect_filled(frag_rect.expand2(vec2(0.0, t.pad * 0.5)), 4.0, style.pre_bg);
                }
                for k in 0..t.quote_depth as usize {
                    let x = geo.col_x + k as f32 * t.quote_step + t.quote_step * 0.25;
                    painter.vline(x, frag_rect.y_range(), Stroke::new(2.0, colors.rule));
                }
                if let Some((block, needle)) = style.needle
                    && *block == index
                {
                    for m in find_matches(&t.lower, needle) {
                        for r in range_rects(g, &t.row_chars, rows.clone(), m) {
                            painter.rect_filled(r.translate(origin.to_vec2()).expand2(vec2(1.0, 0.0)), 2.0, style.highlight_fill);
                        }
                    }
                }
                if rows.start == 0
                    && let Some(marker) = &t.marker
                {
                    let mpos = pos2(text_left - lay.key.font_size * 0.45 - marker.size().x, y);
                    painter.galley(mpos, marker.clone(), colors.text);
                }
                let sub = sub_galley(g, rows.clone());
                painter.galley(pos2(origin.x, y), sub, colors.text);
                if !t.links.is_empty() {
                    self.hits.push(Hit { item: index, origin, rows, rect: frag_rect });
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Geometry

#[derive(Clone, Copy, Debug)]
struct Geo {
    rect: Rect,
    col_x: f32,
    col_w: f32,
    pad_top: f32,
    pad_bottom: f32,
    page_h: f32,
}

impl Geo {
    fn new(rect: Rect, prefs: &ReaderPrefs) -> Self {
        let side = (rect.width() * 0.06).clamp(16.0, 64.0);
        let pad = (rect.height() * 0.07).clamp(16.0, 56.0);
        let want = sane(prefs.page_width, PAGE_WIDTH_RANGE, 680.0);
        let col_w = want.min(rect.width() - 2.0 * side).max(40.0);
        Self {
            rect,
            col_x: (rect.center().x - col_w / 2.0).round(),
            col_w,
            pad_top: pad,
            pad_bottom: pad,
            page_h: (rect.height() - 2.0 * pad).max(1.0),
        }
    }

    fn top(&self) -> f32 {
        self.rect.top() + self.pad_top
    }

    fn view_step(&self) -> f32 {
        (self.rect.height() - self.pad_top - self.pad_bottom).max(20.0) * 0.9
    }

    fn bar_hit_rect(&self) -> Rect {
        Rect::from_x_y_ranges(self.rect.right() - 16.0..=self.rect.right(), self.rect.y_range())
    }

    /// (track, thumb) of the scrolling-mode scrollbar.
    fn bar_geometry(&self, lay: &ChapterLayout, scroll_y: f32) -> (Rect, Rect) {
        let track = Rect::from_x_y_ranges(
            self.rect.right() - 10.0..=self.rect.right() - 4.0,
            self.rect.top() + 8.0..=self.rect.bottom() - 8.0,
        );
        let max = lay.max_scroll(self);
        let total = max + self.rect.height();
        let thumb_h = (self.rect.height() / total * track.height()).clamp(24.0_f32.min(track.height()), track.height());
        let t = if max > 0.0 { (scroll_y / max).clamp(0.0, 1.0) } else { 0.0 };
        let top = track.top() + t * (track.height() - thumb_h);
        (track, Rect::from_x_y_ranges(track.x_range(), top..=top + thumb_h))
    }
}

fn sane(v: f32, range: std::ops::RangeInclusive<f32>, default: f32) -> f32 {
    if v.is_finite() { v.clamp(*range.start(), *range.end()) } else { default }
}

// ---------------------------------------------------------------------------
// Laid-out chapter

#[derive(Clone, Debug, PartialEq)]
struct LayoutKey {
    chapter: usize,
    col_w: f32,
    ppp: f32,
    font_size: f32,
    line_spacing: f32,
    face: Face,
    justify: bool,
    sheet: Sheet,
    have_reading: bool,
}

struct TextItem {
    galley: Arc<Galley>,
    /// Left inset of the text box from the column (quotes, lists).
    inset: f32,
    /// Extra inner padding (preformatted).
    pad: f32,
    /// Where x = 0 of the galley sits within the text box (alignment).
    halign_off: f32,
    /// Character index at the start of each row, plus the total at the end.
    row_chars: Vec<usize>,
    links: Vec<(Range<usize>, String)>,
    lower: Vec<char>,
    quote_depth: u8,
    quote_step: f32,
    marker: Option<Arc<Galley>>,
    pre: bool,
}

enum ItemKind {
    Empty,
    Rule,
    Image { src: String, alt: String, dims: Option<[u32; 2]> },
    Text(TextItem),
}

struct Item {
    kind: ItemKind,
    before: f32,
    after: f32,
    keep_with_next: bool,
}

struct ChapterLayout {
    key: LayoutKey,
    blh: f32,
    items: Vec<Item>,
    metrics_h: f32,
    measures: Vec<Measure>,
    heights: Vec<f32>,
    pages: Vec<Page>,
    tops: Vec<f32>,
    content_h: f32,
}

impl ChapterLayout {
    fn new(key: LayoutKey, items: Vec<Item>) -> Self {
        Self {
            blh: key.font_size * key.line_spacing,
            key,
            items,
            metrics_h: -1.0,
            measures: Vec::new(),
            heights: Vec::new(),
            pages: vec![Page::default()],
            tops: Vec::new(),
            content_h: 0.0,
        }
    }

    fn has_metrics(&self) -> bool {
        self.metrics_h > 0.0
    }

    /// Measures and paginates for a page height. True when it changed.
    fn ensure_metrics(&mut self, page_h: f32) -> bool {
        if (self.metrics_h - page_h).abs() < 0.5 {
            return false;
        }
        self.metrics_h = page_h;
        let col_w = self.key.col_w;
        self.measures = self
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let gap_before = if i == 0 { 0.0 } else { self.items[i - 1].after.max(it.before) };
                let (rows, splittable) = match &it.kind {
                    ItemKind::Empty => (vec![0.0], false),
                    ItemKind::Rule => (vec![self.blh], false),
                    ItemKind::Image { dims, .. } => (vec![image_display_size(*dims, col_w, page_h, self.blh).y], false),
                    ItemKind::Text(t) => (galley_row_heights(&t.galley), true),
                };
                Measure { gap_before, rows, splittable, keep_with_next: it.keep_with_next }
            })
            .collect();
        self.heights = self.measures.iter().map(|m| m.rows.iter().sum()).collect();
        self.pages = paginate(&self.measures, page_h);
        let (tops, content_h) = stack(&self.measures);
        self.tops = tops;
        self.content_h = content_h;
        true
    }

    fn row_char(&self, item: usize, row: usize) -> usize {
        match self.items.get(item).map(|i| &i.kind) {
            Some(ItemKind::Text(t)) => t.row_chars.get(row).copied().unwrap_or(0),
            _ => 0,
        }
    }

    fn page_start(&self, p: usize) -> Anchor {
        match self.pages.get(p).and_then(|pg| pg.frags.first()) {
            Some(f) => (f.item, self.row_char(f.item, f.rows.start)),
            None => (0, 0),
        }
    }

    fn page_index(&self, anchor: Anchor) -> usize {
        let n = self.pages.len();
        let mut lo = 0;
        for p in 0..n {
            if self.pages[p].frags.is_empty() {
                continue;
            }
            if self.page_start(p) <= anchor {
                lo = p;
            } else {
                break;
            }
        }
        lo
    }

    /// Row within `item` that holds character `c`.
    fn row_of_char(&self, item: usize, c: usize) -> usize {
        match self.items.get(item).map(|i| &i.kind) {
            Some(ItemKind::Text(t)) if t.row_chars.len() > 1 => {
                let rows = t.row_chars.len() - 1;
                t.row_chars[..rows].partition_point(|&s| s <= c).saturating_sub(1)
            }
            _ => 0,
        }
    }

    /// Content y of an anchor in scrolling mode.
    fn y_of(&self, anchor: Anchor) -> f32 {
        let Some(&top) = self.tops.get(anchor.0) else { return self.content_h };
        let row = self.row_of_char(anchor.0, anchor.1);
        let rows = &self.measures[anchor.0].rows;
        top + rows[..row.min(rows.len())].iter().sum::<f32>()
    }

    /// The anchor at content y (the first text visible at the reading line).
    fn anchor_at(&self, y: f32) -> Anchor {
        if self.tops.is_empty() {
            return (0, 0);
        }
        let mut i = self.tops.partition_point(|&t| t <= y + 0.5).saturating_sub(1);
        if self.tops[i] + self.heights[i] <= y + 0.5 && i + 1 < self.tops.len() {
            i += 1;
        }
        let mut acc = self.tops[i];
        let rows = &self.measures[i].rows;
        let mut row = 0;
        while row + 1 < rows.len() && acc + rows[row] <= y + 0.5 {
            acc += rows[row];
            row += 1;
        }
        (i, self.row_char(i, row))
    }

    fn max_scroll(&self, geo: &Geo) -> f32 {
        let next_row = self.blh * 3.5;
        (geo.pad_top + self.content_h + next_row + geo.pad_bottom - geo.rect.height()).max(0.0)
    }
}

fn galley_row_heights(g: &Galley) -> Vec<f32> {
    let n = g.rows.len();
    (0..n)
        .map(|i| {
            let top = g.rows[i].pos.y;
            let h = if i + 1 < n { g.rows[i + 1].pos.y - top } else { g.rows[i].max_y() - top };
            h.max(0.0)
        })
        .collect()
}

/// A copy of `g` holding only `rows`, moved up so the first sits at y = 0.
fn sub_galley(g: &Arc<Galley>, rows: Range<usize>) -> Arc<Galley> {
    if rows.start == 0 && rows.end >= g.rows.len() {
        return g.clone();
    }
    let dy = g.rows[rows.start].pos.y;
    let mut s = (**g).clone();
    s.rows = g.rows[rows]
        .iter()
        .map(|r| {
            let mut r = r.clone();
            r.pos.y -= dy;
            r
        })
        .collect();
    let mut rect = Rect::NOTHING;
    let mut mesh = Rect::NOTHING;
    let (mut verts, mut idx) = (0, 0);
    for r in &s.rows {
        rect = rect.union(r.rect());
        if r.visuals.mesh_bounds.is_positive() {
            mesh = mesh.union(r.visuals.mesh_bounds.translate(r.pos.to_vec2()));
        }
        verts += r.visuals.mesh.vertices.len();
        idx += r.visuals.mesh.indices.len();
    }
    s.rect = rect;
    s.mesh_bounds = mesh;
    s.num_vertices = verts;
    s.num_indices = idx;
    Arc::new(s)
}

/// Character index under `local` (galley coordinates), within `rows`.
fn char_at(g: &Galley, rows: Range<usize>, local: Vec2) -> Option<usize> {
    let mut start = 0;
    for (i, row) in g.rows.iter().enumerate() {
        let count = row.char_count_including_newline().0;
        if rows.contains(&i) && local.y >= row.min_y() && local.y < row.max_y() {
            let x = local.x - row.pos.x;
            return row.glyphs.iter().position(|gl| x >= gl.pos.x && x < gl.max_x()).map(|k| start + k);
        }
        start += count;
    }
    None
}

/// Galley-relative rectangles covering characters `range`, for `rows` only.
fn range_rects(g: &Galley, row_chars: &[usize], rows: Range<usize>, range: Range<usize>) -> Vec<Rect> {
    let mut out = Vec::new();
    for ri in rows {
        let (Some(row), Some(&cs)) = (g.rows.get(ri), row_chars.get(ri)) else { break };
        let ce = cs + row.glyphs.len();
        let (s, e) = (range.start.max(cs), range.end.min(ce));
        if s >= e {
            continue;
        }
        let x0 = row.pos.x + row.glyphs[s - cs].pos.x;
        let x1 = row.pos.x + row.glyphs[e - 1 - cs].max_x();
        out.push(Rect::from_min_max(pos2(x0, row.min_y()), pos2(x1, row.max_y())));
    }
    out
}

// ---------------------------------------------------------------------------
// Building items

const HEADING_SCALE: [f32; 6] = [1.7, 1.45, 1.25, 1.12, 1.0, 1.0];

struct Build<'a> {
    key: &'a LayoutKey,
    colors: PaperColors,
    loaded: [[bool; 4]; 3],
}

/// (family, slant synthetically) for a span.
fn reading_family(key: &LayoutKey, bold: bool, italic: bool, mono: bool) -> (FontFamily, bool) {
    reading_family_with(key, bold, italic, mono, &LOADED.lock().map(|l| *l).unwrap_or([[false; 4]; 3]))
}

fn reading_family_with(key: &LayoutKey, bold: bool, italic: bool, mono: bool, loaded: &[[bool; 4]; 3]) -> (FontFamily, bool) {
    if !key.have_reading {
        let fam = if mono { FontFamily::Monospace } else { FontFamily::Proportional };
        return (fam, italic);
    }
    let face = if mono {
        FACE_MONO
    } else {
        match key.face {
            Face::Serif => 0,
            Face::Sans => 1,
        }
    };
    let style = style_index(bold, italic);
    (family_name(face, style), italic && !loaded[face][style])
}

impl Build<'_> {
    fn item(&self, fonts: &mut egui::epaint::text::FontsView<'_>, block: &Block, images: &mut ImageCache, book: &Book) -> Item {
        let blh = self.key.font_size * self.key.line_spacing;
        let in_list = block.list_depth > 0;
        let (before, after) = match &block.kind {
            BlockKind::Heading(1) => (1.6, 0.6),
            BlockKind::Heading(2) => (1.4, 0.5),
            BlockKind::Heading(_) => (1.2, 0.45),
            BlockKind::Preformatted => (0.8, 0.8),
            BlockKind::Rule => (1.0, 1.0),
            BlockKind::Image { .. } => (0.8, 0.8),
            BlockKind::Paragraph if in_list => (0.25, 0.25),
            BlockKind::Paragraph => (0.6, 0.6),
        };
        let keep_with_next = matches!(block.kind, BlockKind::Heading(_));
        let kind = match &block.kind {
            BlockKind::Rule => ItemKind::Rule,
            BlockKind::Image { src, alt } => ItemKind::Image { src: src.clone(), alt: alt.clone(), dims: images.dims(book, src) },
            _ => match self.text(fonts, block) {
                Some(t) => ItemKind::Text(t),
                None => ItemKind::Empty,
            },
        };
        let (before, after) = if matches!(kind, ItemKind::Empty) { (0.3, 0.3) } else { (before, after) };
        Item { kind, before: before * blh, after: after * blh, keep_with_next }
    }

    fn text(&self, fonts: &mut egui::epaint::text::FontsView<'_>, block: &Block) -> Option<TextItem> {
        let base = self.key.font_size;
        let col_w = self.key.col_w;
        let (size, heading) = match block.kind {
            BlockKind::Heading(l) => (base * HEADING_SCALE[(l.clamp(1, 6) - 1) as usize], true),
            BlockKind::Preformatted => (base * 0.88, false),
            _ => (base, false),
        };
        let pre = block.kind == BlockKind::Preformatted;
        let spacing = if heading { self.key.line_spacing.min(1.3) } else { self.key.line_spacing };
        let line_h = (size * spacing).round().max(1.0);
        let quote = block.quote_depth > 0;
        let base_color = if quote { lerp_color(self.colors.text, self.colors.muted, 0.5) } else { self.colors.text };
        let quote_step = (base * 1.4).round();
        let list_step = (base * 1.8).round();
        let inset = (block.quote_depth as f32 * quote_step + block.list_depth as f32 * list_step).min(col_w * 0.4);
        let pad = if pre { (base * 0.6).round() } else { 0.0 };
        let avail = (col_w - inset - 2.0 * pad).max(20.0);

        let full = block.text();
        let keep = full.trim_end_matches(['\n', '\r']).len();
        if full[..keep].trim().is_empty() {
            return None;
        }
        let mut job = LayoutJob { wrap: TextWrapping::wrap_at_width(avail), ..Default::default() };
        let (halign, halign_off) = match block.align {
            Align::Center => (egui::Align::Center, avail / 2.0),
            Align::Right => (egui::Align::RIGHT, avail),
            _ => (egui::Align::LEFT, 0.0),
        };
        job.halign = halign;
        job.justify = self.key.justify && block.align == Align::Default && block.kind == BlockKind::Paragraph;

        let mut links = Vec::new();
        let mut chars = 0usize;
        let mut byte = 0usize;
        for span in &block.spans {
            let start = byte;
            byte += span.text.len();
            let end = byte.min(keep);
            if end <= start {
                continue;
            }
            let text = &span.text[..end - start];
            let st = span.style;
            let bold = st.bold || heading;
            let italic = st.italic || quote;
            let mono = st.code || pre;
            let (family, fake_italic) = reading_family_with(self.key, bold, italic, mono, &self.loaded);
            let mut sz = size;
            if st.small {
                sz *= 0.85;
            }
            if st.sup || st.sub {
                sz *= 0.72;
            }
            if st.code && !pre {
                sz *= 0.92;
            }
            let color = if span.link.is_some() { self.colors.link } else { base_color };
            let mut format = TextFormat {
                font_id: FontId::new(sz, family),
                line_height: Some(line_h),
                color,
                italics: fake_italic,
                ..Default::default()
            };
            if st.sup {
                format.valign = egui::Align::TOP;
            }
            // A raised footnote mark is coloured as a link but not underlined:
            // its underline would sit at the row's baseline, far below it.
            if st.underline || (span.link.is_some() && !st.sup && !st.sub) {
                format.underline = Stroke::new(1.0, color);
            }
            if st.strike {
                format.strikethrough = Stroke::new(1.0, color);
            }
            let c0 = chars;
            chars += text.chars().count();
            if let Some(link) = &span.link {
                links.push((c0..chars, link.clone()));
            }
            job.append(text, 0.0, format);
        }
        let lower = lower_chars(&job.text);
        let galley = fonts.layout_job(job);
        let mut row_chars = Vec::with_capacity(galley.rows.len() + 1);
        let mut c = 0;
        row_chars.push(0);
        for row in &galley.rows {
            c += row.char_count_including_newline().0;
            row_chars.push(c);
        }
        let marker = match (&block.marker, block.list_depth > 0) {
            (Some(m), true) if !m.trim().is_empty() => {
                let (family, _) = reading_family_with(self.key, false, false, false, &self.loaded);
                let format = TextFormat {
                    font_id: FontId::new(base, family),
                    line_height: Some(line_h),
                    color: self.colors.text,
                    ..Default::default()
                };
                let mut mj = LayoutJob::single_section(m.clone(), format);
                mj.wrap = TextWrapping::no_max_width();
                Some(fonts.layout_job(mj))
            }
            _ => None,
        };
        Some(TextItem {
            galley,
            inset,
            pad,
            halign_off,
            row_chars,
            links,
            lower,
            quote_depth: block.quote_depth,
            quote_step,
            marker,
            pre,
        })
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Size of an image in the column: natural size (one image pixel per
/// point), shrunk to fit the column and 85% of the page height. Unknown
/// sizes get a box for the alt text.
fn image_display_size(dims: Option<[u32; 2]>, col_w: f32, page_h: f32, blh: f32) -> Vec2 {
    let max_h = (page_h * 0.85).max(8.0);
    let col_w = col_w.max(8.0);
    match dims {
        Some([w, h]) if w > 0 && h > 0 => {
            let (w, h) = (w as f32, h as f32);
            let scale = 1.0f32.min(col_w / w).min(max_h / h);
            vec2((w * scale).max(1.0), (h * scale).max(1.0))
        }
        _ => vec2(col_w.min(blh * 14.0), (blh * 3.0).min(max_h)),
    }
}

// ---------------------------------------------------------------------------
// Images

#[derive(Clone, Copy, Debug, PartialEq)]
enum TexState {
    Ready(egui::TextureId),
    Pending,
    Failed,
}

struct TexSlot {
    handle: egui::TextureHandle,
    last_used: u64,
}

#[derive(Default)]
struct ImageCache {
    dims: HashMap<String, Option<[u32; 2]>>,
    textures: HashMap<String, TexSlot>,
    failed: HashSet<String>,
    frame: u64,
}

const MAX_IMAGE_SIDE: u32 = 2000;

impl ImageCache {
    /// Natural size from the file header (cheap; no decode).
    fn dims(&mut self, book: &Book, src: &str) -> Option<[u32; 2]> {
        if let Some(d) = self.dims.get(src) {
            return *d;
        }
        let d = book.images.get(src).and_then(|bytes| {
            image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .ok()?
                .into_dimensions()
                .ok()
                .map(|(w, h)| [w, h])
        });
        if self.dims.len() > 4096 {
            self.dims.clear();
        }
        self.dims.insert(src.to_owned(), d);
        d
    }

    fn texture(&mut self, ctx: &egui::Context, book: &Book, src: &str, budget: &mut u32) -> TexState {
        if let Some(slot) = self.textures.get_mut(src) {
            slot.last_used = self.frame;
            return TexState::Ready(slot.handle.id());
        }
        if self.failed.contains(src) {
            return TexState::Failed;
        }
        if *budget == 0 {
            return TexState::Pending;
        }
        *budget -= 1;
        let max_side = ctx.input(|i| i.max_texture_side).max(64) as u32;
        match decode_image(book.images.get(src), MAX_IMAGE_SIDE.min(max_side)) {
            Some(img) => {
                let handle = ctx.load_texture(format!("reader-img:{src}"), img, egui::TextureOptions::LINEAR);
                let id = handle.id();
                self.textures.insert(src.to_owned(), TexSlot { handle, last_used: self.frame });
                TexState::Ready(id)
            }
            None => {
                self.failed.insert(src.to_owned());
                TexState::Failed
            }
        }
    }

    /// Drops the least recently used textures beyond `keep` (never ones
    /// used this frame).
    fn evict(&mut self, keep: usize) {
        while self.textures.len() > keep {
            let Some(oldest) = self
                .textures
                .iter()
                .filter(|(_, s)| s.last_used < self.frame)
                .min_by_key(|(_, s)| s.last_used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.textures.remove(&oldest);
        }
    }
}

fn decode_image(bytes: Option<Vec<u8>>, max_side: u32) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(&bytes?).ok()?;
    let img = if img.width() > max_side || img.height() > max_side {
        img.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    if size[0] == 0 || size[1] == 0 {
        return None;
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

// ---------------------------------------------------------------------------
// Painting helpers

struct PaintStyle<'a> {
    colors: PaperColors,
    highlight_fill: Color32,
    pre_bg: Color32,
    needle: Option<&'a (usize, Vec<char>)>,
}

/// A painted text fragment with links, for hit testing next frame.
struct Hit {
    item: usize,
    origin: Pos2,
    rows: Range<usize>,
    rect: Rect,
}

// ---------------------------------------------------------------------------
// Pure logic: pagination, stacking, wheel, history, matching

/// One item measured for pagination: its rows' heights (one entry for an
/// item that cannot split) and the gap above it when it is not first on a
/// page.
#[derive(Clone, Debug, PartialEq)]
struct Measure {
    gap_before: f32,
    rows: Vec<f32>,
    splittable: bool,
    keep_with_next: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Frag {
    item: usize,
    rows: Range<usize>,
    /// Top of the fragment from the top of the page.
    y: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Page {
    frags: Vec<Frag>,
}

/// Splits items into pages of `page_h`. Rows are never cut or repeated; a
/// heading is not left last on a page; an item taller than a whole page
/// gets a page to itself (one row at a time when splittable), so this
/// always finishes. Never returns an empty list.
fn paginate(items: &[Measure], page_h: f32) -> Vec<Page> {
    const EPS: f32 = 0.01;
    let page_h = if page_h.is_finite() { page_h.max(1.0) } else { 1.0 };
    let mut pages = Vec::new();
    let mut cur = Page::default();
    let mut y = 0.0f32;
    let (mut i, mut r) = (0usize, 0usize);
    while i < items.len() {
        let it = &items[i];
        let len = it.rows.len();
        if r >= len && len > 0 {
            i += 1;
            r = 0;
            continue;
        }
        let gap = if cur.frags.is_empty() { 0.0 } else { it.gap_before };
        let rest = &it.rows[r.min(len)..];
        let total: f32 = rest.iter().sum();
        if y + gap + total <= page_h + EPS {
            cur.frags.push(Frag { item: i, rows: r..len, y: y + gap });
            y += gap + total;
            i += 1;
            r = 0;
            continue;
        }
        let mut k = 0;
        let mut h = 0.0;
        if it.splittable {
            while k < rest.len() && y + gap + h + rest[k] <= page_h + EPS {
                h += rest[k];
                k += 1;
            }
        }
        if k > 0 {
            cur.frags.push(Frag { item: i, rows: r..r + k, y: y + gap });
            r += k;
            pages.push(std::mem::take(&mut cur));
            y = 0.0;
            continue;
        }
        if cur.frags.is_empty() {
            // Nothing fits on an empty page: place one row (or the whole
            // unsplittable item) anyway so the reader can move on.
            let k = if it.splittable { 1 } else { len - r };
            cur.frags.push(Frag { item: i, rows: r..r + k, y: 0.0 });
            r += k;
            if r >= len {
                i += 1;
                r = 0;
            }
            pages.push(std::mem::take(&mut cur));
            y = 0.0;
            continue;
        }
        // Break before item i, taking a trailing heading along.
        if cur.frags.len() > 1
            && let Some(last) = cur.frags.last()
            && items[last.item].keep_with_next
            && last.rows.start == 0
            && last.rows.end == items[last.item].rows.len()
        {
            let last = cur.frags.pop().expect("checked");
            i = last.item;
            r = 0;
        }
        pages.push(std::mem::take(&mut cur));
        y = 0.0;
    }
    if !cur.frags.is_empty() || pages.is_empty() {
        pages.push(cur);
    }
    pages
}

/// Tops of items in one continuous column, and its total height.
fn stack(items: &[Measure]) -> (Vec<f32>, f32) {
    let mut tops = Vec::with_capacity(items.len());
    let mut y = 0.0;
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            y += it.gap_before;
        }
        tops.push(y);
        y += it.rows.iter().sum::<f32>();
    }
    (tops, y)
}

/// Turns wheel input into page turns: one per mouse notch; a trackpad
/// swipe (smooth deltas) turns one page, then waits for the swipe and its
/// momentum to end before turning again.
#[derive(Clone, Debug, Default)]
struct WheelTurns {
    acc: f32,
    quiet_until: f64,
    last: f64,
}

impl WheelTurns {
    /// `notches` > 0 means the content moves down (wheel up: go back).
    /// Returns pages to move forward (negative = back).
    fn feed(&mut self, notches: f32, smooth: bool, now: f64) -> i32 {
        if !notches.is_finite() || notches == 0.0 {
            return 0;
        }
        if now - self.last > 0.5 || self.acc * notches < 0.0 {
            self.acc = 0.0;
        }
        self.last = now;
        if smooth && now < self.quiet_until {
            self.quiet_until = now + 0.15;
            return 0;
        }
        self.acc += notches;
        if self.acc.abs() < 1.0 {
            return 0;
        }
        let turns = if smooth { self.acc.signum() as i32 } else { self.acc.trunc() as i32 };
        if smooth {
            self.acc = 0.0;
            self.quiet_until = now + 0.3;
        } else {
            self.acc -= turns as f32;
        }
        -turns
    }
}

/// A bounded undo stack.
#[derive(Clone, Debug)]
struct History<T> {
    items: Vec<T>,
    cap: usize,
}

impl<T> History<T> {
    fn new(cap: usize) -> Self {
        Self { items: Vec::new(), cap: cap.max(1) }
    }
    fn push(&mut self, item: T) {
        if self.items.len() >= self.cap {
            self.items.remove(0);
        }
        self.items.push(item);
    }
    fn pop(&mut self) -> Option<T> {
        self.items.pop()
    }
    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    fn len(&self) -> usize {
        self.items.len()
    }
}

/// Lowercases one char to one char, so indices stay in step with the text.
fn lower_chars(s: &str) -> Vec<char> {
    s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

/// Non-overlapping char ranges where `needle` occurs in `hay` (both already
/// lowercased).
fn find_matches(hay: &[char], needle: &[char]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if needle.is_empty() || needle.len() > hay.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == *needle {
            out.push(i..i + needle.len());
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

/// WCAG 2 contrast ratio between two colours (1 to 21).
#[cfg(test)]
fn contrast(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    fn luminance(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Chapter, ImageSource, Meta, Span, SpanStyle, TocEntry};

    fn text(rows: &[f32], gap: f32) -> Measure {
        Measure { gap_before: gap, rows: rows.to_vec(), splittable: true, keep_with_next: false }
    }

    fn solid(h: f32, gap: f32) -> Measure {
        Measure { gap_before: gap, rows: vec![h], splittable: false, keep_with_next: false }
    }

    fn heading(h: f32, gap: f32) -> Measure {
        Measure { gap_before: gap, rows: vec![h], splittable: true, keep_with_next: true }
    }

    /// Every row of every item appears exactly once, in order.
    fn assert_complete(items: &[Measure], pages: &[Page], page_h: f32) {
        let mut next = (0usize, 0usize);
        for page in pages {
            let mut bottom = 0.0;
            for f in &page.frags {
                let len = items[f.item].rows.len();
                if next.1 >= len && len > 0 {
                    next = (next.0 + 1, 0);
                }
                while next.0 < f.item && items[next.0].rows.is_empty() {
                    next = (next.0 + 1, 0);
                }
                assert_eq!((f.item, f.rows.start), next, "gap or duplicate in {pages:?}");
                next = (f.item, f.rows.end);
                if f.rows.end >= len {
                    next = (f.item + 1, 0);
                }
                bottom = f.y + items[f.item].rows[f.rows.clone()].iter().sum::<f32>();
            }
            if page.frags.len() > 1 {
                assert!(bottom <= page_h + 0.01, "overfull page {page:?}");
            }
        }
        assert_eq!(next.0, items.len());
    }

    #[test]
    fn paginate_fits_and_splits_rows() {
        let items = vec![text(&[10.0; 5], 0.0), text(&[10.0; 8], 5.0), solid(40.0, 5.0), text(&[10.0; 3], 5.0)];
        let pages = paginate(&items, 60.0);
        assert_complete(&items, &pages, 60.0);
        // Page 1: all of item 0 (50) then no room for gap + a row (5 + 10 = 65 > 60).
        assert_eq!(pages[0].frags, vec![Frag { item: 0, rows: 0..5, y: 0.0 }]);
        assert_eq!(pages[1].frags[0], Frag { item: 1, rows: 0..6, y: 0.0 });
        assert_eq!(pages[2].frags[0], Frag { item: 1, rows: 6..8, y: 0.0 });
        // The image never splits.
        for p in &pages {
            for f in &p.frags {
                if f.item == 2 {
                    assert_eq!(f.rows, 0..1);
                }
            }
        }
    }

    #[test]
    fn paginate_keeps_heading_with_next() {
        let items = vec![text(&[10.0; 4], 0.0), heading(12.0, 4.0), solid(30.0, 4.0)];
        let pages = paginate(&items, 60.0);
        assert_complete(&items, &pages, 60.0);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].frags.len(), 1, "heading moved off page 1: {pages:?}");
        assert_eq!(pages[1].frags[0].item, 1);
        assert_eq!(pages[1].frags[1].item, 2);
    }

    #[test]
    fn paginate_handles_tall_items_and_tiny_pages() {
        let items = vec![solid(500.0, 0.0), text(&[30.0; 4], 10.0), heading(25.0, 0.0), heading(25.0, 0.0)];
        for h in [0.0, 1.0, 20.0, 100.0, f32::NAN] {
            let pages = paginate(&items, h);
            assert_complete(&items, &pages, if h.is_finite() { h.max(1.0) } else { 1.0 });
            assert!(pages.len() <= 1 + 4 + 2 + 1);
        }
        assert_eq!(paginate(&[], 100.0), vec![Page::default()]);
        let empties = vec![text(&[], 0.0), text(&[], 5.0), text(&[10.0], 5.0)];
        let pages = paginate(&empties, 30.0);
        assert_eq!(pages.len(), 1);
    }

    #[test]
    fn paginate_random_lists_are_complete() {
        let mut seed = 7u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) % 100
        };
        for _ in 0..200 {
            let n = rnd() % 20;
            let items: Vec<Measure> = (0..n)
                .map(|_| match rnd() % 4 {
                    0 => solid(5.0 + rnd() as f32 * 2.0, 6.0),
                    1 => heading(20.0, 12.0),
                    _ => text(&vec![17.0; (rnd() % 12) as usize], 8.0),
                })
                .collect();
            let page_h = 40.0 + rnd() as f32 * 3.0;
            let pages = paginate(&items, page_h);
            assert_complete(&items, &pages, page_h);
        }
    }

    #[test]
    fn stack_adds_gaps_between_items() {
        let items = vec![text(&[10.0, 10.0], 99.0), solid(30.0, 5.0), text(&[10.0], 7.0)];
        let (tops, h) = stack(&items);
        assert_eq!(tops, vec![0.0, 25.0, 62.0]);
        assert_eq!(h, 72.0);
    }

    #[test]
    fn wheel_turns_one_page_per_notch_and_per_swipe() {
        let mut w = WheelTurns::default();
        assert_eq!(w.feed(-1.0, false, 0.0), 1);
        assert_eq!(w.feed(-1.0, false, 0.05), 1);
        assert_eq!(w.feed(1.0, false, 0.1), -1);
        assert_eq!(w.feed(-0.5, false, 0.2), 0);
        assert_eq!(w.feed(-0.5, false, 0.25), 1);
        // A trackpad swipe of many small deltas turns once.
        let mut w = WheelTurns::default();
        let mut turns = 0;
        for k in 0..60 {
            turns += w.feed(-0.2, true, 10.0 + k as f64 * 0.016);
        }
        assert_eq!(turns, 1);
        // After a pause the next swipe turns again.
        assert_eq!((0..10).map(|k| w.feed(-0.3, true, 20.0 + k as f64 * 0.016)).sum::<i32>(), 1);
        assert_eq!(w.feed(0.0, false, 30.0), 0);
        assert_eq!(w.feed(f32::NAN, false, 30.0), 0);
    }

    #[test]
    fn history_is_bounded_and_lifo() {
        let mut h = History::new(3);
        assert!(h.is_empty());
        for i in 0..5 {
            h.push(i);
        }
        assert_eq!(h.len(), 3);
        assert_eq!(h.pop(), Some(4));
        assert_eq!(h.pop(), Some(3));
        assert_eq!(h.pop(), Some(2));
        assert_eq!(h.pop(), None);
    }

    #[test]
    fn finds_matches_case_insensitively() {
        let hay = lower_chars("The cat sat on THE mat; thethe");
        assert_eq!(find_matches(&hay, &lower_chars("the")), vec![0..3, 15..18, 24..27, 27..30]);
        assert!(find_matches(&hay, &lower_chars("")).is_empty());
        assert!(find_matches(&lower_chars("ab"), &lower_chars("abc")).is_empty());
        assert_eq!(find_matches(&lower_chars("aaaa"), &lower_chars("aa")), vec![0..2, 2..4]);
        // Indices stay in characters, not bytes.
        assert_eq!(find_matches(&lower_chars("Ünïcode ÜN"), &lower_chars("ün")), vec![0..2, 8..10]);
    }

    #[test]
    fn image_sizes_fit_the_column_and_page() {
        assert_eq!(image_display_size(Some([200, 100]), 600.0, 800.0, 27.0), vec2(200.0, 100.0));
        let s = image_display_size(Some([1200, 600]), 600.0, 800.0, 27.0);
        assert_eq!(s, vec2(600.0, 300.0));
        let s = image_display_size(Some([600, 3000]), 600.0, 800.0, 27.0);
        assert!((s.y - 680.0).abs() < 0.01 && s.x < 600.0);
        let s = image_display_size(None, 600.0, 800.0, 27.0);
        assert!(s.x > 0.0 && s.y > 0.0);
        let s = image_display_size(Some([0, 0]), 0.0, 0.0, 27.0);
        assert!(s.x > 0.0 && s.y > 0.0);
    }

    /// Every text colour reaches WCAG AA (4.5:1) on what it is drawn on.
    #[test]
    fn papers_are_readable() {
        for sheet in [Sheet::White, Sheet::Sepia, Sheet::Dark] {
            let c = sheet_colors(sheet);
            let (hl, pre) = sheet_extras(sheet);
            for (name, fg, bg) in [
                ("text/bg", c.text, c.bg),
                ("muted/bg", c.muted, c.bg),
                ("link/bg", c.link, c.bg),
                ("quote/bg", lerp_color(c.text, c.muted, 0.5), c.bg),
                ("text/highlight", c.text, hl),
                ("link/highlight", c.link, hl),
                ("muted/highlight", c.muted, hl),
                ("text/pre", c.text, pre),
                ("link/pre", c.link, pre),
            ] {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{sheet:?} {name}: {ratio:.2}");
            }
        }
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    }

    #[test]
    fn missing_reading_fonts_fall_back() {
        let key = LayoutKey {
            chapter: 0,
            col_w: 500.0,
            ppp: 1.0,
            font_size: 18.0,
            line_spacing: 1.5,
            face: Face::Serif,
            justify: false,
            sheet: Sheet::White,
            have_reading: false,
        };
        assert_eq!(reading_family_with(&key, true, true, false, &[[true; 4]; 3]), (FontFamily::Proportional, true));
        let key = LayoutKey { have_reading: true, face: Face::Sans, ..key };
        assert_eq!(reading_family_with(&key, false, true, false, &[[false; 4]; 3]), (family_name(1, 1), true));
        assert_eq!(reading_family_with(&key, true, false, true, &[[true; 4]; 3]), (family_name(2, 2), false));
    }

    #[test]
    fn every_reading_family_is_registered_and_non_empty() {
        let mut defs = egui::FontDefinitions::default();
        add_reading_fonts(&mut defs);
        for face in 0..3 {
            for style in 0..4 {
                let list = defs.families.get(&family_name(face, style)).expect("family");
                assert!(!list.is_empty());
                assert!(list.iter().all(|n| defs.font_data.contains_key(n)));
            }
        }
    }

    // -- Whole view, in a headless egui context --------------------------------

    fn lorem(n: usize, seed: usize) -> String {
        const WORDS: [&str; 12] =
            ["lorem", "ipsum", "dolor", "sit", "amet", "consectetur", "adipiscing", "elit", "sed", "do", "eiusmod", "tempor"];
        (0..n).map(|i| WORDS[(i * 7 + seed) % WORDS.len()]).collect::<Vec<_>>().join(" ")
    }

    fn sample_book() -> Arc<Book> {
        let mut chapters = Vec::new();
        for c in 0..3 {
            let mut blocks = vec![Block::heading(1, &format!("Chapter {}", c + 1))];
            for p in 0..25 {
                let mut b = Block::paragraph(&lorem(40 + (p * 13) % 70, p + c));
                if p % 5 == 1 {
                    b.spans.push(Span {
                        text: " a link".into(),
                        style: SpanStyle { italic: true, ..Default::default() },
                        link: Some("OEBPS/c2.xhtml#mid".into()),
                    });
                }
                if p == 3 {
                    b.quote_depth = 1;
                }
                if p == 4 {
                    b.list_depth = 1;
                    b.marker = Some("\u{2022}".into());
                }
                blocks.push(b);
                if p == 8 {
                    blocks.push(Block::new(BlockKind::Rule));
                    blocks.push(Block::new(BlockKind::Image { src: "img/missing.png".into(), alt: "A map".into() }));
                    blocks.push(Block::heading(2, "A section"));
                }
                if p == 12 {
                    let mut pre = Block::new(BlockKind::Preformatted);
                    pre.spans.push(Span { text: "fn main() {\n    println!(\"hi\");\n}\n".into(), ..Default::default() });
                    blocks.push(pre);
                }
            }
            chapters.push(Chapter {
                href: format!("OEBPS/c{}.xhtml", c + 1),
                title: format!("Chapter {}", c + 1),
                blocks,
                anchors: HashMap::from([("mid".to_owned(), 10)]),
            });
            if c == 1 {
                // An empty chapter between two real ones must be skipped.
                chapters.push(Chapter { href: "OEBPS/empty.xhtml".into(), ..Default::default() });
            }
        }
        Arc::new(Book {
            meta: Meta { title: "Test".into(), ..Default::default() },
            chapters,
            toc: vec![TocEntry { title: "Chapter 1".into(), depth: 0, chapter: 0, block: 0 }],
            cover: None,
            images: ImageSource::none(),
        })
    }

    struct Harness {
        ctx: egui::Context,
        size: Vec2,
        time: f64,
    }

    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            let mut defs = egui::FontDefinitions::default();
            add_reading_fonts(&mut defs);
            ctx.set_fonts(defs);
            Self { ctx, size: vec2(900.0, 640.0), time: 0.0 }
        }

        fn frame(&mut self, view: &mut ReaderView, prefs: &ReaderPrefs, events: Vec<egui::Event>) -> ReaderOutput {
            self.time += 0.5;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut out = ReaderOutput::default();
            let full = self.ctx.run_ui(input, |ui| {
                out = view.ui(ui, prefs, true);
            });
            full.drop_without_applying_deltas();
            out
        }
    }

    fn walk(h: &mut Harness, view: &mut ReaderView, prefs: &ReaderPrefs, forward: bool) -> Vec<(Position, Option<(usize, usize)>)> {
        let mut seen = vec![(view.position(), view.page_in_chapter())];
        for _ in 0..2000 {
            if forward {
                view.next_page();
            } else {
                view.prev_page();
            }
            h.frame(view, prefs, Vec::new());
            let now = (view.position(), view.page_in_chapter());
            if now == *seen.last().unwrap() {
                return seen;
            }
            seen.push(now);
        }
        panic!("paging did not stop");
    }

    #[test]
    fn pages_through_the_whole_book_and_back() {
        let mut h = Harness::new();
        let book = sample_book();
        let mut view = ReaderView::new(book.clone(), Position::default());
        let prefs = ReaderPrefs::default();
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.page_in_chapter().map(|p| p.0), Some(1));

        let forward = walk(&mut h, &mut view, &prefs, true);
        let chapters: HashSet<usize> = forward.iter().map(|(p, _)| p.chapter).collect();
        assert_eq!(chapters, HashSet::from([0, 1, 3]), "every non-empty chapter visited");
        for pair in forward.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(a.0 <= b.0, "positions go forward: {a:?} then {b:?}");
            if a.0.chapter == b.0.chapter {
                assert_eq!(b.1.unwrap().0, a.1.unwrap().0 + 1);
            } else {
                assert_eq!(a.1.unwrap().0, a.1.unwrap().1, "left chapter from its last page");
                assert_eq!(b.1.unwrap().0, 1);
            }
        }
        assert!(forward.len() > 10, "a real book has many pages: {}", forward.len());

        let mut back = walk(&mut h, &mut view, &prefs, false);
        back.reverse();
        assert_eq!(back, forward, "forward then back lands on the same pages");
        assert_eq!(view.position(), Position::default());
    }

    #[test]
    fn resize_keeps_the_text_and_scrolling_works() {
        let mut h = Harness::new();
        let mut view = ReaderView::new(sample_book(), Position { chapter: 0, block: 0 });
        let mut prefs = ReaderPrefs { justify: true, ..Default::default() };
        h.frame(&mut view, &prefs, Vec::new());
        for _ in 0..4 {
            view.next_page();
            h.frame(&mut view, &prefs, Vec::new());
        }
        let anchor = view.anchor;
        let before = view.position();
        h.size = vec2(620.0, 480.0);
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.anchor, anchor, "the exact place survives a re-layout");
        let lay = view.layout.as_ref().unwrap();
        let p = lay.page_index(anchor);
        assert!(lay.page_start(p) <= anchor);
        assert!(view.position() <= before);

        // A tiny window neither panics nor loops.
        h.size = vec2(30.0, 20.0);
        h.frame(&mut view, &prefs, Vec::new());
        h.size = vec2(200.0, 90.0);
        h.frame(&mut view, &prefs, Vec::new());
        view.next_page();
        h.frame(&mut view, &prefs, Vec::new());

        // Scrolling mode: keys scroll, End reaches the end, PageDown moves on.
        h.size = vec2(900.0, 640.0);
        prefs.paged = false;
        view.set_position(Position { chapter: 0, block: 0 });
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.page_in_chapter(), None);
        let key = |k| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        h.frame(&mut view, &prefs, vec![key(egui::Key::PageDown)]);
        assert!(view.scroll_y > 100.0);
        assert!(view.position().block > 0);
        h.frame(&mut view, &prefs, vec![key(egui::Key::End)]);
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position().chapter, 0);
        h.frame(&mut view, &prefs, vec![key(egui::Key::PageDown)]);
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position(), Position { chapter: 1, block: 0 });
        h.frame(&mut view, &prefs, vec![key(egui::Key::PageUp)]);
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position().chapter, 0);
        assert!(view.position().block > 10, "back at the end of chapter 1");
    }

    #[test]
    fn jumps_history_and_highlight() {
        let mut h = Harness::new();
        let book = sample_book();
        let mut view = ReaderView::new(book.clone(), Position::default());
        let prefs = ReaderPrefs::default();
        h.frame(&mut view, &prefs, Vec::new());
        assert!(!view.can_go_back());
        let target = Position { chapter: 1, block: 20 };
        view.jump(target);
        view.set_highlight(Some((target, "LOREM".into())));
        let out = h.frame(&mut view, &prefs, Vec::new());
        assert!(out.moved);
        assert_eq!(view.position().chapter, 1);
        let lay = view.layout.as_ref().unwrap();
        let page = &lay.pages[lay.page_index(view.anchor)];
        assert!(page.frags.iter().any(|f| f.item == 20), "highlighted block is on the page");
        assert!(view.can_go_back());
        view.back();
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position(), Position::default());
        assert!(!view.can_go_back());
        let out = h.frame(&mut view, &prefs, Vec::new());
        assert!(!out.moved);

        // Highlight rectangles land on the text, also across rows.
        let lay = view.layout.as_ref().unwrap();
        let ItemKind::Text(t) = &lay.items[1].kind else { panic!("paragraph") };
        assert!(t.galley.rows.len() > 1);
        let all = 0..t.lower.len();
        let rects = range_rects(&t.galley, &t.row_chars, 0..t.galley.rows.len(), all);
        assert_eq!(rects.len(), t.galley.rows.len());
        let row0_end = t.row_chars[1];
        let span = row0_end - 3..row0_end + 3;
        assert_eq!(range_rects(&t.galley, &t.row_chars, 0..t.galley.rows.len(), span).len(), 2);
        // A point on the first glyph maps back to character 0.
        let g0 = &t.galley.rows[0];
        let p = vec2(g0.pos.x + g0.glyphs[0].pos.x + 1.0, g0.pos.y + 2.0);
        assert_eq!(char_at(&t.galley, 0..1, p), Some(0));

        // Splitting a galley keeps exactly the asked rows.
        let sub = sub_galley(&t.galley, 1..2);
        assert_eq!(sub.rows.len(), 1);
        assert_eq!(sub.rows[0].pos.y, 0.0);

        // Wheel notches turn pages; Ctrl+wheel is left to the shell.
        let wheel = |ctrl: bool| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers { ctrl, ..Default::default() },
        };
        let hover = egui::Event::PointerMoved(pos2(450.0, 300.0));
        h.frame(&mut view, &prefs, vec![hover.clone()]);
        h.frame(&mut view, &prefs, vec![hover.clone(), wheel(true)]);
        assert_eq!(view.page_in_chapter().unwrap().0, 1);
        h.frame(&mut view, &prefs, vec![hover, wheel(false)]);
        assert_eq!(view.page_in_chapter().unwrap().0, 2);
    }

    #[test]
    fn empty_book_and_empty_chapters_do_not_trap() {
        let mut h = Harness::new();
        let prefs = ReaderPrefs::default();
        let empty = Arc::new(Book {
            meta: Meta::default(),
            chapters: vec![],
            toc: vec![],
            cover: None,
            images: ImageSource::none(),
        });
        let mut view = ReaderView::new(empty, Position { chapter: 3, block: 3 });
        h.frame(&mut view, &prefs, Vec::new());
        view.next_page();
        view.prev_page();
        view.next_chapter();
        view.back();
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position(), Position::default());

        let mut chapters = vec![Chapter::default(), Chapter::default()];
        chapters[1].blocks.push(Block::paragraph("Only text"));
        chapters.push(Chapter::default());
        let book = Arc::new(Book { meta: Meta::default(), chapters, toc: vec![], cover: None, images: ImageSource::none() });
        let mut view = ReaderView::new(book, Position::default());
        h.frame(&mut view, &prefs, Vec::new());
        view.next_page();
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position(), Position { chapter: 1, block: 0 });
        view.next_page();
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position(), Position { chapter: 1, block: 0 });
        view.prev_page();
        h.frame(&mut view, &prefs, Vec::new());
        assert_eq!(view.position(), Position { chapter: 1, block: 0 });
    }
}
