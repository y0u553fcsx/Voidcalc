//! The area above the keys: expression, result, menus, prompts and data tables.

use crate::app::Act;
use crate::art::{rect, Art, Rect};
use crate::calc::*;
use crate::editor::Editor;
use crate::eval::{Out, Val};
use crate::lang::{t as tr, tf};
use crate::num::Num;
use crate::stat::Reg;
use crate::tables::{conversion_label, CONSTANTS};
use crate::typeset::{hcat, row, text, var_name, Style, Tb};
use crate::view;

pub type Hits = Vec<(Rect, Act)>;

/// The largest size between `max` and `min` at which `f` fits the box.
fn best(w: f32, h: f32, max: f32, min: f32, f: impl Fn(f32) -> Tb) -> Tb {
    let mut z = max;
    loop {
        let b = f(z);
        if z <= min || (b.w <= w && b.height() <= h) {
            return b;
        }
        z = (z * 0.92).max(min);
    }
}

/// Right-aligned, vertically centred on the box; too wide content keeps its start visible.
fn put(a: &mut Art, b: &Tb, r: Rect, dim: bool) {
    let c = if dim { a.th.dim } else { a.th.text };
    let x = (r.x + r.w - b.w).max(r.x);
    let y = r.y + (r.h - b.height()).max(0.0) / 2.0 + b.up;
    a.clipped(r, |a| a.math(b, x, y, c));
}

struct Screenful<'a, 'b> {
    a: &'a mut Art<'b>,
    c: &'a Calc,
    blink: bool,
    hits: &'a mut Hits,
    hover: Act,
}

pub fn draw(a: &mut Art, c: &Calc, r: Rect, blink: bool, hover: Act, hits: &mut Hits) {
    Screenful { a, c, blink, hits, hover }.draw(r);
}

/// Expression being edited, scrolled so that the cursor stays in view.
pub fn edit(a: &mut Art, e: &Editor, prefix: &str, r: Rect, max: f32, comma: bool, blink: bool) {
    let lay = |t: &crate::art::Type, z| {
        let st = Style { size: z, comma };
        hcat([text(t, prefix, z), row(t, &e.root, st, Some((&e.path[..], e.pos)))])
    };
    let b = best(r.w - 6.0, r.h, max, max * 0.53, |z| lay(a.t, z));
    let (cx, cy, ch) = b.cur.unwrap_or((b.w, 0.0, 0.0));
    let mut x = r.x + r.w - 3.0 - b.w;
    if b.w > r.w - 6.0 {
        // Prefer showing the end, but never lose the cursor.
        x = x.max(r.x + r.w * 0.2 - cx).min(r.x + 3.0);
    }
    let mut y = r.y + (r.h - b.height()) / 2.0 + b.up;
    if b.height() > r.h {
        y = (r.y + r.h / 2.0 - cy - ch / 2.0).clamp(r.y + r.h - b.down, r.y + b.up);
    }
    let th = a.th;
    a.clipped(r, |a| {
        a.math(&b, x, y, th.text);
        if blink {
            a.fill(rect(x + cx - 0.8, y + cy, 1.7, ch), 0.8, th.accent, 1.0);
        }
    });
}

impl Screenful<'_, '_> {
    fn draw(&mut self, r: Rect) {
        let c = self.c;
        let s = &c.setup;
        let th = self.a.th;
        let clear = &[("c", if self.keypad() { "AC" } else { "C" })];
        // The scientific pages have a status line for this.
        if !self.keypad() && !(c.env.var('M').re.is_zero() && c.env.var('M').im.is_zero()) {
            self.a.text(true, "M", 11.0, r.x, r.y + 10.0, th.dim);
        }
        if c.stmt.0 + 1 < c.stmt.1 && matches!(c.screen, Screen::Result(_)) {
            let t = tf("{n} of {m}  (= for next)", &[("n", &(c.stmt.0 + 1).to_string()), ("m", &c.stmt.1.to_string())]);
            self.a.text(false, &t, 11.0, r.x + 16.0, r.y + 10.0, th.dim);
        }
        let fx = if c.mode == Mode::Table { "f(x) = " } else { "" };
        let top = rect(r.x, r.y, r.w, r.h * 0.36);
        let low = rect(r.x, r.y + r.h * 0.38, r.w, r.h * 0.62);
        match &c.screen {
            Screen::Off => {}
            Screen::Edit if c.ed.is_empty() && fx.is_empty() => {
                let b = text(self.a.t, "0", (r.h * 0.42).min(46.0));
                put(self.a, &b, low, false);
            }
            Screen::Edit => edit(self.a, &c.ed, fx, r, 32.0, s.comma, self.blink),
            Screen::Result(x) => {
                if let Some(cells) = array(x) {
                    self.expr(rect(r.x + 60.0, r.y, r.w - 60.0, 22.0), 14.0);
                    let body = rect(r.x, r.y + 24.0, r.w, r.h - 24.0);
                    let heads = vec![String::new(); cells[0].len()];
                    return self.table(&heads, &cells, c.sel, body, x.form, None, false);
                }
                self.expr(top, 19.0);
                let b = best(low.w, low.h, 44.0, 13.0, |z| view::result(self.a.t, x, c.radix, z, s));
                put(self.a, &b, low, false);
            }
            Screen::Solved(v, x, d) => {
                self.expr(top, 19.0);
                let f = |z| {
                    let t = &*self.a.t;
                    hcat([text(t, &format!("{} = ", var_name(*v)), z), view::decimal(t, x, z, s)])
                };
                let b = best(low.w, low.h - 18.0, 38.0, 13.0, f);
                put(self.a, &b, rect(low.x, low.y, low.w, low.h - 18.0), false);
                let t = &*self.a.t;
                let b = hcat([text(t, "left − right = ", 12.0), view::decimal(t, d, 12.0, s)]);
                put(self.a, &b, rect(low.x, low.y + low.h - 18.0, low.w, 18.0), true);
            }
            Screen::Error(e, _) => {
                let name = match e {
                    crate::num::Er::Math => "Math error",
                    crate::num::Er::Syntax => "Syntax error",
                    crate::num::Er::Argument => "Argument error",
                    crate::num::Er::Dimension => "Dimension error",
                    crate::num::Er::Variable => "No variable to solve for",
                    crate::num::Er::CantSolve => "No solution found",
                    crate::num::Er::TimeOut => "Takes too long",
                };
                self.message(tr(name), &tf("Press an arrow to fix it, or {c} to clear", clear), r);
            }
            Screen::Message(m) => {
                let m = match *m {
                    "No-Solution" => "No solution",
                    "Infinite Sol" => "Infinitely many solutions",
                    "Insufficient MEM" => "At most 30 rows",
                    m => m,
                };
                self.message(tr(m), &tf("Press {c} to go back", clear), r);
            }
            Screen::Confirm(_) => self.message(tr("Clear?"), &tf("Press = to confirm, {c} to cancel", clear), r),
            Screen::Pick(conv, first, page) => self.pick(*conv, *first, *page, r),
            Screen::Menu(m, page) => self.menu(*m, *page, r),
            Screen::Ask(q) => {
                self.expr(top, 19.0);
                let (v, name) = (q.vars[q.i], var_name(q.vars[q.i]));
                let last = q.solve && q.i + 1 == q.vars.len();
                let label = if last { tf("Solve for {x}, starting at", &[("x", &name.to_string())]) } else { format!("{name} =") };
                self.prompt(&label, &c.env.var(v).re, &q.entry, low);
            }
            Screen::Range(i, e) => {
                let b = best(top.w, top.h, 19.0, 11.0, |z| {
                    let st = Style { size: z, comma: s.comma };
                    hcat([text(self.a.t, fx, z), row(self.a.t, &c.ed.root, st, None)])
                });
                put(self.a, &b, top, true);
                self.prompt(tr(["Start at x =", "End at x =", "Step"][*i]), &c.range[*i], e, low);
            }
            Screen::Roots { list, i, form } => {
                let h = r.h / list.len() as f32;
                for (j, (name, x)) in list.iter().enumerate() {
                    let line = rect(r.x, r.y + h * j as f32, r.w, h).inset(1.0);
                    if j == *i && list.len() > 1 {
                        self.a.fill(line, 6.0, th.text, 0.06);
                    }
                    let f = |z| {
                        let t = &*self.a.t;
                        let v = view::complex(t, x, *form, s.mixed, s.polar, z, s);
                        hcat([text(t, &format!("{} = ", name.to_lowercase()), z), v])
                    };
                    let b = best(line.w - 16.0, line.h - 4.0, 28.0, 11.0, f);
                    put(self.a, &b, rect(line.x + 8.0, line.y, line.w - 16.0, line.h), false);
                }
            }
            Screen::Grid(g) => self.grid(g, r),
            Screen::Table { rows, r: i, c: j } => {
                let cells: Vec<Vec<Option<Num>>> =
                    rows.iter().map(|(x, y)| vec![Some(x.clone()), y.clone()]).collect();
                self.table(&["x".into(), "f(x)".into()], &cells, (*i, *j), r, Form::Dec, None, true);
            }
        }
    }

    fn message(&mut self, title: &str, hint: &str, r: Rect) {
        let (text, dim) = (self.a.th.text, self.a.th.dim);
        let mut z = 26.0;
        while self.a.t.width(true, title, z) > r.w && z > 10.0 {
            z -= 1.0;
        }
        let y = r.y + r.h * 0.5;
        self.a.right(true, title, z, r.x + r.w, y, text);
        self.a.right(false, hint, 12.5, r.x + r.w, y + 24.0, dim);
    }
    /// The finished expression, small and grey.
    fn expr(&mut self, r: Rect, max: f32) {
        let c = self.c;
        let b = best(r.w, r.h, max, 11.0, |z| {
            let st = Style { size: z, comma: c.setup.comma };
            hcat([row(self.a.t, &c.ed.root, st, None), text(self.a.t, &c.suffix, z)])
        });
        put(self.a, &b, r, true);
    }
    fn prompt(&mut self, label: &str, value: &Num, entry: &Editor, r: Rect) {
        let dim = self.a.th.dim;
        self.a.text(false, label, 14.0, r.x, r.y + 14.0, dim);
        let body = rect(r.x, r.y + 18.0, r.w, r.h - 18.0);
        if entry.is_empty() {
            let b = best(body.w, body.h, 34.0, 13.0, |z| view::decimal(self.a.t, value, z, &self.c.setup));
            put(self.a, &b, body, false);
        } else {
            edit(self.a, entry, "", body, 32.0, self.c.setup.comma, self.blink);
        }
    }

    /// Drawn above the scientific keypad.
    fn keypad(&self) -> bool {
        !self.c.simple && self.c.mode != Mode::Base
    }
    /// Arrows to the other pages of a menu.
    fn pager(&mut self, page: usize, pages: usize, r: Rect) {
        if pages < 2 {
            return;
        }
        let th = self.a.th;
        for (k, name, dx) in [(Key::Up, "up", 48.0), (Key::Down, "down", 20.0)] {
            let b = rect(r.x + r.w - dx - 8.0, r.y - 5.0, 26.0, 22.0);
            let (x, y) = b.mid();
            let live = if k == Key::Up { page > 0 } else { page + 1 < pages };
            self.a.icon(name, x, y, 13.0, if live { th.text } else { th.line });
            self.hits.push((b, Act::Key(k)));
        }
    }
    /// The numbered constants or conversions, for a click or two digits.
    fn pick(&mut self, conv: bool, first: Option<u8>, page: usize, r: Rect) {
        let th = self.a.th;
        let what = tr(if conv { "Conversion" } else { "Constant" });
        let n = first.map_or(String::new(), |d| d.to_string());
        self.a.text(true, &format!("{what} 01–40: {n}_"), 12.5, r.x, r.y + 12.0, th.dim);
        let each = if conv { 4 } else { 6 };
        self.pager(page, 40usize.div_ceil(each), r);
        let (y0, gap) = (r.y + 20.0, 4.0);
        let (w, h) = ((r.w + gap) / 2.0, ((r.y + r.h - y0 + gap) / (each / 2) as f32).min(44.0));
        for (i, code) in (page * each + 1..=40).take(each).enumerate() {
            let b = rect(r.x + w * (i % 2) as f32, y0 + h * (i / 2) as f32, w - gap, h - gap);
            let act = Act::Code(code as u8);
            let c = if self.hover == act { th.number } else { th.function };
            self.a.fill(b, 5.0, c, 1.0);
            let y = b.mid().1;
            self.a.text(false, &format!("{code:02}"), 11.0, b.x + 8.0, y + 4.0, th.dim);
            let s = if conv { conversion_label(code as u8) } else { CONSTANTS[code - 1].0.into() };
            let room = if conv { b.w - 36.0 } else { 30.0 };
            let t = best(room, b.h, 14.5, 8.0, |z| text(self.a.t, &s, z));
            self.a.math(&t, b.x + 28.0, y, th.text);
            if !conv {
                self.a.fit(false, tr(CONSTANTS[code - 1].1), 11.0, b.x + 62.0, y + 4.0, b.w - 68.0, th.dim);
            }
            self.hits.push((b, act));
        }
    }

    fn menu(&mut self, m: Menu, page: usize, r: Rect) {
        let title = match m {
            Menu::Mode => "Mode",
            Menu::Setup => "Setup",
            Menu::StatType => "Choose the data or regression",
            Menu::Stat => "Statistics",
            Menu::StatEdit => "Edit data",
            Menu::StatSum => "Sums",
            Menu::StatVar => "Mean and deviation",
            Menu::StatMinMax => "Minimum and maximum",
            Menu::StatDistr => "Normal distribution",
            Menu::StatReg => "Regression",
            Menu::Eqn => "Choose an equation",
            Menu::Matrix => "Matrix",
            Menu::MatPick(true) => "Size of which matrix?",
            Menu::MatPick(false) => "Edit which matrix?",
            Menu::MatDim(_) => "Rows × columns",
            Menu::Vector => "Vector",
            Menu::VctPick(true) => "Size of which vector?",
            Menu::VctPick(false) => "Edit which vector?",
            Menu::VctDim(_) => "Dimensions",
            Menu::Cmplx => "Complex",
            _ => "Choose",
        };
        let th = self.a.th;
        self.a.text(true, tr(title), 12.5, r.x, r.y + 12.0, th.dim);
        let pages = self.c.menu_items(m);
        self.pager(page, pages.len(), r);
        let items = &pages[page];
        let cols = match (m, items.len()) {
            (Menu::Eqn, _) => 1,
            (_, n) if n <= 3 => n.max(1),
            (_, 4) => 2,
            (_, n) if n <= 6 => 3,
            _ => 4,
        };
        let rows = items.len().div_ceil(cols);
        let (y0, gap) = (r.y + 20.0, 4.0);
        let (w, h) = (
            (r.w + gap) / cols as f32,
            ((r.y + r.h - y0 + gap) / rows as f32).min(44.0),
        );
        for (i, label) in items.iter().enumerate() {
            let b = rect(r.x + w * (i % cols) as f32, y0 + h * (i / cols) as f32, w - gap, h - gap);
            let act = Act::Item(i as u8 + 1);
            let c = if self.hover == act { th.number } else { th.function };
            self.a.fill(b, 5.0, c, 1.0);
            let t = best(b.w - 8.0, b.h, 14.5, 9.0, |z| text(self.a.t, &pretty(m, label), z));
            let (x, y) = b.mid();
            self.a.math(&t, x - t.w / 2.0, y, th.text);
            self.hits.push((b, act));
        }
    }

    fn grid(&mut self, g: &Grid, r: Rect) {
        let stats = &self.c.env.stats;
        let mut cells: Vec<Vec<Option<Num>>> =
            g.cells.iter().map(|r| r.iter().cloned().map(Some).collect()).collect();
        let names = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let heads = match g.kind {
            GridKind::Eqn(1 | 3) => names(&["a", "b", "c"]),
            GridKind::Eqn(_) => names(&["a", "b", "c", "d"]),
            GridKind::Stat => {
                let mut h = names(&["x"]);
                if stats.kind != Reg::OneVar {
                    h.push("y".into());
                }
                if self.c.setup.freq {
                    h.push("freq".into());
                }
                cells.push(vec![None; h.len()]);
                h
            }
            _ => vec![String::new(); cells[0].len()],
        };
        self.table(&heads, &cells, (g.r, g.c), r, Form::Dec, Some(&g.entry), true);
        let title = match g.kind {
            GridKind::Mat(i) => format!("Mat{}", (b'A' + i) as char),
            GridKind::Vct(i) => format!("Vct{}", (b'A' + i) as char),
            GridKind::Eqn(_) => tr("= to solve").into(),
            GridKind::Stat => tf("{c} when done", &[("c", "AC")]),
        };
        let dim = self.a.th.dim;
        self.a.text(false, &title, 12.0, r.x + 2.0, r.y + r.h - 8.0, dim);
    }

    /// A table with the selected cell spelled out, or edited, underneath.
    #[allow(clippy::too_many_arguments)]
    fn table(
        &mut self,
        heads: &[String],
        cells: &[Vec<Option<Num>>],
        sel: (usize, usize),
        r: Rect,
        form: Form,
        entry: Option<&Editor>,
        click: bool,
    ) {
        let th = self.a.th;
        let s = &self.c.setup;
        let foot = (r.h * 0.26).clamp(24.0, 40.0);
        let plain = heads.iter().all(|h| h.is_empty());
        let head = if plain { 0.0 } else { 17.0 };
        let body = r.h - foot - head;
        let show = ((body / 21.0) as usize).max(1).min(cells.len());
        let h = (body / show as f32).min(28.0);
        let first = sel.0.saturating_sub(show - 1).min(cells.len() - show);
        let side = if cells.len() > 1 { 22.0 } else { 0.0 };
        let w = (r.w - side) / heads.len() as f32;
        for (j, t) in heads.iter().enumerate() {
            let b = rect(r.x + side + w * j as f32, r.y - 2.0, w, head);
            self.a.center(true, t, 12.0, b, th.dim);
        }
        for (i, line) in cells.iter().enumerate().skip(first).take(show) {
            let y = r.y + head + h * (i - first) as f32;
            if side > 0.0 {
                self.a.right(false, &(i + 1).to_string(), 10.5, r.x + side - 7.0, y + h / 2.0 + 3.5, th.dim);
            }
            for (j, v) in line.iter().enumerate() {
                let b = rect(r.x + side + w * j as f32, y, w, h).inset(1.5);
                let on = (i, j) == sel;
                self.a.fill(b, 4.0, th.number, if on { 1.0 } else { 0.55 });
                if on {
                    self.a.frame(b.inset(0.6), 3.5, th.accent, 1.0, 1.4);
                }
                let max = ((b.w - 10.0) / 8.0).max(3.0) as usize;
                let t = match v {
                    Some(n) => view::cell_text(n, max, s.comma),
                    None if entry.is_none() => tr("error").into(),
                    None => String::new(),
                };
                self.a.right(false, &t, 13.0, b.x + b.w - 6.0, y + h / 2.0 + 4.7, th.text);
                if click {
                    self.hits.push((b, Act::Cell(i, j)));
                }
            }
        }
        let line = rect(r.x + 74.0, r.y + r.h - foot, r.w - 74.0, foot);
        if let Some(e) = entry.filter(|e| !e.is_empty()) {
            return edit(self.a, e, "", line, 24.0, s.comma, self.blink);
        }
        if let Some(n) = &cells[sel.0.min(cells.len() - 1)][sel.1.min(heads.len() - 1)] {
            let b = best(line.w, line.h, 24.0, 10.0, |z| view::number(self.a.t, n, form, false, z, s));
            put(self.a, &b, line, false);
        }
    }
}

/// Matrix and vector results as table cells.
fn array(s: &Shown) -> Option<Vec<Vec<Option<Num>>>> {
    match &s.out {
        Out::One(Val::M(m)) => {
            Some(m.d.chunks(m.c).map(|r| r.iter().cloned().map(Some).collect()).collect())
        }
        Out::One(Val::V(v)) => Some(vec![v.iter().cloned().map(Some).collect()]),
        _ => None,
    }
}

/// Friendlier wording for the calculator's terse menu entries.
fn pretty(m: Menu, s: &str) -> String {
    let equations = |s: &str, n: &str| format!("{s}   {}", tf("({n} equations)", &[("n", n)]));
    tr(match (m, s) {
        (Menu::StatType, "1-VAR") => "One variable",
        (Menu::StatType, "A+BX") => "a + bx",
        (Menu::StatType, "_+CX^{2}") => "… + cx^{2}",
        (Menu::StatType, "ln X") => "a + b ln x",
        (Menu::StatType, "e^X") => "ae^{bx}",
        (Menu::StatType, "A·B^X") => "ab^{x}",
        (Menu::StatType, "A·X^B") => "ax^{b}",
        (Menu::StatType, "1/X") => "a + b/x",
        (Menu::Stat, "Sum") => "Sums",
        (Menu::Stat, "Var") => "Mean, σ",
        (Menu::Stat, "MinMax") => "Min, max",
        (Menu::Stat, "Distr") => "Normal",
        (Menu::Stat, "Reg") => "Regression",
        (Menu::StatEdit, "Ins") => "Insert a row",
        (Menu::StatEdit, "Del-A") => "Delete all",
        (Menu::Matrix | Menu::Vector, "Dim") => "Size",
        (Menu::Matrix | Menu::Vector, "Data") => "Edit",
        (Menu::Matrix, "Trn") => "Transpose",
        (Menu::Matrix, "det") => "Determinant",
        (Menu::Vector, "Dot") => "Dot product",
        (Menu::Eqn, "a_{n}X+b_{n}Y=c_{n}") => return equations("ax + by = c", "2"),
        (Menu::Eqn, "a_{n}X+b_{n}Y+c_{n}Z=d_{n}") => return equations("ax + by + cz = d", "3"),
        (Menu::Eqn, "aX^{2}+bX+c=0") => "ax^{2} + bx + c = 0",
        (Menu::Eqn, "aX^{3}+bX^{2}+cX+d=0") => "ax^{3} + bx^{2} + cx + d = 0",
        _ => return s.into(),
    })
    .into()
}
