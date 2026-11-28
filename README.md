# Highbough EPUB Reader

Windows has no built-in way to read an EPUB book. Edge used to open them and no longer does. Highbough EPUB Reader is a small desktop app that opens EPUB books, shows them as a clean page, and keeps your place in each one. It works offline, with no account and no ads.

## Features

- Open EPUB 2 and EPUB 3 books from a file dialog, by dropping them on the window, or with "Open with" from Windows
- A library with each book's cover, title, author, progress and last read date. A book whose file has moved is marked
- Reopens every book at the place you left it. "Continue reading" is the main action on the library screen
- Paged reading by default, or continuous scrolling
- Table of contents with the current chapter marked, and previous and next chapter
- Text size, serif or sans font, line spacing, column width and justified text
- Paper in white, sepia or dark, or following Windows
- Search the whole book, with results in context
- Bookmarks for each book, listed with a snippet of text
- Images (PNG, JPEG, GIF and WebP), links and footnotes inside the book. A "Back" control returns you after a jump
- Web links open in your default browser, and only when you click them
- Full-screen reading with F11

## Install

Install from the Microsoft Store, or download the Setup file from [GitHub Releases](https://github.com/fredle/epub-reader/releases) and run it. The app checks for updates itself, so you only install once.

Requires Windows 10 or Windows 11.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| Left, Right | Turn the page back or forward |
| PageUp, PageDown, Space | Turn the page back or forward |
| Ctrl+O | Open a book |
| Ctrl+F | Search the book |
| Ctrl+T | Show or hide the contents |
| Ctrl+D | Add a bookmark |
| Ctrl+plus, Ctrl+minus | Text size up or down |
| F11 | Full screen |
| Esc | Go back |

## Where your data lives

The app keeps its data in `%LOCALAPPDATA%\EpubReader` on your PC. That folder holds the library list, reading positions, bookmarks, cover thumbnails and settings.

Book files are read where they are. The app never copies, changes or uploads them.

## Privacy

- No telemetry, no account and no ads
- The only network use is a check for app updates about once a day. Turn it off with the "Automatically update" box
- The optional "What would make this better?" box sends only the note you type, plus the app name and version

## Limits

- Books protected by DRM cannot be opened. This includes books bought from Kindle, Kobo or Apple Books, and Adobe-protected library loans
- MOBI, AZW and PDF files are not supported
- Publisher styling is replaced by the reader's own typography
- Fixed-layout books are not supported

## Build from source

You need Rust stable.

```
cargo build --release
cargo test
```

The release build is in `target\release`.
