#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window: events in, pixels out.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use voidcalc::app::{Act, App, Effect, Nav};
use voidcalc::art::app_icon;
use voidcalc::convert::{Rates, RATES_URL};
use voidcalc::lang::{self, LANGS};
#[cfg(windows)]
use voidcalc::install::{self, Mode};
use voidcalc::setup::{self, Do, Event, Phase, Setup};
use voidcalc::update::{self, Update, LATEST_API, LATEST_PAGE};
use voidcalc::paint::{MIN, START};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::keyboard::{Key as K, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Icon, ResizeDirection, Theme, Window, WindowAttributes, WindowId, WindowLevel};

/// Answers from background downloads.
enum Reply {
    Rates(Option<Rates>),
    Latest(Option<String>),
    /// How far a download of a new version is, or that it is running or failed.
    Update(Update),
    Setup(Event),
    Folder(PathBuf),
}

const BLINK: Duration = Duration::from_millis(530);
/// The cursor stops blinking, and the program sleeps, this long after the last input.
const REST: Duration = Duration::from_secs(10);
/// Two clicks on the title bar within this time are a double click.
const DOUBLE: Duration = Duration::from_millis(400);
const FLASH: Duration = Duration::from_millis(110);

struct View {
    window: Rc<Window>,
    surface: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
}

struct Win {
    app: App,
    view: Option<View>,
    proxy: EventLoopProxy<Reply>,
    mouse: PhysicalPosition<f64>,
    /// Whether the pointer is over the window.
    inside: bool,
    /// Finger on a touch screen, and how far it has moved.
    touch: Option<(u64, f64)>,
    /// The plot is being dragged.
    drag: bool,
    mods: ModifiersState,
    blink: bool,
    next_blink: Instant,
    /// When the cursor stops blinking.
    rest: Instant,
    /// When a key pressed on the keyboard pops back up.
    release: Option<Instant>,
    clipboard: Option<arboard::Clipboard>,
    /// The last press on the title bar.
    caption: Option<Instant>,
    /// The pointer is over an edge that resizes the window.
    edge: Option<ResizeDirection>,
    quit: bool,
}

fn data_file(name: &str) -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else if let Some(d) = std::env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(d)
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    };
    Some(dir.join("voidcalc").join(name))
}
fn write(name: &str, text: &str) {
    if let Some(p) = data_file(name) {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, text);
    }
}
fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(data_file(name)?).ok()
}

/// Download a small text with the system's own `curl`, which Windows 10 and later,
/// macOS and most Linux systems include. That keeps a whole TLS library out of the program.
fn curl() -> Command {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    if let (true, Some(root)) = (cfg!(windows), std::env::var_os("SystemRoot")) {
        c = Command::new(PathBuf::from(root).join("System32").join("curl.exe"));
    }
    c.args(["-sSfL", "--proto", "=https", "--proto-redir", "=https"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}
fn download(url: &str) -> Option<String> {
    let out = curl().args(["--max-time", "15", "--max-filesize", "200000", url]).output().ok()?;
    let out = Some(out).filter(|o| o.status.success())?;
    String::from_utf8(out.stdout).ok()
}
fn rates() -> Option<Rates> {
    let text = download(RATES_URL)?;
    let rates = Rates::parse(&text)?;
    write("rates.json", &text);
    Some(rates)
}

/// Download the setup file of version `v`, compare it with its published checksum and run it.
/// It closes this window, replaces the program and opens it again.
#[cfg(windows)]
fn install_update(v: &str, report: &dyn Fn(Update)) -> Option<()> {
    let name = update::setup_name(v);
    let from = update::files(v);
    let want = update::checksum(&download(&(from.clone() + "SHA256SUMS.txt"))?, &name)?;
    let dir = install::update_folder();
    std::fs::create_dir_all(&dir).ok()?;
    let (file, head) = (dir.join(&name), dir.join("headers.txt"));
    let _ = std::fs::remove_file(&file);
    let mut c = curl();
    c.args(["--max-time", "600", "--max-filesize", "100000000", "--dump-header"]).arg(&head);
    let mut c = c.arg("-o").arg(&file).arg(from + &name).spawn().ok()?;
    let done = loop {
        if let Some(status) = c.try_wait().ok()? {
            break status;
        }
        // The last length is the file's, after those of the redirects.
        let head = std::fs::read_to_string(&head).unwrap_or_default().to_lowercase();
        let total = head.lines().rev().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<u64>().ok());
        if let (Some(total @ 1..), Ok(m)) = (total, std::fs::metadata(&file)) {
            report(Update::Downloading((m.len() * 100 / total).min(100) as u8));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !done.success() || install::sha256(&file)? != want {
        let _ = std::fs::remove_file(&file);
        return None;
    }
    report(Update::Installing);
    Command::new(&file).arg("--update").current_dir(std::env::temp_dir()).spawn().ok().map(|_| ())
}
#[cfg(not(windows))]
fn install_update(_: &str, _: &dyn Fn(Update)) -> Option<()> {
    None
}

/// Install or remove, reporting on the way.
#[cfg(windows)]
fn work(s: &Setup, send: &dyn Fn(Event)) {
    let root = PathBuf::from(&s.root);
    if s.root.is_empty() {
        send(Event::Failed("Windows didn't say where programs go.".into()));
    } else if s.removing {
        let data = data_file("state.txt").and_then(|f| f.parent().map(PathBuf::from));
        install::uninstall(&root, data.as_deref().filter(|_| s.purge), send);
    } else {
        install::install(&root, s.desktop, send);
    }
}
#[cfg(not(windows))]
fn work(_: &Setup, _: &dyn Fn(Event)) {}

#[cfg(windows)]
fn choose_folder(w: &Window, title: &str, proxy: EventLoopProxy<Reply>) {
    let dialog = rfd::FileDialog::new().set_title(title).set_parent(w);
    std::thread::spawn(move || {
        if let Some(mut dir) = dialog.pick_folder() {
            // Its own folder inside the chosen one, unless that already is one.
            if !dir.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("voidcalc")) {
                dir.push("voidcalc");
            }
            let _ = proxy.send_event(Reply::Folder(dir));
        }
    });
}
#[cfg(not(windows))]
fn choose_folder(_: &Window, _: &str, _: EventLoopProxy<Reply>) {}

/// Show the download page in the user's browser.
fn open_download() {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        Command::new("xdg-open")
    };
    let _ = c.arg(LATEST_PAGE).spawn();
}

/// The index into `LANGS` of the language the system is shown in.
#[cfg(windows)]
fn system_language() -> usize {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: the function takes nothing and returns a number.
    let id = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    LANGS.iter().position(|l| l.2 == id).unwrap_or(0)
}
#[cfg(not(windows))]
fn system_language() -> usize {
    let tag = std::env::var("LANG").unwrap_or_default();
    LANGS.iter().position(|l| tag.starts_with(l.0)).unwrap_or(0)
}

/// Windows draws no frame around this window; keep its shadow and round corners.
fn frameless(a: WindowAttributes) -> WindowAttributes {
    #[cfg(windows)]
    let a = {
        use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
        a.with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round)
    };
    a.with_decorations(false)
}

impl Win {
    /// Leave if the window was closed. Call from an event: `about_to_wait` would sleep once more.
    fn leave(&mut self, el: &ActiveEventLoop) {
        if !self.quit {
            return;
        }
        match &self.app.setup {
            None => write("state.txt", &self.app.save()),
            #[cfg(windows)]
            Some(s) if s.removing => install::delete_self_later(),
            Some(_) => {}
        }
        el.exit();
    }
    fn redraw(&self) {
        if let Some(v) = &self.view {
            v.window.request_redraw();
        }
    }
    /// Show the cursor right after input, then resume blinking.
    fn wake(&mut self) {
        self.blink = true;
        self.next_blink = Instant::now() + BLINK;
        self.rest = Instant::now() + REST;
        self.effects();
        self.redraw();
    }
    fn blinking(&self) -> bool {
        self.app.editing() && (!self.blink || Instant::now() < self.rest)
    }
    fn effects(&mut self) {
        let Some(v) = &self.view else { return };
        for e in std::mem::take(&mut self.app.effects) {
            match e {
                Effect::Fetch => {
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let _ = proxy.send_event(Reply::Rates(rates()));
                    });
                }
                Effect::Check => {
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let latest = download(LATEST_API).and_then(|s| update::parse(&s));
                        let _ = proxy.send_event(Reply::Latest(latest));
                    });
                }
                Effect::OpenDownload => open_download(),
                Effect::Install(version) => {
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let report = |u| {
                            let _ = proxy.send_event(Reply::Update(u));
                        };
                        if install_update(&version, &report).is_none() {
                            report(Update::DownloadFailed(version));
                        }
                    });
                }
                Effect::Setup(what) => {
                    let Some(s) = self.app.setup.clone() else { continue };
                    let proxy = self.proxy.clone();
                    match what {
                        Do::Start => {
                            std::thread::spawn(move || {
                                work(&s, &|e| {
                                    let _ = proxy.send_event(Reply::Setup(e));
                                });
                            });
                        }
                        Do::Folder => choose_folder(&v.window, lang::t("Install voidcalc in"), proxy),
                        Do::Launch => {
                            #[cfg(windows)]
                            install::launch(std::path::Path::new(&s.root));
                            self.quit = true;
                        }
                        Do::Desktop | Do::Purge => {}
                    }
                }
                Effect::Min => v.window.set_minimized(true),
                Effect::Max => v.window.set_maximized(!v.window.is_maximized()),
                Effect::Close => self.quit = true,
                Effect::Pin(on) => {
                    v.window.set_window_level(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
                }
                Effect::Look => {
                    v.window.set_theme(match self.app.look {
                        1 => Some(Theme::Dark),
                        2 => Some(Theme::Light),
                        _ => None,
                    });
                    if self.app.look == 0 {
                        self.app.system_dark = v.window.theme() != Some(Theme::Light);
                    }
                }
            }
        }
    }
    fn paint(&mut self) {
        let Some(v) = &mut self.view else { return };
        let size = v.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        let k = v.window.scale_factor() as f32;
        self.app.maximized = v.window.is_maximized();
        let Some(px) = self.app.paint(self.blink, w.get(), h.get(), k) else { return };
        if v.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = v.surface.buffer_mut() else { return };
        for (out, p) in buf.iter_mut().zip(px.pixels()) {
            *out = (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32;
        }
        v.window.pre_present_notify();
        let _ = buf.present();
        // Things may have moved under a resting pointer.
        self.hover();
    }
    /// The window edge under the pointer.
    fn border(&self) -> Option<ResizeDirection> {
        use ResizeDirection::*;
        let w = &self.view.as_ref()?.window;
        if !self.inside || self.drag || w.is_maximized() {
            return None;
        }
        let (size, m) = (w.inner_size(), 5.0 * w.scale_factor());
        let (x, y) = (self.mouse.x, self.mouse.y);
        let (right, bottom) = (x >= size.width as f64 - m, y >= size.height as f64 - m);
        Some(match (x < m, right, y < m, bottom) {
            (true, _, true, _) => NorthWest,
            (_, true, true, _) => NorthEast,
            (true, _, _, true) => SouthWest,
            (_, true, _, true) => SouthEast,
            (true, ..) => West,
            (_, true, ..) => East,
            (_, _, true, _) => North,
            (_, _, _, true) => South,
            _ => return None,
        })
    }
    fn hover(&mut self) {
        let edge = self.border();
        if edge != self.edge {
            self.edge = edge;
            // Set the cursor again below once the edge is left.
            self.app.hover = Act::None;
            if let Some(v) = &self.view {
                v.window.set_cursor(edge.map_or(CursorIcon::Default, CursorIcon::from));
            }
            self.redraw();
        }
        let hit = match self.inside && edge.is_none() {
            true => self.app.hit(self.mouse.x as f32, self.mouse.y as f32),
            false => Act::None,
        };
        if hit != self.app.hover {
            self.app.hover = hit;
            if let Some(v) = &self.view {
                v.window.set_cursor(match hit {
                    Act::None | Act::Away | Act::Caption | Act::Min | Act::Max | Act::Close => CursorIcon::Default,
                    Act::Plot => CursorIcon::Crosshair,
                    _ => CursorIcon::Pointer,
                });
            }
            self.redraw();
        }
    }
    fn moved(&mut self, to: PhysicalPosition<f64>) {
        let (dx, dy) = (to.x - self.mouse.x, to.y - self.mouse.y);
        self.mouse = to;
        if self.drag {
            self.app.drag(dx as f32, dy as f32);
            self.redraw();
        }
        self.hover();
        if self.app.trace(to.x as f32, to.y as f32) {
            self.redraw();
        }
    }
    fn press(&mut self) {
        self.release = None;
        let Some(v) = &self.view else { return };
        if let Some(d) = self.edge {
            let _ = v.window.drag_resize_window(d);
            return;
        }
        let act = self.app.hit(self.mouse.x as f32, self.mouse.y as f32);
        match act {
            Act::Caption => {
                if self.caption.take().is_some_and(|t| t.elapsed() < DOUBLE) {
                    self.app.click(Act::Max);
                    self.wake();
                } else {
                    self.caption = Some(Instant::now());
                    let _ = v.window.drag_window();
                }
                return;
            }
            // Like every window button, these act when the button is let go.
            Act::Min | Act::Max | Act::Close => {
                self.app.down = act;
                return;
            }
            _ => {}
        }
        self.drag = act == Act::Plot;
        self.app.click(act);
        self.wake();
    }
    fn lift(&mut self) {
        self.drag = false;
        let act = std::mem::replace(&mut self.app.down, Act::None);
        if matches!(act, Act::Min | Act::Max | Act::Close)
            && self.app.hit(self.mouse.x as f32, self.mouse.y as f32) == act
        {
            self.app.click(act);
            self.app.down = Act::None;
        }
        self.wake();
    }
    /// A tap clicks when the finger lifts; moving it scrolls a list or drags the plot.
    fn finger(&mut self, t: Touch) {
        let slop = 8.0 * self.view.as_ref().map_or(1.0, |v| v.window.scale_factor());
        match (t.phase, self.touch) {
            (TouchPhase::Started, None) => {
                self.touch = Some((t.id, 0.0));
                self.mouse = t.location;
                self.drag = self.app.hit(t.location.x as f32, t.location.y as f32) == Act::Plot;
            }
            (TouchPhase::Moved, Some((id, far))) if id == t.id => {
                let dy = t.location.y - self.mouse.y;
                let far = far + dy.abs() + (t.location.x - self.mouse.x).abs();
                self.touch = Some((id, far));
                if far > slop && !self.drag {
                    self.app.scroll_by(dy as f32);
                    self.redraw();
                }
                self.moved(t.location);
            }
            (TouchPhase::Ended, Some((id, far))) if id == t.id => {
                self.touch = None;
                if far <= slop {
                    self.press();
                }
                self.lift();
            }
            (TouchPhase::Cancelled, Some((id, _))) if id == t.id => {
                self.touch = None;
                self.lift();
            }
            _ => {}
        }
    }
    fn copy(&mut self) {
        if let (Some(t), Some(c)) = (self.app.copy_text(), &mut self.clipboard) {
            let _ = c.set_text(t);
        }
    }
    fn paste(&mut self) {
        if let Some(t) = self.clipboard.as_mut().and_then(|c| c.get_text().ok()) {
            self.app.paste(&t);
        }
    }
    fn key(&mut self, key: &K) {
        let (ctrl, alt) = (self.mods.control_key() || self.mods.super_key(), self.mods.alt_key());
        match key {
            // AltGr reports Ctrl+Alt and must still type characters.
            K::Character(s) if ctrl && !alt => match s.to_lowercase().as_str() {
                "c" => self.copy(),
                "v" => self.paste(),
                s => s.chars().for_each(|c| self.app.ctrl(c)),
            },
            K::Character(s) if alt && !ctrl => s.chars().for_each(|c| self.app.alt(c)),
            K::Character(s) => s.chars().for_each(|c| self.app.typed(c)),
            K::Named(NamedKey::Space) => self.app.typed(' '),
            K::Named(n) => {
                let n = match n {
                    NamedKey::Enter => Nav::Enter,
                    NamedKey::Backspace => Nav::Back,
                    NamedKey::Escape => Nav::Escape,
                    NamedKey::Delete => Nav::Delete,
                    NamedKey::ArrowLeft => Nav::Left,
                    NamedKey::ArrowRight => Nav::Right,
                    NamedKey::ArrowUp => Nav::Up,
                    NamedKey::ArrowDown => Nav::Down,
                    NamedKey::Tab if !alt => Nav::Tab,
                    NamedKey::Home => Nav::Home,
                    NamedKey::End => Nav::End,
                    NamedKey::F3 => Nav::F(3),
                    NamedKey::F4 if !alt => Nav::F(4),
                    NamedKey::F5 => Nav::F(5),
                    NamedKey::F6 => Nav::F(6),
                    NamedKey::F7 => Nav::F(7),
                    NamedKey::F8 => Nav::F(8),
                    NamedKey::F9 => Nav::F(9),
                    _ => return,
                };
                self.app.nav(n, self.mods.shift_key());
            }
            _ => return,
        }
        if self.app.down != Act::None {
            self.release = Some(Instant::now() + FLASH);
        }
        self.wake();
    }
}

impl ApplicationHandler<Reply> for Win {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        // Leave room for the taskbar and title bar on small screens.
        let monitor = el.primary_monitor().or_else(|| el.available_monitors().next());
        let room = monitor.map_or(800.0, |m| m.size().height as f64 / m.scale_factor()) - 110.0;
        let art = app_icon(64);
        let theme = match self.app.look {
            1 => Some(Theme::Dark),
            2 => Some(Theme::Light),
            _ => None,
        };
        let (title, start, min) = match &self.app.setup {
            Some(s) if s.removing => ("Remove voidcalc", setup::SIZE, setup::SIZE),
            Some(_) => ("voidcalc setup", setup::SIZE, setup::SIZE),
            None => ("voidcalc", START, MIN),
        };
        let level = if self.app.pinned && self.app.setup.is_none() { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
        let attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(start.0 as f64, (start.1 as f64).min(room.max(min.1 as f64))))
            .with_min_inner_size(LogicalSize::new(min.0 as f64, min.1 as f64))
            .with_theme(theme)
            .with_window_level(level)
            .with_window_icon(Icon::from_rgba(art.data().to_vec(), 64, 64).ok())
            .with_visible(false);
        let window = match el.create_window(frameless(attrs)) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                eprintln!("voidcalc: cannot open a window: {e}");
                return el.exit();
            }
        };
        self.app.system_dark = window.theme() != Some(Theme::Light);
        let surface = softbuffer::Context::new(el.owned_display_handle())
            .and_then(|c| softbuffer::Surface::new(&c, window.clone()));
        match surface {
            Ok(surface) => self.view = Some(View { window: window.clone(), surface }),
            Err(e) => {
                eprintln!("voidcalc: cannot draw to the window: {e}");
                return el.exit();
            }
        }
        self.effects();
        // Paint before showing, so the window never appears empty.
        self.paint();
        window.set_visible(true);
        window.focus_window();
    }

    fn user_event(&mut self, el: &ActiveEventLoop, reply: Reply) {
        match reply {
            Reply::Rates(r) => self.app.fetched(r),
            Reply::Latest(v) => self.app.checked(v),
            Reply::Update(u) => self.app.update = u,
            Reply::Setup(e) => {
                if let Some(s) = &mut self.app.setup {
                    s.hear(e);
                    if s.auto && s.phase == Phase::Done {
                        self.app.click(Act::Setup(Do::Launch));
                        self.effects();
                    }
                }
            }
            Reply::Folder(dir) => {
                if let Some(s) = &mut self.app.setup {
                    s.root = dir.display().to_string();
                }
            }
        }
        self.leave(el);
        self.redraw();
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if !matches!(cause, StartCause::ResumeTimeReached { .. }) {
            return;
        }
        let now = Instant::now();
        if self.release.is_some_and(|t| now >= t) {
            self.release = None;
            self.app.down = Act::None;
            self.redraw();
        }
        if self.blinking() && now >= self.next_blink {
            // Come to rest with the cursor visible.
            self.blink = !self.blink || now >= self.rest;
            self.next_blink = now + BLINK;
            self.redraw();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Sleep completely unless a cursor blinks or a key has to pop up.
        let blink = self.blinking().then_some(self.next_blink);
        el.set_control_flow(match [blink, self.release].into_iter().flatten().min() {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => {
                self.app.click(Act::Close);
                self.effects();
            }
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::ThemeChanged(t) => {
                if self.app.look == 0 {
                    self.app.system_dark = t == Theme::Dark;
                }
                self.redraw();
            }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                self.inside = true;
                self.moved(position);
            }
            WindowEvent::CursorLeft { .. } => {
                // Keep the position: coming back to the same spot sends no new one.
                self.inside = false;
                self.app.hover = Act::None;
                self.app.graph.trace = None;
                self.redraw();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if state == ElementState::Pressed {
                    self.press();
                } else {
                    self.lift();
                }
            }
            WindowEvent::Touch(t) => self.finger(t),
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                self.app.wheel(self.mouse.x as f32, self.mouse.y as f32, lines);
                self.redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(&event.logical_key);
            }
            _ => {}
        }
        self.leave(el);
    }
}

/// What the arguments and the file itself ask for, or `None` when there is nothing left to do.
#[cfg(windows)]
fn begin() -> Option<Option<Setup>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_setup = std::env::current_exe().ok().and_then(|exe| install::app_len(&exe)).is_some();
    let earlier = install::installed().is_some();
    let new = |removing, root: Option<PathBuf>| Setup {
        removing,
        update: !removing && earlier,
        auto: !removing && earlier && args.iter().any(|a| a == "--update"),
        // An update keeps what was chosen before.
        desktop: !earlier || install::has_desktop_shortcut(),
        purge: false,
        root: root.map(|r| r.display().to_string()).unwrap_or_default(),
        phase: Phase::Ready,
    };
    match install::mode(&args, is_setup) {
        Mode::Quiet => install::run_quiet(),
        Mode::Install => Some(Some(new(false, install::default_root()))),
        Mode::Uninstall(root) => {
            let root = root.or_else(install::installed);
            if root.as_deref().is_some_and(install::hop_out_of) {
                return None;
            }
            Some(Some(new(true, root)))
        }
        Mode::App => {
            // What an earlier update left behind.
            let _ = std::fs::remove_dir_all(install::update_folder());
            Some(None)
        }
    }
}
#[cfg(not(windows))]
fn begin() -> Option<Option<Setup>> {
    Some(None)
}

fn main() {
    let Some(setup) = begin() else { return };
    let mut app = App::new();
    if let Some(r) = read("rates.json").and_then(|s| Rates::parse(&s)) {
        app.set_rates(r);
    }
    if let Some(s) = read("state.txt") {
        app.load(&s);
    }
    app.system_lang = system_language();
    app.setup = setup;
    if app.setup.as_ref().is_some_and(|s| s.auto) {
        app.click(Act::Setup(Do::Start));
    } else if app.setup.is_none() {
        #[cfg(windows)]
        if install::is_installed_copy() {
            app.can_install = true;
            install::identify();
        }
        app.start();
    }
    let run = EventLoop::with_user_event().build().and_then(|el| {
        let mut win = Win {
            app,
            view: None,
            proxy: el.create_proxy(),
            mouse: PhysicalPosition::new(-1.0, -1.0),
            inside: false,
            touch: None,
            drag: false,
            mods: ModifiersState::empty(),
            blink: true,
            next_blink: Instant::now() + BLINK,
            rest: Instant::now() + REST,
            release: None,
            clipboard: arboard::Clipboard::new().ok(),
            caption: None,
            edge: None,
            quit: false,
        };
        el.run_app(&mut win)
    });
    if let Err(e) = run {
        eprintln!("voidcalc: {e}");
        std::process::exit(1);
    }
}
