//! Event-driven native window and lightweight software surface for Nuance Fog.
//! This is a browser shell around Nuance Fog's own HTML pipeline; it does not embed a WebView.
use fontdue::{Font, FontSettings};
use softbuffer::{Context, Surface};
use std::{num::NonZeroU32, rc::Rc, thread};
use urlencoding;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{Window, WindowId},
};

const PAGE_BG: u32 = 0x00F7F8FA;
const TOOLBAR_BG: u32 = 0x00E9EDF2;
const TEXT: u32 = 0x001B2430;
const MUTED: u32 = 0x00697788;
const ACCENT: u32 = 0x003C73D9;
const WHITE: u32 = 0x00FFFFFF;

enum UserEvent {
    PageLoaded(u64, Result<String, String>),
}

pub fn run(initial: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let mut app = BrowserApp::new(proxy, initial);
    event_loop.run_app(&mut app)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

struct Tab {
    #[allow(dead_code)]
    id: u64,
    title: String,
    url: String,
    address: String,
    content: String,
    loading: bool,
    scroll: usize,
    history: Vec<String>,
    history_index: usize,
    #[allow(dead_code)]
    favicon: Option<String>,
}

impl Tab {
    fn new(id: u64) -> Self {
        Self {
            id,
            title: "New Tab".into(),
            url: String::new(),
            address: String::new(),
            content: new_tab_page(),
            loading: false,
            scroll: 0,
            history: Vec::new(),
            history_index: 0,
            favicon: None,
        }
    }
}

fn new_tab_page() -> String {
    r#"
Nuance Fog

A fast, minimal native browser engine written in Rust.
No WebView, WebView2, CEF, or Electron — pure Rust.

Getting Started
───────────────
• Type a URL (https://example.com) or search query in the address bar
• Press Enter to navigate
• Click + or press Ctrl+T for a new tab
• Click ✕ on a tab or press Ctrl+W to close

Keyboard Shortcuts
──────────────────
Ctrl+L          Focus address bar
Ctrl+T          New tab
Ctrl+W          Close tab
Ctrl+Tab        Next tab
Ctrl+Shift+Tab  Previous tab
F5              Reload page
Backspace       Go back (when not editing)
Escape          Cancel editing

Quick Links
───────────
https://example.com        https://github.com
https://google.com         https://rust-lang.org
https://duckduckgo.com     https://wikipedia.org

────────────────────────────────────────
Nuance Fog 0.1  •  MIT License  •  github.com/FAl101/nuance-fog
"#
    .into()
}

struct BrowserApp {
    proxy: EventLoopProxy<UserEvent>,
    window: Option<Rc<Window>>,
    context: Option<Context<Rc<Window>>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    font: Option<Font>,
    tabs: Vec<Tab>,
    active_tab: usize,
    next_tab_id: u64,
    address: String,
    editing: bool,
    control: bool,
    shift: bool,
    request_id: u64,
    cursor_pos: (i32, i32),
    // UI layout rects
    toolbar_rect: Rect,
    address_rect: Rect,
    back_rect: Rect,
    forward_rect: Rect,
    reload_rect: Rect,
    new_tab_rect: Rect,
    tab_bar_rect: Rect,
    tab_rects: Vec<Rect>,
    content_rect: Rect,
    hover_tab: Option<usize>,
    hover_button: Option<&'static str>,
}

impl BrowserApp {
    fn new(proxy: EventLoopProxy<UserEvent>, initial: Option<String>) -> Self {
        let initial_url = initial.clone();
        let mut app = Self {
            proxy,
            window: None,
            context: None,
            surface: None,
            font: system_font(),
            tabs: Vec::new(),
            active_tab: 0,
            next_tab_id: 1,
            address: initial.unwrap_or_default(),
            editing: false,
            control: false,
            shift: false,
            request_id: 0,
            cursor_pos: (0, 0),
            toolbar_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            address_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            back_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            forward_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            reload_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            new_tab_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            tab_bar_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            tab_rects: Vec::new(),
            content_rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            hover_tab: None,
            hover_button: None,
        };
        app.tabs.push(Tab::new(app.next_tab_id));
        app.next_tab_id += 1;
        if let Some(url) = initial_url {
            app.address = url;
        }
        app
    }

    fn load(&mut self) {
        let mut target = self.address.trim().to_owned();
        if target.is_empty() {
            return;
        }
        // Check if it's a valid URL (has scheme, or looks like a domain)
        let is_url = target.contains("://")
            || (target.contains('.') && !target.contains(' ') && !target.contains(':'))
            || target.starts_with("localhost")
            || target.starts_with("127.0.0.1")
            || target.starts_with("192.168.")
            || target.starts_with("10.")
            || target.starts_with("172.16.")
            || target.starts_with("172.17.")
            || target.starts_with("172.18.")
            || target.starts_with("172.19.")
            || target.starts_with("172.20.")
            || target.starts_with("172.21.")
            || target.starts_with("172.22.")
            || target.starts_with("172.23.")
            || target.starts_with("172.24.")
            || target.starts_with("172.25.")
            || target.starts_with("172.26.")
            || target.starts_with("172.27.")
            || target.starts_with("172.28.")
            || target.starts_with("172.29.")
            || target.starts_with("172.30.")
            || target.starts_with("172.31.")
            || target.starts_with("[::1]");

        if !is_url {
            // Treat as search query - use DuckDuckGo
            let query = urlencoding::encode(&target);
            target = format!("https://duckduckgo.com/html/?q={query}");
        } else if !target.contains("://") {
            // Looks like a domain but no scheme - add https://
            target = format!("https://{target}");
        }

        // Update current tab
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.url = target.clone();
            tab.address = target.clone();
            tab.content = format!("Loading {target} …");
            tab.loading = true;
            tab.scroll = 0;

            // Add to history if not already the last entry
            if tab.history.is_empty() || tab.history.last() != Some(&target) {
                tab.history.truncate(tab.history_index + 1);
                tab.history.push(target.clone());
                tab.history_index = tab.history.len() - 1;
            }
        }

        self.address = target.clone();
        self.editing = false;
        self.request_id += 1;
        let id = self.request_id;
        let proxy = self.proxy.clone();
        thread::spawn(move || {
            let result = super::load_page(&target);
            let _ = proxy.send_event(UserEvent::PageLoaded(id, result));
        });
        self.redraw();
    }

    fn go_back(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if tab.history_index > 0 {
                tab.history_index -= 1;
                if let Some(url) = tab.history.get(tab.history_index).cloned() {
                    tab.url = url.clone();
                    self.address = url.clone();
                    tab.content = format!("Loading {url} …");
                    tab.loading = true;
                    tab.scroll = 0;
                    self.request_id += 1;
                    let id = self.request_id;
                    let proxy = self.proxy.clone();
                    thread::spawn(move || {
                        let result = super::load_page(&url);
                        let _ = proxy.send_event(UserEvent::PageLoaded(id, result));
                    });
                    self.redraw();
                }
            }
        }
    }

    fn go_forward(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if tab.history_index + 1 < tab.history.len() {
                tab.history_index += 1;
                if let Some(url) = tab.history.get(tab.history_index).cloned() {
                    tab.url = url.clone();
                    self.address = url.clone();
                    tab.content = format!("Loading {url} …");
                    tab.loading = true;
                    tab.scroll = 0;
                    self.request_id += 1;
                    let id = self.request_id;
                    let proxy = self.proxy.clone();
                    thread::spawn(move || {
                        let result = super::load_page(&url);
                        let _ = proxy.send_event(UserEvent::PageLoaded(id, result));
                    });
                    self.redraw();
                }
            }
        }
    }

    fn reload(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if !tab.url.is_empty() {
                let url = tab.url.clone();
                tab.content = format!("Loading {url} …");
                tab.loading = true;
                tab.scroll = 0;
                self.request_id += 1;
                let id = self.request_id;
                let proxy = self.proxy.clone();
                thread::spawn(move || {
                    let result = super::load_page(&url);
                    let _ = proxy.send_event(UserEvent::PageLoaded(id, result));
                });
                self.redraw();
            }
        }
    }

    fn new_tab(&mut self) {
        let tab = Tab::new(self.next_tab_id);
        self.next_tab_id += 1;
        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        self.address = String::new();
        self.editing = false;
        self.redraw();
    }

    fn close_tab(&mut self, index: usize) {
        if self.tabs.len() <= 1 {
            return;
        }
        self.tabs.remove(index);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        if let Some(tab) = self.tabs.get(self.active_tab) {
            self.address = tab.url.clone();
        }
        self.redraw();
    }

    fn redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn compute_layout(
        &self,
        width: u32,
        height: u32,
    ) -> (
        Rect,
        Rect,
        Rect,
        Rect,
        Rect,
        Rect,
        Rect,
        Rect,
        Rect,
        Vec<Rect>,
    ) {
        let w = width as i32;
        let h = height as i32;

        // Toolbar height: 44px
        let toolbar_rect = Rect {
            x: 0,
            y: 0,
            w,
            h: 44,
        };

        // Tab bar: 32px below toolbar
        let tab_bar_rect = Rect {
            x: 0,
            y: 44,
            w,
            h: 32,
        };

        // Content area: everything below tab bar
        let content_rect = Rect {
            x: 0,
            y: 76,
            w,
            h: h - 76,
        };

        // Navigation buttons in toolbar
        let btn_size = 32;
        let btn_y = 6;
        let back_rect = Rect {
            x: 8,
            y: btn_y,
            w: btn_size,
            h: btn_size,
        };
        let forward_rect = Rect {
            x: 44,
            y: btn_y,
            w: btn_size,
            h: btn_size,
        };
        let reload_rect = Rect {
            x: 80,
            y: btn_y,
            w: btn_size,
            h: btn_size,
        };

        // Address bar: starts after reload button, ends before new tab button
        let addr_x = 120;
        let addr_w = w - addr_x - 50;
        let address_rect = Rect {
            x: addr_x,
            y: 6,
            w: addr_w,
            h: 32,
        };

        // New tab button: far right
        let new_tab_rect = Rect {
            x: w - 44,
            y: 6,
            w: 36,
            h: 32,
        };

        // Tab rects
        let mut tab_rects = Vec::new();
        let mut tab_x = 8;
        let tab_h = 28;
        let tab_y = 46;
        for tab in &self.tabs {
            let tab_title = if tab.url.is_empty() {
                "New Tab"
            } else {
                &tab.title
            };
            let tab_w = (tab_title.chars().count() as i32 * 8 + 32).clamp(80, 200);
            tab_rects.push(Rect {
                x: tab_x,
                y: tab_y,
                w: tab_w,
                h: tab_h,
            });
            tab_x += tab_w + 4;
        }

        (
            toolbar_rect,
            tab_bar_rect,
            content_rect,
            back_rect,
            forward_rect,
            reload_rect,
            address_rect,
            new_tab_rect,
            content_rect,
            tab_rects,
        )
    }

    fn paint(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let (
            toolbar_rect,
            tab_bar_rect,
            content_rect,
            back_rect,
            forward_rect,
            reload_rect,
            address_rect,
            new_tab_rect,
            _content_rect2,
            tab_rects,
        ) = self.compute_layout(width, height);

        let Some(surface) = &mut self.surface else {
            return;
        };

        if surface
            .resize(
                NonZeroU32::new(width).unwrap(),
                NonZeroU32::new(height).unwrap(),
            )
            .is_err()
        {
            return;
        }
        let Ok(mut frame) = surface.buffer_mut() else {
            return;
        };

        let w = width as usize;
        let h = height as usize;
        let tab = &self.tabs[self.active_tab];

        // Background
        frame.fill(PAGE_BG);

        // Toolbar background
        fill_rect(
            &mut frame,
            w,
            h,
            toolbar_rect.x,
            toolbar_rect.y,
            toolbar_rect.w,
            toolbar_rect.h,
            TOOLBAR_BG,
        );

        // Toolbar separator
        fill_rect(&mut frame, w, h, 0, 43, w as i32, 1, 0x00D5DAE0);

        // Tab bar background
        fill_rect(
            &mut frame,
            w,
            h,
            tab_bar_rect.x,
            tab_bar_rect.y,
            tab_bar_rect.w,
            tab_bar_rect.h,
            0x00EDEFF2,
        );
        fill_rect(&mut frame, w, h, 0, 75, w as i32, 1, 0x00D5DAE0);

        if let Some(font) = &self.font {
            // Back button
            let back_color = if self.hover_button == Some("back") {
                0x00D0D8E0
            } else {
                TOOLBAR_BG
            };
            fill_rect(
                &mut frame,
                w,
                h,
                back_rect.x,
                back_rect.y,
                back_rect.w,
                back_rect.h,
                back_color,
            );
            draw_text(
                &mut frame,
                w,
                h,
                font,
                back_rect.x + 8,
                back_rect.y + 8,
                16.0,
                "◀",
                if tab.history_index > 0 { TEXT } else { MUTED },
            );

            // Forward button
            let fwd_color = if self.hover_button == Some("forward") {
                0x00D0D8E0
            } else {
                TOOLBAR_BG
            };
            fill_rect(
                &mut frame,
                w,
                h,
                forward_rect.x,
                forward_rect.y,
                forward_rect.w,
                forward_rect.h,
                fwd_color,
            );
            draw_text(
                &mut frame,
                w,
                h,
                font,
                forward_rect.x + 8,
                forward_rect.y + 8,
                16.0,
                "▶",
                if tab.history_index + 1 < tab.history.len() {
                    TEXT
                } else {
                    MUTED
                },
            );

            // Reload button
            let reload_color = if self.hover_button == Some("reload") {
                0x00D0D8E0
            } else {
                TOOLBAR_BG
            };
            fill_rect(
                &mut frame,
                w,
                h,
                reload_rect.x,
                reload_rect.y,
                reload_rect.w,
                reload_rect.h,
                reload_color,
            );
            draw_text(
                &mut frame,
                w,
                h,
                font,
                reload_rect.x + 8,
                reload_rect.y + 8,
                16.0,
                "⟳",
                TEXT,
            );

            // Address bar background
            let addr_bg = if self.editing { WHITE } else { 0x00FAFAFC };
            fill_rect(
                &mut frame,
                w,
                h,
                address_rect.x,
                address_rect.y,
                address_rect.w,
                address_rect.h,
                addr_bg,
            );

            // Address bar border
            let border_color = if self.editing { ACCENT } else { 0x00D5DAE0 };
            fill_rect(
                &mut frame,
                w,
                h,
                address_rect.x,
                address_rect.y,
                address_rect.w,
                1,
                border_color,
            );
            fill_rect(
                &mut frame,
                w,
                h,
                address_rect.x,
                address_rect.y + address_rect.h - 1,
                address_rect.w,
                1,
                border_color,
            );
            fill_rect(
                &mut frame,
                w,
                h,
                address_rect.x,
                address_rect.y,
                1,
                address_rect.h,
                border_color,
            );
            fill_rect(
                &mut frame,
                w,
                h,
                address_rect.x + address_rect.w - 1,
                address_rect.y,
                1,
                address_rect.h,
                border_color,
            );

            // Address text
            let display_url = if self.editing {
                &self.address
            } else {
                &tab.url
            };
            draw_text(
                &mut frame,
                w,
                h,
                font,
                address_rect.x + 10,
                address_rect.y + 8,
                14.0,
                display_url,
                TEXT,
            );

            // Security indicator (lock icon for HTTPS)
            if tab.url.starts_with("https://") && !self.editing {
                draw_text(
                    &mut frame,
                    w,
                    h,
                    font,
                    address_rect.x + address_rect.w - 28,
                    address_rect.y + 8,
                    14.0,
                    "🔒",
                    MUTED,
                );
            }

            // Caret when editing
            if self.editing {
                let caret_x = address_rect.x
                    + 10
                    + (self.address.chars().count() as i32 * 8).min(address_rect.w - 20);
                fill_rect(&mut frame, w, h, caret_x, address_rect.y + 6, 2, 20, ACCENT);
            }

            // New tab button
            let new_tab_color = if self.hover_button == Some("newtab") {
                0x00D0D8E0
            } else {
                TOOLBAR_BG
            };
            fill_rect(
                &mut frame,
                w,
                h,
                new_tab_rect.x,
                new_tab_rect.y,
                new_tab_rect.w,
                new_tab_rect.h,
                new_tab_color,
            );
            draw_text(
                &mut frame,
                w,
                h,
                font,
                new_tab_rect.x + 10,
                new_tab_rect.y + 8,
                18.0,
                "+",
                TEXT,
            );

            // Tabs
            for (i, tab_rect) in tab_rects.iter().enumerate() {
                let is_active = i == self.active_tab;
                let is_hover = self.hover_tab == Some(i);

                let bg_color = if is_active {
                    WHITE
                } else if is_hover {
                    0x00E0E4E8
                } else {
                    0x00D5D9DD
                };

                // Tab background
                fill_rect(
                    &mut frame, w, h, tab_rect.x, tab_rect.y, tab_rect.w, tab_rect.h, bg_color,
                );

                // Tab borders
                fill_rect(
                    &mut frame, w, h, tab_rect.x, tab_rect.y, 1, tab_rect.h, 0x00B0B4B8,
                );
                fill_rect(
                    &mut frame,
                    w,
                    h,
                    tab_rect.x + tab_rect.w - 1,
                    tab_rect.y,
                    1,
                    tab_rect.h,
                    0x00B0B4B8,
                );
                fill_rect(
                    &mut frame, w, h, tab_rect.x, tab_rect.y, tab_rect.w, 1, 0x00B0B4B8,
                );

                // Active tab bottom border (white to blend with content)
                if is_active {
                    fill_rect(
                        &mut frame,
                        w,
                        h,
                        tab_rect.x,
                        tab_rect.y + tab_rect.h - 1,
                        tab_rect.w,
                        1,
                        WHITE,
                    );
                } else {
                    fill_rect(
                        &mut frame,
                        w,
                        h,
                        tab_rect.x,
                        tab_rect.y + tab_rect.h - 1,
                        tab_rect.w,
                        1,
                        0x00B0B4B8,
                    );
                }

                // Tab title
                let tab_title = if self.tabs[i].url.is_empty() {
                    "New Tab"
                } else {
                    &self.tabs[i].title
                };
                let max_chars = ((tab_rect.w - 24) / 8) as usize;
                let display_title = if tab_title.chars().count() > max_chars {
                    tab_title
                        .chars()
                        .take(max_chars.saturating_sub(1))
                        .collect::<String>()
                        + "…"
                } else {
                    tab_title.to_string()
                };
                let title_color = if is_active { TEXT } else { MUTED };
                draw_text(
                    &mut frame,
                    w,
                    h,
                    font,
                    tab_rect.x + 8,
                    tab_rect.y + 6,
                    13.0,
                    &display_title,
                    title_color,
                );

                // Close button on hover or active
                if is_hover || is_active {
                    let close_x = tab_rect.x + tab_rect.w - 20;
                    let close_y = tab_rect.y + 4;
                    let close_color = if is_hover { 0x00FF4444 } else { MUTED };
                    fill_rect(&mut frame, w, h, close_x, close_y, 16, 16, 0x00000000); // transparent
                    draw_text(
                        &mut frame,
                        w,
                        h,
                        font,
                        close_x + 2,
                        close_y + 2,
                        14.0,
                        "✕",
                        close_color,
                    );
                }
            }

            // Content area
            let content = &tab.content;
            let lines =
                nuance_fog::text_wrap::wrap_lines(content, (content_rect.w / 8).max(20) as usize);
            let visible = (content_rect.h / 20) as usize;

            for (row, line) in lines.iter().skip(tab.scroll).take(visible).enumerate() {
                draw_text(
                    &mut frame,
                    w,
                    h,
                    font,
                    content_rect.x + 16,
                    content_rect.y + 16 + row as i32 * 20,
                    14.0,
                    line,
                    TEXT,
                );
            }

            // Loading indicator
            if tab.loading {
                draw_text(
                    &mut frame,
                    w,
                    h,
                    font,
                    content_rect.x + 16,
                    content_rect.y + 16,
                    14.0,
                    "Loading…",
                    MUTED,
                );
            }
        }

        // Store rects for mouse handling
        self.toolbar_rect = toolbar_rect;
        self.tab_bar_rect = tab_bar_rect;
        self.content_rect = content_rect;
        self.back_rect = back_rect;
        self.forward_rect = forward_rect;
        self.reload_rect = reload_rect;
        self.address_rect = address_rect;
        self.new_tab_rect = new_tab_rect;
        self.tab_rects = tab_rects;

        let _ = frame.present();
    }
}

impl ApplicationHandler<UserEvent> for BrowserApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Nuance Fog")
            .with_inner_size(LogicalSize::new(1100.0, 760.0));
        let Ok(window) = event_loop.create_window(attrs) else {
            event_loop.exit();
            return;
        };
        let window = Rc::new(window);
        let Ok(context) = Context::new(window.clone()) else {
            event_loop.exit();
            return;
        };
        let Ok(surface) = Surface::new(&context, window.clone()) else {
            event_loop.exit();
            return;
        };
        self.surface = Some(surface);
        self.context = Some(context);
        self.window = Some(window);
        if !self.address.is_empty() {
            self.load();
        }
        self.redraw();
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::PageLoaded(id, result) if id == self.request_id => {
                if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                    tab.loading = false;
                    tab.content =
                        result.unwrap_or_else(|error| format!("Could not load page:\n\n{error}"));
                    tab.scroll = 0;

                    // Update title from content (first line)
                    let first_line = tab.content.lines().next().unwrap_or("");
                    if !first_line.is_empty() && first_line.len() < 100 {
                        tab.title = first_line.to_string();
                    }
                }
                self.address = self.tabs[self.active_tab].url.clone();
                self.redraw();
            }
            UserEvent::PageLoaded(_, _) => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(PhysicalSize { .. }) => self.redraw(),
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.control = state.contains(ModifiersState::CONTROL);
                self.shift = state.contains(ModifiersState::SHIFT);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let x = position.x as i32;
                let y = position.y as i32;
                self.cursor_pos = (x, y);

                // Update hover states
                self.hover_button = None;
                if self.back_rect.contains(x, y) && self.tabs[self.active_tab].history_index > 0 {
                    self.hover_button = Some("back");
                } else if self.forward_rect.contains(x, y)
                    && self.tabs[self.active_tab].history_index + 1
                        < self.tabs[self.active_tab].history.len()
                {
                    self.hover_button = Some("forward");
                } else if self.reload_rect.contains(x, y) {
                    self.hover_button = Some("reload");
                } else if self.new_tab_rect.contains(x, y) {
                    self.hover_button = Some("newtab");
                }

                // Tab hover
                self.hover_tab = None;
                for (i, rect) in self.tab_rects.iter().enumerate() {
                    if rect.contains(x, y) {
                        self.hover_tab = Some(i);
                        break;
                    }
                }
                self.redraw();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Pressed && button == MouseButton::Left {
                    let (x, y) = self.cursor_pos;

                    // Address bar click
                    if self.address_rect.contains(x, y) {
                        self.editing = true;
                        self.redraw();
                        return;
                    }

                    // Back button
                    if self.back_rect.contains(x, y) && self.tabs[self.active_tab].history_index > 0
                    {
                        self.go_back();
                        return;
                    }

                    // Forward button
                    if self.forward_rect.contains(x, y)
                        && self.tabs[self.active_tab].history_index + 1
                            < self.tabs[self.active_tab].history.len()
                    {
                        self.go_forward();
                        return;
                    }

                    // Reload button
                    if self.reload_rect.contains(x, y) {
                        self.reload();
                        return;
                    }

                    // New tab button
                    if self.new_tab_rect.contains(x, y) {
                        self.new_tab();
                        return;
                    }

                    // Tab clicks
                    for (i, rect) in self.tab_rects.iter().enumerate() {
                        if rect.contains(x, y) {
                            // Check if close button clicked (right side of tab)
                            let close_x = rect.x + rect.w - 20;
                            if x >= close_x
                                && x < close_x + 16
                                && y >= rect.y + 4
                                && y < rect.y + 20
                            {
                                self.close_tab(i);
                            } else {
                                self.active_tab = i;
                                self.address = self.tabs[i].url.clone();
                                self.editing = false;
                            }
                            self.redraw();
                            return;
                        }
                    }

                    // Click outside address bar while editing -> unfocus
                    if self.editing && !self.address_rect.contains(x, y) {
                        self.editing = false;
                        self.address = self.tabs[self.active_tab].url.clone();
                        self.redraw();
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let tab = &mut self.tabs[self.active_tab];
                match delta {
                    MouseScrollDelta::LineDelta(_, y) if y < 0.0 => {
                        tab.scroll = tab.scroll.saturating_add(3)
                    }
                    MouseScrollDelta::LineDelta(_, y) if y > 0.0 => {
                        tab.scroll = tab.scroll.saturating_sub(3)
                    }
                    MouseScrollDelta::PixelDelta(pos) if pos.y < 0.0 => {
                        tab.scroll = tab.scroll.saturating_add(3)
                    }
                    MouseScrollDelta::PixelDelta(pos) if pos.y > 0.0 => {
                        tab.scroll = tab.scroll.saturating_sub(3)
                    }
                    _ => {}
                }
                self.redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if self.control
                    && matches!(&event.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("l"))
                {
                    self.editing = true;
                    self.redraw();
                    return;
                }
                if self.control
                    && matches!(&event.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("t"))
                {
                    self.new_tab();
                    return;
                }
                if self.control
                    && matches!(&event.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("w"))
                {
                    self.close_tab(self.active_tab);
                    return;
                }
                if self.control
                    && !self.shift
                    && matches!(&event.logical_key, Key::Named(NamedKey::Tab))
                {
                    if self.tabs.len() > 1 {
                        self.active_tab = (self.active_tab + 1) % self.tabs.len();
                        self.address = self.tabs[self.active_tab].url.clone();
                        self.editing = false;
                        self.redraw();
                    }
                    return;
                }
                if self.control
                    && self.shift
                    && matches!(&event.logical_key, Key::Named(NamedKey::Tab))
                {
                    if self.tabs.len() > 1 {
                        self.active_tab = if self.active_tab == 0 {
                            self.tabs.len() - 1
                        } else {
                            self.active_tab - 1
                        };
                        self.address = self.tabs[self.active_tab].url.clone();
                        self.editing = false;
                        self.redraw();
                    }
                    return;
                }
                match event.logical_key.clone() {
                    Key::Named(NamedKey::Enter) => {
                        if self.editing {
                            self.editing = false;
                            self.load();
                        }
                    }
                    Key::Named(NamedKey::Escape) => {
                        self.editing = false;
                        self.redraw();
                    }
                    Key::Named(NamedKey::Backspace) if self.editing => {
                        self.address.pop();
                        self.redraw();
                    }
                    Key::Named(NamedKey::F5) => {
                        self.reload();
                    }
                    Key::Named(NamedKey::Backspace) if !self.editing => {
                        self.go_back();
                    }
                    _ => {
                        if self.editing {
                            if let Some(text) = event.text {
                                if !text.chars().any(char::is_control) {
                                    self.address.push_str(&text);
                                    self.redraw();
                                }
                            }
                        } else if matches!(&event.logical_key, Key::Named(NamedKey::PageDown)) {
                            let tab = &mut self.tabs[self.active_tab];
                            tab.scroll = tab.scroll.saturating_add(15);
                            self.redraw();
                        } else if matches!(&event.logical_key, Key::Named(NamedKey::PageUp)) {
                            let tab = &mut self.tabs[self.active_tab];
                            tab.scroll = tab.scroll.saturating_sub(15);
                            self.redraw();
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => self.paint(),
            _ => {}
        }
    }
}

fn system_font() -> Option<Font> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let id = db.faces().next()?.id;
    db.with_face_data(id, |bytes, index| {
        Font::from_bytes(
            bytes,
            FontSettings {
                collection_index: index,
                ..FontSettings::default()
            },
        )
        .ok()
    })?
}

fn fill_rect(
    frame: &mut [u32],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    rw: i32,
    rh: i32,
    color: u32,
) {
    let left = x.max(0) as usize;
    let top = y.max(0) as usize;
    let right = (x + rw).max(0).min(width as i32) as usize;
    let bottom = (y + rh).max(0).min(height as i32) as usize;
    if left >= right || top >= bottom {
        return;
    }
    for row in top..bottom {
        frame[row * width + left..row * width + right].fill(color);
    }
}

fn draw_text(
    frame: &mut [u32],
    width: usize,
    height: usize,
    font: &Font,
    mut x: i32,
    y: i32,
    px: f32,
    text: &str,
    color: u32,
) {
    for ch in text.chars() {
        if ch == '\t' {
            x += (px as i32) * 2;
            continue;
        }
        let (metrics, bitmap) = font.rasterize(ch, px);
        let top = y + (px as i32 - metrics.height as i32) / 2 - metrics.ymin;
        for gy in 0..metrics.height {
            for gx in 0..metrics.width {
                if bitmap[gy * metrics.width + gx] > 90 {
                    let dx = x + metrics.xmin + gx as i32;
                    let dy = top + gy as i32;
                    if dx >= 0 && dy >= 0 && (dx as usize) < width && (dy as usize) < height {
                        frame[dy as usize * width + dx as usize] = color;
                    }
                }
            }
        }
        x += metrics.advance_width.round() as i32;
    }
}
