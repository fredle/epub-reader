# Highbough EPUB Reader

Read EPUB books offline, with a library that remembers your place.

## Problem

Windows has no built-in way to read an EPUB since Edge dropped it. The Store
leaders are either old, ad-supported, or push an account and a shop. People
want to double-click a book and read it: a clean page, their place kept, no
sign-in, no ads, nothing sent anywhere.

## Features (1.0)

- Open `.epub` files (EPUB 2 and 3) from a file dialog, by dropping them on the window, or from a path on the command line ("Open with")
- Library screen: every book opened so far with cover, title, author, progress and when it was last read; remove a book from the list; a book whose file has gone is marked
- Remembers the place in every book and reopens it there; "Continue reading" is the primary action on the library screen
- Reading view with a comfortable column: paged by default (Left/Right, PageUp/PageDown, Space, mouse wheel, click the page edges), or continuous scrolling
- Table of contents panel, with the current chapter marked; previous/next chapter
- Typography settings: text size, serif or sans, line spacing, column width, justified text; paper White, Sepia, Dark, or follow Windows
- Renders headings, emphasis, lists, block quotes, preformatted text, rules and images (PNG, JPEG, GIF, WebP); internal links and footnotes jump with a "Back" to return; web links open in the browser
- Search the whole book, with a list of results in context; jumping to one highlights it
- Bookmarks per book, listed with a snippet
- Progress: percent through the book and the chapter title in a slim bar; F11 for a full-screen page with no chrome
- A DRM-protected or damaged book gets a plain message saying why it cannot be opened

## Non-goals

- No DRM removal
- No book shop, cloud sync or account
- No MOBI, AZW, PDF or comic formats
- No highlights, notes or export
- No text to speech
- No publisher CSS fidelity or fixed-layout books: the reader's own typography is used

## Architecture (frozen contract - see the module docs)

| File | Owns |
|---|---|
| `src/book.rs` | Shared model: `Book`, `Chapter`, `Block`, `Span`, `Position`, `ImageSource`, `resolve_path`. Frozen. |
| `src/epub.rs` | Zip container, OPF, spine, TOC (nav + NCX), cover, images -> `Book` |
| `src/html.rs` | Tolerant XHTML -> `Vec<Block>` |
| `src/library.rs` | `library.json`, cover thumbnails, bookmarks, positions |
| `src/search.rs` | Full-text search over a `Book` |
| `src/reader.rs` | `ReaderView`: text layout, pagination, images, input, paper colours, reading fonts |
| `src/app.rs`, `src/theme.rs`, `src/settings.rs` | Window shell: library screen, reader chrome, panels, settings, screenshot scenes |

## Evidence of demand

- https://apps.microsoft.com/search?query=epub+reader
- Measured with tools/store-demand.ps1, US, 2026-11-28: EPUB+ Reader gaining 67.9 ratings a month; freda 14,014 and Aquile 2,740 ratings
