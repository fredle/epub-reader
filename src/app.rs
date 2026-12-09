//! The window shell: the library screen, the reader's chrome around the
//! page (top bar, progress bar, side panel, text settings), opening books on
//! a background thread, keyboard shortcuts, saving the place, and the
//! made-up scenes for the Store screenshots. The footer with the auto-update
//! toggle, the "What would make this better?" link and the version is
//! required on every factory app.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use eframe::egui::{self, Key, Modifiers, Rect};

use crate::book::{Book, Position};
use crate::epub::{self, EpubError};
use crate::i18n::{self, Lang, fill};
use crate::library::{self, Library};
use crate::reader::{self, Face, Paper, ReaderView};
use crate::search::{self, Hit};
use crate::shots::Shots;
use crate::theme::{self, Icon, Palette, TileAction};

const WIDTH: f32 = 1040.0;
const HEIGHT: f32 = 720.0;
const MIN_WIDTH: f32 = 720.0;
const MIN_HEIGHT: f32 = 480.0;
/// How many scenes screenshot mode captures (see `show_scene`).
const SHOT_SCENES: usize = 4;
/// Most search results listed.
const SEARCH_LIMIT: usize = 200;
/// Seconds between writes of the reading place while reading.
const SAVE_EVERY: f64 = 2.0;
const APP_NAME: &str = "Highbough EPUB Reader";

/// The app's own icon for the title bar and taskbar, drawn by
/// `assets/make-icon.ps1`. Without it the window shows egui's logo.
fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/icon-64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

/// The Microsoft Store product id, for the "rate it" line.
const STORE_ID: &str = "XP87Z357QWJG63";

/// Page turns in one session before reading counts as a good moment.
const GOOD_PAGE_TURNS: u32 = 8;

pub fn run(args: Vec<String>) -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([WIDTH, HEIGHT])
        .with_min_inner_size([MIN_WIDTH, MIN_HEIGHT])
        .with_drag_and_drop(true)
        .with_icon(window_icon());
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&args, &cc.egui_ctx)))),
    )
}

/// Seconds since 1970.
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Command-line flags that take a value, so the value is not a book.
const VALUE_FLAGS: [&str; 3] = ["--shots", "--theme", "--lang"];

/// The book named on the command line ("Open with"): the first argument
/// that is neither a `--flag` nor a flag's value and ends in `.epub`.
pub fn book_from_args(args: &[String]) -> Option<PathBuf> {
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
            continue;
        }
        if arg.starts_with("--") {
            skip = VALUE_FLAGS.contains(&arg.as_str());
            continue;
        }
        if is_epub(Path::new(arg)) {
            return Some(PathBuf::from(arg));
        }
    }
    None
}

fn is_epub(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("epub"))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Writes at most every `SAVE_EVERY` seconds while changes keep coming.
#[derive(Debug, Default)]
pub struct SaveThrottle {
    last: Option<f64>,
    dirty: bool,
}

impl SaveThrottle {
    /// Something changed that should reach the disk.
    pub fn mark(&mut self) {
        self.dirty = true;
    }

    /// True when there is a change and the last write was long enough ago.
    pub fn due(&self, now: f64) -> bool {
        self.dirty && self.last.is_none_or(|last| now - last >= SAVE_EVERY)
    }

    pub fn saved(&mut self, now: f64) {
        self.dirty = false;
        self.last = Some(now);
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }
}

/// One step of text size, kept inside the reader's range.
pub fn step_font_size(size: f32, step: f32) -> f32 {
    (size.round() + step).clamp(*reader::FONT_SIZE_RANGE.start(), *reader::FONT_SIZE_RANGE.end())
}

/// "Page 3 of 14 in chapter".
pub fn page_label(page: Option<(usize, usize)>) -> Option<String> {
    page.filter(|&(_, n)| n > 0).map(|(i, n)| {
        fill(i18n::t().page_label, &[("i", &i.clamp(1, n).to_string()), ("n", &n.to_string())])
    })
}

/// "12 results", "1 result", "200 or more results".
pub fn result_count(n: usize, limit: usize) -> String {
    let t = i18n::t();
    match n {
        1 => t.result_one.to_owned(),
        n if n >= limit => fill(t.results_more, &[("n", &limit.to_string())]),
        n => fill(t.results_n, &[("n", &n.to_string())]),
    }
}

/// "7 books".
pub fn book_count(n: usize) -> String {
    let t = i18n::t();
    if n == 1 { t.book_one.to_owned() } else { fill(t.book_n, &[("n", &n.to_string())]) }
}

/// Decodes a cover image for a texture.
fn decode_cover(bytes: &[u8]) -> Option<egui::ColorImage> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

/// Cover textures by book path: from the library's thumbnails on disk, or
/// from bytes handed in directly (screenshot scenes).
#[derive(Default)]
struct Covers {
    textures: HashMap<PathBuf, Option<egui::TextureHandle>>,
    injected: HashMap<PathBuf, Vec<u8>>,
}

impl Covers {
    fn inject(&mut self, path: PathBuf, encoded: Vec<u8>) {
        self.textures.remove(&path);
        self.injected.insert(path, encoded);
    }

    fn forget(&mut self, path: &Path) {
        self.textures.remove(path);
    }

    fn clear(&mut self) {
        self.textures.clear();
        self.injected.clear();
    }

    fn get(&mut self, ctx: &egui::Context, library: &Library, entry: &library::Entry) -> Option<egui::TextureHandle> {
        if let Some(found) = self.textures.get(&entry.path) {
            return found.clone();
        }
        let bytes = match self.injected.get(&entry.path) {
            Some(bytes) => Some(bytes.clone()),
            None => library.cover_path(entry).and_then(|p| std::fs::read(p).ok()),
        };
        let texture = bytes.as_deref().and_then(decode_cover).map(|image| {
            ctx.load_texture(
                format!("cover:{}", entry.path.display()),
                image,
                egui::TextureOptions::LINEAR,
            )
        });
        self.textures.insert(entry.path.clone(), texture.clone());
        texture
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Library,
    Reader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Contents,
    Search,
    Bookmarks,
}

const TABS: [Tab; 3] = [Tab::Contents, Tab::Search, Tab::Bookmarks];

struct Reading {
    path: PathBuf,
    view: ReaderView,
}

type Opened = (PathBuf, Result<Book, EpubError>);

/// Books being read on a background thread.
struct Opening {
    name: String,
    rx: mpsc::Receiver<Opened>,
    /// Go straight to the reader (one book opened, not a batch dropped).
    into_reader: bool,
}

struct OpenError {
    heading: String,
    message: String,
}

#[derive(Default)]
struct SearchState {
    query: String,
    /// The query the shown hits are for.
    ran: Option<String>,
    hits: Vec<Hit>,
    /// The result last jumped to.
    current: Option<usize>,
    rx: Option<mpsc::Receiver<(String, Vec<Hit>)>>,
    /// Put the cursor in the field on the next frame.
    focus: bool,
}

/// A library book's menu.
struct Menu {
    path: PathBuf,
    anchor: Rect,
    missing: bool,
    /// The frame it opened on, so the opening click does not close it.
    opened: u64,
}

enum LibraryAction {
    Open(PathBuf),
    Locate(PathBuf),
    Remove(PathBuf),
    Menu(PathBuf, Rect, bool),
    OpenDialog,
    DismissError,
}

enum ReaderAction {
    ToLibrary,
    Toggle(Tab),
    Bookmark,
    TextSettings,
    FullScreen,
    Back,
    Seek(f32),
}

pub struct App {
    settings: crate::settings::Settings,
    version: String,
    shots: Option<Shots>,
    feedback: crate::feedback::Feedback,
    /// Display language (the texts come from `i18n::t()`).
    lang: Lang,
    library: Library,
    screen: Screen,
    reading: Option<Reading>,
    opening: Option<Opening>,
    error: Option<OpenError>,
    covers: Covers,
    side: Option<Tab>,
    /// Scroll the current contents entry into view on the next frame.
    toc_scroll: bool,
    search: SearchState,
    text_settings: bool,
    text_settings_opened: u64,
    text_button: Rect,
    popover_rect: Rect,
    menu: Option<Menu>,
    menu_rect: Rect,
    fullscreen: bool,
    /// In full screen: chrome shown by a tap on the page.
    chrome_tapped: bool,
    place_save: SaveThrottle,
    settings_save: SaveThrottle,
    /// Whether each book's file is missing, rechecked now and then.
    missing: HashMap<PathBuf, bool>,
    missing_checked: f64,
    window_title: String,
    /// Screenshot mode was asked for in the dark theme.
    dark_shots: bool,
    rate: crate::rate::RatePrompt,
    /// Page turns made since the last book was opened.
    page_turns: u32,
}

impl App {
    fn new(args: &[String], ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let settings = crate::settings::load();
        let shots = Shots::from_args(args);
        // Store screenshots are in English unless `--lang <locale>` asks otherwise.
        let asked_lang = args.windows(2).find(|a| a[0] == "--lang").map(|a| Lang::from_locale(&a[1]));
        let lang = if shots.is_some() {
            asked_lang.unwrap_or(Lang::En)
        } else {
            settings.language.unwrap_or_else(Lang::system)
        };
        i18n::set_current(lang);
        theme::install_fonts(ctx, &[lang, Lang::system()]);
        // For checking both looks without changing Windows' setting.
        let asked_theme = crate::shots::theme_from_args(args);
        if let Some(theme) = asked_theme {
            ctx.set_theme(theme);
        }
        let library = if shots.is_some() {
            Library::in_memory()
        } else {
            Library::load(&crate::settings::data_dir())
        };
        let mut app = Self {
            settings,
            rate: Default::default(),
            page_turns: 0,
            version: crate::update::current_version(),
            shots,
            feedback: {
                let mut feedback = crate::feedback::Feedback::default();
                feedback.set_texts(lang.feedback_texts());
                feedback
            },
            lang,
            library,
            screen: Screen::Library,
            reading: None,
            opening: None,
            error: None,
            covers: Covers::default(),
            side: None,
            toc_scroll: false,
            search: SearchState::default(),
            text_settings: false,
            text_settings_opened: 0,
            text_button: Rect::NOTHING,
            popover_rect: Rect::NOTHING,
            menu: None,
            menu_rect: Rect::NOTHING,
            fullscreen: false,
            chrome_tapped: false,
            place_save: SaveThrottle::default(),
            settings_save: SaveThrottle::default(),
            missing: HashMap::new(),
            missing_checked: 0.0,
            window_title: APP_NAME.to_owned(),
            dark_shots: asked_theme == Some(egui::Theme::Dark),
        };
        if app.shots.is_some() {
            // Screenshots show the app as a new user first sees it.
            ctx.set_pixels_per_point(1.0);
            app.settings = crate::settings::Settings::default();
            app.version = env!("CARGO_PKG_VERSION").to_owned();
        } else if let Some(path) = book_from_args(args) {
            app.open_paths(ctx, vec![path]);
        }
        app
    }

    /// Switches the display language and remembers the choice.
    fn set_language(&mut self, lang: Lang, ctx: &egui::Context) {
        self.lang = lang;
        i18n::set_current(lang);
        self.feedback.set_texts(lang.feedback_texts());
        theme::install_fonts(ctx, &[lang, Lang::system()]);
        self.settings.language = Some(lang);
        self.save_settings();
    }

    /// Saves settings, except in screenshot mode.
    fn save_settings(&self) {
        if self.shots.is_none() {
            crate::settings::save(&self.settings);
        }
    }

    /// Writes the library, except in screenshot mode (where it is in memory
    /// anyway).
    fn save_library(&mut self, now: f64) {
        if self.shots.is_none() {
            self.library.save();
        }
        self.place_save.saved(now);
    }

    /// Puts the app into made-up state number `scene` (0-based) for a Store
    /// screenshot. Fill the window with believable content; start nothing
    /// real.
    fn show_scene(&mut self, scene: usize) {
        let now = now_secs();
        let book = Arc::new(crate::sample::novel());
        self.library = Library::in_memory();
        self.covers.clear();
        for (entry, cover) in crate::sample::library(now, &book) {
            self.covers.inject(entry.path.clone(), cover);
            self.library.entries.push(entry);
        }
        self.settings.reader = Default::default();
        self.side = None;
        self.text_settings = false;
        self.menu = None;
        self.error = None;
        self.opening = None;
        self.fullscreen = false;
        self.search = SearchState::default();
        let path = crate::sample::novel_path();
        let mut view = ReaderView::new(book.clone(), crate::sample::reading_position());
        match scene {
            0 => {
                self.screen = Screen::Library;
            }
            1 => {
                self.screen = Screen::Reader;
            }
            2 => {
                self.screen = Screen::Reader;
                self.side = Some(Tab::Search);
                let query = crate::sample::SEARCH_WORD.to_owned();
                let hits = search::search(&book, &query, SEARCH_LIMIT);
                // Jump to a result a little way down the list, as if it had
                // just been clicked.
                if let Some(hit) = hits.get(3).or(hits.first()) {
                    view.jump(hit.position);
                    view.set_highlight(Some((hit.position, hit.matched.clone())));
                }
                self.search = SearchState { query: query.clone(), ran: Some(query), hits, current: Some(3), rx: None, focus: false };
            }
            _ => {
                self.screen = Screen::Reader;
                self.settings.reader.paper = if self.dark_shots { Paper::Sepia } else { Paper::Dark };
                self.settings.reader.font_size = 19.0;
                self.text_settings = true;
                view.set_position(Position { chapter: 2, block: 0 });
            }
        }
        self.reading = Some(Reading { path, view });
    }

    // ---- Opening books --------------------------------------------------

    /// Opens books on a background thread. One book goes straight to the
    /// reader; several (dropped together) are added to the library.
    fn open_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if self.shots.is_some() || self.opening.is_some() {
            return;
        }
        let (books, others): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|p| is_epub(p));
        if books.is_empty() {
            if let Some(other) = others.first() {
                self.error = Some(OpenError {
                    heading: fill(i18n::t().not_epub_title, &[("name", &file_name(other))]),
                    message: i18n::t().not_epub_body.into(),
                });
                self.go_to_library();
            }
            return;
        }
        // The book already open needs no second read.
        if books.len() == 1
            && let Some(reading) = &self.reading
            && reading.path == books[0]
        {
            self.error = None;
            self.screen = Screen::Reader;
            return;
        }
        self.error = None;
        let name = if books.len() == 1 { file_name(&books[0]) } else { book_count(books.len()) };
        let into_reader = books.len() == 1;
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            for path in books {
                let result = epub::open(&path);
                if tx.send((path, result)).is_err() {
                    break;
                }
                repaint.request_repaint();
            }
            repaint.request_repaint();
        });
        self.go_to_library();
        self.opening = Some(Opening { name, rx, into_reader });
    }

    fn poll_opening(&mut self, now: f64) {
        let Some(opening) = &self.opening else { return };
        let mut done = false;
        let mut results = Vec::new();
        loop {
            match opening.rx.try_recv() {
                Ok(result) => results.push(result),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
            }
        }
        let into_reader = opening.into_reader;
        if done {
            self.opening = None;
        }
        for (path, result) in results {
            match result {
                Ok(book) => {
                    self.library.opened(&path, &book, now_secs());
                    self.covers.forget(&path);
                    self.missing.remove(&path);
                    self.save_library(now);
                    if into_reader {
                        self.start_reading(path, book, now);
                    }
                }
                Err(error) => {
                    self.rate.bad_moment();
                    self.error = Some(OpenError {
                        heading: fill(i18n::t().could_not_open, &[("name", &file_name(&path))]),
                        message: error.to_string(),
                    });
                }
            }
        }
    }

    fn start_reading(&mut self, path: PathBuf, book: Book, now: f64) {
        self.leave_reader(now);
        let position = self
            .library
            .find(&path)
            .map(|i| self.library.entries[i].position)
            .unwrap_or_default();
        self.page_turns = 0;
        self.reading = Some(Reading { path, view: ReaderView::new(Arc::new(book), position) });
        self.screen = Screen::Reader;
        self.side = None;
        self.search = SearchState::default();
        self.error = None;
    }

    /// Stores the place in the open book and writes the library now.
    fn flush_place(&mut self, now: f64) {
        if let Some(reading) = &self.reading {
            self.library.set_position(&reading.path, reading.view.position(), reading.view.progress());
            self.save_library(now);
        }
    }

    fn leave_reader(&mut self, now: f64) {
        if self.screen == Screen::Reader || self.place_save.dirty() {
            self.flush_place(now);
        }
    }

    fn go_to_library(&mut self) {
        if self.screen == Screen::Reader {
            self.leave_reader(0.0);
        }
        self.screen = Screen::Library;
        self.text_settings = false;
        self.side = None;
        self.missing_checked = 0.0;
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.shots.is_some() {
            return;
        }
        let mut dialog = rfd::FileDialog::new().add_filter(i18n::t().epub_books, &["epub"]);
        if let Some(dir) = &self.settings.open_dir {
            dialog = dialog.set_directory(dir);
        }
        if let Some(paths) = dialog.pick_files() {
            if let Some(dir) = paths.first().and_then(|p| p.parent()) {
                self.settings.open_dir = Some(dir.to_owned());
                self.save_settings();
            }
            self.open_paths(ctx, paths);
        }
    }

    /// Asks where a missing book went, points its entry there and opens it.
    fn locate(&mut self, ctx: &egui::Context, old: PathBuf) {
        if self.shots.is_some() {
            return;
        }
        let mut dialog = rfd::FileDialog::new().add_filter(i18n::t().epub_books, &["epub"]);
        if let Some(dir) = old.parent().filter(|d| d.exists()).or(self.settings.open_dir.as_deref()) {
            dialog = dialog.set_directory(dir);
        }
        let Some(new) = dialog.pick_file() else { return };
        if let Some(i) = self.library.find(&old)
            && self.library.find(&new).is_none()
        {
            self.library.entries[i].path = new.clone();
        }
        self.covers.forget(&old);
        self.missing.remove(&old);
        self.open_paths(ctx, vec![new]);
    }

    fn remove(&mut self, path: &Path, now: f64) {
        self.library.remove(path);
        self.covers.forget(path);
        if self.reading.as_ref().is_some_and(|r| r.path == path) {
            self.reading = None;
        }
        self.save_library(now);
    }

    fn is_missing(&mut self, path: &Path) -> bool {
        if self.shots.is_some() {
            return false;
        }
        *self.missing.entry(path.to_owned()).or_insert_with(|| !path.exists())
    }

    // ---- Search -----------------------------------------------------------

    fn run_search(&mut self, ctx: &egui::Context) {
        let Some(reading) = &self.reading else { return };
        let query = self.search.query.trim().to_owned();
        if query.is_empty() {
            self.search.ran = None;
            self.search.hits.clear();
            return;
        }
        let book = reading.view.book().clone();
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        let q = query.clone();
        std::thread::spawn(move || {
            let hits = search::search(&book, &q, SEARCH_LIMIT);
            let _ = tx.send((q, hits));
            repaint.request_repaint();
        });
        self.search.rx = Some(rx);
    }

    fn poll_search(&mut self) {
        let Some(rx) = &self.search.rx else { return };
        match rx.try_recv() {
            Ok((query, hits)) => {
                self.search.ran = Some(query);
                self.search.hits = hits;
                self.search.current = None;
                self.search.rx = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => self.search.rx = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    // ---- Reader actions -------------------------------------------------

    fn toggle_tab(&mut self, tab: Tab) {
        if self.side == Some(tab) {
            self.side = None;
        } else {
            self.side = Some(tab);
            self.toc_scroll = tab == Tab::Contents;
            self.search.focus = tab == Tab::Search;
        }
        self.text_settings = false;
    }

    fn toggle_bookmark(&mut self, now: f64) {
        let Some(reading) = &self.reading else { return };
        let position = reading.view.position();
        let label = library::bookmark_label(reading.view.book(), position);
        let path = reading.path.clone();
        self.library.toggle_bookmark(&path, position, &label, now_secs());
        self.save_library(now);
    }

    fn set_font_size(&mut self, size: f32) {
        if size != self.settings.reader.font_size {
            self.settings.reader.font_size = size;
            self.settings_save.mark();
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        if self.fullscreen != on {
            self.fullscreen = on;
            self.chrome_tapped = false;
            if self.shots.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
            }
        }
    }

    /// Esc steps back one level: a menu or popover, the side panel, full
    /// screen, then the reader itself.
    fn escape(&mut self, ctx: &egui::Context) {
        if self.menu.is_some() {
            self.menu = None;
        } else if self.text_settings {
            self.text_settings = false;
        } else if self.side.is_some() {
            self.side = None;
        } else if self.fullscreen {
            self.set_fullscreen(ctx, false);
        } else if self.screen == Screen::Reader {
            self.go_to_library();
        } else if self.error.is_some() {
            self.error = None;
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context, now: f64) {
        let typing = ctx.egui_wants_keyboard_input();
        let ctrl = Modifiers::COMMAND;
        let pressed = |key: Key, modifiers: Modifiers| ctx.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Key::O, ctrl) {
            self.open_dialog(ctx);
        }
        if pressed(Key::Escape, Modifiers::NONE) {
            if typing && self.side == Some(Tab::Search) {
                ctx.memory_mut(|m| m.surrender_focus(search_field_id()));
            }
            self.escape(ctx);
        }
        if self.screen != Screen::Reader || self.reading.is_none() {
            return;
        }
        if pressed(Key::F, ctrl) {
            self.side = Some(Tab::Search);
            self.search.focus = true;
            self.text_settings = false;
        }
        if pressed(Key::T, ctrl) || (!typing && pressed(Key::T, Modifiers::NONE)) {
            self.toggle_tab(Tab::Contents);
        }
        if pressed(Key::D, ctrl) {
            self.toggle_bookmark(now);
        }
        if pressed(Key::Plus, ctrl) || pressed(Key::Equals, ctrl) {
            self.set_font_size(step_font_size(self.settings.reader.font_size, 1.0));
        }
        if pressed(Key::Minus, ctrl) {
            self.set_font_size(step_font_size(self.settings.reader.font_size, -1.0));
        }
        if pressed(Key::Num0, ctrl) {
            self.set_font_size(reader::ReaderPrefs::default().font_size);
        }
        let zoom = ctx.input(|i| i.zoom_delta());
        if zoom > 1.001 {
            self.set_font_size(step_font_size(self.settings.reader.font_size, 1.0));
        } else if zoom < 0.999 {
            self.set_font_size(step_font_size(self.settings.reader.font_size, -1.0));
        }
        if pressed(Key::F11, Modifiers::NONE) {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        if pressed(Key::ArrowLeft, Modifiers::ALT)
            && let Some(reading) = &mut self.reading
            && reading.view.can_go_back()
        {
            reading.view.back();
            self.place_save.mark();
        }
    }

    // ---- Library screen -------------------------------------------------

    fn library_screen(&mut self, ui: &mut egui::Ui, p: Palette) {
        let ctx = ui.ctx().clone();
        let now = now_secs();
        if ctx.input(|i| i.time) - self.missing_checked > 5.0 {
            self.missing.clear();
            self.missing_checked = ctx.input(|i| i.time);
        }
        let order = self.library.recent();
        let missing: Vec<bool> = order
            .iter()
            .map(|&i| {
                let path = self.library.entries[i].path.clone();
                self.is_missing(&path)
            })
            .collect();
        let featured = order
            .iter()
            .zip(&missing)
            .position(|(&i, &gone)| !gone && self.library.entries[i].progress < 0.995);
        let rest: Vec<(usize, bool)> = order
            .iter()
            .zip(&missing)
            .enumerate()
            .filter(|(k, _)| Some(*k) != featured)
            .map(|(_, (&i, &gone))| (i, gone))
            .collect();
        let mut action = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Tiles reach `TILE_PAD` into the margin so their covers line
                // up with everything else.
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric((theme::MARGIN - theme::TILE_PAD) as i8, theme::MARGIN as i8))
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(theme::TILE_PAD as i8, 0))
                            .show(ui, |ui| {
                                self.library_header(ui, order.len(), &mut action, p);
                                if let Some(opening) = &self.opening {
                                    ui.add_space(theme::GAP);
                                    theme::opening_card(ui, &opening.name, ctx.input(|i| i.time), p);
                                    ctx.request_repaint();
                                }
                                if let Some(error) = &self.error {
                                    ui.add_space(theme::GAP);
                                    match theme::error_card(ui, &error.heading, &error.message, p) {
                                        theme::ErrorAction::TryAnother => action = Some(LibraryAction::OpenDialog),
                                        theme::ErrorAction::Dismiss => action = Some(LibraryAction::DismissError),
                                        theme::ErrorAction::None => {}
                                    }
                                }
                                if order.is_empty() {
                                    if self.opening.is_none() {
                                        ui.add_space(theme::GAP);
                                        if self.empty_library(ui, p) {
                                            action = Some(LibraryAction::OpenDialog);
                                        }
                                    }
                                    return;
                                }
                                if let Some(f) = featured {
                                    let i = order[f];
                                    ui.add_space(theme::GAP);
                                    let entry = self.library.entries[i].clone();
                                    let texture = self.covers.get(&ctx, &self.library, &entry);
                                    let when = library::ago(entry.last_opened, now);
                                    let chapter = self
                                        .reading
                                        .as_ref()
                                        .filter(|r| r.path == entry.path)
                                        .map(|r| r.view.book().chapter_title(r.view.position()))
                                        .unwrap_or_default();
                                    let tile = theme::Tile {
                                        cover: theme::Cover { texture: texture.as_ref(), title: &entry.title, author: &entry.author },
                                        progress: entry.progress,
                                        when: &when,
                                        missing: false,
                                        menu_open: self.menu.as_ref().is_some_and(|m| m.path == entry.path),
                                    };
                                    match theme::continue_card(ui, &tile, &chapter, p) {
                                        TileAction::Open => action = Some(LibraryAction::Open(entry.path.clone())),
                                        TileAction::Menu(r) => action = Some(LibraryAction::Menu(entry.path.clone(), r, false)),
                                        _ => {}
                                    }
                                }
                                if !rest.is_empty() {
                                    ui.add_space(theme::GAP + theme::SPACE);
                                    let label = if featured.is_some() { i18n::t().other_books } else { i18n::t().your_books };
                                    theme::section_label(ui, label, p);
                                }
                                ui.add_space(theme::SPACE - theme::TILE_PAD);
                            });
                        self.library_grid(ui, &rest, now, &mut action, p);
                    });
            });

        match action {
            Some(LibraryAction::Open(path)) => self.open_paths(&ctx, vec![path]),
            Some(LibraryAction::Locate(path)) => self.locate(&ctx, path),
            Some(LibraryAction::Remove(path)) => self.remove(&path, ctx.input(|i| i.time)),
            Some(LibraryAction::Menu(path, anchor, missing)) => {
                if self.menu.as_ref().is_some_and(|m| m.path == path) {
                    self.menu = None;
                } else {
                    self.menu = Some(Menu { path, anchor, missing, opened: ctx.cumulative_frame_nr() });
                }
            }
            Some(LibraryAction::OpenDialog) => self.open_dialog(&ctx),
            Some(LibraryAction::DismissError) => self.error = None,
            None => {}
        }
        self.book_menu(&ctx, p);
    }

    fn library_header(&mut self, ui: &mut egui::Ui, count: usize, action: &mut Option<LibraryAction>, p: Palette) {
        ui.horizontal(|ui| {
            ui.set_min_height(theme::CONTROL_HEIGHT);
            theme::screen_title(ui, i18n::t().library, p);
            if count > 0 {
                ui.add_space(2.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Max), |ui| {
                    ui.add_space(0.0);
                    theme::small_text(ui, &book_count(count), p.muted);
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if count > 0
                    && theme::secondary_icon_button(ui, Icon::Plus, i18n::t().open_book, p)
                        .on_hover_text(i18n::t().open_book_tip)
                        .clicked()
                {
                    *action = Some(LibraryAction::OpenDialog);
                }
            });
        });
    }

    fn library_grid(&mut self, ui: &mut egui::Ui, rest: &[(usize, bool)], now: u64, action: &mut Option<LibraryAction>, p: Palette) {
        if rest.is_empty() {
            return;
        }
        let ctx = ui.ctx().clone();
        let spacing = theme::GAP - theme::TILE_PAD;
        let (columns, tile_w) = theme::grid_columns(ui.available_width(), spacing);
        for row in rest.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                for &(i, gone) in row {
                    let entry = self.library.entries[i].clone();
                    let texture = self.covers.get(&ctx, &self.library, &entry);
                    let when = library::ago(entry.last_opened, now);
                    let tile = theme::Tile {
                        cover: theme::Cover { texture: texture.as_ref(), title: &entry.title, author: &entry.author },
                        progress: entry.progress,
                        when: &when,
                        missing: gone,
                        menu_open: self.menu.as_ref().is_some_and(|m| m.path == entry.path),
                    };
                    match theme::book_tile(ui, tile_w, &tile, p) {
                        TileAction::Open => *action = Some(LibraryAction::Open(entry.path.clone())),
                        TileAction::Locate => *action = Some(LibraryAction::Locate(entry.path.clone())),
                        TileAction::Remove => *action = Some(LibraryAction::Remove(entry.path.clone())),
                        TileAction::Menu(r) => *action = Some(LibraryAction::Menu(entry.path.clone(), r, gone)),
                        TileAction::None => {}
                    }
                }
            });
            ui.add_space(spacing);
        }
    }

    /// The empty library: a drawn open book, one sentence, the Open button.
    fn empty_library(&mut self, ui: &mut egui::Ui, p: Palette) -> bool {
        let mut open = false;
        let height = (ui.available_height() - theme::MARGIN).max(280.0);
        theme::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(height - 24.0);
            ui.vertical_centered(|ui| {
                ui.add_space(((height - 24.0 - 250.0) / 2.0).max(theme::MARGIN));
                let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 112.0), egui::Sense::hover());
                theme::paint_open_book(ui.painter(), rect.center(), 150.0, p);
                ui.add_space(theme::MARGIN);
                theme::text(ui, i18n::t().empty_text, p.muted);
                ui.add_space(theme::GAP);
                if ui.add(theme::primary_button(p, i18n::t().open_book, true, 200.0)).clicked() {
                    open = true;
                }
                ui.add_space(theme::SPACE);
                theme::small_text(ui, i18n::t().drop_epub_hint, p.muted);
            });
        });
        open
    }

    fn book_menu(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(menu) = &self.menu else { return };
        let path = menu.path.clone();
        let missing = menu.missing;
        let opened = menu.opened;
        let anchor = menu.anchor;
        let mut choice = None;
        let area = egui::Area::new(egui::Id::new("book_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu.anchor.left_bottom() + egui::vec2(0.0, 4.0))
            .constrain(true)
            .show(ctx, |ui| {
                theme::menu_frame(p).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if theme::menu_item(ui, if missing { i18n::t().locate_file } else { i18n::t().open }, false, p).clicked() {
                        choice = Some(if missing { LibraryAction::Locate(path.clone()) } else { LibraryAction::Open(path.clone()) });
                    }
                    if theme::menu_item(ui, i18n::t().remove_from_library, true, p)
                        .on_hover_text(i18n::t().file_left_tip)
                        .clicked()
                    {
                        choice = Some(LibraryAction::Remove(path.clone()));
                    }
                });
            });
        self.menu_rect = area.response.rect;
        let outside = clicked_outside(ctx, &[self.menu_rect, anchor]);
        if choice.is_some() || (outside && ctx.cumulative_frame_nr() > opened) {
            self.menu = None;
        }
        let now = ctx.input(|i| i.time);
        match choice {
            Some(LibraryAction::Open(path)) => self.open_paths(ctx, vec![path]),
            Some(LibraryAction::Locate(path)) => self.locate(ctx, path),
            Some(LibraryAction::Remove(path)) => self.remove(&path, now),
            _ => {}
        }
    }

    // ---- Reader screen --------------------------------------------------

    /// Colours for the chrome on the current paper, and for panels beside
    /// it (light or dark to match the paper).
    fn chrome(&self, ctx: &egui::Context) -> (Palette, Palette, bool) {
        let paper = reader::paper_colors(self.settings.reader.paper, ctx);
        let dark = theme::is_dark(paper.bg);
        (theme::on_paper(dark, paper.bg, paper.text, paper.muted, paper.rule), theme::palette_for(dark), dark)
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, bar: Palette) -> Option<ReaderAction> {
        let reading = self.reading.as_ref()?;
        let book = reading.view.book().clone();
        let position = reading.view.position();
        let bookmarked = self.library.is_bookmarked(&reading.path, position);
        let mut action = None;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if theme::icon_button(ui, Icon::ArrowLeft, bar).on_hover_text(i18n::t().tip_library).clicked() {
                action = Some(ReaderAction::ToLibrary);
            }
            ui.add_space(theme::SPACE);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (icon, tip) = if self.fullscreen {
                    (Icon::ExitFullScreen, i18n::t().tip_leave_full)
                } else {
                    (Icon::FullScreen, i18n::t().tip_full)
                };
                if theme::icon_button(ui, icon, bar).on_hover_text(tip).clicked() {
                    action = Some(ReaderAction::FullScreen);
                }
                let text = theme::toggle_icon_button(ui, Icon::Text, self.text_settings, bar).on_hover_text(i18n::t().tip_text);
                self.text_button = text.rect;
                if text.clicked() {
                    action = Some(ReaderAction::TextSettings);
                }
                let (icon, tip) = if bookmarked {
                    (Icon::BookmarkFilled, i18n::t().tip_unbookmark)
                } else {
                    (Icon::Bookmark, i18n::t().tip_bookmark)
                };
                if theme::icon_button(ui, icon, bar).on_hover_text(tip).clicked() {
                    action = Some(ReaderAction::Bookmark);
                }
                if theme::toggle_icon_button(ui, Icon::Search, self.side == Some(Tab::Search), bar)
                    .on_hover_text(i18n::t().tip_search)
                    .clicked()
                {
                    action = Some(ReaderAction::Toggle(Tab::Search));
                }
                if theme::toggle_icon_button(ui, Icon::Contents, self.side == Some(Tab::Contents), bar)
                    .on_hover_text(i18n::t().tip_contents)
                    .clicked()
                {
                    action = Some(ReaderAction::Toggle(Tab::Contents));
                }
                ui.add_space(theme::GAP);
                // The title and chapter take what is left, cut to fit.
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(egui::vec2(width, theme::CONTROL_HEIGHT), egui::Sense::hover());
                let painter = ui.painter();
                let title = theme::truncated(painter, &book.meta.title, theme::body_strong(), bar.text, (width * 0.6).max(60.0));
                let title_w = title.size().x;
                let y = rect.center().y - title.size().y / 2.0;
                painter.galley(egui::pos2(rect.left(), y), title, bar.text);
                let chapter = book.chapter_title(position);
                let left = rect.left() + title_w + theme::GAP;
                if rect.right() - left > 40.0 && !chapter.is_empty() {
                    let galley = theme::truncated(painter, &chapter, theme::body(), bar.muted, rect.right() - left);
                    painter.galley(egui::pos2(left, y), galley, bar.muted);
                }
            });
        });
        action
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui, bar: Palette) -> Option<ReaderAction> {
        let reading = self.reading.as_ref()?;
        let progress = reading.view.progress();
        let page = page_label(reading.view.page_in_chapter());
        let can_go_back = reading.view.can_go_back();
        let mut action = None;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = theme::GAP;
            if can_go_back && theme::link(ui, i18n::t().back, theme::small(), bar).on_hover_text(i18n::t().back_tip).clicked() {
                action = Some(ReaderAction::Back);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(page) = &page {
                    theme::small_text(ui, page, bar.muted);
                }
                ui.label(egui::RichText::new(theme::percent(progress)).font(theme::small_strong()).color(bar.text));
                let width = ui.available_width();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if let Some(f) = theme::scrubber(ui, width, progress, bar) {
                        action = Some(ReaderAction::Seek(f));
                    }
                });
            });
        });
        action
    }

    fn apply_reader_action(&mut self, ctx: &egui::Context, action: ReaderAction, now: f64) {
        match action {
            ReaderAction::ToLibrary => self.go_to_library(),
            ReaderAction::Toggle(tab) => self.toggle_tab(tab),
            ReaderAction::Bookmark => self.toggle_bookmark(now),
            ReaderAction::TextSettings => {
                self.text_settings = !self.text_settings;
                self.text_settings_opened = ctx.cumulative_frame_nr();
            }
            ReaderAction::FullScreen => self.set_fullscreen(ctx, !self.fullscreen),
            ReaderAction::Back => {
                if let Some(reading) = &mut self.reading {
                    reading.view.back();
                    self.place_save.mark();
                }
            }
            ReaderAction::Seek(fraction) => {
                if let Some(reading) = &mut self.reading {
                    let position = reading.view.book().position_at(fraction);
                    if position != reading.view.position() {
                        reading.view.set_position(position);
                        self.place_save.mark();
                    }
                }
            }
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui, p: Palette, now: f64) {
        let ctx = ui.ctx().clone();
        let Some(tab) = self.side else { return };
        ui.horizontal(|ui| {
            let width = ui.available_width() - theme::ICON_BUTTON - theme::SPACE;
            let selected = TABS.iter().position(|t| *t == tab).unwrap_or(0);
            ui.allocate_ui(egui::vec2(width, theme::CONTROL_HEIGHT), |ui| {
                if let Some(i) = theme::segmented(ui, egui::Id::new("side_tabs"), &[i18n::t().contents, i18n::t().search, i18n::t().bookmarks], selected, p) {
                    self.side = Some(TABS[i]);
                    self.toc_scroll = TABS[i] == Tab::Contents;
                    self.search.focus = TABS[i] == Tab::Search;
                }
            });
            if theme::icon_button(ui, Icon::Close, p).on_hover_text(i18n::t().close_tip).clicked() {
                self.side = None;
            }
        });
        ui.add_space(theme::GAP);
        match tab {
            Tab::Contents => self.contents_tab(ui, p),
            Tab::Search => self.search_tab(ui, &ctx, p),
            Tab::Bookmarks => self.bookmarks_tab(ui, p, now),
        }
    }

    fn contents_tab(&mut self, ui: &mut egui::Ui, p: Palette) {
        let Some(reading) = &mut self.reading else { return };
        let book = reading.view.book().clone();
        let position = reading.view.position();
        let scroll = std::mem::take(&mut self.toc_scroll);
        let mut jump = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if book.toc.is_empty() {
                for c in 0..book.chapters.len() {
                    let at = Position { chapter: c, block: 0 };
                    let current = c == position.chapter;
                    let row = theme::list_row(ui, &book.chapter_title(at), 0.0, current, p);
                    if current && scroll {
                        row.scroll_to_me(Some(egui::Align::Center));
                    }
                    if row.clicked() {
                        jump = Some(at);
                    }
                }
            } else {
                let current = book.toc_index(position);
                for (i, entry) in book.toc.iter().enumerate() {
                    let indent = entry.depth.min(4) as f32 * theme::GAP + if entry.depth > 0 { 4.0 } else { 0.0 };
                    let row = theme::list_row(ui, &entry.title, indent, current == Some(i), p);
                    if current == Some(i) && scroll {
                        row.scroll_to_me(Some(egui::Align::Center));
                    }
                    if row.clicked() {
                        jump = Some(Position { chapter: entry.chapter, block: entry.block });
                    }
                }
            }
        });
        if let Some(at) = jump {
            reading.view.set_highlight(None);
            reading.view.jump(at);
            self.place_save.mark();
        }
    }

    fn search_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Palette) {
        let id = search_field_id();
        let field = theme::search_field(ui, &mut self.search.query, i18n::t().search_hint, id, p);
        if std::mem::take(&mut self.search.focus) {
            field.request_focus();
        }
        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.run_search(ctx);
            field.request_focus();
        }
        ui.add_space(theme::SPACE);
        if self.search.rx.is_some() {
            theme::small_text(ui, i18n::t().searching, p.muted);
            return;
        }
        let Some(ran) = self.search.ran.clone() else {
            theme::small_text(ui, i18n::t().search_prompt, p.muted);
            return;
        };
        if self.search.hits.is_empty() {
            ui.add_space(theme::SPACE);
            theme::text(ui, &fill(i18n::t().no_matches, &[("query", &ran)]), p.text);
            theme::small_text(ui, i18n::t().search_tips, p.muted);
            return;
        }
        theme::small_text(ui, &result_count(self.search.hits.len(), SEARCH_LIMIT), p.muted);
        ui.add_space(2.0);
        let mut chosen = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, hit) in self.search.hits.iter().enumerate() {
                let selected = self.search.current == Some(i);
                if theme::search_hit(ui, &hit.chapter_title, &hit.before, &hit.matched, &hit.after, selected, p).clicked() {
                    chosen = Some(i);
                }
            }
        });
        if let Some(i) = chosen
            && let Some(reading) = &mut self.reading
        {
            let hit = &self.search.hits[i];
            self.search.current = Some(i);
            reading.view.jump(hit.position);
            reading.view.set_highlight(Some((hit.position, hit.matched.clone())));
            self.place_save.mark();
        }
    }

    fn bookmarks_tab(&mut self, ui: &mut egui::Ui, p: Palette, now: f64) {
        let Some(reading) = &self.reading else { return };
        let path = reading.path.clone();
        let marks = self
            .library
            .find(&path)
            .map(|i| self.library.entries[i].bookmarks.clone())
            .unwrap_or_default();
        if marks.is_empty() {
            ui.add_space(theme::SPACE);
            theme::text(ui, i18n::t().no_bookmarks, p.text);
            theme::small_text(ui, i18n::t().bookmarks_hint, p.muted);
            return;
        }
        let unix_now = now_secs();
        let mut jump = None;
        let mut remove = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for mark in &marks {
                let (row, removed) = theme::bookmark_row(ui, &mark.label, &library::ago(mark.created, unix_now), p);
                if removed {
                    remove = Some(mark.position);
                } else if row.clicked() {
                    jump = Some(mark.position);
                }
            }
        });
        if let Some(position) = remove {
            self.library.toggle_bookmark(&path, position, "", unix_now);
            self.save_library(now);
        }
        if let (Some(position), Some(reading)) = (jump, &mut self.reading) {
            reading.view.set_highlight(None);
            reading.view.jump(position);
            self.place_save.mark();
        }
    }

    fn text_settings_popover(&mut self, ctx: &egui::Context, p: Palette, dark: bool) {
        if !self.text_settings {
            return;
        }
        let mut prefs = self.settings.reader.clone();
        let area = egui::Area::new(egui::Id::new("text_settings"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(self.text_button.right_bottom() + egui::vec2(0.0, 6.0))
            .constrain(true)
            .show(ctx, |ui| {
                *ui.visuals_mut() = theme::visuals_for(dark);
                theme::popover_frame(p).show(ui, |ui| {
                    ui.set_width(theme::POPOVER_WIDTH - 2.0 * theme::MARGIN);
                    ui.spacing_mut().item_spacing.y = theme::SPACE;
                    theme::setting_row(ui, i18n::t().text_size, p, |ui| {
                        let range = reader::FONT_SIZE_RANGE;
                        let size = prefs.font_size;
                        let (down, up) = theme::stepper(
                            ui,
                            &format!("{} pt", size.round() as i32),
                            size > *range.start(),
                            size < *range.end(),
                            p,
                        );
                        if down {
                            prefs.font_size = step_font_size(size, -1.0);
                        }
                        if up {
                            prefs.font_size = step_font_size(size, 1.0);
                        }
                    });
                    theme::setting_row(ui, i18n::t().font, p, |ui| {
                        let selected = if prefs.face == Face::Serif { 0 } else { 1 };
                        if let Some(i) = theme::segmented(ui, egui::Id::new("face"), &[i18n::t().serif, i18n::t().sans], selected, p) {
                            prefs.face = if i == 0 { Face::Serif } else { Face::Sans };
                        }
                    });
                    theme::setting_row(ui, i18n::t().line_spacing, p, |ui| {
                        let shown = format!("{:.1}\u{00D7}", prefs.line_spacing);
                        theme::slider(ui, &mut prefs.line_spacing, reader::LINE_SPACING_RANGE, 0.1, &shown, p);
                    });
                    theme::setting_row(ui, i18n::t().page_width, p, |ui| {
                        let shown = format!("{} px", prefs.page_width.round() as i32);
                        theme::slider(ui, &mut prefs.page_width, reader::PAGE_WIDTH_RANGE, 20.0, &shown, p);
                    });
                    theme::setting_row(ui, i18n::t().layout, p, |ui| {
                        let selected = if prefs.paged { 0 } else { 1 };
                        if let Some(i) = theme::segmented(ui, egui::Id::new("layout"), &[i18n::t().pages, i18n::t().scrolling], selected, p) {
                            prefs.paged = i == 0;
                        }
                    });
                    theme::setting_row(ui, "", p, |ui| {
                        let label = egui::RichText::new(i18n::t().justify).font(theme::body()).color(p.text);
                        theme::checkbox(ui, &mut prefs.justify, label);
                    });
                    ui.add_space(2.0);
                    theme::section_label(ui, i18n::t().paper, p);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE;
                        let white = reader::paper_colors(Paper::White, ctx);
                        let dark_paper = reader::paper_colors(Paper::Dark, ctx);
                        for (paper, label) in [
                            (Paper::Auto, i18n::t().paper_auto),
                            (Paper::White, i18n::t().paper_white),
                            (Paper::Sepia, i18n::t().paper_sepia),
                            (Paper::Dark, i18n::t().paper_dark),
                        ] {
                            let colors = reader::paper_colors(paper, ctx);
                            let (look, split) = if paper == Paper::Auto {
                                ((white.bg, white.text), Some((dark_paper.bg, dark_paper.text)))
                            } else {
                                ((colors.bg, colors.text), None)
                            };
                            let response = theme::paper_swatch(ui, look, split, label, prefs.paper == paper, p);
                            let response = if paper == Paper::Auto { response.on_hover_text(i18n::t().paper_auto_tip) } else { response };
                            if response.clicked() {
                                prefs.paper = paper;
                            }
                        }
                    });
                });
            });
        self.popover_rect = area.response.rect;
        if prefs != self.settings.reader {
            self.settings.reader = prefs;
            self.settings_save.mark();
        }
        if clicked_outside(ctx, &[self.popover_rect, self.text_button]) && ctx.cumulative_frame_nr() > self.text_settings_opened {
            self.text_settings = false;
        }
    }

    fn reader_screen(&mut self, ui_root: &mut egui::Ui, now: f64) {
        let ctx = ui_root.ctx().clone();
        if self.reading.is_none() {
            self.screen = Screen::Library;
            return;
        }
        let (bar, panel, dark) = self.chrome(&ctx);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let content = ctx.content_rect();
        let near_edge = pointer.is_some_and(|pos| {
            pos.y < content.top() + theme::REVEAL_EDGE || pos.y > content.bottom() - theme::REVEAL_EDGE
        });
        let chrome = !self.fullscreen || self.chrome_tapped || near_edge || self.text_settings || self.side.is_some();
        let mut action = None;

        if !self.fullscreen {
            egui::Panel::top("reader_bar")
                .exact_size(theme::BAR_HEIGHT)
                .show_separator_line(false)
                .frame(theme::strip(bar.bg, 0, 0))
                .show(ui_root, |ui| action = self.top_bar(ui, bar).or(action.take()));
            egui::Panel::bottom("footer")
                .show_separator_line(false)
                .frame(theme::strip(bar.bg, 2, 6))
                .show(ui_root, |ui| {
                    *ui.visuals_mut() = theme::visuals_for(dark);
                    self.footer(ui, bar);
                });
            egui::Panel::bottom("reader_progress")
                .exact_size(theme::BOTTOM_BAR_HEIGHT)
                .show_separator_line(false)
                .frame(theme::strip(bar.bg, 0, 0))
                .show(ui_root, |ui| {
                    if let Some(a) = self.bottom_bar(ui, bar) {
                        action = Some(a);
                    }
                });
        }
        if self.side.is_some() {
            egui::Panel::left("side")
                .exact_size(theme::SIDE_WIDTH)
                .resizable(false)
                .frame(theme::side_frame(panel))
                .show(ui_root, |ui| {
                    *ui.visuals_mut() = theme::visuals_for(dark);
                    self.side_panel(ui, panel, now);
                });
        }
        let typing = ctx.egui_wants_keyboard_input();
        let keys = !typing && !self.text_settings && self.menu.is_none();
        let prefs = self.settings.reader.clone();
        let mut output = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bar.bg))
            .show(ui_root, |ui| {
                if let Some(reading) = &mut self.reading {
                    output = Some(reading.view.ui(ui, &prefs, keys));
                }
            });

        // In full screen the bars float over the page while shown.
        if self.fullscreen && chrome {
            let top = egui::Area::new(egui::Id::new("fs_top"))
                .order(egui::Order::Middle)
                .fixed_pos(content.left_top())
                .show(&ctx, |ui| {
                    theme::strip(bar.bg, 0, 0).show(ui, |ui| {
                        ui.set_width(content.width() - 2.0 * theme::MARGIN);
                        ui.set_height(theme::BAR_HEIGHT);
                        self.top_bar(ui, bar)
                    })
                    .inner
                });
            if let Some(a) = top.inner {
                action = Some(a);
            }
            let bottom = egui::Area::new(egui::Id::new("fs_bottom"))
                .order(egui::Order::Middle)
                .pivot(egui::Align2::LEFT_BOTTOM)
                .fixed_pos(content.left_bottom())
                .show(&ctx, |ui| {
                    theme::strip(bar.bg, 0, 0).show(ui, |ui| {
                        ui.set_width(content.width() - 2.0 * theme::MARGIN);
                        ui.set_height(theme::BOTTOM_BAR_HEIGHT);
                        self.bottom_bar(ui, bar)
                    })
                    .inner
                });
            if let Some(a) = bottom.inner {
                action = Some(a);
            }
        }

        if let Some(output) = output {
            if output.moved {
                self.place_save.mark();
                // Several pages turned in an open book is a good moment.
                self.page_turns += 1;
                if self.page_turns == GOOD_PAGE_TURNS
                    && self.shots.is_none()
                    && self.rate.good_moment(&mut self.settings.rate, &self.version, STORE_ID)
                {
                    self.save_settings();
                }
            }
            if let Some(url) = output.open_url
                && self.shots.is_none()
            {
                ctx.open_url(egui::OpenUrl::new_tab(url));
            }
            if output.tapped {
                if self.text_settings {
                    self.text_settings = false;
                } else if self.fullscreen {
                    self.chrome_tapped = !self.chrome_tapped;
                }
            }
        }
        if let Some(action) = action {
            self.apply_reader_action(&ctx, action, now);
        }
        self.text_settings_popover(&ctx, panel, dark);
    }

    fn footer(&mut self, ui: &mut egui::Ui, p: Palette) {
        ui.visuals_mut().hyperlink_color = p.accent_text;
        ui.horizontal(|ui| {
            let mut auto_update = self.settings.auto_update;
            let label = egui::RichText::new(i18n::t().auto_update).font(theme::small()).color(p.muted);
            if theme::checkbox(ui, &mut auto_update, label)
                .on_hover_text(i18n::t().auto_update_hint)
                .changed()
            {
                self.settings.auto_update = auto_update;
                self.save_settings();
            }
            if self.shots.is_none() && self.rate.show(ui, &mut self.settings.rate, STORE_ID, Some(self.lang.code()), self.opening.is_some()) {
                self.save_settings();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("v{}", self.version))
                        .font(theme::small())
                        .color(p.muted),
                );
                ui.add_space(8.0);
                self.feedback.link(ui);
                let mut chosen = self.lang;
                egui::ComboBox::from_id_salt("language")
                    .selected_text(egui::RichText::new(self.lang.name()).font(theme::small()))
                    .show_ui(ui, |ui| {
                        for lang in Lang::ALL {
                            ui.selectable_value(&mut chosen, lang, lang.name());
                        }
                    })
                    .response
                    .on_hover_text(i18n::t().language);
                if chosen != self.lang {
                    self.set_language(chosen, ui.ctx());
                }
            });
        });
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match (&self.reading, self.screen) {
            (Some(reading), Screen::Reader) => format!("{} - {APP_NAME}", reading.view.book().meta.title),
            _ => APP_NAME.to_owned(),
        };
        if title != self.window_title {
            self.window_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }
}

fn search_field_id() -> egui::Id {
    egui::Id::new("search_field")
}

/// True on the frame the pointer is pressed outside all of `rects`.
fn clicked_outside(ctx: &egui::Context, rects: &[Rect]) -> bool {
    ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|pos| !rects.iter().any(|r| r.contains(pos)))
    })
}

impl eframe::App for App {
    fn ui(&mut self, ui_root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui_root.ctx().clone();
        if let Some(scene) = self.shots.as_mut().and_then(|shots| shots.drive(&ctx, SHOT_SCENES)) {
            self.show_scene(scene);
        }
        let now = ctx.input(|i| i.time);
        self.poll_opening(now);
        self.poll_search();
        if self.shots.is_none() {
            let dropped: Vec<PathBuf> = ctx.input(|i| {
                i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
            });
            if !dropped.is_empty() {
                self.open_paths(&ctx, dropped);
            }
        }
        self.shortcuts(&ctx, now);

        let p = theme::palette(&ctx);
        match self.screen {
            Screen::Library => {
                egui::Panel::bottom("footer")
                    .show_separator_line(false)
                    .frame(theme::strip(p.bg, 6, 8))
                    .show(ui_root, |ui| self.footer(ui, p));
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(p.bg))
                    .show(ui_root, |ui| self.library_screen(ui, p));
            }
            Screen::Reader => self.reader_screen(ui_root, now),
        }

        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering && self.shots.is_none() {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
            theme::drop_overlay(&painter, ctx.content_rect(), p);
        }

        if self.place_save.due(now) {
            self.flush_place(now);
        }
        if self.settings_save.due(now) {
            self.save_settings();
            self.settings_save.saved(now);
        }
        if self.place_save.dirty() || self.settings_save.dirty() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SAVE_EVERY));
        }
        self.update_title(&ctx);
        self.feedback.show(&ctx, &self.version, self.shots.is_some());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.shots.is_some() {
            return;
        }
        if self.reading.is_some() {
            self.flush_place(0.0);
        } else if self.place_save.dirty() {
            self.library.save();
        }
        if self.settings_save.dirty() {
            self.save_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn finds_the_book_on_the_command_line() {
        assert_eq!(book_from_args(&args(&[r"C:\Books\a.epub"])), Some(PathBuf::from(r"C:\Books\a.epub")));
        assert_eq!(book_from_args(&args(&["--theme", "dark", "b.EPUB"])), Some(PathBuf::from("b.EPUB")));
        assert_eq!(book_from_args(&args(&["--shots", "x.epub"])), None);
        assert_eq!(book_from_args(&args(&["notes.txt", "--auto-update"])), None);
        assert_eq!(book_from_args(&args(&["--auto-update", "c.epub"])), Some(PathBuf::from("c.epub")));
        assert_eq!(book_from_args(&[]), None);
    }

    #[test]
    fn throttle_writes_at_most_every_two_seconds() {
        let mut t = SaveThrottle::default();
        assert!(!t.due(0.0));
        t.mark();
        assert!(t.due(0.0));
        t.saved(0.0);
        assert!(!t.due(0.5));
        t.mark();
        assert!(!t.due(1.0));
        assert!(t.due(2.0));
        t.saved(2.0);
        assert!(!t.dirty());
    }

    #[test]
    fn text_size_steps_stay_in_range() {
        assert_eq!(step_font_size(18.0, 1.0), 19.0);
        assert_eq!(step_font_size(18.4, -1.0), 17.0);
        assert_eq!(step_font_size(*reader::FONT_SIZE_RANGE.end(), 1.0), *reader::FONT_SIZE_RANGE.end());
        assert_eq!(step_font_size(*reader::FONT_SIZE_RANGE.start(), -1.0), *reader::FONT_SIZE_RANGE.start());
    }

    #[test]
    fn labels_read_naturally() {
        assert_eq!(page_label(Some((3, 14))).as_deref(), Some("Page 3 of 14 in chapter"));
        assert_eq!(page_label(None), None);
        assert_eq!(page_label(Some((0, 0))), None);
        assert_eq!(result_count(1, 200), "1 result");
        assert_eq!(result_count(12, 200), "12 results");
        assert_eq!(result_count(200, 200), "200 or more results");
        assert_eq!(book_count(1), "1 book");
        assert_eq!(book_count(7), "7 books");
    }

    #[test]
    fn only_epub_files_are_books() {
        assert!(is_epub(Path::new("a.epub")));
        assert!(is_epub(Path::new("A.EPUB")));
        assert!(!is_epub(Path::new("a.pdf")));
        assert!(!is_epub(Path::new("epub")));
    }

    #[test]
    fn covers_decode_from_png() {
        let png = crate::sample::novel().cover.expect("sample cover");
        let image = decode_cover(&png).expect("decodes");
        assert!(image.size[0] > 0 && image.size[1] > image.size[0]);
        assert!(decode_cover(b"not an image").is_none());
    }
}
