# Nuance Fog Roadmap

> **Direction update (2026-12-17):** Nuance Fog is pivoting from a from-scratch
> rendering engine to **embedding Servo's WebView API**. The hand-written parser
> and Boa runtime are retained as a foundation/reference, but the rendering
> backend will become Servo. An independent, from-scratch browser engine remains
> a **long-term aspiration**, not the current path. See DEVELOPMENT_LOG.md.

## Guiding Goals

1. Lightweight, low CPU/RAM (the core reason this project exists)
2. Windows-native, daily-usable
3. Genuine Rust project (shell + engine both Rust)
4. Honest about limitations (no overselling)

---

## Phase 0: Servo Toolchain & First Build 🔜 (current focus)

- [ ] Install Windows build prerequisites (VS Build Tools, Windows SDK, `uv`, `rustup`)
- [ ] Clone Servo and run `.\mach bootstrap`
- [ ] Build servoshell: `.\mach build`
- [ ] Run `servoshell` and confirm a real page renders on this machine
- [ ] Locate the desktop WebView embedder example in the Servo repo (reference)

**Gate:** Do not proceed to Phase 1 until Servo builds and renders locally.
This de-risks the entire integration.

## Phase 1: Minimal Servo + Own Shell (first pixel)

- [ ] Create a "Nuance Fog-on-Servo" project structure
- [ ] Implement a correct `EventLoopWaker` bridging Servo's compositor to the
      winit event loop (the #1 correctness risk)
- [ ] Render Servo's WebView inside a winit window
- [ ] Navigate to a simple URL (start with a static page)
- [ ] Confirm interactive rendering (scroll, click)

## Phase 2: Daily-Usable Shell

- [ ] Tabs (independent state, history, scroll) — reuse existing `desktop.rs` design
- [ ] Address bar with URL/search detection
- [ ] Navigation controls (back, forward, reload)
- [ ] Bookmarks (add/manage/persist)
- [ ] Cookie storage & sending (SQLite-backed jar)
- [ ] History database
- [ ] System-browser fallback for DRM/streaming sites (YouTube 1080p+, Netflix)

## Phase 3: Lightweight Optimizations (the differentiator)

- [ ] Aggressive background-tab freezing / memory reclamation
- [ ] Instant cold-start (warm cache strategy)
- [ ] Battery-aware throttling (timers, rAF, background work)
- [ ] Predictive link prefetch
- [ ] Memory-pressure response (shed caches under low RAM)

## Phase 4: Polish & Platform Integration

- [ ] Dark mode / system theme
- [ ] Find in page (Ctrl+F)
- [ ] Zoom, fullscreen
- [ ] Windows integration (protocol handler, jumplist, native dialogs)
- [ ] Settings page

---

## Long-Term / Future Aspirations (not current focus)

- [ ] **Independent browser engine** (Ladybird-style) — a future idea, explored
      only after a usable Servo-based browser exists, if at all.
- [ ] Extension API, developer tools, reader mode, ad-blocking
- [ ] Cross-platform (Linux/macOS) support

---

## Completed Milestones (pre-pivot foundation)

- 2026-12-16: Initial commit — HTML parser, CSS, text/SVG rendering, JS runtime, CLI
- 2026-12-17: Desktop shell with tabs, navigation, polished UI
- 2026-12-17 (Session 2): Redirect handling, image loading, search queries
- 2026-12-17 (Session 3): **Pivot decision — adopt Servo as rendering engine**

## Design References

- Servo (engine + embeddable WebView API)
- Ladybird (independent-engine inspiration, future only)
- Safari / Firefox / Arc (UI inspiration only — not copied)