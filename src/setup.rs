//! The setup and removal window, in the app's own look, theme and language.
//! What it does to the system is in `install.rs`.

use crate::app::Act;
use crate::art::*;
use crate::lang::{self, t, tf};
use crate::paint::{Look, Painter};
use crate::settings::Ctl;
use crate::update::VERSION;

/// The size of the window, which also is its smallest.
pub const SIZE: (f32, f32) = (640.0, 470.0);

#[derive(Clone, PartialEq, Debug)]
pub enum Phase {
    Ready,
    Working(&'static str, f32),
    Done,
    /// The reason, in English.
    Failed(String),
}

/// What can be clicked in the window, besides closing it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Desktop,
    Purge,
    Folder,
    /// Install, update or remove.
    Start,
    Launch,
}

/// What the work in the background reports.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Step(&'static str, f32),
    Done,
    Failed(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Setup {
    pub removing: bool,
    /// An earlier install was found.
    pub update: bool,
    /// The app's own update started this: no questions, and the app opens again after.
    pub auto: bool,
    pub desktop: bool,
    pub purge: bool,
    pub root: String,
    pub phase: Phase,
}

impl Setup {
    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Working(..))
    }
    /// Returns whether the click needs work outside the window.
    pub fn click(&mut self, what: Do) -> bool {
        match what {
            Do::Desktop => self.desktop = !self.desktop,
            Do::Purge => self.purge = !self.purge,
            Do::Start if self.busy() => {}
            Do::Start => {
                let step = if self.removing { "Removing voidcalc…" } else { "Copying voidcalc…" };
                self.phase = Phase::Working(step, 0.0);
                return true;
            }
            Do::Folder | Do::Launch => return true,
        }
        false
    }
    pub fn hear(&mut self, e: Event) {
        self.phase = match e {
            Event::Step(s, p) => Phase::Working(s, p),
            Event::Done => Phase::Done,
            Event::Failed(why) => Phase::Failed(why),
        };
    }
    /// What Enter does.
    pub fn main_act(&self) -> Act {
        match (&self.phase, self.removing) {
            (Phase::Working(..), _) => Act::None,
            // Removing takes a click.
            (Phase::Ready, true) => Act::None,
            (Phase::Done, true) => Act::Close,
            (Phase::Done, false) => Act::Setup(Do::Launch),
            _ => Act::Setup(Do::Start),
        }
    }
}

impl Painter<'_, '_> {
    pub(crate) fn setup(&mut self, s: &Setup, w: f32, h: f32) {
        const HEAD: f32 = 36.0;
        let th = self.a.th;
        // The accent shines down from the top and from behind the logo.
        let x = if lang::rtl() { w - 78.0 } else { 78.0 };
        self.a.glow(w / 2.0, -0.9 * w, 1.3 * w, th.accent, 0.4);
        self.a.glow(x, 104.0, 150.0, th.accent, 0.24);
        self.hit(rect(0.0, 0.0, w, HEAD), Act::Caption);
        let x = self.captions(w);
        let v = format!("v{VERSION}");
        self.a.right(false, &v, 11.5, x - 10.0, 22.4, th.faint);
        self.a.logo(rect(16.0, 10.0, 16.0, 16.0), th.dim, th.dim);
        let at = self.a.text(false, "voidcalc", 13.0, 40.0, 22.6, th.faint) + 7.0;
        let at = self.a.text(false, "/", 13.0, at, 22.6, th.faint) + 7.0;
        self.a.text(true, t(if s.removing { "Remove" } else { "Setup" }), 13.0, at, 22.6, th.text);
        let r = rect(0.0, HEAD, w, h - HEAD);
        self.mirrored(r, |p| p.setup_page(s, rect(40.0, 66.0, w - 80.0, h - 66.0 - 28.0)));
    }

    fn setup_page(&mut self, s: &Setup, r: Rect) {
        let th = self.a.th;
        let version = tf("Version {v}", &[("v", VERSION)]).replace(' ', "\u{a0}");
        let about = format!("{} · {version}", t("A modern calculator, from simple to scientific."));
        let (title, about) = match (&s.phase, s.removing) {
            (Phase::Ready, false) if s.update => ("Update voidcalc", about),
            (Phase::Ready, false) => ("Install voidcalc", about),
            (Phase::Ready, true) => ("Remove voidcalc?", t("This removes voidcalc and its shortcuts.").into()),
            (Phase::Working(..), true) => ("Removing voidcalc…", t("This takes a few seconds.").into()),
            (Phase::Working(..), false) => (
                if s.update { "Updating voidcalc…" } else { "Installing voidcalc…" },
                t("This takes a few seconds.").into(),
            ),
            (Phase::Done, false) => ("voidcalc is ready", t("Find it in the Start menu, or open it now.").into()),
            (Phase::Done, true) => ("voidcalc was removed", t("Thanks for trying it.").into()),
            (Phase::Failed(why), removing) => (
                if removing { "voidcalc couldn't be removed" } else { "Setup couldn't finish" },
                lang::find(why).to_string(),
            ),
        };
        self.a.logo(rect(r.x, r.y, 76.0, 76.0), th.text, th.accent);
        if s.phase == Phase::Done {
            let (x, y) = (r.x + 68.0, r.y + 68.0);
            self.a.dot(x, y, 16.0, th.back);
            self.a.dot(x, y, 14.0, th.accent);
            self.a.icon("check", x, y, 15.0, th.on_accent);
        }
        let x = r.x + 98.0;
        let lines = self.a.t.wrap(&about, 14.0, r.w - 98.0);
        let mut y = r.y + 41.0 - 10.0 * lines.len() as f32;
        self.a.fit(true, t(title), 22.0, x, y, r.w - 98.0, th.text);
        y += 26.0;
        for l in &lines {
            self.a.text(false, l, 14.0, x, y, th.dim);
            y += 20.0;
        }

        let y = r.y + 102.0;
        let mut buttons = vec![(t("Close"), Act::Close, false)];
        let mut note = "";
        match (&s.phase, s.removing) {
            (Phase::Ready, false) => {
                let room = r.w - 60.0 - self.a.t.width(false, t("Change…"), 12.5) - 28.0;
                let root = self.shorten(&s.root, room);
                self.group(r, y, vec![
                    (
                        t("Desktop shortcut"),
                        t("Put voidcalc on your desktop as well as in the Start menu."),
                        Ctl::Switch(Act::Setup(Do::Desktop), s.desktop),
                    ),
                    (t("Install in"), &root, Ctl::Button(t("Change…"), Act::Setup(Do::Folder), Look::Number)),
                ]);
                note = t("Installs just for you. No admin rights needed.");
                let go = t(if s.update { "Update" } else { "Install" });
                buttons = vec![(t("Cancel"), Act::Close, false), (go, Act::Setup(Do::Start), true)];
            }
            (Phase::Ready, true) => {
                self.group(r, y, vec![(
                    t("Also delete my settings"),
                    t("Your theme, language, memory and other settings."),
                    Ctl::Switch(Act::Setup(Do::Purge), s.purge),
                )]);
                buttons = vec![(t("Keep it"), Act::Close, false), (t("Remove"), Act::Setup(Do::Start), true)];
            }
            (Phase::Working(step, done), _) => {
                let b = rect(r.x, r.y + r.h * 0.62, r.w, 8.0);
                self.a.fill(b, 4.0, th.text, 0.08);
                self.a.fill(rect(b.x, b.y, (b.w * done.clamp(0.0, 1.0)).max(8.0), b.h), 4.0, th.accent, 1.0);
                self.a.text(false, t(step), 13.0, b.x, b.y + 30.0, th.dim);
                let percent = format!("{:.0}%", done * 100.0);
                self.a.right(false, &percent, 13.0, b.x + b.w, b.y + 30.0, th.faint);
                buttons.clear();
            }
            (Phase::Done, false) => buttons.push((t("Open voidcalc"), Act::Setup(Do::Launch), true)),
            (Phase::Done, true) => buttons[0].2 = true,
            (Phase::Failed(_), _) => buttons.push((t("Try again"), Act::Setup(Do::Start), true)),
        }
        let mut x = r.x + r.w;
        for (label, act, main) in buttons.into_iter().rev() {
            let w = (self.a.t.width(true, label, 13.0) + 36.0).max(96.0);
            x -= w;
            let b = rect(x, r.y + r.h - 34.0, w, 34.0);
            let c = self.button(b, act, if main { Look::Primary } else { Look::Number }, true);
            self.a.center(true, label, 13.0, b, c);
            x -= 10.0;
        }
        if !note.is_empty() {
            let y = r.y + r.h - 17.0;
            self.a.dot(r.x + 3.0, y, 3.0, th.accent);
            let room = x - r.x - 20.0;
            let size = 12.5 * (room / self.a.t.width(false, note, 12.5)).clamp(0.8, 1.0);
            self.a.fit(false, note, size, r.x + 14.0, y + 4.4, room + 0.5, th.faint);
        }
    }

    /// A path with its middle left out where it is too long.
    fn shorten(&self, s: &str, room: f32) -> String {
        let fits = |s: &str| self.a.t.width(false, s, 12.0) <= room;
        let all: Vec<char> = s.chars().collect();
        let mut out = s.to_string();
        let mut cut = 1;
        while !fits(&out) && cut < all.len() {
            let head = (all.len() - cut) / 3;
            let part = |c: &[char]| c.iter().collect::<String>();
            out = part(&all[..head]) + "…" + &part(&all[head + cut..]);
            cut += 1;
        }
        out.replace(' ', "\u{a0}")
    }
}
