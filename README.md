# Nuance Fog

A lightweight, Windows-first browser written in Rust.

Nuance Fog began as a from-scratch browser experiment — a hand-written HTML/CSS
parser, a Boa-based JavaScript runtime, and a native desktop shell built on
winit + softbuffer. After an honest assessment of what building a full web
engine from scratch actually requires, the project is **pivoting to embed
[Servo](https://servo.org/) as the rendering engine**, while keeping Nuance Fog's
own Rust shell (window, tabs, address bar, bookmarks).

> **Why the pivot?** A production-quality browser engine (full HTML/CSS/JS,
> video, DRM, web-platform APIs) is a multi-year effort. Servo is a real,
> actively-maintained Rust browser engine — governed by the Linux Foundation,
> released monthly, with official Windows support and an embeddable WebView
> API. Embedding it lets Nuance Fog focus on what's valuable and fun: a fast,
> low-resource native shell, instead of reinventing a rendering engine.

## Current Status

| Component | State |
|-----------|-------|
| Own HTML/CSS parser + text/SVG renderer | ✅ Built (foundation / reference) |
| Native desktop shell (winit + softbuffer, tabs, nav) | ✅ Built |
| Boa JS runtime (minimal DOM) | ✅ Built (limited) |
| **Servo WebView integration** | 🔜 **Next phase** |
| Bookmarks, cookies, history | 📋 Planned |
| Memory/startup optimizations | 📋 Planned |

The existing parser and shell are retained as a foundation and reference
implementation. The near-term goal is to get Servo's WebView rendering inside
Nuance Fog's own window.

## Honest Limitations

- This is a **learning / portfolio + lightweight-browsing** project, not a
  Chrome competitor.
- **DRM-locked streaming** (Netflix, and 1080p+ YouTube) is out of reach for
  any independent engine — Widevine is proprietary and licensed under NDA.
  Nuance Fog will gracefully fall back to the system browser for such sites.
- Web compatibility depends on Servo's maturity, which is improving but not
  yet Chrome-level.

## The Existing Engine (pre-pivot foundation)

Before the Servo pivot, Nuance Fog included a self-contained engine:

- **Custom HTML Parser** — forgiving subset parser (elements, attributes,
  comments, void elements, implied end tags, raw-text elements)
- **CSS Subset Engine** — tag/class/ID selectors, display/visibility, box model,
  colors, typography
- **Text & SVG Rendering** — line-wrapped text and SVG vector output
- **JavaScript Runtime** — Boa Engine with a minimal DOM (`document.body.innerText`,
  `innerHTML`)
- **Network Layer** — HTTP/HTTPS via `ureq` with stylesheet/script/image loading
- **Native Desktop Shell** — winit + softbuffer, tabbed browsing, navigation

### Building & Running (existing engine)

```bash
cargo build --release

# Text mode
echo "<h1>Hello</h1><p>World</p>" | cargo run
cargo run -- index.html
cargo run -- --svg=output.svg index.html
cargo run -- https://example.com

# Desktop (GUI)
cargo run -- --desktop
```

#### Keyboard Shortcuts
| Shortcut | Action |
|----------|--------|
| `Ctrl+L` | Focus address bar |
| `Ctrl+T` | New tab |
| `Ctrl+W` | Close tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `F5` | Reload |
| `Backspace` | Go back (when not editing) |
| `Enter` | Navigate (when editing) |
| `Escape` | Cancel editing |

## Architecture (target, post-pivot)

```
nuance-fog/
├── src/
│   ├── lib.rs      # Original parser/render engine (reference)
│   ├── main.rs     # CLI entry, JS runtime, network layer
│   └── desktop.rs  # Native GUI shell (winit, softbuffer, tabs, UI)
├── Cargo.toml
└── .cargo/config.toml
```

The plan is to keep the shell in `desktop.rs` and swap the rendering backend
from the hand-written engine to Servo's WebView API.

## Roadmap & Progress

See [ROADMAP.md](ROADMAP.md) for the phased plan and
[DEVELOPMENT_LOG.md](DEVELOPMENT_LOG.md) for the decision history (including
the pivot to Servo).

## Attribution & License

- **Nuance Fog** shell/code: MIT License (see below).
- **Servo**: when integrated, Servo is used under its **MPL-2.0** license.
  Servo is a project of the Servo Project Developers (Linux Foundation Europe).
  Proper attribution and license compliance will be maintained.

## License

MIT