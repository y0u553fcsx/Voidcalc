//! Puts the pages on screen and records what can be clicked where.

use tiny_skia::Pixmap;

use crate::app::*;
use crate::art::*;
use crate::calc::*;
use crate::convert::{currency_name, CATEGORIES, TEMPERATURE};
use crate::date::{month_len, Date, MONTHS};
use crate::display::{self, Hits};
use crate::eval::format_int;
use crate::expr::{F, K, T};
use crate::graph::{self, Graph, FUNCTIONS};
use crate::num::{Angle, Digits};
use crate::tables::{conversion_label, CONSTANTS};
use crate::typeset::{row, text, var_name, Style};
use crate::update::{Update, VERSION};
use crate::view;

/// The layout never gets smaller than this; tiny windows scale it down.
pub const MIN: (f32, f32) = (320.0, 520.0);
pub const START: (f32, f32) = (376.0, 684.0);
/// Wide windows show history and memory beside the keys.
const WIDE: f32 = 620.0;
const HEAD: f32 = 44.0;

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Number,
    Function,
    Accent,
    /// No background until hovered.
    Flat,
}

struct Cap(&'static str, Act, Look);

struct Painter<'a, 'b> {
    a: Art<'b>,
    app: &'a App,
    graph: &'a mut Graph,
    hits: Hits,
    scroll: [Scroll; 4],
    plot: Rect,
    blink: bool,
}

const fn num(d: u8) -> Act {
    Act::T(T::Digit(d))
}
fn f(x: F) -> Act {
    Act::T(T::Fn(x))
}

impl App {
    /// Draw at `w` × `h` pixels, `scale` pixels per unit.
    pub fn paint(&mut self, blink: bool, w: u32, h: u32, scale: f32) -> Option<Pixmap> {
        let mut px = Pixmap::new(w, h)?;
        let k = scale.min(w as f32 / MIN.0).min(h as f32 / MIN.1).max(0.01);
        let th = self.theme();
        let mut t = self.t.take().unwrap_or_default();
        let mut graph = std::mem::take(&mut self.graph);
        let mut p = Painter {
            a: Art::new(&mut px, &mut t, th, k),
            app: self,
            graph: &mut graph,
            hits: vec![],
            scroll: self.scroll,
            plot: Rect::default(),
            blink,
        };
        p.window(w as f32 / k, h as f32 / k);
        let (hits, scroll, plot) = (p.hits, p.scroll, p.plot);
        (self.hits, self.scroll, self.plot, self.k) = (hits, scroll, plot, k);
        self.graph = graph;
        self.t = Some(t);
        Some(px)
    }
}

impl Painter<'_, '_> {
    fn window(&mut self, w: f32, h: f32) {
        let th = self.a.th;
        self.a.fill(rect(0.0, 0.0, w, h), 0.0, th.back, 1.0);
        let app = self.app;
        let wide = w >= WIDE && app.page.has_side();
        let side = if wide { (w * 0.36).min(340.0) } else { 0.0 };
        let main = rect(0.0, 0.0, w - side, h);
        self.header(main, wide);
        let body = rect(8.0, HEAD, main.w - 16.0, h - HEAD - 8.0);
        match app.page {
            Page::Date => self.dates(body),
            Page::Convert(c) => self.converter(c, body),
            Page::Settings => self.settings(body),
            Page::Graphing => self.graphing(body),
            Page::Programmer => self.programmer(body),
            Page::Standard => self.standard(body),
            _ => self.scientific(body),
        }
        if wide {
            self.side(rect(main.w + 4.0, 8.0, side - 12.0, h - 16.0), true);
        } else if app.side && app.page.has_side() {
            self.shade(rect(0.0, 0.0, w, h));
            let top = (h * 0.3).max(HEAD + 40.0);
            self.side(rect(0.0, top, w, h - top), false);
        }
        if app.drawer {
            self.shade(rect(0.0, 0.0, w, h));
            self.drawer(rect(0.0, 0.0, 264.0f32.min(w - 40.0), h));
        }
    }

    // ------------------------------------------------------------ building blocks

    /// Dim everything; a click there closes what is on top.
    fn shade(&mut self, r: Rect) {
        self.a.fill(r, 0.0, [0, 0, 0], 0.35);
        self.hits.push((r, Act::Away));
    }
    fn button(&mut self, r: Rect, act: Act, look: Look, on: bool) -> Rgb {
        let th = self.a.th;
        let (hover, down) = (self.app.hover == act && on, self.app.down == act && on);
        let q = 5.0f32.min(r.h / 4.0);
        let base = match look {
            Look::Number => Some(th.number),
            Look::Function => Some(th.function),
            Look::Accent => Some(th.accent),
            Look::Flat => None,
        };
        if let Some(c) = base {
            self.a.fill(r, q, c, 1.0);
            if !th.dark && look != Look::Accent {
                self.a.frame(r.inset(0.5), q, th.line, 0.8, 1.0);
            }
        }
        if hover || down {
            let c = if look == Look::Accent { th.back } else { th.text };
            self.a.fill(r, q, c, if down { 0.13 } else { 0.06 });
        }
        if on {
            self.hits.push((r, act));
        }
        match (look, on) {
            (_, false) => mix(th.dim, th.back, 0.55),
            (Look::Accent, _) => th.on_accent,
            _ => th.text,
        }
    }
    /// A label with sub- and superscripts, or `#name` for an icon, centred.
    fn label(&mut self, s: &str, size: f32, r: Rect, c: Rgb) {
        let (x, y) = r.mid();
        if let Some(name) = s.strip_prefix('#') {
            return self.a.icon(name, x, y, size * 1.12, c);
        }
        let mut b = text(self.a.t, s, size);
        if b.w > r.w - 6.0 {
            b = text(self.a.t, s, size * (r.w - 6.0) / b.w);
        }
        self.a.math(&b, x - b.w / 2.0, y, c);
    }
    fn chip(&mut self, r: Rect, s: &str, act: Act, on: bool) {
        let c = self.button(r, act, Look::Flat, on);
        self.label(s, 13.0, r, c);
    }
    /// A row of equally spaced small buttons.
    fn chips(&mut self, r: Rect, items: &[(&str, Act, bool)]) {
        let w = r.w / items.len() as f32;
        for (i, (s, a, on)) in items.iter().enumerate() {
            self.chip(rect(r.x + w * i as f32, r.y, w, r.h), s, *a, *on);
        }
    }
    fn keys(&mut self, r: Rect, cols: usize, caps: &[Cap], usable: impl Fn(&Act) -> bool) {
        let rows = caps.len().div_ceil(cols);
        let gap = 2.5;
        let (w, h) = ((r.w + gap) / cols as f32, (r.h + gap) / rows as f32);
        let size = (h * 0.37).min(w * 0.3).clamp(11.0, 24.0);
        for (i, Cap(s, act, look)) in caps.iter().enumerate() {
            let b = rect(r.x + w * (i % cols) as f32, r.y + h * (i / cols) as f32, w - gap, h - gap);
            let c = self.button(b, *act, *look, usable(act));
            if *look == Look::Number {
                self.a.center(true, s, size, b, c);
            } else {
                self.label(s, size * 0.93, b, c);
            }
        }
    }
    fn dropdown(&mut self, r: Rect, s: &str, icon: &str, p: Popup) {
        let act = Act::Open(p);
        let c = self.button(r, act, Look::Flat, true);
        if self.app.popup == Some(p) {
            self.a.fill(r, 5.0, c, 0.08);
        }
        let mut x = r.x + 8.0;
        let y = r.y + r.h / 2.0;
        if !icon.is_empty() {
            self.a.icon(icon, x + 7.0, y, 14.0, c);
            x += 20.0;
        }
        let w = r.x + r.w - x - 18.0;
        self.a.fit(false, s, 13.0, x, y + 4.7, w, c);
        let end = x + self.a.t.width(false, s, 13.0).min(w);
        self.a.icon("down", end + 10.0, y + 1.0, 10.0, c);
    }
    /// Choices side by side, one of them selected.
    fn segments(&mut self, r: Rect, items: &[(&str, Act)], sel: usize) {
        let th = self.a.th;
        self.a.fill(r, 6.0, th.function, 1.0);
        if !th.dark {
            self.a.frame(r.inset(0.5), 6.0, th.line, 1.0, 1.0);
        }
        let w = r.w / items.len() as f32;
        for (i, (s, act)) in items.iter().enumerate() {
            let b = rect(r.x + w * i as f32, r.y, w, r.h).inset(2.5);
            let c = self.button(b, *act, if i == sel { Look::Accent } else { Look::Flat }, true);
            self.label(s, 13.0, b, c);
        }
    }
    fn thumb(&mut self, r: Rect, i: usize, content: f32) {
        self.scroll[i].max = (content - r.h).max(0.0);
        self.scroll[i].at = self.scroll[i].at.min(self.scroll[i].max);
        let s = self.scroll[i];
        if s.max > 0.0 {
            let h = (r.h * r.h / content).max(24.0);
            let y = r.y + (r.h - h) * s.at / s.max;
            let c = self.a.th.dim;
            self.a.fill(rect(r.x + r.w - 3.5, y, 2.5, h), 1.2, c, 0.6);
        }
    }
    /// Draw inside `r` only, and drop what cannot be seen from the clickable spots.
    fn inside(&mut self, r: Rect, f: impl FnOnce(&mut Painter)) {
        let (app, blink, plot) = (self.app, self.blink, self.plot);
        let (scroll, graph, hits) = (self.scroll, &mut *self.graph, &mut self.hits);
        self.a.clipped(r, |a| {
            let th = a.th;
            let mut p = Painter { a: a.again(th), app, graph, hits: vec![], scroll, plot, blink };
            f(&mut p);
            for (b, act) in p.hits {
                let b = b.clip(&r);
                if b.w > 0.0 && b.h > 1.0 {
                    hits.push((b, act));
                }
            }
        });
    }

    fn header(&mut self, r: Rect, wide: bool) {
        let app = self.app;
        let c = self.button(rect(5.0, 5.0, 38.0, 34.0), Act::Drawer, Look::Flat, true);
        self.a.icon("menu", 24.0, 22.0, 17.0, c);
        if matches!(app.update, Update::Ready(_)) {
            self.a.dot(35.0, 13.0, 3.5, self.a.th.accent);
        }
        let title = app.page.title();
        self.a.text(true, title, 18.0, 52.0, 28.5, c);
        let mut x = r.w - 43.0;
        if app.page.has_side() && !wide {
            let c = self.button(rect(x, 5.0, 38.0, 34.0), Act::Side(false), Look::Flat, true);
            self.a.icon("history", x + 19.0, 22.0, 18.0, c);
            x -= 40.0;
        }
        // One click between simple and scientific.
        let other = match app.page {
            Page::Standard => Page::Scientific,
            Page::Scientific => Page::Standard,
            _ => return,
        };
        let name = other.title();
        let w = self.a.t.width(false, name, 12.5) + 38.0;
        let b = rect(x + 38.0 - w, 8.0, w, 28.0);
        let c = self.button(b, Act::Go(other), Look::Function, true);
        let icon = if other == Page::Standard { "standard" } else { "scientific" };
        self.a.icon(icon, b.x + 15.0, 22.0, 14.0, c);
        self.a.text(false, name, 12.5, b.x + 27.0, 26.4, c);
    }

    // -------------------------------------------------------- calculator pages

    fn screen(&mut self, r: Rect) {
        let r = rect(r.x + 8.0, r.y, r.w - 16.0, r.h);
        display::draw(&mut self.a, &self.app.calc, r, self.blink, self.app.hover, &mut self.hits);
    }
    fn memory_row(&mut self, r: Rect) {
        let some = !self.app.memory.is_empty();
        self.chips(r, &[
            ("MC", Act::MemClear, some),
            ("MR", Act::MemRecall(0), some),
            ("M+", Act::MemAdd(0, false), true),
            ("M−", Act::MemAdd(0, true), true),
            ("MS", Act::MemStore, true),
            ("M", Act::Side(true), some),
        ]);
        let w = r.w / 6.0;
        let th = self.a.th;
        let c = if some { th.text } else { mix(th.dim, th.back, 0.55) };
        self.a.icon("down", r.x + w * 5.5 + 13.0, r.y + r.h / 2.0 + 1.0, 9.0, c);
    }

    fn standard(&mut self, r: Rect) {
        use Look::*;
        let d = (r.h * 0.25).clamp(96.0, 190.0);
        self.screen(rect(r.x, r.y, r.w, d));
        self.memory_row(rect(r.x, r.y + d + 4.0, r.w, 30.0));
        let y = r.y + d + 38.0;
        let caps = [
            Cap("%", Act::T(T::Pct), Function),
            Cap("CE", Act::ClearEntry, Function),
            Cap("C", Act::Key(Key::Ac), Function),
            Cap("#back", Act::Key(Key::Del), Function),
            Cap("^{1}/x", Act::T(T::Inv), Function),
            Cap("x^{2}", Act::T(T::Sq), Function),
            Cap("^{2}√x", Act::Root, Function),
            Cap("÷", Act::T(T::Div), Function),
            Cap("7", num(7), Number),
            Cap("8", num(8), Number),
            Cap("9", num(9), Number),
            Cap("×", Act::T(T::Mul), Function),
            Cap("4", num(4), Number),
            Cap("5", num(5), Number),
            Cap("6", num(6), Number),
            Cap("−", Act::T(T::Sub), Function),
            Cap("1", num(1), Number),
            Cap("2", num(2), Number),
            Cap("3", num(3), Number),
            Cap("+", Act::T(T::Add), Function),
            Cap("^{+}/_{−}", Act::Negate, Number),
            Cap("0", num(0), Number),
            Cap(self.mark(), Act::T(T::Dot), Number),
            Cap("=", Act::Key(Key::Eq), Accent),
        ];
        self.sign_label(&caps, 4, rect(r.x, y, r.w, r.y + r.h - y), |_| true);
    }
    fn mark(&self) -> &'static str {
        if self.app.calc.setup.comma {
            ","
        } else {
            "."
        }
    }
    /// Keys whose ± label is markup rather than a digit.
    fn sign_label(&mut self, caps: &[Cap], cols: usize, r: Rect, on: impl Fn(&Act) -> bool) {
        let caps: Vec<Cap> = caps
            .iter()
            .map(|c| if c.1 == Act::Negate || c.1 == Act::Digit('-') { Cap("+/−", c.1, c.2) } else { Cap(c.0, c.1, c.2) })
            .collect();
        self.keys(r, cols, &caps, on);
    }

    /// Scientific, and the pages that add a row of their own to it.
    fn scientific(&mut self, r: Rect) {
        use Look::*;
        let app = self.app;
        let calc = &app.calc;
        let extra: Vec<(&str, Act, bool)> = match app.page {
            Page::Complex => vec![
                ("i", Act::T(T::I), true),
                ("r∠θ", Act::T(T::Angle), true),
                ("arg", f(F::Arg), true),
                ("Conjg", f(F::Conjg), true),
                ("→a+bi", Act::T(T::ToRect), true),
                ("→r∠θ", Act::T(T::ToPolar), true),
            ],
            Page::Equation => vec![
                ("2 unknowns", Act::Eqn(1), true),
                ("3 unknowns", Act::Eqn(2), true),
                ("Quadratic", Act::Eqn(3), true),
                ("Cubic", Act::Eqn(4), true),
            ],
            Page::Matrix => vec![
                ("Size", Act::Menu(Menu::MatPick(true)), true),
                ("Edit", Act::Menu(Menu::MatPick(false)), true),
                ("A", Act::T(T::Mat(0)), true),
                ("B", Act::T(T::Mat(1)), true),
                ("C", Act::T(T::Mat(2)), true),
                ("Ans", Act::T(T::Mat(3)), true),
                ("det", f(F::Det), true),
                ("Trn", f(F::Trn), true),
            ],
            Page::Vector => vec![
                ("Size", Act::Menu(Menu::VctPick(true)), true),
                ("Edit", Act::Menu(Menu::VctPick(false)), true),
                ("A", Act::T(T::Vct(0)), true),
                ("B", Act::T(T::Vct(1)), true),
                ("C", Act::T(T::Vct(2)), true),
                ("Ans", Act::T(T::Vct(3)), true),
                ("a·b", Act::T(T::DotP), true),
            ],
            Page::Stats => vec![
                ("Type", Act::Menu(Menu::StatType), true),
                ("Data", Act::Menu(Menu::Stat), true),
                ("Sums", Act::Menu(Menu::StatSum), true),
                ("Mean", Act::Menu(Menu::StatVar), true),
                ("Min/Max", Act::Menu(Menu::StatMinMax), true),
                match calc.env.stats.kind {
                    crate::stat::Reg::OneVar => ("Normal", Act::Menu(Menu::StatDistr), true),
                    _ => ("Fit", Act::Menu(Menu::StatReg), true),
                },
            ],
            Page::Table => vec![("x", Act::T(T::Var('X')), true), ("Edit f(x)", Act::Key(Key::Ac), true)],
            _ => vec![],
        };
        let tight = r.h < 560.0;
        let line = if tight { 27.0 } else { 31.0 };
        let lines = if extra.is_empty() { 3.0 } else { 4.0 };
        let d = ((r.h - line * lines) * 0.27).clamp(104.0, 210.0);
        self.screen(rect(r.x, r.y, r.w, d));
        let mut y = r.y + d + 4.0;

        // Angle unit, notation, exact/decimal and the cursor keys.
        let angle = match calc.setup.angle {
            Angle::Deg => "DEG",
            Angle::Rad => "RAD",
            Angle::Gra => "GRAD",
        };
        let th = self.a.th;
        let result = matches!(calc.screen, Screen::Result(_) | Screen::Roots { .. });
        let w = r.w / 8.6;
        let mut x = r.x;
        for (s, act, k, on) in [
            (angle, Act::CycleAngle, 1.2, true),
            ("F-E", Act::SciNotation, 1.0, true),
            ("S⇔D", Act::Key(Key::SD), 1.2, result),
            ("ENG", Act::Key(Key::Eng), 1.2, matches!(calc.screen, Screen::Result(_))),
            ("#left", Act::Key(Key::Left), 1.0, true),
            ("#up", Act::Key(Key::Up), 1.0, true),
            ("#down", Act::Key(Key::Down), 1.0, true),
            ("#right", Act::Key(Key::Right), 1.0, true),
        ] {
            let b = rect(x, y, w * k, line);
            self.chip(b, s, act, on);
            if s == "F-E" && app.sci.is_some() {
                self.a.fill(rect(b.x + b.w * 0.25, b.y + b.h - 4.0, b.w * 0.5, 2.5), 1.2, th.accent, 1.0);
            }
            x += w * k;
        }
        y += line;
        self.memory_row(rect(r.x, y, r.w, line));
        y += line + 1.0;
        self.a.fill(rect(r.x + 4.0, y - 1.0, r.w - 8.0, 1.0), 0.0, th.line, 1.0);
        if !extra.is_empty() {
            self.chips(rect(r.x, y, r.w, line), &extra);
            y += line;
        }
        self.dropdowns(rect(r.x, y, r.w, line));
        y += line + 2.0;

        let s = app.second;
        let pick = |a: Cap, b: Cap| if s { b } else { a };
        let caps = [
            Cap("2^{nd}", Act::Second, if s { Accent } else { Function }),
            pick(Cap("π", Act::T(T::Pi), Function), Cap("Ans", Act::T(T::Ans), Function)),
            pick(Cap("e", Act::T(T::E), Function), Cap("x", Act::T(T::Var('X')), Function)),
            Cap("C", Act::Key(Key::Ac), Function),
            Cap("#back", Act::Key(Key::Del), Function),
            pick(Cap("x^{2}", Act::T(T::Sq), Function), Cap("x^{3}", Act::T(T::Cube), Function)),
            pick(Cap("^{1}/x", Act::T(T::Inv), Function), Cap("^{a}/b", Act::B(K::Frac), Function)),
            pick(Cap("|x|", Act::B(K::Abs), Function), Cap("%", Act::T(T::Pct), Function)),
            pick(Cap("exp", Act::T(T::Exp), Function), Cap("Ran#", Act::T(T::Ran), Function)),
            pick(Cap("mod", Act::T(T::Mod), Function), Cap("=", Act::T(T::Eq), Function)),
            pick(Cap("^{2}√x", Act::B(K::Sqrt), Function), Cap("^{3}√x", Act::B(K::Cbrt), Function)),
            pick(Cap("(", Act::T(T::LP), Function), Cap(":", Act::T(T::Colon), Function)),
            pick(Cap(")", Act::T(T::RP), Function), Cap(self.comma(), Act::T(T::Comma), Function)),
            pick(Cap("n!", Act::T(T::Fact), Function), Cap("nCr", Act::T(T::Ncr), Function)),
            Cap("÷", Act::T(T::Div), Function),
            pick(Cap("x^{y}", Act::B(K::Pow), Function), Cap("^{y}√x", Act::B(K::Root), Function)),
            Cap("7", num(7), Number),
            Cap("8", num(8), Number),
            Cap("9", num(9), Number),
            Cap("×", Act::T(T::Mul), Function),
            pick(Cap("10^{x}", Act::B(K::TenP), Function), Cap("2^{x}", Act::TwoPow, Function)),
            Cap("4", num(4), Number),
            Cap("5", num(5), Number),
            Cap("6", num(6), Number),
            Cap("−", Act::T(T::Sub), Function),
            pick(Cap("log", f(F::Log), Function), Cap("log_{y}x", Act::B(K::LogB), Function)),
            Cap("1", num(1), Number),
            Cap("2", num(2), Number),
            Cap("3", num(3), Number),
            Cap("+", Act::T(T::Add), Function),
            pick(Cap("ln", f(F::Ln), Function), Cap("e^{x}", Act::B(K::EP), Function)),
            Cap("", Act::Negate, Number),
            Cap("0", num(0), Number),
            Cap(self.mark(), Act::T(T::Dot), Number),
            Cap("=", Act::Key(Key::Eq), Accent),
        ];
        let pad = rect(r.x, y, r.w, r.y + r.h - y);
        self.sign_label(&caps, 5, pad, |_| true);
        self.popups(pad);
    }
    fn comma(&self) -> &'static str {
        if self.app.calc.setup.comma {
            ";"
        } else {
            ","
        }
    }
    fn dropdowns(&mut self, r: Rect) {
        let w = r.w / 3.0;
        self.dropdown(rect(r.x, r.y, w * 1.12, r.h), "Trigonometry", "trig", Popup::Trig);
        self.dropdown(rect(r.x + w * 1.12, r.y, w * 0.94, r.h), "Function", "graph", Popup::Function);
        self.dropdown(rect(r.x + w * 2.06, r.y, w * 0.94, r.h), "Variables", "", Popup::Variables);
    }

    /// The open dropdown, over the top of the keys.
    fn popups(&mut self, pad: Rect) {
        let Some(p) = self.app.popup else { return };
        let graph = self.app.page == Page::Graphing;
        let dms: (&str, Act) = if matches!(self.app.calc.screen, Screen::Result(_)) {
            ("°′″", Act::Key(Key::Dms))
        } else {
            ("°′″", Act::T(T::Dms))
        };
        let items: Vec<(&str, Act)> = match p {
            Popup::Trig => vec![
                ("sin", f(F::Sin)),
                ("cos", f(F::Cos)),
                ("tan", f(F::Tan)),
                ("sin^{−1}", f(F::Asin)),
                ("cos^{−1}", f(F::Acos)),
                ("tan^{−1}", f(F::Atan)),
                ("sinh", f(F::Sinh)),
                ("cosh", f(F::Cosh)),
                ("tanh", f(F::Tanh)),
                ("sinh^{−1}", f(F::Asinh)),
                ("cosh^{−1}", f(F::Acosh)),
                ("tanh^{−1}", f(F::Atanh)),
                ("x° deg", Act::T(T::DegU)),
                ("x^{r} rad", Act::T(T::RadU)),
                ("x^{g} grad", Act::T(T::GraU)),
                dms,
                ("Pol(x,y)", f(F::Pol)),
                ("Rec(r,θ)", f(F::Rec)),
            ],
            Popup::Function => {
                let mut v = vec![
                    ("∫ dx", Act::B(K::Int)),
                    ("d/dx", Act::B(K::Diff)),
                    ("∑", Act::B(K::Sum)),
                    ("a/b", Act::B(K::Frac)),
                    ("a b/c", Act::B(K::Mixed)),
                    ("|x|", Act::B(K::Abs)),
                    ("^{3}√x", Act::B(K::Cbrt)),
                    ("^{y}√x", Act::B(K::Root)),
                    ("log_{y}x", Act::B(K::LogB)),
                    ("nPr", Act::T(T::Npr)),
                    ("nCr", Act::T(T::Ncr)),
                    ("e^{x}", Act::B(K::EP)),
                ];
                if !graph {
                    v.extend([
                        ("Rnd", f(F::Rnd)),
                        ("Ran#", Act::T(T::Ran)),
                        ("Ans", Act::T(T::Ans)),
                    ]);
                    if self.app.page == Page::Scientific {
                        v.extend([("Solve", Act::Solve), ("Calc…", Act::Key(Key::Calc)), ("x =", Act::T(T::Eq))]);
                    }
                }
                v.push(("Constants", Act::Open(Popup::Constants)));
                v.push(("Convert", Act::Open(Popup::Conversions)));
                v
            }
            Popup::Variables => return self.variables(pad),
            Popup::Constants | Popup::Conversions => return self.lists(p, pad),
            _ => return,
        };
        let cols = 3;
        let h = (pad.h / items.len().div_ceil(cols) as f32).min(42.0);
        let b = rect(pad.x, pad.y, pad.w, h * items.len().div_ceil(cols) as f32 + 8.0);
        self.panel(b);
        let w = (b.w - 8.0) / cols as f32;
        for (i, (s, act)) in items.iter().enumerate() {
            let k = rect(b.x + 4.0 + w * (i % cols) as f32, b.y + 4.0 + h * (i / cols) as f32, w, h);
            let c = self.button(k.inset(1.0), *act, Look::Flat, true);
            self.label(s, 15.0, k, c);
        }
    }
    fn panel(&mut self, r: Rect) {
        let th = self.a.th;
        for i in 1..5 {
            let d = i as f32 * 2.0;
            self.a.fill(rect(r.x - d / 2.0, r.y, r.w + d, r.h + d), 9.0, [0, 0, 0], 0.05);
        }
        self.a.fill(r, 8.0, th.panel, 1.0);
        self.a.frame(r.inset(0.5), 8.0, th.line, 1.0, 1.0);
        self.hits.push((r, Act::None));
    }
    fn variables(&mut self, pad: Rect) {
        let calc = &self.app.calc;
        let names: Vec<char> = "ABCDEFXYM".chars().collect();
        let graph = self.app.page == Page::Graphing;
        let h = ((pad.h - 30.0) / names.len() as f32).min(34.0);
        let b = rect(pad.x, pad.y, pad.w, h * names.len() as f32 + 30.0);
        self.panel(b);
        let th = self.a.th;
        self.a.text(false, "Click a name to use it", 11.5, b.x + 14.0, b.y + 18.0, th.dim);
        for (i, n) in names.iter().enumerate() {
            let l = rect(b.x + 4.0, b.y + 24.0 + h * i as f32, b.w - 8.0, h);
            let end = if graph { 0.0 } else { 74.0 };
            let c = self.button(rect(l.x, l.y, l.w - end, l.h), Act::T(T::Var(*n)), Look::Flat, true);
            let y = l.y + l.h / 2.0 + 5.0;
            self.a.text(true, &var_name(*n).to_string(), 15.0, l.x + 12.0, y, c);
            let plot_var = graph && *n == 'X';
            if !plot_var {
                let v = calc.env.var(*n);
                let v = view::complex(self.a.t, v, Form::Dec, false, false, 14.0, &calc.setup);
                let r = rect(l.x + 40.0, l.y, l.w - end - 48.0, l.h);
                self.a.clipped(r, |a| a.math(&v, r.x, l.y + l.h / 2.0, th.dim));
            }
            if !graph {
                let s = rect(l.x + l.w - 72.0, l.y + 3.0, 68.0, l.h - 6.0);
                let c = self.button(s, Act::Store(*n), Look::Function, true);
                self.a.center(false, "Store", 12.5, s, c);
            }
        }
    }
    fn lists(&mut self, p: Popup, pad: Rect) {
        self.panel(pad);
        let r = pad.inset(5.0);
        let (n, h) = (CONSTANTS.len(), 32.0);
        self.thumb(r, 2, n as f32 * h);
        let at = self.scroll[2].at;
        self.inside(r, |p2| {
            for (i, constant) in CONSTANTS.iter().enumerate() {
                let l = rect(r.x, r.y + h * i as f32 - at, r.w - 8.0, h);
                if l.y > r.y + r.h || l.y + h < r.y {
                    continue;
                }
                let code = i as u8 + 1;
                let y = l.y + h / 2.0;
                let dim = p2.a.th.dim;
                if p == Popup::Constants {
                    let c = p2.button(l, Act::T(T::Const(code)), Look::Flat, true);
                    let b = text(p2.a.t, constant.0, 15.0);
                    p2.a.math(&b, l.x + 10.0, y, c);
                    p2.a.fit(false, constant.1, 13.0, l.x + 60.0, y + 4.7, l.w - 66.0, dim);
                } else {
                    let c = p2.button(l, Act::T(T::Conv(code)), Look::Flat, true);
                    let s = conversion_label(code).replace('▶', "  →  ");
                    let b = text(p2.a.t, &s, 14.5);
                    p2.a.math(&b, l.x + 10.0, y, c);
                }
            }
        });
    }

    fn programmer(&mut self, r: Rect) {
        use Look::*;
        let app = self.app;
        let calc = &app.calc;
        let th = self.a.th;
        let d = (r.h * 0.2).clamp(92.0, 150.0);
        self.screen(rect(r.x, r.y, r.w, d));
        let v = calc.live_int();
        let mut y = r.y + d + 2.0;
        let h = if r.h < 540.0 { 24.0 } else { 28.0 };
        for (name, radix) in [("HEX", 16), ("DEC", 10), ("OCT", 8), ("BIN", 2)] {
            let l = rect(r.x, y, r.w, h);
            let c = self.button(l, Act::Radix(radix), Flat, true);
            let on = calc.radix == radix;
            if on {
                self.a.fill(rect(l.x + 2.0, l.y + 5.0, 3.0, l.h - 10.0), 1.5, th.accent, 1.0);
            }
            let mid = l.y + h / 2.0 + 4.7;
            self.a.text(on, name, 13.0, l.x + 14.0, mid, if on { th.accent } else { c });
            let s = view::group_int(&format_int(v, radix).unwrap_or_default(), radix);
            let mut z = 13.0;
            while self.a.t.width(false, &s, z) > l.w - 70.0 && z > 7.0 {
                z -= 0.5;
            }
            self.a.text(false, &s, z, l.x + 60.0, mid, c);
            y += h;
        }
        y += 2.0;
        self.a.fill(rect(r.x + 4.0, y, r.w - 8.0, 1.0), 0.0, th.line, 1.0);
        self.chips(rect(r.x, y + 2.0, r.w, 30.0), &[
            ("AND", Act::T(T::And), true),
            ("OR", Act::T(T::Or), true),
            ("NOT", f(F::Not), true),
            ("XOR", Act::T(T::Xor), true),
            ("XNOR", Act::T(T::Xnor), true),
            ("#left", Act::Key(Key::Left), true),
            ("#right", Act::Key(Key::Right), true),
        ]);
        y += 35.0;
        let caps = [
            Cap("A", num(10), Number),
            Cap("<<", Act::T(T::Shl), Function),
            Cap(">>", Act::T(T::Shr), Function),
            Cap("C", Act::Key(Key::Ac), Function),
            Cap("#back", Act::Key(Key::Del), Function),
            Cap("B", num(11), Number),
            Cap("(", Act::T(T::LP), Function),
            Cap(")", Act::T(T::RP), Function),
            Cap("mod", Act::T(T::Mod), Function),
            Cap("÷", Act::T(T::Div), Function),
            Cap("C", num(12), Number),
            Cap("7", num(7), Number),
            Cap("8", num(8), Number),
            Cap("9", num(9), Number),
            Cap("×", Act::T(T::Mul), Function),
            Cap("D", num(13), Number),
            Cap("4", num(4), Number),
            Cap("5", num(5), Number),
            Cap("6", num(6), Number),
            Cap("−", Act::T(T::Sub), Function),
            Cap("E", num(14), Number),
            Cap("1", num(1), Number),
            Cap("2", num(2), Number),
            Cap("3", num(3), Number),
            Cap("+", Act::T(T::Add), Function),
            Cap("F", num(15), Number),
            Cap("", Act::Negate, Number),
            Cap("0", num(0), Number),
            Cap("Ans", Act::T(T::Ans), Function),
            Cap("=", Act::Key(Key::Eq), Accent),
        ];
        let radix = calc.radix;
        self.sign_label(&caps, 5, rect(r.x, y, r.w, r.y + r.h - y), |a| match a {
            Act::T(T::Digit(d)) => (*d as u32) < radix,
            _ => true,
        });
    }

    fn graphing(&mut self, r: Rect) {
        use Look::*;
        let app = self.app;
        let th = self.a.th;
        let line = 32.0;
        let pad_h = (r.h * 0.34).clamp(165.0, 280.0);
        let plot = rect(r.x, r.y, r.w, r.h - pad_h - line * (FUNCTIONS as f32 + 1.0) - 10.0);
        self.plot = plot;
        self.hits.push((plot, Act::Plot));
        self.graph.draw(&mut self.a, plot, &app.calc.env);
        for (i, (s, z)) in [("+", 1), ("−", -1), ("#refresh", 0)].iter().enumerate() {
            let b = rect(plot.x + plot.w - 36.0, plot.y + 8.0 + 32.0 * i as f32, 28.0, 28.0);
            let c = self.button(b, Act::Zoom(*z), Function, true);
            self.label(s, 15.0, b, c);
        }
        let mut y = plot.y + plot.h + 5.0;
        for i in 0..FUNCTIONS {
            let l = rect(r.x, y, r.w, line - 2.0);
            let on = i == self.graph.active;
            let c = self.button(l, Act::Function(i), if on { Number } else { Function }, true);
            let mark = graph::colour(i, th.dark);
            self.a.fill(rect(l.x + 6.0, l.y + 7.0, 3.5, l.h - 14.0), 1.7, mark, 1.0);
            self.a.text(false, "y =", 14.0, l.x + 17.0, l.y + l.h / 2.0 + 5.0, th.dim);
            let b = rect(l.x + 46.0, l.y + 1.0, l.w - 54.0, l.h - 2.0);
            let comma = app.calc.setup.comma;
            let nodes = &self.graph.rows[i];
            // Left-aligned like a list, unless the text is longer than its box.
            let st = Style { size: 16.0, comma };
            let w = row(self.a.t, nodes, st, None).w + 8.0;
            if on {
                let b = rect(b.x, b.y, w.min(b.w), b.h);
                display::edit(&mut self.a, &app.calc.ed, "", b, 16.0, comma, self.blink);
            } else if nodes.is_empty() {
                self.a.text(false, "add a function of x", 13.0, b.x, b.y + b.h / 2.0 + 4.7, th.dim);
            } else {
                let mut z = 16.0;
                let mut t = row(self.a.t, nodes, st, None);
                while (t.w > b.w || t.height() > b.h) && z > 7.0 {
                    z -= 1.0;
                    t = row(self.a.t, nodes, Style { size: z, comma }, None);
                }
                self.a.clipped(b, |a| a.math(&t, b.x, b.y + (b.h - t.height()) / 2.0 + t.up, c));
            }
            y += line;
        }
        self.dropdowns(rect(r.x, y, r.w, line - 2.0));
        y += line;
        let caps = [
            Cap("x", Act::T(T::Var('X')), Function),
            Cap("sin", f(F::Sin), Function),
            Cap("cos", f(F::Cos), Function),
            Cap("tan", f(F::Tan), Function),
            Cap("C", Act::Key(Key::Ac), Function),
            Cap("#back", Act::Key(Key::Del), Function),
            Cap("x^{2}", Act::T(T::Sq), Function),
            Cap("7", num(7), Number),
            Cap("8", num(8), Number),
            Cap("9", num(9), Number),
            Cap("÷", Act::T(T::Div), Function),
            Cap("√x", Act::B(K::Sqrt), Function),
            Cap("x^{y}", Act::B(K::Pow), Function),
            Cap("4", num(4), Number),
            Cap("5", num(5), Number),
            Cap("6", num(6), Number),
            Cap("×", Act::T(T::Mul), Function),
            Cap("ln", f(F::Ln), Function),
            Cap("(", Act::T(T::LP), Function),
            Cap("1", num(1), Number),
            Cap("2", num(2), Number),
            Cap("3", num(3), Number),
            Cap("−", Act::T(T::Sub), Function),
            Cap("π", Act::T(T::Pi), Function),
            Cap(")", Act::T(T::RP), Function),
            Cap("e", Act::T(T::E), Function),
            Cap("0", num(0), Number),
            Cap(self.mark(), Act::T(T::Dot), Number),
            Cap("+", Act::T(T::Add), Function),
            Cap("Next", Act::Key(Key::Eq), Accent),
        ];
        let pad = rect(r.x, y, r.w, r.y + r.h - y);
        self.keys(pad, 6, &caps, |_| true);
        // The lists are taller than this keypad: let them cover the functions too.
        let top = (y - 170.0).max(plot.y);
        if matches!(app.popup, Some(Popup::Trig | Popup::Function | Popup::Variables | Popup::Constants | Popup::Conversions)) {
            self.popups(rect(pad.x, top, pad.w, r.y + r.h - top));
        }
    }

    // ---------------------------------------------------- history and memory

    fn side(&mut self, r: Rect, docked: bool) {
        let app = self.app;
        let th = self.a.th;
        if docked {
            self.a.fill(rect(r.x - 4.0, r.y, 1.0, r.h), 0.0, th.line, 1.0);
        } else {
            self.a.fill(rect(r.x, r.y, r.w, r.h + 12.0), 10.0, th.panel, 1.0);
        }
        self.hits.push((r, Act::None));
        for (i, s) in ["History", "Memory"].iter().enumerate() {
            let b = rect(r.x + 10.0 + 84.0 * i as f32, r.y + 6.0, 80.0, 32.0);
            let on = app.side_memory == (i == 1);
            // The shown tab does nothing; clicking it must not close the panel.
            let act = if on { Act::None } else { Act::Side(i == 1) };
            let c = self.button(b, act, Look::Flat, true);
            self.a.center(on, s, 14.0, b, if on { c } else { th.dim });
            if on {
                self.a.fill(rect(b.x + 22.0, b.y + 28.0, 36.0, 3.0), 1.5, th.accent, 1.0);
            }
        }
        let full = if app.side_memory { !app.memory.is_empty() } else { !app.calc.history.is_empty() };
        if full {
            let act = if app.side_memory { Act::MemClear } else { Act::ClearHistory };
            let b = rect(r.x + r.w - 42.0, r.y + 6.0, 34.0, 32.0);
            let c = self.button(b, act, Look::Flat, true);
            self.a.icon("trash", b.mid().0, b.mid().1, 16.0, c);
        }
        let list = rect(r.x + 6.0, r.y + 44.0, r.w - 12.0, r.h - 50.0);
        if !full {
            let s = if app.side_memory { "Nothing saved in memory" } else { "No history yet" };
            self.a.text(false, s, 13.5, list.x + 10.0, list.y + 22.0, th.dim);
            return;
        }
        let setup = &app.calc.setup;
        let n = if app.side_memory { app.memory.len() } else { app.calc.history.len() };
        let h = if app.side_memory { 72.0 } else { 74.0 };
        self.thumb(list, 1, h * n as f32);
        let at = self.scroll[1].at;
        self.inside(list, |p| {
            for i in 0..n {
                let l = rect(list.x, list.y + h * i as f32 - at, list.w - 6.0, h - 4.0);
                if l.y > list.y + list.h || l.y + h < list.y {
                    continue;
                }
                let w = l.w - 20.0;
                let fitted = |p: &Painter, max: f32, height: f32, f: &dyn Fn(&Type, f32) -> crate::typeset::Tb| {
                    let mut z = max;
                    loop {
                        let b = f(p.a.t, z);
                        if z <= 9.0 || (b.w <= w && b.height() <= height) {
                            return b;
                        }
                        z -= 1.0;
                    }
                };
                if app.side_memory {
                    p.button(l, Act::MemRecall(i), Look::Flat, true);
                    let m = &app.memory[i];
                    let b = fitted(p, 20.0, 34.0, &|t, z| view::complex(t, m, Form::Dec, false, false, z, setup));
                    p.a.math(&b, l.x + l.w - 10.0 - b.w, l.y + 20.0, th.text);
                    for (j, (s, act)) in [
                        ("MC", Act::MemDelete(i)),
                        ("M+", Act::MemAdd(i, false)),
                        ("M−", Act::MemAdd(i, true)),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let b = rect(l.x + l.w - 134.0 + 42.0 * j as f32, l.y + 39.0, 40.0, 25.0);
                        let c = p.button(b, *act, Look::Function, true);
                        p.a.center(false, s, 12.0, b, c);
                    }
                } else {
                    // Newest first.
                    let i = n - 1 - i;
                    let e = &app.calc.history[i];
                    p.button(l, Act::Entry(i), Look::Flat, true);
                    if app.calc.hist_pos == Some(i) {
                        p.a.fill(rect(l.x + 1.0, l.y + 18.0, 3.0, l.h - 36.0), 1.5, th.accent, 1.0);
                    }
                    let b = fitted(p, 14.0, 30.0, &|t, z| view::entry(t, e, z, setup));
                    p.a.math(&b, l.x + l.w - 10.0 - b.w.min(w), l.y + 18.0, th.dim);
                    let b = fitted(p, 20.0, 34.0, &|t, z| view::result(t, &e.shown, e.radix, z, setup));
                    p.a.math(&b, l.x + l.w - 10.0 - b.w.min(w), l.y + 51.0, th.text);
                }
            }
        });
    }

    // -------------------------------------------------------------- drawer

    fn drawer(&mut self, r: Rect) {
        let th = self.a.th;
        let app = self.app;
        self.a.fill(r, 0.0, th.panel, 1.0);
        self.a.fill(rect(r.x + r.w - 1.0, r.y, 1.0, r.h), 0.0, th.line, 1.0);
        self.hits.push((r, Act::None));
        let b = rect(5.0, 5.0, 38.0, 34.0);
        let c = self.button(b, Act::Drawer, Look::Flat, true);
        self.a.fill(b, 5.0, c, 0.07);
        self.a.icon("menu", 24.0, 22.0, 17.0, c);

        enum Line {
            Head(&'static str),
            Item(Page, &'static str, &'static str),
        }
        let item = |p: &(Page, &'static str, &'static str)| Line::Item(p.0, p.1, p.2);
        let mut lines = vec![Line::Head("Calculator")];
        lines.extend(PAGES[..5].iter().map(item));
        lines.push(Line::Head("Advanced"));
        lines.extend(PAGES[5..].iter().map(item));
        lines.push(Line::Head("Converter"));
        lines.extend(CATEGORIES.iter().enumerate().map(|(i, c)| Line::Item(Page::Convert(i), c.name, c.icon)));

        let h = 36.0;
        let list = rect(r.x + 4.0, 46.0, r.w - 8.0, r.h - 46.0 - 50.0);
        self.thumb(list, 0, h * lines.len() as f32);
        let at = self.scroll[0].at;
        self.inside(list, |p| {
            for (i, l) in lines.iter().enumerate() {
                let b = rect(list.x, list.y + h * i as f32 - at, list.w - 5.0, h);
                match l {
                    Line::Head(s) => {
                        p.a.text(true, s, 13.5, b.x + 12.0, b.y + 23.0, th.text);
                    }
                    Line::Item(page, s, icon) => p.entry(b, *page, s, icon, app.page == *page),
                }
            }
        });
        let y = r.y + r.h - 46.0;
        self.a.fill(rect(r.x, y - 3.0, r.w, 1.0), 0.0, th.line, 1.0);
        let b = rect(r.x + 4.0, y + 1.0, r.w - 13.0, h + 2.0);
        self.entry(b, Page::Settings, "Settings", "settings", app.page == Page::Settings);
        if matches!(app.update, Update::Ready(_)) {
            self.a.right(true, "Update", 12.0, b.x + b.w - 12.0, b.mid().1 + 4.4, th.accent);
        }
    }
    fn entry(&mut self, r: Rect, p: Page, s: &str, icon: &str, on: bool) {
        let th = self.a.th;
        let b = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
        let c = self.button(b, Act::Go(p), Look::Flat, true);
        if on {
            self.a.fill(b, 5.0, th.text, 0.08);
            self.a.fill(rect(b.x + 1.0, b.y + 9.0, 3.0, b.h - 18.0), 1.5, th.accent, 1.0);
        }
        let y = b.y + b.h / 2.0;
        self.a.icon(icon, b.x + 23.0, y, 17.0, c);
        self.a.fit(false, s, 14.0, b.x + 46.0, y + 5.0, b.w - 52.0, c);
    }

    // ----------------------------------------------------------- converter

    fn converter(&mut self, c: usize, r: Rect) {
        use Look::*;
        let app = self.app;
        let th = self.a.th;
        let money = CATEGORIES[c].units.is_empty();
        let comma = app.calc.setup.comma;
        let foot = if money { 44.0 } else { 10.0 };
        let top = (r.h * 0.46).clamp(212.0, 330.0);
        let half = (top - foot) / 2.0;
        let values = app.converted();
        let ready = !money || !app.rates.per_usd.is_empty();
        for i in 0..2 {
            let b = rect(r.x, r.y + half * i as f32, r.w, half - 4.0);
            let on = app.conv.side == i;
            let v = rect(b.x, b.y, b.w, b.h - 34.0);
            let ink = self.button(v, Act::Value(i), Flat, true);
            let s = match values[i] {
                _ if on => {
                    let t = &app.conv.text;
                    view::group(t, comma)
                }
                Some(x) => {
                    let s = crate::convert::show(x, money);
                    match s.split_once('e') {
                        Some((m, e)) => format!("{} × 10^{}", view::group(m, comma), e.replace('-', "−")),
                        None => view::group(&s, comma),
                    }
                }
                None => "–".into(),
            };
            let mut z = (v.h * 0.72).min(38.0);
            while self.a.t.width(on, &s, z) > v.w - 20.0 && z > 10.0 {
                z -= 1.0;
            }
            self.a.text(on, &s, z, v.x + 10.0, v.y + v.h / 2.0 + z * 0.36, ink);
            let name = if money {
                currency_name(&app.conv.money[i])
            } else {
                CATEGORIES[c].units[app.conv.units[c][i]].name.to_string()
            };
            if ready {
                self.dropdown(rect(b.x, b.y + b.h - 34.0, b.w - 44.0, 30.0), &name, "", Popup::Unit(i));
            }
        }
        let b = rect(r.x + r.w - 42.0, r.y + half - 21.0, 38.0, 34.0);
        let ink = self.button(b, Act::Swap, Function, true);
        self.a.icon("swap", b.mid().0, b.mid().1, 17.0, ink);
        if money {
            let y = r.y + top - foot;
            let s = match app.fetch {
                Fetch::Busy => "Getting today's rates…".to_string(),
                Fetch::Failed if ready => format!("Could not update. Rates from {}", app.rates.date),
                Fetch::Failed => "Could not get the rates. Check the connection.".into(),
                Fetch::Idle if ready => format!("Rates from {}", app.rates.date),
                Fetch::Idle => "Rates are downloaded once a day".into(),
            };
            self.a.fit(false, &s, 12.0, r.x + 10.0, y + 15.0, r.w - 100.0, th.dim);
            self.a.text(false, "Rates By Exchange Rate API", 11.0, r.x + 10.0, y + 31.0, th.dim);
            let b = rect(r.x + r.w - 84.0, y + 3.0, 80.0, 28.0);
            let c = self.button(b, Act::Refresh, Function, app.fetch != Fetch::Busy);
            self.a.center(false, "Update", 12.5, b, c);
        }
        let y = r.y + top;
        let caps = [
            Cap("", Act::None, Flat),
            Cap("CE", Act::Digit('C'), Function),
            Cap("#back", Act::Digit('<'), Function),
            Cap("7", Act::Digit('7'), Number),
            Cap("8", Act::Digit('8'), Number),
            Cap("9", Act::Digit('9'), Number),
            Cap("4", Act::Digit('4'), Number),
            Cap("5", Act::Digit('5'), Number),
            Cap("6", Act::Digit('6'), Number),
            Cap("1", Act::Digit('1'), Number),
            Cap("2", Act::Digit('2'), Number),
            Cap("3", Act::Digit('3'), Number),
            Cap("", Act::Digit('-'), Number),
            Cap("0", Act::Digit('0'), Number),
            Cap(self.mark(), Act::Digit('.'), Number),
        ];
        let pad = rect(r.x, y, r.w, r.y + r.h - y);
        self.sign_label(&caps, 3, pad, |a| match a {
            Act::None => false,
            Act::Digit('-') => c == TEMPERATURE,
            _ => true,
        });
        if let Some(Popup::Unit(i)) = app.popup {
            self.units(c, i, rect(r.x, r.y, r.w, r.h));
        }
    }
    fn units(&mut self, c: usize, side: usize, r: Rect) {
        self.a.fill(r, 0.0, self.a.th.back, 0.6);
        self.panel(r);
        let app = self.app;
        let money = CATEGORIES[c].units.is_empty();
        let codes = if money { app.rates.codes() } else { vec![] };
        let names: Vec<String> = if money {
            codes.iter().map(|c| currency_name(c)).collect()
        } else {
            CATEGORIES[c].units.iter().map(|u| u.name.to_string()).collect()
        };
        let sel = if money {
            codes.iter().position(|x| *x == app.conv.money[side])
        } else {
            Some(app.conv.units[c][side])
        };
        let r = r.inset(5.0);
        let h = 34.0;
        self.thumb(r, 2, h * names.len() as f32);
        let at = self.scroll[2].at;
        let th = self.a.th;
        self.inside(r, |p| {
            for (i, s) in names.iter().enumerate() {
                let l = rect(r.x, r.y + h * i as f32 - at, r.w - 8.0, h);
                if l.y > r.y + r.h || l.y + h < r.y {
                    continue;
                }
                let c = p.button(l.inset(1.0), Act::Unit(i), Look::Flat, true);
                if sel == Some(i) {
                    p.a.fill(l.inset(1.0), 5.0, th.text, 0.08);
                    p.a.fill(rect(l.x + 2.0, l.y + 9.0, 3.0, h - 18.0), 1.5, th.accent, 1.0);
                }
                p.a.fit(false, s, 14.0, l.x + 14.0, l.y + h / 2.0 + 5.0, l.w - 20.0, c);
            }
        });
    }

    // --------------------------------------------------------------- dates

    fn dates(&mut self, r: Rect) {
        let app = self.app;
        let d = &app.dates;
        let th = self.a.th;
        let r = rect(r.x + 6.0, r.y, r.w - 12.0, r.h);
        self.segments(
            rect(r.x, r.y + 4.0, r.w, 34.0),
            &[("Difference", Act::DateMode(false)), ("Add or subtract", Act::DateMode(true))],
            d.add as usize,
        );
        let mut y = r.y + 58.0;
        let n = if d.add { 1 } else { 2 };
        for (i, name) in ["From", "To"].iter().enumerate().take(n) {
            self.a.text(false, name, 13.0, r.x + 2.0, y + 12.0, th.dim);
            let b = rect(r.x, y + 19.0, r.w, 38.0);
            let c = self.button(b, Act::Open(Popup::Calendar(i)), Look::Number, true);
            self.a.icon("date", b.x + 20.0, b.mid().1, 17.0, c);
            self.a.fit(false, &d.from[i].long(), 15.0, b.x + 40.0, b.mid().1 + 5.4, b.w - 48.0, c);
            y += 72.0;
        }
        if d.add {
            self.segments(
                rect(r.x, y, r.w, 34.0),
                &[("Add", Act::Subtract(false)), ("Subtract", Act::Subtract(true))],
                d.subtract as usize,
            );
            y += 46.0;
            let w = (r.w + 8.0) / 3.0;
            for (i, name) in ["Years", "Months", "Days"].iter().enumerate() {
                let x = r.x + w * i as f32;
                self.a.text(false, name, 13.0, x + 2.0, y + 12.0, th.dim);
                let b = rect(x, y + 19.0, w - 8.0, 38.0);
                let c = self.button(b, Act::Field(i), Look::Number, true);
                if d.field == i {
                    self.a.frame(b.inset(0.7), 5.0, th.accent, 1.0, 1.4);
                }
                self.a.center(true, &d.count[i].to_string(), 16.0, b, c);
                for (j, (s, k)) in [("−", -1), ("+", 1)].iter().enumerate() {
                    let q = rect(b.x + (b.w + 3.0) / 2.0 * j as f32, b.y + 42.0, (b.w - 3.0) / 2.0, 30.0);
                    let c = self.button(q, Act::Step(i, *k), Look::Function, true);
                    self.a.center(false, s, 17.0, q, c);
                }
            }
            y += 108.0;
        }
        let out = app.date_result();
        let head = if d.add { "Date" } else { "Difference" };
        self.a.text(false, head, 13.0, r.x + 2.0, y + 12.0, th.dim);
        let mut z = 23.0;
        while self.a.t.width(true, &out[0], z) > r.w - 4.0 && z > 10.0 {
            z -= 0.5;
        }
        self.a.text(true, &out[0], z, r.x + 2.0, y + 42.0, th.text);
        if let Some(s) = out.get(1) {
            self.a.text(false, s, 15.0, r.x + 2.0, y + 66.0, th.dim);
        }
        if let Some(Popup::Calendar(i)) = app.popup {
            let h = 316.0f32.min(r.h - 80.0);
            let y = (r.y + 116.0 + 72.0 * i as f32).min(r.y + r.h - h);
            self.calendar(d.view, d.from[i], rect(r.x, y, r.w.min(340.0), h));
        }
    }
    fn calendar(&mut self, view: Date, sel: Date, r: Rect) {
        let th = self.a.th;
        self.panel(r);
        for (s, n, x) in [
            ("«", -12, r.x + 6.0),
            ("#left", -1, r.x + 38.0),
            ("#right", 1, r.x + r.w - 68.0),
            ("»", 12, r.x + r.w - 36.0),
        ] {
            let b = rect(x, r.y + 6.0, 30.0, 30.0);
            let c = self.button(b, Act::Months(n), Look::Flat, true);
            self.label(s, 15.0, b, c);
        }
        let title = format!("{} {}", MONTHS[view.m as usize - 1], view.y);
        self.a.center(true, &title, 14.5, rect(r.x, r.y + 6.0, r.w, 30.0), th.text);
        let w = (r.w - 12.0) / 7.0;
        let h = (r.h - 66.0) / 6.0;
        let first = Date::new(view.y, view.m, 1);
        let lead = first.weekday();
        for (i, s) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
            self.a.center(false, s, 12.0, rect(r.x + 6.0 + w * i as f32, r.y + 38.0, w, 20.0), th.dim);
        }
        let today = Date::today();
        for d in 1..=month_len(view.y, view.m) {
            let i = lead + d as usize - 1;
            let b = rect(r.x + 6.0 + w * (i % 7) as f32, r.y + 60.0 + h * (i / 7) as f32, w, h).inset(1.5);
            let day = Date::new(view.y, view.m, d);
            let look = if day == sel { Look::Accent } else { Look::Flat };
            let c = self.button(b, Act::Day(day.number()), look, true);
            if day == today && day != sel {
                self.a.frame(b.inset(0.7), 5.0, th.accent, 1.0, 1.2);
            }
            self.a.center(false, &d.to_string(), 14.0, b, c);
        }
    }

    // ------------------------------------------------------------ settings

    fn settings(&mut self, r: Rect) {
        let app = self.app;
        let s = app.calc.setup;
        let digits = app.sci.unwrap_or(s.digits);
        let th = self.a.th;
        let set = Act::Set;
        type Line<'a> = (&'a str, Vec<(&'a str, Act)>, usize);
        let mut lines: Vec<Line> = vec![
            ("Appearance", vec![("System", set(Opt::Look, 0)), ("Dark", set(Opt::Look, 1)), ("Light", set(Opt::Look, 2))], app.look as usize),
            ("Accent color", vec![], 0),
            ("Always on top", vec![("Off", set(Opt::Pin, 0)), ("On", set(Opt::Pin, 1))], app.pinned as usize),
            ("Angle unit", vec![("Degrees", set(Opt::Angle, 0)), ("Radians", set(Opt::Angle, 1)), ("Gradians", set(Opt::Angle, 2))], s.angle as usize),
        ];
        let (format, places) = match digits {
            Digits::Norm1 => (0, None),
            Digits::Norm2 => (1, None),
            Digits::Fix(n) => (2, Some(n)),
            Digits::Sci(n) => (3, Some(n)),
        };
        lines.push((
            "Number format",
            vec![("Norm 1", set(Opt::Format, 0)), ("Norm 2", set(Opt::Format, 1)), ("Fixed", set(Opt::Format, 2)), ("Scientific", set(Opt::Format, 3))],
            format,
        ));
        if let Some(n) = places {
            let names = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
            let title = if format == 2 { "Decimal places" } else { "Significant digits (0 is 10)" };
            let v = (0..10).map(|i| (names[i], set(Opt::Places, i as u8))).collect();
            lines.push((title, v, n as usize));
        }
        lines.extend([
            ("Decimal mark", vec![("1.5", set(Opt::Mark, 0)), ("1,5", set(Opt::Mark, 1))], s.comma as usize),
            ("Entry", vec![("Textbook", set(Opt::Textbook, 0)), ("One line", set(Opt::Textbook, 1))], !s.math as usize),
            ("Fractions", vec![("7/3", set(Opt::Mixed, 0)), ("2 1/3", set(Opt::Mixed, 1))], s.mixed as usize),
            ("Complex results", vec![("a+bi", set(Opt::Polar, 0)), ("r∠θ", set(Opt::Polar, 1))], s.polar as usize),
            ("Frequency column in statistics", vec![("Off", set(Opt::Freq, 0)), ("On", set(Opt::Freq, 1))], s.freq as usize),
        ]);
        lines.push((
            "Check for updates daily",
            vec![("Off", set(Opt::Updates, 0)), ("On", set(Opt::Updates, 1))],
            app.auto_update as usize,
        ));
        let (state, button, act) = match &app.update {
            Update::Unknown => ("Updates come from GitHub".to_string(), "Check now", Act::CheckUpdate),
            Update::Checking => ("Checking…".into(), "Check now", Act::CheckUpdate),
            Update::Current => ("This is the latest version".into(), "Check now", Act::CheckUpdate),
            Update::Failed => ("Could not check. Try again later.".into(), "Check now", Act::CheckUpdate),
            Update::Ready(v) => (format!("Version {v} is available"), "Download", Act::GetUpdate),
        };
        let h = 70.0;
        self.thumb(r, 3, h * lines.len() as f32 + 206.0);
        let at = self.scroll[3].at;
        self.inside(r, |p| {
            let w = (r.w - 22.0).min(460.0);
            let x = r.x + 8.0;
            let mut y = r.y + 2.0 - at;
            let ready = act == Act::GetUpdate;
            p.a.text(true, &format!("voidcalc {VERSION}"), 14.0, x, y + 18.0, th.text);
            p.a.fit(false, &state, 12.5, x, y + 37.0, w - 110.0, if ready { th.accent } else { th.dim });
            let b = rect(x + w - 100.0, y + 7.0, 100.0, 32.0);
            let look = if ready { Look::Accent } else { Look::Function };
            let c = p.button(b, act, look, app.update != Update::Checking);
            p.a.center(false, button, 13.0, b, c);
            y += 56.0;
            for (name, items, sel) in &lines {
                p.a.text(false, name, 13.5, x, y + 15.0, th.text);
                let b = rect(x, y + 23.0, w, 33.0);
                if items.is_empty() {
                    for (i, a) in ACCENTS.iter().enumerate() {
                        let q = rect(x + 42.0 * i as f32, b.y, 33.0, 33.0);
                        p.button(q, Act::Set(Opt::Accent, i as u8), Look::Flat, true);
                        let (cx, cy) = q.mid();
                        p.a.dot(cx, cy, 12.0, if th.dark { a.1 } else { a.2 });
                        if app.accent == i {
                            p.a.icon("check", cx, cy, 14.0, th.on_accent);
                        }
                    }
                } else {
                    p.segments(b, items, *sel);
                }
                y += h;
            }
            let b = rect(x, y + 6.0, w, 35.0);
            let c = p.button(b, Act::Set(Opt::Clear, 0), if app.sure { Look::Accent } else { Look::Function }, true);
            let s = if app.sure { "Click again to clear everything" } else { "Clear history, memory and settings" };
            p.a.center(false, s, 13.5, b, c);
            p.a.text(true, &format!("voidcalc {VERSION}"), 13.5, x, y + 70.0, th.text);
            p.a.text(false, "Free and open source (MIT), by y0u553fcsx", 12.0, x, y + 89.0, th.dim);
            p.a.text(false, "github.com/y0u553fcsx/Voidcalc", 12.0, x, y + 106.0, th.dim);
        });
    }
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let m = |i: usize| (a[i] as f32 * (1.0 - k) + b[i] as f32 * k) as u8;
    [m(0), m(1), m(2)]
}
