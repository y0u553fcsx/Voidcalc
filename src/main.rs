#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window: events in, pixels out.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use voidcalc::calc::{Calc, Key, Screen, MODES};
use voidcalc::input;
use voidcalc::ui::{icon, Hit, Ui, PANEL_W};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key as K, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Icon, Theme, Window, WindowId, WindowLevel};

const BLINK: Duration = Duration::from_millis(530);
const FLASH: Duration = Duration::from_millis(110);

struct View {
    window: Rc<Window>,
    surface: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
}

struct App {
    calc: Calc,
    ui: Ui,
    view: Option<View>,
    mouse: PhysicalPosition<f64>,
    mods: ModifiersState,
    blink: bool,
    next_blink: Instant,
    /// When a key pressed on the keyboard pops back up.
    release: Option<Instant>,
    clipboard: Option<arboard::Clipboard>,
}

fn state_file() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else if let Some(d) = std::env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(d)
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    };
    Some(dir.join("voidcalc").join("state.txt"))
}

impl App {
    fn redraw(&self) {
        if let Some(v) = &self.view {
            v.window.request_redraw();
        }
    }
    /// Show the cursor right after input, then resume blinking.
    fn wake(&mut self) {
        self.blink = true;
        self.next_blink = Instant::now() + BLINK;
        self.redraw();
    }
    fn paint(&mut self) {
        let Some(v) = &mut self.view else { return };
        let size = v.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        let Some(px) = self.ui.paint(&self.calc, self.blink, w.get(), h.get()) else { return };
        if v.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = v.surface.buffer_mut() else { return };
        for (out, p) in buf.iter_mut().zip(px.pixels()) {
            *out = (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32;
        }
        v.window.pre_present_notify();
        let _ = buf.present();
    }
    fn hover(&mut self) {
        let Some(v) = &self.view else { return };
        let s = v.window.inner_size();
        let hit = self.ui.hit(self.mouse.x as f32, self.mouse.y as f32, s.width, s.height);
        if hit != self.ui.hover {
            self.ui.hover = hit;
            let hand = !matches!(hit, Hit::None | Hit::Away);
            v.window.set_cursor(if hand { CursorIcon::Pointer } else { CursorIcon::Default });
            self.redraw();
        }
    }
    fn toggle_panel(&mut self) {
        self.ui.panel = !self.ui.panel;
        self.ui.scroll = 0.0;
        let Some(v) = &self.view else { return };
        if !v.window.is_maximized() && v.window.fullscreen().is_none() {
            let s = v.window.inner_size();
            let (w, h) = self.ui.size();
            let before = if self.ui.panel { w - PANEL_W } else { w + PANEL_W };
            let k = (s.width as f32 / before).min(s.height as f32 / h);
            let _ = v.window.request_inner_size(PhysicalSize::new((w * k).round() as u32, s.height));
        }
    }
    fn click(&mut self) {
        self.hover();
        match self.ui.hover {
            Hit::Key(k) => {
                self.ui.down = Some(k);
                self.release = None;
                self.calc.press(k);
            }
            Hit::Menu => self.ui.nav = true,
            Hit::Away => self.ui.nav = false,
            Hit::Nav(i) => {
                self.ui.nav = false;
                self.calc.set_mode(MODES[i].0);
            }
            Hit::History => self.toggle_panel(),
            Hit::Pin => {
                self.ui.pinned = !self.ui.pinned;
                if let Some(v) = &self.view {
                    let on = self.ui.pinned;
                    v.window.set_window_level(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
                }
            }
            Hit::Entry(i) => self.calc.show_history(i),
            Hit::ClearHistory => {
                self.calc.history.clear();
                self.calc.hist_pos = None;
            }
            Hit::None => {}
        }
        self.hover();
        self.wake();
    }
    fn flash(&mut self, k: Key) {
        self.ui.down = Some(k);
        self.release = Some(Instant::now() + FLASH);
    }
    fn copy(&mut self) {
        if let (Some(t), Some(c)) = (self.calc.copy_text(), &mut self.clipboard) {
            let _ = c.set_text(t);
        }
    }
    fn paste(&mut self) {
        if let Some(t) = self.clipboard.as_mut().and_then(|c| c.get_text().ok()) {
            self.calc.paste(&t);
        }
    }
    fn key(&mut self, key: &K) {
        if self.ui.nav && *key == K::Named(NamedKey::Escape) {
            self.ui.nav = false;
            return self.wake();
        }
        // Ctrl alone; AltGr reports Ctrl+Alt and must still type characters.
        if (self.mods.control_key() && !self.mods.alt_key()) || self.mods.super_key() {
            if let K::Character(s) = key {
                match s.to_lowercase().as_str() {
                    "c" => self.copy(),
                    "v" => self.paste(),
                    "h" => self.toggle_panel(),
                    _ => return,
                }
                self.wake();
            }
            return;
        }
        let k = match key {
            K::Character(s) => {
                let mut last = None;
                for ch in s.chars() {
                    last = input::typed(&mut self.calc, ch).or(last);
                }
                if let Some(k) = last {
                    self.flash(k);
                    self.wake();
                }
                return;
            }
            K::Named(n) => match n {
                NamedKey::Enter => {
                    if self.mods.shift_key() {
                        self.calc.shift = true;
                    }
                    Key::Eq
                }
                NamedKey::Backspace => Key::Del,
                NamedKey::Delete | NamedKey::Escape => {
                    self.calc.shift = false;
                    Key::Ac
                }
                NamedKey::ArrowLeft => Key::Left,
                NamedKey::ArrowRight => Key::Right,
                NamedKey::ArrowUp => Key::Up,
                NamedKey::ArrowDown => Key::Down,
                NamedKey::Tab => Key::SD,
                NamedKey::F1 => Key::Shift,
                NamedKey::F2 => Key::Alpha,
                NamedKey::F3 => Key::Mode,
                NamedKey::F4 => Key::Calc,
                NamedKey::F9 => Key::Neg,
                NamedKey::Home | NamedKey::End => {
                    if matches!(self.calc.screen, Screen::Edit) {
                        if *n == NamedKey::Home {
                            self.calc.ed.home();
                        } else {
                            self.calc.ed.end();
                        }
                        self.wake();
                    }
                    return;
                }
                _ => return,
            },
            _ => return,
        };
        let k = if matches!(self.calc.screen, Screen::Off) { Key::On } else { k };
        self.calc.press(k);
        self.flash(k);
        self.wake();
    }
    fn save(&self) {
        if let Some(p) = state_file() {
            let _ = p.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(p, self.calc.save());
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let (w, h) = self.ui.size();
        // Leave room for the taskbar and title bar on small screens.
        let monitor = el.primary_monitor().or_else(|| el.available_monitors().next());
        let room = monitor.map_or(800.0, |m| m.size().height as f64 / m.scale_factor()) - 110.0;
        let k = (room / h as f64).clamp(0.5, 1.0);
        let art = icon(64);
        let attrs = Window::default_attributes()
            .with_title("voidcalc")
            .with_inner_size(LogicalSize::new(w as f64 * k, h as f64 * k))
            .with_min_inner_size(LogicalSize::new(230.0, 414.0))
            .with_theme(Some(Theme::Dark))
            .with_window_icon(Icon::from_rgba(art.data().to_vec(), 64, 64).ok())
            .with_visible(false);
        let window = match el.create_window(attrs) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                eprintln!("voidcalc: cannot open a window: {e}");
                return el.exit();
            }
        };
        let surface = softbuffer::Context::new(el.owned_display_handle())
            .and_then(|c| softbuffer::Surface::new(&c, window.clone()));
        match surface {
            Ok(surface) => self.view = Some(View { window: window.clone(), surface }),
            Err(e) => {
                eprintln!("voidcalc: cannot draw to the window: {e}");
                return el.exit();
            }
        }
        // Paint before showing, so the window never appears empty.
        self.paint();
        window.set_visible(true);
        window.focus_window();
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if !matches!(cause, StartCause::ResumeTimeReached { .. }) {
            return;
        }
        let now = Instant::now();
        if self.release.is_some_and(|t| now >= t) {
            self.release = None;
            self.ui.down = None;
            self.redraw();
        }
        if self.calc.editing() && now >= self.next_blink {
            self.blink = !self.blink;
            self.next_blink = now + BLINK;
            self.redraw();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Sleep completely unless a cursor blinks or a key has to pop up.
        let blink = self.calc.editing().then_some(self.next_blink);
        el.set_control_flow(match [blink, self.release].into_iter().flatten().min() {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => {
                self.save();
                el.exit();
            }
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = position;
                self.hover();
            }
            WindowEvent::CursorLeft { .. } => {
                self.ui.hover = Hit::None;
                self.redraw();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if state == ElementState::Pressed {
                    self.click();
                } else {
                    self.ui.down = None;
                    self.redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                if self.ui.panel {
                    self.ui.wheel(lines);
                    self.redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(&event.logical_key);
            }
            _ => {}
        }
    }
}

fn main() {
    let mut calc = Calc::new();
    if let Some(s) = state_file().and_then(|p| std::fs::read_to_string(p).ok()) {
        calc.load(&s);
    }
    let mut app = App {
        calc,
        ui: Ui::new(),
        view: None,
        mouse: PhysicalPosition::default(),
        mods: ModifiersState::empty(),
        blink: true,
        next_blink: Instant::now() + BLINK,
        release: None,
        clipboard: arboard::Clipboard::new().ok(),
    };
    let run = EventLoop::new().and_then(|el| el.run_app(&mut app));
    if let Err(e) = run {
        eprintln!("voidcalc: {e}");
        std::process::exit(1);
    }
}
