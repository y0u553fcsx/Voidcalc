//! The settings page: sections on the left in wide windows and as tabs in narrow ones.

use crate::app::*;
use crate::art::*;
use crate::lang::{self, t, tf, LANGS};
use crate::num::Digits;
use crate::paint::{Look, Painter};
use crate::themes::THEMES;
use crate::update::{Update, VERSION};

/// Name, icon, subtitle and extra words that find it in the search.
pub const TABS: [(&str, &str, &str, &str); 4] = [
    ("Appearance", "palette", "Choose the color theme and whether it is light or dark", "language mode accent colour system"),
    ("Calculator", "standard", "Angles, number format, entry and data", "angle degrees radians decimal comma fraction complex frequency clear memory history top pin"),
    ("Shortcuts", "keyboard", "Every keyboard shortcut", "keys keyboard hotkeys"),
    ("About", "info", "Version, updates and credits", "github license rust fonts"),
];
const NAV: f32 = 206.0;

/// Whether a section matches the search.
pub fn found(i: usize, search: &str) -> bool {
    let (name, _, about, words) = TABS[i];
    let mut all = format!("{name} {} {} {words}", t(name), t(about)).to_lowercase();
    if i == 0 {
        all += &THEMES.iter().map(|t| t.name.to_lowercase()).collect::<String>();
    }
    search.to_lowercase().split_whitespace().all(|w| all.contains(w))
}

/// The control at the end of a setting.
pub(crate) enum Ctl<'a> {
    Choice(Vec<(&'a str, Act)>, usize),
    Switch(Act, bool),
    Button(&'a str, Act, Look),
    Accents,
}
type Row<'a> = (&'a str, &'a str, Ctl<'a>);

const SHORTCUTS: [(&str, &[&str]); 25] = [
    ("Equals", &["Enter"]),
    ("Decimal result", &["Shift", "Enter"]),
    ("Exact or decimal", &["Tab"]),
    ("Clear", &["Esc"]),
    ("Clear entry", &["Del"]),
    ("Change sign", &["F9"]),
    ("sin, cos, tan", &["S", "C", "T"]),
    ("Square root", &["R"]),
    ("Square", &["Q"]),
    ("Fraction", &["F"]),
    ("π", &["P"]),
    ("Angle unit", &["F3", "F4", "F5"]),
    ("HEX, DEC, OCT, BIN", &["F5", "–", "F8"]),
    ("Calculator pages", &["Alt", "1", "–", "5"]),
    ("History", &["Ctrl", "H"]),
    ("Save to memory", &["Ctrl", "M"]),
    ("Add to memory", &["Ctrl", "P"]),
    ("Subtract from memory", &["Ctrl", "Q"]),
    ("Recall memory", &["Ctrl", "R"]),
    ("Clear memory", &["Ctrl", "L"]),
    ("Copy", &["Ctrl", "C"]),
    ("Paste", &["Ctrl", "V"]),
    ("Always on top", &["Ctrl", "T"]),
    ("Settings", &["Ctrl", ","]),
    ("Back to app", &["Esc"]),
];

impl Painter<'_, '_> {
    pub(crate) fn settings(&mut self, r: Rect) {
        let app = self.app;
        let th = self.a.th;
        self.nav = r.w >= 660.0;
        let tab = app.tab;
        let mut body = if self.nav {
            let total = (r.w - 40.0).min(NAV + 40.0 + 680.0);
            let x = r.x + (r.w - total) / 2.0;
            self.sections(rect(x, r.y + 26.0, NAV, r.h - 26.0));
            rect(x + NAV + 40.0, r.y, total - NAV - 40.0, r.h)
        } else {
            let items: Vec<_> = TABS.iter().enumerate().map(|(i, s)| (t(s.0), Act::Tab(i))).collect();
            self.segments(rect(r.x, r.y, r.w, 32.0), &items, tab);
            rect(r.x + 2.0, r.y + 38.0, r.w - 2.0, r.h - 38.0)
        };
        let at = self.scroll[3].at;
        let nav = self.nav;
        let mut end = 0.0;
        self.inside(body, |p| {
            body.w -= 10.0;
            let mut y = body.y - at + if nav { 28.0 } else { 10.0 };
            if nav && tab != 3 {
                p.a.text(true, t(TABS[tab].0), 15.5, body.x, y + 14.0, th.text);
                p.a.fit(false, t(TABS[tab].2), 13.0, body.x, y + 35.0, body.w, th.dim);
                y += 58.0;
            }
            end = match tab {
                0 => p.appearance(body, y),
                1 => p.calculation(body, y),
                2 => p.shortcuts(body, y),
                _ => p.about(body, y),
            };
        });
        let r = rect(body.x, body.y, body.w + 10.0, body.h);
        self.thumb(r, 3, end + at - body.y + if nav { 40.0 } else { 8.0 });
    }

    fn sections(&mut self, r: Rect) {
        let app = self.app;
        let th = self.a.th;
        let line = |i: f32| rect(r.x, r.y + i, r.w, 30.0);
        let b = line(0.0);
        let c = self.button(b, Act::Back, Look::Flat, true);
        self.a.icon("arrow", b.x + 15.0, b.mid().1, 13.0, th.dim);
        self.a.fit(false, t("Back to app"), 13.0, b.x + 32.0, b.mid().1 + 4.6, b.w - 38.0, c);
        let b = line(48.0);
        self.a.icon("search", b.x + 15.0, b.mid().1, 13.0, th.faint);
        let y = b.mid().1 + 4.6;
        if app.search.is_empty() {
            self.a.fit(false, t("Search"), 13.0, b.x + 32.0, y, b.w - 38.0, th.faint);
        } else {
            let end = self.a.text(false, &app.search, 13.0, b.x + 32.0, y, th.text);
            self.a.fill(rect(end + 1.5, b.y + 8.0, 1.4, 14.0), 0.7, th.accent, 1.0);
        }
        let mut y = 90.0;
        for (i, s) in TABS.iter().enumerate() {
            if !found(i, &app.search) {
                continue;
            }
            let b = line(y);
            let on = app.tab == i;
            let c = self.button(b, Act::Tab(i), Look::Flat, true);
            if on {
                self.a.fill(b, 6.0, th.text, 0.09);
            }
            self.a.icon(s.1, b.x + 15.0, b.mid().1, 14.0, if on { c } else { th.dim });
            self.a.fit(false, t(s.0), 13.0, b.x + 32.0, b.mid().1 + 4.6, b.w - 38.0, c);
            y += if i == 1 { 46.0 } else { 32.0 };
        }
        if y == 90.0 {
            self.a.fit(false, t("No settings match"), 12.0, r.x + 8.0, r.y + 108.0, r.w - 12.0, th.faint);
        }
    }

    fn heading(&mut self, s: &str, about: &str, r: Rect, y: f32) -> f32 {
        let th = self.a.th;
        self.a.text(true, s, 13.0, r.x, y + 12.0, th.text);
        if about.is_empty() {
            return y + 24.0;
        }
        self.a.fit(false, about, 12.0, r.x, y + 30.0, r.w, th.faint);
        y + 42.0
    }

    /// A card of settings separated by hairlines. Controls that do not fit go underneath.
    pub(crate) fn group(&mut self, r: Rect, y: f32, rows: Vec<Row>) -> f32 {
        const PAD: f32 = 16.0;
        let th = self.a.th;
        let inner = r.w - 2.0 * PAD;
        let lines: Vec<_> = rows
            .iter()
            .map(|(_, about, ctl)| {
                let w = |s: &str| self.a.t.width(false, s, 12.5);
                let cw = match ctl {
                    Ctl::Choice(v, _) => {
                        let widest = v.iter().map(|x| w(x.0)).fold(0.0, f32::max);
                        (widest + 22.0).max(40.0) * v.len() as f32
                    }
                    Ctl::Switch(..) => 30.0,
                    Ctl::Button(s, ..) => w(s) + 28.0,
                    Ctl::Accents => 30.0 * ACCENTS.len() as f32,
                };
                let below = !matches!(ctl, Ctl::Switch(..)) && inner - cw - 20.0 < 190.0;
                let text = if below { inner } else { inner - cw - 20.0 };
                let about = self.a.t.wrap(about, 12.0, text);
                let h = 46.0 + 16.0 * about.len() as f32 + if below { 40.0 } else { 0.0 };
                (cw, below, about, h)
            })
            .collect();
        let card = rect(r.x, y, r.w, lines.iter().map(|l| l.3).sum());
        self.a.fill(card, 10.0, th.text, 0.03);
        self.a.frame(card.inset(0.5), 10.0, th.line, 1.0, 1.0);
        let mut y = y;
        for (i, ((title, _, ctl), (cw, below, about, h))) in rows.iter().zip(lines).enumerate() {
            if i > 0 {
                self.a.fill(rect(r.x + PAD, y, inner, 1.0), 0.0, th.line, 0.8);
            }
            self.a.text(true, title, 13.0, r.x + PAD, y + 26.0, th.text);
            for (j, s) in about.iter().enumerate() {
                self.a.text(false, s, 12.0, r.x + PAD, y + 44.0 + 16.0 * j as f32, th.dim);
            }
            let b = if below {
                rect(r.x + PAD, y + h - 46.0, inner, 32.0)
            } else {
                rect(r.x + r.w - PAD - cw, y + h / 2.0 - 16.0, cw, 32.0)
            };
            match ctl {
                Ctl::Choice(v, sel) => self.segments(b, v, *sel),
                Ctl::Switch(act, on) => self.switch(b, *act, *on),
                Ctl::Button(s, act, look) => {
                    let b = rect(b.x, b.y, cw, b.h);
                    let c = self.button(b, *act, *look, true);
                    self.a.center(false, s, 12.5, b, c);
                }
                Ctl::Accents => self.accents(b),
            }
            y += h;
        }
        y + 26.0
    }
    fn switch(&mut self, b: Rect, act: Act, on: bool) {
        let th = self.a.th;
        let s = rect(b.x + b.w - 30.0, b.mid().1 - 9.0, 30.0, 18.0);
        self.hit(rect(s.x - 8.0, s.y - 8.0, 46.0, 34.0), act);
        let (c, a) = if on { (th.accent, 1.0) } else { (th.text, 0.16) };
        self.a.fill(s, 5.0, c, a);
        if self.app.hover == act {
            self.a.fill(s, 5.0, th.text, 0.1);
        }
        let x = s.x + if on { 15.0 } else { 3.0 };
        self.a.fill(rect(x, s.y + 3.0, 12.0, 12.0), 3.5, [255; 3], 1.0);
    }
    fn accents(&mut self, b: Rect) {
        let app = self.app;
        for i in 0..ACCENTS.len() {
            let q = rect(b.x + 30.0 * i as f32, b.y + 1.0, 30.0, 30.0);
            self.button(q, Act::Set(Opt::Accent, i as u8), Look::Flat, true);
            let own = Theme::new(app.theme, self.a.th.dark, i);
            let (cx, cy) = q.mid();
            self.a.dot(cx, cy, 9.0, own.accent);
            if app.accent == i {
                self.a.icon("check", cx, cy, 11.0, own.on_accent);
            }
        }
    }

    fn appearance(&mut self, r: Rect, mut y: f32) -> f32 {
        let app = self.app;
        let th = self.a.th;
        y = self.heading(t("Language"), "", r, y);
        let cols = ((r.w / 150.0) as usize).clamp(2, 4);
        let w = (r.w + 8.0) / cols as f32;
        let names = [t("Same as Windows")].into_iter().chain(LANGS.iter().map(|l| l.1));
        for (i, s) in names.enumerate() {
            let b = rect(r.x + w * (i % cols) as f32, y + 44.0 * (i / cols) as f32, w - 8.0, 36.0);
            let on = app.lang as usize == i;
            let c = self.button(b, Act::Set(Opt::Lang, i as u8), Look::Flat, true);
            self.a.fill(b, 8.0, th.text, if on { 0.1 } else { 0.03 });
            self.a.frame(b.inset(0.5), 8.0, th.text, if on { 0.28 } else { 0.09 }, 1.0);
            self.a.fit(false, s, 13.0, b.x + 12.0, b.mid().1 + 4.6, b.w - 18.0, c);
        }
        y += 44.0 * (LANGS.len() + 1).div_ceil(cols) as f32 + 18.0;

        y = self.heading(t("Color scheme"), "", r, y);
        let set = Act::Set;
        let look = [0, 2, 1][app.look.min(2) as usize];
        y = self.group(r, y, vec![
            (
                t("Mode"),
                t("Follow Windows, or always light or dark"),
                Ctl::Choice(vec![(t("System"), set(Opt::Look, 0)), (t("Light"), set(Opt::Look, 2)), (t("Dark"), set(Opt::Look, 1))], look),
            ),
            (t("Accent color"), t("The theme's own color, or one of these"), Ctl::Accents),
        ]);

        let about = tf("{n} themes from OpenCode, each light and dark", &[("n", &THEMES.len().to_string())]);
        y = self.heading(t("Theme"), &format!("{} · {about}", THEMES[app.theme].name), r, y);
        let cols = (((r.w + 12.0) / 162.0) as usize).max(2);
        let w = (r.w + 12.0) / cols as f32;
        for i in 0..THEMES.len() {
            let b = rect(r.x + w * (i % cols) as f32, y + 116.0 * (i / cols) as f32, w - 12.0, 104.0);
            if b.y < r.y + r.h && b.y + b.h > r.y {
                self.card(i, b);
            }
        }
        y + 116.0 * THEMES.len().div_ceil(cols) as f32
    }
    /// A theme as a small picture of its page.
    fn card(&mut self, i: usize, b: Rect) {
        let th = self.a.th;
        let on = self.app.theme == i;
        let own = Theme::new(i, th.dark, 0);
        let def = if th.dark { &THEMES[i].dark } else { &THEMES[i].light };
        self.button(b, Act::Set(Opt::Theme, i as u8), Look::Flat, true);
        self.a.fill(b, 10.0, th.text, if on { 0.06 } else { 0.025 });
        let q = rect(b.x + 8.0, b.y + 8.0, b.w - 16.0, 66.0);
        self.a.fill(q, 6.0, own.back, 1.0);
        self.a.frame(q.inset(0.5), 6.0, th.text, 0.1, 1.0);
        let p = rect(q.x + 9.0, q.y + 9.0, q.w - 18.0, q.h - 9.0);
        self.a.fill(p, 4.0, own.panel, 1.0);
        self.a.frame(p.inset(0.5), 4.0, own.text, 0.16, 1.0);
        self.a.fill(rect(p.x + 8.0, p.y + 9.0, 22.0, 5.0), 2.5, own.accent, 1.0);
        self.a.fill(rect(p.x + 8.0, p.y + 21.0, p.w * 0.62, 3.5), 1.7, own.text, 1.0);
        self.a.fill(rect(p.x + 8.0, p.y + 30.0, p.w * 0.44, 3.5), 1.7, own.dim, 1.0);
        for (j, c) in def[6..].iter().enumerate() {
            self.a.dot(p.x + 11.5 + 11.0 * j as f32, p.y + 44.0, 3.5, hex(*c));
        }
        let name = rect(b.x + 4.0, b.y + 76.0, b.w - 8.0, 24.0);
        let size = 12.0 * (name.w / self.a.t.width(false, THEMES[i].name, 12.0)).min(1.0);
        self.a.center(false, THEMES[i].name, size, name, if on { th.text } else { th.dim });
        if on {
            self.a.frame(b.inset(0.75), 10.0, th.accent, 1.0, 1.5);
            let (x, y) = (b.x + b.w - 12.0, b.y + 12.0);
            self.a.dot(x, y, 9.0, th.accent);
            self.a.icon("check", x, y, 11.0, th.on_accent);
        } else {
            self.a.frame(b.inset(0.5), 10.0, th.line, 0.9, 1.0);
        }
    }

    fn calculation(&mut self, r: Rect, mut y: f32) -> f32 {
        let app = self.app;
        let s = app.calc.setup;
        let set = Act::Set;
        let clear = if app.sure { (t("Click again"), Look::Accent) } else { (t("Clear"), Look::Number) };
        y = self.heading(t("General"), "", r, y);
        y = self.group(r, y, vec![
            (t("Always on top"), t("Stay above other windows"), Ctl::Switch(set(Opt::Pin, !app.pinned as u8), app.pinned)),
            (
                t("Angle unit"),
                t("Used by sin, cos and tan"),
                Ctl::Choice(
                    vec![(t("Degrees"), set(Opt::Angle, 0)), (t("Radians"), set(Opt::Angle, 1)), (t("Gradians"), set(Opt::Angle, 2))],
                    s.angle as usize,
                ),
            ),
            (
                t("Entry"),
                t("Write fractions and roots as in a textbook, or on one line"),
                Ctl::Choice(vec![(t("Textbook"), set(Opt::Textbook, 0)), (t("One line"), set(Opt::Textbook, 1))], !s.math as usize),
            ),
        ]);
        let (format, places) = match app.sci.unwrap_or(s.digits) {
            Digits::Norm1 => (0, None),
            Digits::Norm2 => (1, None),
            Digits::Fix(n) => (2, Some(n)),
            Digits::Sci(n) => (3, Some(n)),
        };
        let mut rows = vec![(
            t("Number format"),
            t("Norm 1 uses powers of ten sooner than Norm 2"),
            Ctl::Choice(
                vec![
                    ("Norm 1", set(Opt::Format, 0)),
                    ("Norm 2", set(Opt::Format, 1)),
                    (t("Fixed"), set(Opt::Format, 2)),
                    ("× 10^{n}", set(Opt::Format, 3)),
                ],
                format,
            ),
        )];
        if let Some(n) = places {
            let names = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
            let v = (0..10).map(|i| (names[i], set(Opt::Places, i as u8))).collect();
            let (a, b) = if format == 2 { ("Decimal places", "") } else { ("Significant digits (0 is 10)", "") };
            rows.push((t(a), b, Ctl::Choice(v, n as usize)));
        }
        rows.extend([
            (
                t("Decimal mark"),
                t("A point or a comma"),
                Ctl::Choice(vec![("1.5", set(Opt::Mark, 0)), ("1,5", set(Opt::Mark, 1))], s.comma as usize),
            ),
            (
                t("Fractions"),
                t("Improper or mixed"),
                Ctl::Choice(vec![("7/3", set(Opt::Mixed, 0)), ("2 1/3", set(Opt::Mixed, 1))], s.mixed as usize),
            ),
            (
                t("Complex results"),
                t("Rectangular or polar"),
                Ctl::Choice(vec![("a+bi", set(Opt::Polar, 0)), ("r∠θ", set(Opt::Polar, 1))], s.polar as usize),
            ),
            (
                t("Frequency column"),
                t("How often each value occurs in statistics"),
                Ctl::Switch(set(Opt::Freq, !s.freq as u8), s.freq),
            ),
        ]);
        y = self.heading(t("Numbers"), "", r, y);
        y = self.group(r, y, rows);
        y = self.heading(t("Data"), "", r, y);
        self.group(r, y, vec![(
            t("Clear everything"),
            t("History, memory and calculator settings"),
            Ctl::Button(clear.0, set(Opt::Clear, 0), clear.1),
        )])
    }

    fn shortcuts(&mut self, r: Rect, y: f32) -> f32 {
        let th = self.a.th;
        let top = self.heading(t("Keyboard"), "", r, y);
        let cols = if r.w >= 560.0 { 2 } else { 1 };
        let each = SHORTCUTS.len().div_ceil(cols);
        let w = (r.w + 12.0) / cols as f32;
        for (c, items) in SHORTCUTS.chunks(each).enumerate() {
            let b = rect(r.x + w * c as f32, top, w - 12.0, 37.0 * items.len() as f32);
            self.a.fill(b, 10.0, th.text, 0.03);
            self.a.frame(b.inset(0.5), 10.0, th.line, 1.0, 1.0);
            for (i, (what, keys)) in items.iter().enumerate() {
                let l = rect(b.x + 14.0, b.y + 37.0 * i as f32, b.w - 28.0, 37.0);
                if i > 0 {
                    self.a.fill(rect(l.x, l.y, l.w, 1.0), 0.0, th.line, 0.8);
                }
                let mut x = l.x + l.w;
                // Key names keep their order in every language.
                let keys: Vec<_> = if lang::rtl() { keys.to_vec() } else { keys.iter().rev().copied().collect() };
                for k in keys {
                    let kw = if k == "–" { 14.0 } else { (self.a.t.width(false, k, 11.0) + 12.0).max(20.0) };
                    x -= kw;
                    let q = rect(x, l.mid().1 - 9.5, kw, 19.0);
                    if k != "–" {
                        self.a.fill(q, 5.0, th.number, 1.0);
                        self.a.frame(q.inset(0.5), 5.0, th.line, 1.0, 1.0);
                    }
                    self.a.center(false, k, 11.0, q, th.dim);
                    x -= 4.0;
                }
                self.a.fit(false, t(what), 13.0, l.x, l.mid().1 + 4.6, x - l.x - 4.0, th.text);
            }
        }
        top + 37.0 * each as f32 + 12.0
    }

    fn about(&mut self, r: Rect, y: f32) -> f32 {
        let app = self.app;
        let th = self.a.th;
        let mut y = y + 12.0;
        let q = 76.0;
        self.a.logo(rect(r.mid().0 - q / 2.0, y, q, q), th.text, th.accent);
        y += q + 14.0;
        let mut line = |p: &mut Self, bold: bool, s: &str, size: f32, c: Rgb| {
            for s in p.a.t.wrap(s, size, r.w - 8.0) {
                p.a.center(bold, &s, size, rect(r.x, y, r.w, size * 1.5), c);
                y += size * 1.5;
            }
            y += 5.0;
        };
        line(self, true, "voidcalc", 22.0, th.text);
        line(self, false, &tf("Version {v}", &[("v", VERSION)]), 13.0, th.dim);
        let state = match &app.update {
            Update::Unknown => String::new(),
            Update::Checking => t("Checking for updates…").into(),
            Update::Current => t("You have the latest version.").into(),
            Update::Failed => t("Couldn't check for updates. Is this PC online?").into(),
            Update::Ready(v) => tf("Version {v} is available.", &[("v", v)]),
            Update::Downloading(n) => tf("Downloading… {n}%", &[("n", &n.to_string())]),
            Update::Installing => t("Installing the update…").into(),
            Update::DownloadFailed(_) => t("Couldn't download the update.").into(),
        };
        if !state.is_empty() {
            line(self, false, &state, 13.0, th.text);
        }
        let (s, act, look) = match app.update {
            Update::DownloadFailed(_) => (t("Try again"), Act::GetUpdate, Look::Primary),
            Update::Ready(_) | Update::Downloading(_) | Update::Installing if app.can_install => {
                (t("Update now"), Act::GetUpdate, Look::Primary)
            }
            Update::Ready(_) => (t("Open the download page"), Act::GetUpdate, Look::Primary),
            _ => (t("Check for updates"), Act::CheckUpdate, Look::Number),
        };
        y += 6.0;
        let w = self.a.t.width(true, s, 13.0) + 32.0;
        let b = rect(r.mid().0 - w / 2.0, y, w, 34.0);
        let c = self.button(b, act, look, !app.updating());
        self.a.center(look == Look::Primary, s, 13.0, b, c);
        y += 58.0;
        y = self.group(r, y, vec![(
            t("Check for updates every day"),
            t("Asks GitHub for the newest version"),
            Ctl::Switch(Act::Set(Opt::Updates, !app.auto_update as u8), app.auto_update),
        )]);
        for (s, c) in [
            (t("Made with Rust"), th.dim),
            (t("Free and open source (MIT)"), th.dim),
            ("github.com/y0u553fcsx/Voidcalc", th.dim),
            (t("Themes from OpenCode, typefaces Inter and Noto Sans"), th.faint),
        ] {
            for s in self.a.t.wrap(s, 12.0, r.w - 8.0) {
                self.a.center(false, &s, 12.0, rect(r.x, y, r.w, 18.0), c);
                y += 18.0;
            }
            y += 4.0;
        }
        y
    }
}

/// Characters drawn outside `t`, for the font test.
pub fn labels() -> String {
    SHORTCUTS.iter().flat_map(|s| s.1.iter().copied().chain([s.0])).collect()
}
