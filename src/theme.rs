//! The app's look: colours for light and dark, type, spacing, fonts and the
//! painted pieces (cards, book tiles, covers, buttons, rows, icons, progress,
//! the segmented control). Everything visual that is not layout lives here,
//! so the window code in `app.rs` only says what goes where.
//!
//! The page itself (paper and reading faces) belongs to `reader.rs`; the
//! chrome drawn next to the page takes its colours from the paper through
//! `on_paper`.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use crate::i18n::{self, Lang};

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, TextStyle, Theme, Vec2, pos2, vec2,
};

/// Corner radius of cards.
pub const CARD_RADIUS: u8 = 12;
/// Corner radius of buttons, inputs and the segmented control.
pub const CONTROL_RADIUS: u8 = 8;
/// Corner radius of book covers.
pub const COVER_RADIUS: u8 = 4;
/// Height of buttons and single-line controls.
pub const CONTROL_HEIGHT: f32 = 32.0;
/// Height of the main button.
pub const PRIMARY_HEIGHT: f32 = 44.0;
/// Text sizes.
pub const BODY_SIZE: f32 = 14.5;
pub const SMALL_SIZE: f32 = 12.5;
pub const TITLE_SIZE: f32 = 20.0;
pub const HEADLINE_SIZE: f32 = 24.0;

/// The layout grid: window margin, gap between cards, gap between controls.
pub const MARGIN: f32 = 16.0;
pub const GAP: f32 = 12.0;
pub const SPACE: f32 = 8.0;

/// Reader chrome.
pub const BAR_HEIGHT: f32 = 48.0;
pub const BOTTOM_BAR_HEIGHT: f32 = 40.0;
pub const FOOTER_HEIGHT: f32 = 34.0;
pub const SIDE_WIDTH: f32 = 312.0;
pub const POPOVER_WIDTH: f32 = 332.0;
pub const MENU_WIDTH: f32 = 208.0;
/// Pointer this close to the top edge brings the chrome back in full screen.
pub const REVEAL_EDGE: f32 = 56.0;

/// Library grid.
pub const TILE_MIN_WIDTH: f32 = 150.0;
pub const TILE_MAX_WIDTH: f32 = 280.0;
pub const TILE_PAD: f32 = 8.0;
pub const COVER_RATIO: f32 = 1.5;
pub const FEATURE_COVER: Vec2 = vec2(124.0, 186.0);
pub const FEATURE_BUTTON_WIDTH: f32 = 196.0;
pub const LIST_ROW_HEIGHT: f32 = 34.0;
pub const ICON_BUTTON: f32 = 32.0;

/// Font family for headings and the main button. Always defined; it falls
/// back to the regular face when Segoe UI Semibold is missing.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn body() -> FontId {
    FontId::new(BODY_SIZE, FontFamily::Proportional)
}

pub fn body_strong() -> FontId {
    FontId::new(BODY_SIZE, semibold())
}

pub fn small() -> FontId {
    FontId::new(SMALL_SIZE, FontFamily::Proportional)
}

pub fn small_strong() -> FontId {
    FontId::new(SMALL_SIZE, semibold())
}

pub fn title() -> FontId {
    FontId::new(TITLE_SIZE, semibold())
}

pub fn headline() -> FontId {
    FontId::new(HEADLINE_SIZE, semibold())
}

pub fn margin() -> egui::Margin {
    egui::Margin::same(MARGIN as i8)
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Window background.
    pub bg: Color32,
    /// Cards and inputs.
    pub surface: Color32,
    /// A row under the pointer.
    pub hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Fills: the main button, the selected segment, progress.
    pub accent: Color32,
    /// Accent-coloured text, dark enough to read on surfaces and on
    /// `accent_soft`.
    pub accent_text: Color32,
    /// Text on an accent fill.
    pub on_accent: Color32,
    /// Accent at low strength, for tiles, pills and highlights.
    pub accent_soft: Color32,
    /// Resting fill of secondary buttons.
    pub control: Color32,
    pub control_hover: Color32,
    /// Unchecked boxes, progress tracks and the segmented control's track.
    pub track: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub error: Color32,
    pub error_soft: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Warm paper-like neutrals with a burnt orange accent: the colour of an old
/// cloth binding.
const LIGHT: Palette = Palette {
    bg: hex(0xF6F4F1),
    surface: hex(0xFFFFFF),
    hover: hex(0xF4EFEA),
    border: hex(0xE4DED7),
    text: hex(0x1F1B18),
    muted: hex(0x645D56),
    accent: hex(0xB4532A),
    accent_text: hex(0x9A4220),
    on_accent: hex(0xFFFFFF),
    accent_soft: hex(0xF7E8E0),
    control: hex(0xFFFFFF),
    control_hover: hex(0xF1ECE6),
    track: hex(0xEBE6E0),
    success: hex(0x1E7346),
    success_soft: hex(0xE4F2E9),
    warn: hex(0x8A5300),
    warn_soft: hex(0xFAEFDC),
    error: hex(0xBC2F2C),
    error_soft: hex(0xFBEAE8),
};

const DARK: Palette = Palette {
    bg: hex(0x151413),
    surface: hex(0x1E1C1A),
    hover: hex(0x282522),
    border: hex(0x36322E),
    text: hex(0xEEEAE5),
    muted: hex(0xA49D95),
    accent: hex(0xE08A5E),
    accent_text: hex(0xF2A782),
    on_accent: hex(0x1C0F08),
    accent_soft: hex(0x3B271D),
    control: hex(0x262321),
    control_hover: hex(0x302C29),
    track: hex(0x35312D),
    success: hex(0x63C892),
    success_soft: hex(0x1B3126),
    warn: hex(0xE5AE55),
    warn_soft: hex(0x3A2E19),
    error: hex(0xFF8A85),
    error_soft: hex(0x3E2226),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

pub fn palette_for(dark: bool) -> Palette {
    if dark { DARK } else { LIGHT }
}

/// The palette for chrome drawn on a reading paper: the paper's own ground
/// and inks, with the accent of the matching light or dark palette.
pub fn on_paper(dark: bool, bg: Color32, text: Color32, muted: Color32, rule: Color32) -> Palette {
    let mut p = palette_for(dark);
    p.bg = bg;
    p.text = text;
    p.muted = muted;
    p.border = rule;
    p.hover = bg.lerp_to_gamma(text, 0.07);
    p.track = bg.lerp_to_gamma(text, 0.13);
    p.control = bg;
    p.control_hover = p.hover;
    p
}

/// Whether a paper ground is dark (for choosing the chrome around it).
pub fn is_dark(color: Color32) -> bool {
    let [r, g, b, _] = color.to_array();
    (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 < 128
}

fn visuals(p: Palette, mut v: egui::Visuals) -> egui::Visuals {
    let radius = CornerRadius::same(CONTROL_RADIUS);
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    v.window_shadow = egui::epaint::Shadow::NONE;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.menu_corner_radius = CornerRadius::same(CONTROL_RADIUS);
    v.extreme_bg_color = p.surface;
    v.faint_bg_color = p.bg;
    v.hyperlink_color = p.accent_text;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    v.text_cursor.stroke = Stroke::new(1.5, p.accent_text);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = radius;

    w.inactive.bg_fill = p.track;
    w.inactive.weak_bg_fill = p.control;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = radius;

    w.hovered.bg_fill = p.control_hover;
    w.hovered.weak_bg_fill = p.control_hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    w.hovered.fg_stroke = Stroke::new(1.5, p.text);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.accent_soft;
    w.active.weak_bg_fill = p.accent_soft;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.5, p.text);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.control_hover;
    w.open.weak_bg_fill = p.control_hover;
    w.open.bg_stroke = Stroke::new(1.0, p.accent);
    w.open.fg_stroke = Stroke::new(1.0, p.text);
    w.open.corner_radius = radius;
    v
}

/// The full widget look for a light or dark surface, for a panel whose
/// darkness follows the paper rather than Windows.
pub fn visuals_for(dark: bool) -> egui::Visuals {
    if dark {
        visuals(DARK, egui::Visuals::dark())
    } else {
        visuals(LIGHT, egui::Visuals::light())
    }
}

/// Colours, type sizes and spacing. Call once at start.
pub fn apply(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Light, visuals_for(false));
    ctx.set_visuals_of(Theme::Dark, visuals_for(true));
    // Ctrl+plus/minus/0 change the text size of the book, not the window.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(SPACE, SPACE);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = CONTROL_HEIGHT;
        style.spacing.slider_width = 150.0;
        style.spacing.icon_width = 18.0;
        style.spacing.combo_width = 110.0;
        for (text_style, size) in [
            (TextStyle::Body, BODY_SIZE),
            (TextStyle::Button, BODY_SIZE),
            (TextStyle::Small, 12.0),
            (TextStyle::Heading, TITLE_SIZE),
        ] {
            style
                .text_styles
                .insert(text_style, FontId::new(size, FontFamily::Proportional));
        }
    });
}

/// Uses Windows' Segoe UI for the interface, so the app looks at home, with
/// Windows' East Asian fonts behind it so file names in any script show.
/// The fonts for the display language and Windows' language come first,
/// shifted onto Segoe UI's baseline. egui's built-in fonts stay as the last
/// fallback.
pub fn install_fonts(ctx: &egui::Context, languages: &[Lang]) {
    let fonts_dir = PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    let add = |fonts: &mut egui::FontDefinitions, file: &str, shift: f32| -> bool {
        if fonts.font_data.contains_key(file) {
            return true;
        }
        let Ok(bytes) = std::fs::read(fonts_dir.join(file)) else {
            return false;
        };
        let data = egui::FontData::from_owned(bytes).tweak(egui::FontTweak {
            y_offset_factor: shift,
            ..Default::default()
        });
        fonts.font_data.insert(file.to_owned(), Arc::new(data));
        true
    };

    let mut regular = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if add(&mut fonts, "segoeui.ttf", 0.0) {
        regular.insert(0, "segoeui.ttf".to_owned());
    }
    let mut strong = regular.clone();
    if add(&mut fonts, "seguisb.ttf", 0.0) {
        strong.insert(0, "seguisb.ttf".to_owned());
    }
    for lang in languages {
        // The shift puts mixed text on one baseline: some of these fonts sit
        // higher on the line than the Latin font.
        let found = lang
            .system_fonts()
            .iter()
            .find(|(file, shift)| add(&mut fonts, file, *shift));
        if let Some((file, _)) = found {
            for list in [&mut regular, &mut strong] {
                if !list.iter().any(|name| name == file) {
                    list.push((*file).to_owned());
                }
            }
        }
    }
    for file in ["YuGothR.ttc", "msyh.ttc", "malgun.ttf"] {
        if add(&mut fonts, file, 0.0) {
            for list in [&mut regular, &mut strong] {
                if !list.iter().any(|name| name == file) {
                    list.push(file.to_owned());
                }
            }
        }
    }
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(semibold(), strong);
    crate::reader::add_reading_fonts(&mut fonts);
    ctx.set_fonts(fonts);
}

/// A rounded panel that groups related things.
pub fn card(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(egui::Margin::symmetric(16, 12))
}

/// A plain strip of window: the given fill and the grid's side margins.
pub fn strip(fill: Color32, top: i8, bottom: i8) -> egui::Frame {
    egui::Frame::new().fill(fill).inner_margin(egui::Margin {
        left: MARGIN as i8,
        right: MARGIN as i8,
        top,
        bottom,
    })
}

/// The side panel's frame.
pub fn side_frame(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .inner_margin(egui::Margin { left: 12, right: 12, top: 12, bottom: 12 })
}

/// A floating card (text settings, a book's menu).
pub fn popover_frame(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(egui::Margin::same(16))
}

pub fn menu_frame(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CONTROL_RADIUS + 2)
        .inner_margin(egui::Margin::same(4))
}

/// A small heading above a group of controls.
pub fn section_label(ui: &mut egui::Ui, text: &str, p: Palette) {
    ui.label(
        egui::RichText::new(text)
            .family(semibold())
            .size(SMALL_SIZE)
            .color(p.muted),
    );
}

/// The heading of a screen ("Library").
pub fn screen_title(ui: &mut egui::Ui, text: &str, p: Palette) {
    ui.label(egui::RichText::new(text).font(headline()).color(p.text));
}

/// Plain body text in a given colour.
pub fn text(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    ui.label(egui::RichText::new(text).font(body()).color(color))
}

pub fn small_text(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    ui.label(egui::RichText::new(text).font(small()).color(color))
}

/// The one filled button on the screen: the thing to press next.
pub fn primary_button<'a>(p: Palette, text: impl Into<String>, enabled: bool, width: f32) -> egui::Button<'a> {
    let label = egui::RichText::new(text)
        .family(semibold())
        .size(15.5)
        .color(if enabled { p.on_accent } else { p.muted });
    egui::Button::new(label)
        .fill(if enabled { p.accent } else { p.track })
        .stroke(Stroke::NONE)
        .corner_radius(10)
        .min_size(Vec2::new(width, PRIMARY_HEIGHT))
}

/// A quiet bordered button for everything that is not the next step.
pub fn secondary_button<'a>(p: Palette, text: impl Into<String>) -> egui::Button<'a> {
    egui::Button::new(egui::RichText::new(text).color(p.text))
        .fill(p.control)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CONTROL_RADIUS)
        .min_size(Vec2::new(0.0, CONTROL_HEIGHT))
}

/// A secondary button with a drawn icon before its label.
pub fn secondary_icon_button(ui: &mut egui::Ui, icon: Icon, text: &str, p: Palette) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), body(), p.text);
    let size = vec2(galley.size().x + 12.0 + 18.0 + 8.0 + 14.0, CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        p.track
    } else if response.hovered() {
        p.control_hover
    } else {
        p.control
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    painter.rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0, p.border), StrokeKind::Inside);
    paint_icon(painter, pos2(rect.left() + 12.0 + 9.0, rect.center().y), icon, p.text);
    painter.galley(
        pos2(rect.left() + 12.0 + 18.0 + 8.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A text link: accent text, underlined under the pointer.
pub fn link(ui: &mut egui::Ui, text: &str, font: FontId, p: Palette) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, p.accent_text);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    let color = if response.is_pointer_button_down_on() { p.text } else { p.accent_text };
    if response.hovered() {
        let y = rect.bottom() - 1.0;
        ui.painter().line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, color));
    }
    ui.painter().galley(rect.min, galley, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A one-line text cut to `width` with an ellipsis.
pub fn truncated(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    painter.layout_job(job)
}

/// Text wrapped to `width`, at most `rows` lines, the last cut with an
/// ellipsis.
pub fn wrapped(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    painter.layout_job(job)
}

/// A small rounded label such as a status, laid out like a widget.
pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let max = ui.available_width().max(40.0);
    let galley = truncated(ui.painter(), text, FontId::new(12.0, semibold()), fg, max - 20.0);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, 12, bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    response
}

/// Icons drawn with lines, so they never depend on a font having a glyph.
/// Never put emoji or symbol characters in labels: draw the icon here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    ArrowLeft,
    Close,
    Plus,
    Folder,
    Contents,
    Search,
    Bookmark,
    BookmarkFilled,
    /// "Aa": text settings.
    Text,
    /// A small "A": smaller text.
    TextSmaller,
    /// A large "A": larger text.
    TextLarger,
    FullScreen,
    ExitFullScreen,
    More,
    Book,
    Check,
}

/// An "A" drawn with three lines, `h` tall, standing on `base`.
fn letter_a(painter: &egui::Painter, base: Pos2, h: f32, stroke: Stroke) {
    let half = h * 0.42;
    let top = base + vec2(0.0, -h);
    let left = base + vec2(-half, 0.0);
    let right = base + vec2(half, 0.0);
    painter.add(Shape::line(vec![left, top, right], stroke));
    let t = 0.62;
    let a = left.lerp(top, 1.0 - t);
    let b = right.lerp(top, 1.0 - t);
    painter.line_segment([a, b], stroke);
}

pub fn paint_icon(painter: &egui::Painter, centre: Pos2, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    let c = centre;
    match icon {
        Icon::ArrowLeft => {
            painter.line_segment([c + vec2(6.5, 0.0), c + vec2(-6.5, 0.0)], stroke);
            painter.add(Shape::line(
                vec![c + vec2(-1.5, -5.0), c + vec2(-6.5, 0.0), c + vec2(-1.5, 5.0)],
                stroke,
            ));
        }
        Icon::Close => {
            let d = 4.5;
            painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
            painter.line_segment([c + vec2(d, -d), c + vec2(-d, d)], stroke);
        }
        Icon::Plus => {
            let d = 5.0;
            painter.line_segment([c + vec2(-d, 0.0), c + vec2(d, 0.0)], stroke);
            painter.line_segment([c + vec2(0.0, -d), c + vec2(0.0, d)], stroke);
        }
        Icon::Folder => {
            let body = Rect::from_center_size(c + vec2(0.0, 1.0), vec2(14.0, 10.0));
            painter.rect_stroke(body, 2, stroke, StrokeKind::Middle);
            let tab = [
                body.left_top(),
                body.left_top() + vec2(0.0, -2.5),
                body.left_top() + vec2(5.0, -2.5),
                body.left_top() + vec2(6.5, 0.0),
            ];
            painter.add(Shape::line(tab.to_vec(), stroke));
        }
        Icon::Contents => {
            for dy in [-5.0, 0.0, 5.0] {
                painter.circle_filled(c + vec2(-6.0, dy), 1.2, color);
                painter.line_segment([c + vec2(-2.5, dy), c + vec2(7.0, dy)], stroke);
            }
        }
        Icon::Search => {
            painter.circle_stroke(c + vec2(-1.5, -1.5), 5.0, stroke);
            painter.line_segment([c + vec2(2.2, 2.2), c + vec2(6.5, 6.5)], Stroke::new(1.9, color));
        }
        Icon::Bookmark | Icon::BookmarkFilled => {
            let (l, r, t, b) = (c.x - 5.0, c.x + 5.0, c.y - 7.0, c.y + 7.0);
            let notch = pos2(c.x, b - 4.0);
            if icon == Icon::BookmarkFilled {
                painter.rect_filled(Rect::from_min_max(pos2(l, t), pos2(r, notch.y)), 1, color);
                painter.add(Shape::convex_polygon(vec![pos2(l, notch.y), notch, pos2(l, b)], color, Stroke::NONE));
                painter.add(Shape::convex_polygon(vec![notch, pos2(r, notch.y), pos2(r, b)], color, Stroke::NONE));
            }
            painter.add(Shape::closed_line(
                vec![pos2(l, t), pos2(r, t), pos2(r, b), notch, pos2(l, b)],
                stroke,
            ));
        }
        Icon::Text => {
            letter_a(painter, c + vec2(-3.0, 6.5), 13.0, stroke);
            letter_a(painter, c + vec2(5.0, 6.5), 8.0, stroke);
        }
        Icon::TextSmaller => letter_a(painter, c + vec2(0.0, 4.0), 8.0, stroke),
        Icon::TextLarger => letter_a(painter, c + vec2(0.0, 6.5), 13.0, stroke),
        Icon::FullScreen | Icon::ExitFullScreen => {
            let d = 6.5;
            let arm = 4.0;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = if icon == Icon::FullScreen {
                    c + vec2(sx * d, sy * d)
                } else {
                    c + vec2(sx * 2.0, sy * 2.0)
                };
                let (ax, ay) = if icon == Icon::FullScreen { (-sx * arm, -sy * arm) } else { (sx * arm, sy * arm) };
                painter.add(Shape::line(
                    vec![corner + vec2(ax, 0.0), corner, corner + vec2(0.0, ay)],
                    stroke,
                ));
            }
        }
        Icon::More => {
            for dx in [-5.0, 0.0, 5.0] {
                painter.circle_filled(c + vec2(dx, 0.0), 1.6, color);
            }
        }
        Icon::Book => {
            let spine_top = c + vec2(0.0, -4.5);
            let spine_bottom = c + vec2(0.0, 6.0);
            for s in [-1.0f32, 1.0] {
                painter.add(Shape::line(
                    vec![
                        spine_top,
                        c + vec2(s * 7.5, -6.5),
                        c + vec2(s * 7.5, 4.0),
                        spine_bottom,
                    ],
                    stroke,
                ));
            }
            painter.line_segment([spine_top, spine_bottom], stroke);
        }
        Icon::Check => {
            painter.add(Shape::line(
                vec![c + vec2(-5.0, 0.5), c + vec2(-1.5, 4.0), c + vec2(5.5, -4.0)],
                Stroke::new(2.0, color),
            ));
        }
    }
}

/// A round, borderless icon button with a soft hover disc.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, p: Palette) -> egui::Response {
    toggle_icon_button(ui, icon, false, p)
}

/// An icon button that shows when what it opens is open (`on`).
pub fn toggle_icon_button(ui: &mut egui::Ui, icon: Icon, on: bool, p: Palette) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ICON_BUTTON, ICON_BUTTON), Sense::click());
    let hot = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, CONTROL_RADIUS, p.accent_soft);
    } else if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, CONTROL_RADIUS, p.track);
    } else if hot > 0.0 {
        painter.rect_filled(rect, CONTROL_RADIUS, p.hover.gamma_multiply(hot));
    }
    let color = if on || icon == Icon::BookmarkFilled {
        p.accent_text
    } else if response.hovered() {
        p.text
    } else {
        p.muted
    };
    paint_icon(painter, rect.center(), icon, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A square bordered icon button, as in a stepper.
pub fn icon_square(ui: &mut egui::Ui, icon: Icon, enabled: bool, p: Palette) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(CONTROL_HEIGHT + 4.0, CONTROL_HEIGHT), sense);
    let fill = if !enabled {
        p.control
    } else if response.is_pointer_button_down_on() {
        p.track
    } else if response.hovered() {
        p.control_hover
    } else {
        p.control
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    painter.rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0, p.border), StrokeKind::Inside);
    paint_icon(painter, rect.center(), icon, if enabled { p.text } else { p.muted.gamma_multiply(0.5) });
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A rounded progress track. `None` is an unknown amount: a short segment
/// sweeps along the track instead.
pub fn progress_track(painter: &egui::Painter, rect: Rect, fraction: Option<f32>, time: f64, p: Palette) {
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, p.track);
    let fill = match fraction {
        Some(f) => Rect::from_min_size(rect.min, vec2(rect.width() * f.clamp(0.0, 1.0), rect.height())),
        None => {
            let span = rect.width() * 0.3;
            let t = (time * 0.8).fract() as f32;
            let left = rect.left() - span + (rect.width() + span) * t;
            Rect::from_x_y_ranges(left.max(rect.left())..=(left + span).min(rect.right()), rect.y_range())
        }
    };
    if fill.width() > 0.5 {
        painter.rect_filled(fill, radius, p.accent);
    }
}

/// Where along a track starting at `left` and `width` wide the pointer at
/// `x` is, 0.0 to 1.0.
pub fn fraction_at(x: f32, left: f32, width: f32) -> f32 {
    if width <= 0.0 {
        return 0.0;
    }
    ((x - left) / width).clamp(0.0, 1.0)
}

/// The book's progress as a slim track you can click or drag along. Returns
/// the fraction the pointer chose this frame.
pub fn scrubber(ui: &mut egui::Ui, width: f32, fraction: f32, p: Palette) -> Option<f32> {
    let (rect, response) = ui.allocate_exact_size(vec2(width.max(40.0), 24.0), Sense::click_and_drag());
    let hot = response.hovered() || response.dragged();
    let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 12.0, if hot { 6.0 } else { 4.0 }));
    progress_track(ui.painter(), track, Some(fraction), 0.0, p);
    let knob = pos2(track.left() + track.width() * fraction.clamp(0.0, 1.0), track.center().y);
    if hot {
        ui.painter().circle_filled(knob, 7.0, p.accent);
        ui.painter().circle_filled(knob, 3.0, p.on_accent);
    }
    let chosen = if response.dragged() || response.clicked() {
        response
            .interact_pointer_pos()
            .map(|pos| fraction_at(pos.x, track.left(), track.width()))
    } else {
        None
    };
    let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    chosen
}

/// Choices side by side on one track; the chosen one is filled with the
/// accent, which slides when the choice changes. Returns the newly chosen
/// index, if any.
pub fn segmented(ui: &mut egui::Ui, id: egui::Id, labels: &[&str], selected: usize, p: Palette) -> Option<usize> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::hover());
    let enabled = ui.is_enabled();
    ui.painter().rect_filled(rect, CONTROL_RADIUS, p.track);
    let inner = rect.shrink(3.0);
    // Cells share the track equally, unless a long label needs more room:
    // then each cell is as wide as its text needs and the spare is split.
    let font = FontId::new(13.5, semibold());
    let wants: Vec<f32> = labels
        .iter()
        .map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), p.text).size().x + 16.0)
        .collect();
    let n = labels.len().max(1) as f32;
    let equal = inner.width() / n;
    let widths: Vec<f32> = if wants.iter().all(|w| *w <= equal) {
        vec![equal; labels.len()]
    } else {
        let total: f32 = wants.iter().sum();
        let scale = if total > inner.width() { inner.width() / total } else { 1.0 };
        let spare = (inner.width() - total * scale).max(0.0) / n;
        wants.iter().map(|w| w * scale + spare).collect()
    };
    let mut lefts = Vec::with_capacity(widths.len());
    let mut x = inner.left();
    for w in &widths {
        lefts.push(x);
        x += w;
    }
    let slide = ui.ctx().animate_value_with_time(id, selected as f32, 0.15);
    let at = |f: f32| -> (f32, f32) {
        let i = (f.floor().max(0.0) as usize).min(widths.len().saturating_sub(1));
        let j = (i + 1).min(widths.len().saturating_sub(1));
        let t = (f - i as f32).clamp(0.0, 1.0);
        (lefts[i] + (lefts[j] - lefts[i]) * t, widths[i] + (widths[j] - widths[i]) * t)
    };
    let (knob_left, knob_w) = if widths.is_empty() { (inner.left(), 0.0) } else { at(slide) };
    let knob = Rect::from_min_size(pos2(knob_left, inner.top()), vec2(knob_w, inner.height()));
    let knob_fill = if enabled { p.accent } else { p.muted };
    ui.painter().rect_filled(knob, CONTROL_RADIUS - 2, knob_fill);
    let mut chosen = None;
    for (i, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(lefts[i], inner.top()), vec2(widths[i], inner.height()));
        let response = ui.interact(cell, id.with(i), Sense::click());
        if response.clicked() && i != selected {
            chosen = Some(i);
        }
        let on = i == selected;
        if response.hovered() && !on {
            ui.painter().rect_filled(cell, CONTROL_RADIUS - 2, p.surface.gamma_multiply(0.7));
        }
        let fg = if on { p.on_accent } else { p.text };
        let galley = truncated(ui.painter(), label, font.clone(), fg, cell.width() - 8.0);
        ui.painter().galley(cell.center() - galley.size() / 2.0, galley, fg);
        let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    chosen
}

/// A checkbox with squarer corners than the buttons: at this size the
/// button radius would make it look like a radio button.
pub fn checkbox(ui: &mut egui::Ui, checked: &mut bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            state.corner_radius = CornerRadius::same(5);
        }
        ui.checkbox(checked, text)
    })
    .inner
}

/// A labelled row in a settings card: the label in a fixed column on the
/// left, the control filling the rest.
pub fn setting_row<R>(ui: &mut egui::Ui, label: &str, p: Palette, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(CONTROL_HEIGHT);
        // Long translations wrap onto a second line rather than being cut.
        let galley = wrapped(ui.painter(), label, body(), p.text, 108.0, 2);
        let (rect, _) = ui.allocate_exact_size(vec2(108.0, CONTROL_HEIGHT.max(galley.size().y)), Sense::hover());
        ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, p.text);
        add(ui)
    })
    .inner
}

/// A slider with its value and unit to the right, in a fixed column: a
/// slim accent track and a round knob, dragged or clicked.
pub fn slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    shown: &str,
    p: Palette,
) -> egui::Response {
    let value_w = 60.0;
    let width = (ui.available_width() - value_w - SPACE).max(60.0);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::click_and_drag());
    let (lo, hi) = (*range.start(), *range.end());
    let knob_r = 8.0;
    let track = Rect::from_min_max(
        pos2(rect.left() + knob_r, rect.center().y - 2.0),
        pos2(rect.right() - knob_r, rect.center().y + 2.0),
    );
    if (response.dragged() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let new = snap(lo + fraction_at(pos.x, track.left(), track.width()) * (hi - lo), lo, hi, step);
        if new != *value {
            *value = new;
            response.mark_changed();
        }
    }
    let fraction = if hi > lo { ((*value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
    progress_track(ui.painter(), track, Some(fraction), 0.0, p);
    let knob = pos2(track.left() + track.width() * fraction, track.center().y);
    let hot = response.hovered() || response.dragged();
    ui.painter().circle_filled(knob, if hot { knob_r + 1.0 } else { knob_r }, p.accent);
    ui.painter().circle_filled(knob, 3.0, p.on_accent);
    let (rect, _) = ui.allocate_exact_size(vec2(value_w, CONTROL_HEIGHT), Sense::hover());
    let galley = ui.painter().layout_no_wrap(shown.to_owned(), body(), p.muted);
    ui.painter().galley(
        pos2(rect.right() - galley.size().x, rect.center().y - galley.size().y / 2.0),
        galley,
        p.muted,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `value` rounded to the nearest `step` from `lo`, kept in `lo..=hi`.
pub fn snap(value: f32, lo: f32, hi: f32, step: f32) -> f32 {
    let v = if step > 0.0 { lo + ((value - lo) / step).round() * step } else { value };
    // Rounding away float noise so 1.5 stays 1.5.
    ((v.clamp(lo, hi)) * 1000.0).round() / 1000.0
}

/// A minus button, a value, a plus button. Returns (minus, plus) clicked.
pub fn stepper(ui: &mut egui::Ui, value: &str, can_down: bool, can_up: bool, p: Palette) -> (bool, bool) {
    let down = icon_square(ui, Icon::TextSmaller, can_down, p).on_hover_text(i18n::t().smaller_text).clicked();
    let (rect, _) = ui.allocate_exact_size(vec2(64.0, CONTROL_HEIGHT), Sense::hover());
    let galley = ui.painter().layout_no_wrap(value.to_owned(), body_strong(), p.text);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, p.text);
    let up = icon_square(ui, Icon::TextLarger, can_up, p).on_hover_text(i18n::t().larger_text).clicked();
    (down, up)
}

/// A paper choice: a small swatch of the paper with "Aa" in its ink and the
/// name under it. `split` paints the swatch half one paper, half another
/// (for "follow Windows").
pub fn paper_swatch(
    ui: &mut egui::Ui,
    paper: (Color32, Color32),
    split: Option<(Color32, Color32)>,
    label: &str,
    selected: bool,
    p: Palette,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(60.0, 58.0), Sense::click());
    let tile = Rect::from_min_size(rect.min + vec2(4.0, 2.0), vec2(52.0, 34.0));
    let painter = ui.painter();
    match split {
        None => {
            painter.rect_filled(tile, CONTROL_RADIUS, paper.0);
        }
        Some((bg2, _)) => {
            let r = CONTROL_RADIUS;
            let (left, right) = tile.split_left_right_at_fraction(0.5);
            painter.rect_filled(left, CornerRadius { nw: r, sw: r, ne: 0, se: 0 }, paper.0);
            painter.rect_filled(right, CornerRadius { nw: 0, sw: 0, ne: r, se: r }, bg2);
        }
    }
    let ring = if selected {
        Stroke::new(2.0, p.accent)
    } else if response.hovered() {
        Stroke::new(1.0, p.muted)
    } else {
        Stroke::new(1.0, p.border)
    };
    painter.rect_stroke(tile, CONTROL_RADIUS, ring, StrokeKind::Outside);
    let font = FontId::new(14.0, semibold());
    match split {
        None => {
            let g = painter.layout_no_wrap("Aa".into(), font, paper.1);
            painter.galley(tile.center() - g.size() / 2.0, g, paper.1);
        }
        Some((_, ink2)) => {
            // "A" on the light half, "a" on the dark half.
            let (left, right) = tile.split_left_right_at_fraction(0.5);
            let a = painter.layout_no_wrap("A".into(), font.clone(), paper.1);
            painter.galley(left.center() - a.size() / 2.0 + vec2(2.0, 0.0), a, paper.1);
            let b = painter.layout_no_wrap("a".into(), font, ink2);
            painter.galley(right.center() - b.size() / 2.0 - vec2(2.0, 0.0), b, ink2);
        }
    }
    let color = if selected { p.text } else { p.muted };
    let font = if selected { small_strong() } else { small() };
    let name = painter.layout_no_wrap(label.to_owned(), font, color);
    painter.galley(pos2(rect.center().x - name.size().x / 2.0, tile.bottom() + 5.0), name, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row in a list (contents, a menu): text indented by `indent`; the
/// selected row is tinted and marked with a bar at its left edge.
pub fn list_row(ui: &mut egui::Ui, text: &str, indent: f32, selected: bool, p: Palette) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, LIST_ROW_HEIGHT), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CONTROL_RADIUS, p.accent_soft);
        let bar = Rect::from_min_size(rect.left_top() + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0));
        painter.rect_filled(bar, 2, p.accent);
    } else if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, CONTROL_RADIUS, p.track);
    } else if response.hovered() {
        painter.rect_filled(rect, CONTROL_RADIUS, p.hover);
    }
    let (font, color) = if selected { (body_strong(), p.accent_text) } else { (body(), p.text) };
    let left = 12.0 + indent;
    let galley = truncated(painter, text, font, color, rect.width() - left - 8.0);
    painter.galley(pos2(rect.left() + left, rect.center().y - galley.size().y / 2.0), galley, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A menu entry.
pub fn menu_item(ui: &mut egui::Ui, text: &str, danger: bool, p: Palette) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(MENU_WIDTH - 8.0, CONTROL_HEIGHT), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, CONTROL_RADIUS - 2, if danger { p.error_soft } else { p.hover });
    }
    let color = if danger && response.hovered() { p.error } else { p.text };
    let galley = truncated(ui.painter(), text, body(), color, rect.width() - 24.0);
    ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A search result: the chapter, then the match in its sentence with the
/// matched words in the accent.
pub fn search_hit(
    ui: &mut egui::Ui,
    chapter: &str,
    before: &str,
    matched: &str,
    after: &str,
    selected: bool,
    p: Palette,
) -> egui::Response {
    use egui::text::{LayoutJob, TextFormat};
    let width = ui.available_width();
    let inner = width - 24.0;
    let mut job = LayoutJob::default();
    let plain = TextFormat::simple(FontId::new(13.5, FontFamily::Proportional), p.text);
    let strong = TextFormat::simple(FontId::new(13.5, semibold()), p.accent_text);
    job.append(before, 0.0, plain.clone());
    job.append(matched, 0.0, strong);
    job.append(after, 0.0, plain);
    job.wrap.max_width = inner;
    job.wrap.max_rows = 3;
    let painter = ui.painter();
    let quote = painter.layout_job(job);
    let head = truncated(painter, chapter, small_strong(), p.muted, inner);
    let height = 10.0 + head.size().y + 2.0 + quote.size().y + 10.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let painter = ui.painter();
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, CONTROL_RADIUS, p.track);
    } else if selected {
        painter.rect_filled(rect, CONTROL_RADIUS, p.accent_soft);
        let bar = Rect::from_min_size(rect.left_top() + vec2(0.0, 10.0), vec2(3.0, rect.height() - 20.0));
        painter.rect_filled(bar, 2, p.accent);
    } else if response.hovered() {
        painter.rect_filled(rect, CONTROL_RADIUS, p.hover);
    }
    let head_h = head.size().y;
    painter.galley(rect.left_top() + vec2(12.0, 10.0), head, p.muted);
    painter.galley(rect.left_top() + vec2(12.0, 12.0 + head_h), quote, p.text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A bookmark: its label and when it was made, with a remove button that
/// shows under the pointer. Returns (row, remove).
pub fn bookmark_row(ui: &mut egui::Ui, label: &str, when: &str, p: Palette) -> (egui::Response, bool) {
    let width = ui.available_width();
    let inner = width - 24.0 - ICON_BUTTON;
    let painter = ui.painter();
    let text = wrapped(painter, label, FontId::new(13.5, FontFamily::Proportional), p.text, inner, 2);
    let meta = truncated(painter, when, small(), p.muted, inner);
    let height = 10.0 + text.size().y + 2.0 + meta.size().y + 10.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let painter = ui.painter();
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, CONTROL_RADIUS, p.track);
    } else if response.hovered() {
        painter.rect_filled(rect, CONTROL_RADIUS, p.hover);
    }
    paint_icon(painter, rect.left_top() + vec2(14.0, 18.0), Icon::BookmarkFilled, p.accent);
    let th = text.size().y;
    painter.galley(rect.left_top() + vec2(28.0, 10.0), text, p.text);
    painter.galley(rect.left_top() + vec2(28.0, 12.0 + th), meta, p.muted);
    let close_rect = Rect::from_center_size(pos2(rect.right() - 20.0, rect.top() + 20.0), vec2(28.0, 28.0));
    let close = ui.interact(close_rect, response.id.with("remove"), Sense::click());
    let mut removed = false;
    if response.hovered() || close.hovered() {
        if close.hovered() {
            ui.painter().rect_filled(close_rect, CONTROL_RADIUS, p.track);
        }
        paint_icon(ui.painter(), close_rect.center(), Icon::Close, if close.hovered() { p.text } else { p.muted });
        removed = close.on_hover_text(i18n::t().remove_bookmark).clicked();
    }
    (response.on_hover_cursor(egui::CursorIcon::PointingHand), removed)
}

/// A single-line text field with a search glass in it.
pub fn search_field(ui: &mut egui::Ui, text: &mut String, hint: &str, id: egui::Id, p: Palette) -> egui::Response {
    let focused = ui.memory(|m| m.has_focus(id));
    let frame = egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(if focused { 1.5 } else { 1.0 }, if focused { p.accent } else { p.border }))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(egui::Margin { left: 32, right: 10, top: 8, bottom: 8 });
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(egui::RichText::new(hint).color(p.muted))
            .font(body())
            .text_color(p.text)
            .frame(frame)
            .desired_width(f32::INFINITY),
    );
    paint_icon(ui.painter(), response.rect.left_center() + vec2(17.0, 0.0), Icon::Search, p.muted);
    response
}

/// Drawn with lines: an open book, for the empty library.
pub fn paint_open_book(painter: &egui::Painter, centre: Pos2, width: f32, p: Palette) {
    let w = width / 2.0;
    let h = width * 0.36;
    let spine_top = centre + vec2(0.0, -h * 0.82);
    let spine_bottom = centre + vec2(0.0, h);
    for s in [-1.0f32, 1.0] {
        let outer_top = centre + vec2(s * w, -h);
        let outer_bottom = centre + vec2(s * w, h * 0.78);
        let page = vec![spine_top, outer_top, outer_bottom, spine_bottom];
        painter.add(Shape::convex_polygon(page.clone(), p.surface, Stroke::NONE));
        painter.add(Shape::closed_line(page, Stroke::new(2.0, p.accent)));
        // Lines of text on the page.
        for i in 0..5 {
            let t = 0.2 + i as f32 * 0.14;
            let y_out = outer_top.y + (outer_bottom.y - outer_top.y) * t;
            let y_in = spine_top.y + (spine_bottom.y - spine_top.y) * t;
            let a = pos2(centre.x + s * w * 0.18, y_in + (y_out - y_in) * 0.18);
            let len = if i == 4 { 0.45 } else { 0.68 };
            let b = pos2(centre.x + s * w * (0.18 + len), y_in + (y_out - y_in) * (0.18 + len));
            painter.line_segment([a, b], Stroke::new(2.0, p.accent_soft.lerp_to_gamma(p.accent, 0.35)));
        }
    }
    // A ribbon down the right page.
    let rx = centre.x + w * 0.62;
    let top_y = centre.y - h * 0.94 + (w * 0.62 / w) * (h * 0.18);
    let ribbon = vec![
        pos2(rx - 5.0, top_y),
        pos2(rx + 5.0, top_y),
        pos2(rx + 5.0, top_y + h * 0.8),
        pos2(rx, top_y + h * 0.8 - 6.0),
        pos2(rx - 5.0, top_y + h * 0.8),
    ];
    painter.add(Shape::convex_polygon(ribbon[..3].to_vec(), p.accent, Stroke::NONE));
    painter.add(Shape::convex_polygon(vec![ribbon[0], ribbon[2], ribbon[3]], p.accent, Stroke::NONE));
    painter.add(Shape::convex_polygon(vec![ribbon[0], ribbon[3], ribbon[4]], p.accent, Stroke::NONE));
}

/// A tint over the window while files are dragged over it.
pub fn drop_overlay(painter: &egui::Painter, rect: Rect, p: Palette) {
    let area = rect.shrink(MARGIN);
    painter.rect_filled(area, CARD_RADIUS, p.accent_soft.gamma_multiply(0.94));
    painter.rect_stroke(area, CARD_RADIUS, Stroke::new(2.0, p.accent), StrokeKind::Inside);
    paint_open_book(painter, area.center() - vec2(0.0, 28.0), 96.0, p);
    let galley = painter.layout_no_wrap(i18n::t().drop_to_open.into(), title(), p.accent_text);
    painter.galley(pos2(area.center().x - galley.size().x / 2.0, area.center().y + 26.0), galley, p.accent_text);
}

/// What is known about a book for drawing its cover.
pub struct Cover<'a> {
    /// The cover image, if there is one.
    pub texture: Option<&'a egui::TextureHandle>,
    pub title: &'a str,
    pub author: &'a str,
}

/// Splits `text` into at most `max_lines` lines of at most `max_chars`
/// characters, breaking between words where it can; a word longer than a
/// line is cut. When the text does not fit, the last line ends in "...".
pub fn wrap_words(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut overflow = false;
    for word in text.split_whitespace() {
        let mut word: String = word.to_owned();
        loop {
            let need = if current.is_empty() { word.chars().count() } else { current.chars().count() + 1 + word.chars().count() };
            if need <= max_chars {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(&word);
                break;
            }
            if current.is_empty() {
                // A word longer than the line: cut it.
                let head: String = word.chars().take(max_chars).collect();
                word = word.chars().skip(max_chars).collect();
                lines.push(head);
            } else {
                lines.push(std::mem::take(&mut current));
            }
            if lines.len() >= max_lines {
                overflow = true;
                break;
            }
        }
        if overflow {
            break;
        }
    }
    if !overflow && !current.is_empty() {
        if lines.len() < max_lines {
            lines.push(current);
        } else {
            overflow = true;
        }
    }
    if overflow && let Some(last) = lines.last_mut() {
        let keep = max_chars.saturating_sub(3);
        let mut cut: String = last.chars().take(keep).collect();
        while cut.ends_with(' ') {
            cut.pop();
        }
        cut.push_str("...");
        *last = cut;
    }
    lines
}

/// Paints a book cover into `rect`: the image cropped to fill it, or, with
/// none, a drawn cover with the title set on it. `dim` fades it (the file is
/// missing).
pub fn paint_cover(painter: &egui::Painter, rect: Rect, cover: &Cover, dim: bool, p: Palette) {
    let fade = |c: Color32| if dim { c.gamma_multiply(0.35) } else { c };
    if let Some(texture) = cover.texture {
        let [w, h] = texture.size();
        let image_aspect = w as f32 / h.max(1) as f32;
        let rect_aspect = rect.width() / rect.height().max(1.0);
        let uv = if image_aspect > rect_aspect {
            let u = rect_aspect / image_aspect;
            Rect::from_min_max(pos2((1.0 - u) / 2.0, 0.0), pos2((1.0 + u) / 2.0, 1.0))
        } else {
            let v = image_aspect / rect_aspect;
            Rect::from_min_max(pos2(0.0, (1.0 - v) / 2.0), pos2(1.0, (1.0 + v) / 2.0))
        };
        if dim {
            painter.rect_filled(rect, COVER_RADIUS, p.track);
        }
        painter.add(
            egui::epaint::RectShape::filled(rect, COVER_RADIUS, fade(Color32::WHITE)).with_texture(texture.id(), uv),
        );
        painter.rect_stroke(rect, COVER_RADIUS, Stroke::new(1.0, p.text.gamma_multiply(0.08)), StrokeKind::Inside);
        return;
    }
    painter.rect_filled(rect, COVER_RADIUS, fade(p.accent_soft));
    let inset = rect.shrink((rect.width() * 0.07).max(5.0));
    painter.rect_stroke(inset, 2, Stroke::new(1.0, fade(p.accent.gamma_multiply(0.45))), StrokeKind::Inside);
    let size = (rect.width() * 0.105).clamp(11.0, 19.0);
    let chars = ((inset.width() - 12.0) / (size * 0.56)).floor().max(4.0) as usize;
    let lines = wrap_words(cover.title, chars, 4);
    let font = FontId::new(size, semibold());
    let line_h = size * 1.2;
    let mut y = inset.top() + inset.height() * 0.18;
    for line in &lines {
        let g = painter.layout_no_wrap(line.clone(), font.clone(), fade(p.accent_text));
        painter.galley(pos2(rect.center().x - g.size().x / 2.0, y), g, fade(p.accent_text));
        y += line_h;
    }
    if !cover.author.is_empty() && rect.height() > 90.0 {
        let a = truncated(painter, cover.author, FontId::new((size * 0.72).max(10.0), FontFamily::Proportional), fade(p.accent_text), inset.width() - 12.0);
        painter.galley(pos2(rect.center().x - a.size().x / 2.0, inset.bottom() - 10.0 - a.size().y), a, fade(p.accent_text));
    }
}

/// What a library tile shows besides the cover.
pub struct Tile<'a> {
    pub cover: Cover<'a>,
    pub progress: f32,
    /// "Today", "3 days ago".
    pub when: &'a str,
    /// The file has gone.
    pub missing: bool,
    /// Its menu is open, so the menu button stays visible.
    pub menu_open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TileAction {
    None,
    Open,
    /// The more button was clicked; the menu goes under this rect.
    Menu(Rect),
    Locate,
    Remove,
}

/// Columns and tile width for the library grid `width` wide, with
/// `spacing` between tiles: as many as fit at the smallest tile width, but
/// never more than six unless tiles would grow past `TILE_MAX_WIDTH`.
pub fn grid_columns(width: f32, spacing: f32) -> (usize, f32) {
    let fit = ((width + spacing) / (TILE_MIN_WIDTH + 2.0 * TILE_PAD + spacing)).floor().max(1.0) as usize;
    let wide = ((width + spacing) / (TILE_MAX_WIDTH + spacing)).ceil() as usize;
    let columns = fit.min(wide.max(6)).max(1);
    let tile = ((width - spacing * (columns - 1) as f32) / columns as f32).floor();
    (columns, tile)
}

/// The height of a library tile `width` wide.
pub fn tile_height(width: f32) -> f32 {
    (width - 2.0 * TILE_PAD) * COVER_RATIO + TILE_PAD + 92.0
}

fn more_button(ui: &mut egui::Ui, centre: Pos2, id: egui::Id, visible: bool, p: Palette) -> Option<Rect> {
    let rect = Rect::from_center_size(centre, vec2(28.0, 28.0));
    let response = ui.interact(rect, id, Sense::click());
    if visible || response.hovered() {
        let fill = if response.hovered() { p.surface } else { p.surface.gamma_multiply(0.9) };
        ui.painter().circle_filled(rect.center(), 14.0, fill);
        ui.painter().circle_stroke(rect.center(), 14.0, Stroke::new(1.0, p.border));
        paint_icon(ui.painter(), rect.center(), Icon::More, if response.hovered() { p.text } else { p.muted });
    }
    let clicked = response.on_hover_text(i18n::t().more).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    clicked.then_some(rect)
}

/// The progress line under a book: a slim bar and the percent, or
/// "Finished" / "Not started".
fn progress_line(painter: &egui::Painter, rect: Rect, progress: f32, p: Palette) {
    if progress >= 0.995 {
        let g = painter.layout_no_wrap(i18n::t().finished.into(), small_strong(), p.success);
        painter.galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, p.success);
        return;
    }
    if progress <= 0.0 {
        let g = painter.layout_no_wrap(i18n::t().not_started.into(), small(), p.muted);
        painter.galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, p.muted);
        return;
    }
    let pct = painter.layout_no_wrap(percent(progress), small(), p.muted);
    let bar = Rect::from_min_max(
        pos2(rect.left(), rect.center().y - 2.0),
        pos2(rect.right() - pct.size().x - SPACE, rect.center().y + 2.0),
    );
    progress_track(painter, bar, Some(progress), 0.0, p);
    painter.galley(pos2(rect.right() - pct.size().x, rect.center().y - pct.size().y / 2.0), pct, p.muted);
}

/// "38%", never "100%" before the end nor "0%" once started.
pub fn percent(progress: f32) -> String {
    let p = progress.clamp(0.0, 1.0) * 100.0;
    let n = if p > 0.0 && p < 1.0 {
        1
    } else if p < 100.0 {
        (p.round() as u32).min(99)
    } else {
        100
    };
    format!("{n}%")
}

/// A book in the library grid: cover, title, author, progress and when it
/// was last read. A missing book is faded with "File not found" and offers
/// Locate and Remove.
pub fn book_tile(ui: &mut egui::Ui, width: f32, tile: &Tile, p: Palette) -> TileAction {
    let (rect, response) = ui.allocate_exact_size(vec2(width, tile_height(width)), Sense::click());
    let id = response.id;
    let hovered = ui.rect_contains_pointer(rect);
    if response.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, CARD_RADIUS, p.track);
    } else if hovered || tile.menu_open {
        ui.painter().rect_filled(rect, CARD_RADIUS, p.surface);
        ui.painter().rect_stroke(rect, CARD_RADIUS, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    let inner_w = width - 2.0 * TILE_PAD;
    let cover_rect = Rect::from_min_size(rect.min + vec2(TILE_PAD, TILE_PAD), vec2(inner_w, inner_w * COVER_RATIO));
    paint_cover(ui.painter(), cover_rect, &tile.cover, tile.missing, p);

    let x = rect.left() + TILE_PAD;
    let mut y = cover_rect.bottom() + 10.0;
    let title_color = if tile.missing { p.muted } else { p.text };
    let g = truncated(ui.painter(), tile.cover.title, body_strong(), title_color, inner_w);
    ui.painter().galley(pos2(x, y), g, title_color);
    y += 21.0;
    let author = if tile.cover.author.is_empty() { i18n::t().unknown_author } else { tile.cover.author };
    let g = truncated(ui.painter(), author, small(), p.muted, inner_w);
    ui.painter().galley(pos2(x, y), g, p.muted);
    y += 20.0;
    let line = Rect::from_min_size(pos2(x, y), vec2(inner_w, 18.0));
    let mut action = TileAction::None;
    if tile.missing {
        let g = ui.painter().layout_no_wrap(i18n::t().file_not_found.into(), small_strong(), p.warn);
        ui.painter().galley(pos2(x, line.center().y - g.size().y / 2.0), g, p.warn);
        y += 22.0;
        let mut links = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(pos2(x, y), vec2(inner_w, 18.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        links.spacing_mut().item_spacing.x = 14.0;
        if link(&mut links, i18n::t().locate, small(), p).on_hover_text(i18n::t().locate_tip).clicked() {
            action = TileAction::Locate;
        }
        if link(&mut links, i18n::t().remove, small(), p).on_hover_text(i18n::t().remove_from_library).clicked() {
            action = TileAction::Remove;
        }
    } else {
        progress_line(ui.painter(), line, tile.progress, p);
        y += 22.0;
        let g = truncated(ui.painter(), tile.when, small(), p.muted, inner_w);
        ui.painter().galley(pos2(x, y), g, p.muted);
    }
    let more_centre = cover_rect.right_top() + vec2(-20.0, 20.0);
    if let Some(r) = more_button(ui, more_centre, id.with("more"), hovered || tile.menu_open, p) {
        action = TileAction::Menu(r);
    }
    if action == TileAction::None && response.clicked() {
        action = if tile.missing { TileAction::Locate } else { TileAction::Open };
    }
    if !tile.missing {
        let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    action
}

/// The book to pick up again, wide across the top of the library: cover,
/// title, author, progress, and the screen's one filled button.
pub fn continue_card(ui: &mut egui::Ui, tile: &Tile, chapter: &str, p: Palette) -> TileAction {
    let width = ui.available_width();
    let height = FEATURE_COVER.y + 2.0 * MARGIN;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, CARD_RADIUS, p.surface);
    painter.rect_stroke(
        rect,
        CARD_RADIUS,
        Stroke::new(1.0, if response.hovered() { p.accent.gamma_multiply(0.6) } else { p.border }),
        StrokeKind::Inside,
    );
    let cover_rect = Rect::from_min_size(rect.min + vec2(MARGIN, MARGIN), FEATURE_COVER);
    paint_cover(painter, cover_rect, &tile.cover, false, p);

    let button_rect = Rect::from_min_size(
        pos2(rect.right() - MARGIN - FEATURE_BUTTON_WIDTH, rect.bottom() - MARGIN - PRIMARY_HEIGHT),
        vec2(FEATURE_BUTTON_WIDTH, PRIMARY_HEIGHT),
    );
    let x = cover_rect.right() + 20.0;
    let col_w = (rect.right() - MARGIN - x).max(40.0);
    let text_w = (button_rect.left() - GAP - x).max(40.0);
    let mut y = cover_rect.top() + 2.0;
    let label = i18n::fill(i18n::t().last_read, &[("when", &lower_first(tile.when))]);
    let g = truncated(painter, &label, small_strong(), p.accent_text, col_w - 40.0);
    painter.galley(pos2(x, y), g, p.accent_text);
    y += 22.0;
    let g = truncated(painter, tile.cover.title, title(), p.text, col_w - 8.0);
    painter.galley(pos2(x, y), g, p.text);
    y += 30.0;
    let g = truncated(painter, tile.cover.author, body(), p.muted, col_w);
    painter.galley(pos2(x, y), g, p.muted);

    // Bottom left: the chapter and the progress bar, level with the button.
    let bar_w = text_w.min(320.0);
    let bar_y = button_rect.bottom() - 6.0;
    if !chapter.is_empty() {
        let g = truncated(painter, chapter, small(), p.muted, bar_w);
        painter.galley(pos2(x, bar_y - 14.0 - g.size().y), g, p.muted);
    }
    let pct = painter.layout_no_wrap(format!("{} read", percent(tile.progress)), small_strong(), p.text);
    let bar = Rect::from_min_max(pos2(x, bar_y - 3.0), pos2(x + bar_w - pct.size().x - GAP, bar_y + 3.0));
    progress_track(painter, bar, Some(tile.progress), 0.0, p);
    painter.galley(pos2(bar.right() + GAP, bar.center().y - pct.size().y / 2.0), pct, p.text);

    let mut action = TileAction::None;
    if ui.put(button_rect, primary_button(p, i18n::t().continue_reading, true, FEATURE_BUTTON_WIDTH)).clicked() {
        action = TileAction::Open;
    }
    let more_centre = pos2(rect.right() - MARGIN - 14.0, rect.top() + MARGIN + 14.0);
    if let Some(r) = more_button(ui, more_centre, response.id.with("more"), true, p) {
        action = TileAction::Menu(r);
    }
    if action == TileAction::None && response.clicked() {
        action = TileAction::Open;
    }
    let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    action
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        // Only lower a capitalised ordinary word ("Today"), not "3 days ago".
        Some(first) if first.is_uppercase() => first.to_lowercase().chain(c).collect(),
        Some(first) => std::iter::once(first).chain(c).collect(),
        None => String::new(),
    }
}

/// A book being opened: its name and a sweeping bar.
pub fn opening_card(ui: &mut egui::Ui, name: &str, time: f64, p: Palette) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CARD_RADIUS, p.surface);
    painter.rect_stroke(rect, CARD_RADIUS, Stroke::new(1.0, p.border), StrokeKind::Inside);
    paint_icon(painter, pos2(rect.left() + MARGIN + 10.0, rect.center().y), Icon::Book, p.accent_text);
    let bar_w = 160.0f32.min(width * 0.3);
    let text_x = rect.left() + MARGIN + 32.0;
    let g = truncated(painter, &i18n::fill(i18n::t().opening, &[("name", name)]), body(), p.text, rect.right() - MARGIN - bar_w - GAP - text_x);
    painter.galley(pos2(text_x, rect.center().y - g.size().y / 2.0), g, p.text);
    let bar = Rect::from_min_size(pos2(rect.right() - MARGIN - bar_w, rect.center().y - 2.0), vec2(bar_w, 4.0));
    progress_track(painter, bar, None, time, p);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorAction {
    None,
    TryAnother,
    Dismiss,
}

/// A book that could not be opened: what and why, in the error colours,
/// with a way on.
pub fn error_card(ui: &mut egui::Ui, heading: &str, message: &str, p: Palette) -> ErrorAction {
    let mut action = ErrorAction::None;
    egui::Frame::new()
        .fill(p.error_soft)
        .corner_radius(CARD_RADIUS)
        .inner_margin(egui::Margin { left: 16, right: 12, top: 12, bottom: 12 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close = toggle_icon_button(ui, Icon::Close, false, Palette { hover: p.error_soft.lerp_to_gamma(p.error, 0.12), track: p.error_soft.lerp_to_gamma(p.error, 0.2), ..p });
                    if close.on_hover_text(i18n::t().dismiss).clicked() {
                        action = ErrorAction::Dismiss;
                    }
                    if ui.add(secondary_button(p, i18n::t().try_another)).clicked() {
                        action = ErrorAction::TryAnother;
                    }
                    ui.add_space(SPACE);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let w = ui.available_width();
                        let g = truncated(ui.painter(), heading, body_strong(), p.error, w);
                        ui.label(g);
                        let g = wrapped(ui.painter(), message, body(), p.text, w, 3);
                        ui.label(g);
                    });
                });
            });
        });
    action
}

/// WCAG 2 contrast ratio between two colours (1 to 21).
#[cfg(test)]
fn contrast(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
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

    #[test]
    fn contrast_of_known_pairs() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.01);
    }

    /// Every text colour reaches WCAG AA (4.5:1) on what it is drawn on.
    #[test]
    fn text_is_readable_in_both_palettes() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            let pairs = [
                ("text/bg", p.text, p.bg),
                ("text/surface", p.text, p.surface),
                ("text/hover", p.text, p.hover),
                ("text/track", p.text, p.track),
                ("muted/bg", p.muted, p.bg),
                ("muted/surface", p.muted, p.surface),
                ("muted/hover", p.muted, p.hover),
                ("muted/track", p.muted, p.track),
                ("on_accent/accent", p.on_accent, p.accent),
                ("accent_text/surface", p.accent_text, p.surface),
                ("accent_text/accent_soft", p.accent_text, p.accent_soft),
                ("accent_text/bg", p.accent_text, p.bg),
                ("success/surface", p.success, p.surface),
                ("warn/surface", p.warn, p.surface),
                ("warn/bg", p.warn, p.bg),
                ("error/surface", p.error, p.surface),
                ("success/success_soft", p.success, p.success_soft),
                ("warn/warn_soft", p.warn, p.warn_soft),
                ("error/error_soft", p.error, p.error_soft),
                ("text/error_soft", p.text, p.error_soft),
                ("text/control", p.text, p.control),
            ];
            for (pair, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{name} {pair}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn words_wrap_into_lines() {
        assert_eq!(wrap_words("The Cartographer's Winter", 14, 3), vec!["The", "Cartographer's", "Winter"]);
        assert_eq!(wrap_words("A Harbour of Small Lights", 12, 4), vec!["A Harbour of", "Small Lights"]);
        assert_eq!(wrap_words("", 10, 3), Vec::<String>::new());
    }

    #[test]
    fn long_titles_are_cut_with_an_ellipsis() {
        let lines = wrap_words("one two three four five six seven eight", 9, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with("..."), "{lines:?}");
        assert!(lines.iter().all(|l| l.chars().count() <= 9), "{lines:?}");
        let lines = wrap_words("Supercalifragilistic", 8, 2);
        assert_eq!(lines[0], "Supercal");
        assert!(lines[1].ends_with("..."));
    }

    #[test]
    fn track_maps_pointer_to_fraction() {
        assert_eq!(fraction_at(50.0, 0.0, 100.0), 0.5);
        assert_eq!(fraction_at(-10.0, 0.0, 100.0), 0.0);
        assert_eq!(fraction_at(150.0, 0.0, 100.0), 1.0);
        assert_eq!(fraction_at(10.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn percent_is_honest_at_the_ends() {
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.001), "1%");
        assert_eq!(percent(0.384), "38%");
        assert_eq!(percent(0.998), "99%");
        assert_eq!(percent(1.0), "100%");
        assert_eq!(lower_first("Today"), "today");
        assert_eq!(lower_first("3 days ago"), "3 days ago");
    }

    #[test]
    fn grid_fits_the_window() {
        assert_eq!(grid_columns(1024.0, 4.0).0, 6);
        assert_eq!(grid_columns(1544.0, 4.0).0, 6);
        assert_eq!(grid_columns(700.0, 4.0).0, 4);
        assert_eq!(grid_columns(100.0, 4.0).0, 1);
        let (n, w) = grid_columns(3000.0, 4.0);
        assert!(n > 6 && w <= TILE_MAX_WIDTH, "{n} {w}");
    }

    #[test]
    fn slider_values_snap_to_steps() {
        assert_eq!(snap(1.53, 1.1, 2.0, 0.1), 1.5);
        assert_eq!(snap(9.0, 1.1, 2.0, 0.1), 2.0);
        assert_eq!(snap(431.0, 420.0, 960.0, 20.0), 440.0);
    }

    #[test]
    fn paper_darkness() {
        assert!(is_dark(hex(0x16171B)));
        assert!(!is_dark(hex(0xF4ECD8)));
    }
}
