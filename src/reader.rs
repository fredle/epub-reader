//! The page: lays a book's blocks out as text and images in a reading
//! column, paged or scrolling, on its own paper colour, and handles reading
//! input. STUB: the public items below are a frozen contract; the bodies are
//! to be written.
//!
//! This module owns its own colours (the paper) and fonts (the reading
//! faces); the rest of the window uses `theme.rs`.

#![allow(dead_code)]

use std::sync::Arc;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::book::{Book, Position};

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
    pub bg: egui::Color32,
    pub text: egui::Color32,
    pub muted: egui::Color32,
    pub link: egui::Color32,
    pub rule: egui::Color32,
}

/// Resolves `Paper::Auto` against the current egui theme.
pub fn paper_colors(paper: Paper, ctx: &egui::Context) -> PaperColors {
    let dark = match paper {
        Paper::Auto => ctx.theme() == egui::Theme::Dark,
        Paper::Dark => true,
        _ => false,
    };
    if dark {
        PaperColors {
            bg: egui::Color32::from_rgb(0x16, 0x17, 0x1B),
            text: egui::Color32::from_rgb(0xD8, 0xDA, 0xE0),
            muted: egui::Color32::from_rgb(0x8E, 0x93, 0xA0),
            link: egui::Color32::from_rgb(0xF0, 0xA0, 0x78),
            rule: egui::Color32::from_rgb(0x34, 0x37, 0x40),
        }
    } else {
        PaperColors {
            bg: egui::Color32::WHITE,
            text: egui::Color32::from_rgb(0x1E, 0x1F, 0x24),
            muted: egui::Color32::from_rgb(0x66, 0x6B, 0x78),
            link: egui::Color32::from_rgb(0xA4, 0x48, 0x22),
            rule: egui::Color32::from_rgb(0xDD, 0xDF, 0xE5),
        }
    }
}

/// Adds the reading faces (regular, italic, bold, bold italic for serif and
/// sans, and a monospace) to `fonts` under this module's own family names.
/// Called once from `theme::install_fonts` before `ctx.set_fonts`.
pub fn add_reading_fonts(fonts: &mut egui::FontDefinitions) {
    let _ = fonts;
}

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

pub struct ReaderView {
    book: Arc<Book>,
    position: Position,
}

impl ReaderView {
    pub fn new(book: Arc<Book>, position: Position) -> Self {
        let position = book.clamp(position);
        Self { book, position }
    }

    /// Paints the page into all of `ui`'s available rect (paper background
    /// included) and handles input over it: wheel, clicks on the page edges
    /// and on links, and, when `keys` is true, the reading keys (Left/Right,
    /// PageUp/PageDown, Space/Shift+Space, Home/End, and Up/Down in
    /// scrolling mode). Pass `keys: false` while a text field has focus or a
    /// panel is open.
    pub fn ui(&mut self, ui: &mut egui::Ui, prefs: &ReaderPrefs, keys: bool) -> ReaderOutput {
        let _ = keys;
        let rect = ui.available_rect_before_wrap();
        ui.painter().rect_filled(rect, 0, paper_colors(prefs.paper, ui.ctx()).bg);
        ui.allocate_rect(rect, egui::Sense::hover());
        ReaderOutput::default()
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
        self.position = self.book.clamp(position);
    }

    /// Moves without recording history (restoring a saved place, dragging
    /// the progress bar).
    pub fn set_position(&mut self, position: Position) {
        self.position = self.book.clamp(position);
    }

    /// True when a jump (link, contents, search, bookmark) can be undone.
    pub fn can_go_back(&self) -> bool {
        false
    }

    /// Returns to where the last jump was made from.
    pub fn back(&mut self) {}

    pub fn next_page(&mut self) {}
    pub fn prev_page(&mut self) {}
    pub fn next_chapter(&mut self) {}
    pub fn prev_chapter(&mut self) {}

    /// In paged mode, once laid out: (page within the chapter, 1-based;
    /// pages in the chapter). `None` in scrolling mode or before layout.
    pub fn page_in_chapter(&self) -> Option<(usize, usize)> {
        None
    }

    /// Marks every occurrence of `text` (case-insensitive) in the block at
    /// `position` until cleared with `None`: for a search result.
    pub fn set_highlight(&mut self, highlight: Option<(Position, String)>) {
        let _ = highlight;
    }
}
