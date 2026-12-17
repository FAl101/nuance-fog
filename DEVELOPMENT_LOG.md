# Nuance Fog Development Log

## 2026-12-17 (Session 3) - Strategic Pivot: Adopting Servo as the Rendering Engine

### The Decision

After research and an honest assessment of the project's goals, Nuance Fog is
**pivoting from a from-scratch rendering engine to embedding Servo's WebView
API** as the rendering backend.

### Why

1. **A full browser engine is a multi-year effort.** The hand-written HTML/CSS
   parser and Boa-based JS runtime are a good foundation, but reaching
   daily-use web compatibility (modern CSS, full JS web-platform APIs, video,
   DRM) from scratch is not realistic for this project's scope or timeline.

2. **Servo is a real, active Rust engine.** Servo is governed by the Linux
   Foundation, releases monthly, officially supports Windows, and — critically —
   ships an **embeddable WebView API** designed exactly for this use case.

3. **It keeps the project genuinely Rust.** Both the shell and the engine would
   be Rust, preserving the "browser written in Rust" identity that motivated
   the project.

4. **It focuses effort on what's valuable.** Nuance Fog's differentiator is a
   fast, low-resource native shell (tabs, bookmarks, memory/startup
   optimizations) — not reinventing a rendering engine.

### What This Means

- The existing parser, CSS engine, text/SVG renderers, and Boa runtime are
  **retained as a foundation and reference implementation**, not deleted.
- The near-term work is **Phase 0/1 in ROADMAP.md**: get Servo building on
  Windows, then render Servo's WebView inside Nuance Fog's own winit shell.
- The biggest technical risk is a correct `EventLoopWaker` bridging Servo's
  compositor to the winit event loop.

### Honest Scope Notes

- **DRM-locked streaming** (Netflix, 1080p+ YouTube) remains out of reach for
  any independent engine — Widevine is proprietary/licensed. Nuance Fog will fall
  back to the system browser for such sites.
- The **independent, from-scratch browser engine** vision (Ladybird-style) is
  recorded as a **future aspiration**, not the current path.

### Attribution

When Servo is integrated, it is used under its **MPL-2.0** license. Servo is a
project of the Servo Project Developers (Linux Foundation Europe). Proper
attribution and license compliance will be maintained in the repository.

---

## 2026-12-17 - Major UI Overhaul and Bug Fixes

### Issues Fixed

1. **Address Bar Click Handling** - Fixed the major bug where clicking the address bar did not focus it. Added proper mouse event handling:
   - `CursorMoved` event tracking for hover states
   - `MouseInput` event handling for clicks on address bar, navigation buttons, tabs, and new tab button
   - Click outside address bar while editing now unfocuses it

2. **Tab System** - Implemented full tab support:
   - Multiple tabs with independent history, scroll position, and content
   - Tab switching via mouse click and keyboard shortcuts (Ctrl+Tab, Ctrl+Shift+Tab)
   - New tab button (+) in tab bar
   - Close tab button on hover/active tab
   - Ctrl+T for new tab, Ctrl+W for close tab

3. **Navigation Controls** - Added functional navigation buttons:
   - Back button (◀) - navigates back in history
   - Forward button (▶) - navigates forward in history
   - Reload button (⟳) - reloads current page
   - F5 key for reload
   - Backspace key for go back (when not editing)

4. **Keyboard Shortcuts** - Added comprehensive keyboard support:
   - Ctrl+L: Focus address bar
   - Ctrl+T: New tab
   - Ctrl+W: Close tab
   - Ctrl+Tab / Ctrl+Shift+Tab: Switch tabs
   - F5: Reload
   - Backspace: Go back (when not editing)
   - Enter: Navigate when editing address bar
   - Escape: Cancel editing

5. **New Tab Page** - Redesigned with polished UI inspired by Zephium:
   - ASCII art logo
   - Clear instructions
   - Keyboard shortcuts reference
   - Quick links section

6. **Visual Improvements** - Modern browser UI:
   - Toolbar with navigation buttons and address bar
   - Tab bar with active/inactive/hover states
   - Proper visual hierarchy with borders, backgrounds, and spacing
   - Loading indicator
   - HTTPS lock icon in address bar
   - Caret in address bar when editing
   - Hover states on all interactive elements

### Architecture Changes

- Refactored `BrowserApp` to use tab-based architecture (`Tab` struct with independent state)
- Separated layout computation (`compute_layout`) from painting to satisfy borrow checker
- Added `Rect` struct for UI layout calculations
- Mouse position tracking for click handling
- Modifier key tracking (Ctrl, Shift)

### Testing

- All 11 existing library tests pass
- Code compiles with `cargo build`
- Code passes `cargo fmt --check`
- CLI rendering works (text and SVG)
- JavaScript execution works (inline scripts modify DOM)
- Binary builds successfully

### Remaining Work

- [ ] Dark theme support
- [ ] Bookmarks sidebar
- [ ] History sidebar
- [ ] Downloads panel
- [ ] Settings page
- [ ] Favicon loading and display
- [ ] Improved CSS rendering (flexbox, grid, positioning)
- [ ] Better JavaScript DOM API (querySelector, createElement, events)
- [ ] Form input handling
- [ ] Context menus
- [ ] Find in page
- [ ] Print support

---

## 2026-12-17 (Session 2) - Phase 2: Network & Rendering Improvements

### Issues Fixed

1. **HTTP Redirect Handling** - ureq 3.x follows redirects automatically. Updated fetch functions to capture final URL via `ResponseExt::get_uri()` for correct relative URL resolution after redirects.

2. **Image Loading Support** - Added image fetching pipeline:
   - `image_urls()` in lib.rs extracts `<img src>` and `srcset` URLs
   - `fetch_image()` in main.rs downloads images with proper Accept headers
   - `fill_image_data()` converts images to base64 data URIs and updates `<img src>` attributes
   - Supports PNG, JPEG, GIF, WebP, BMP, ICO formats via magic byte detection
   - Images embedded as data URIs in DOM (text renderer shows alt text)

3. **Search Query Handling** - Improved URL detection in desktop `load()`:
   - Properly distinguishes URLs from search queries
   - Search queries redirected to DuckDuckGo HTML endpoint
   - Added `urlencoding` crate for query parameter encoding

4. **Ctrl+Tab / Ctrl+Shift+Tab Fix** - Fixed keyboard shortcut bug where Tab key was incorrectly matched as character "tab" instead of `NamedKey::Tab`.

### Architecture Changes

- Refactored fetch functions to return `(content, final_url)` tuples for proper redirect handling
- Added `base64` crate for image data URI encoding
- Added `urlencoding` crate for search query encoding
- Image fetching integrated into both CLI and desktop page loading pipelines

### Testing

- All 14 tests pass (11 lib + 3 main)
- Verified against real websites:
  - `https://example.com` ✓ (basic HTML)
  - `https://www.rust-lang.org` ✓ (complex CSS, JS, images)
  - `https://github.com` ✓ (modern web app)
  - `https://duckduckgo.com/html/?q=...` ✓ (search)
  - `https://httpbin.org/redirect-to?url=...` ✓ (HTTP redirects)
- Code compiles and passes `cargo fmt --check` / `cargo clippy`