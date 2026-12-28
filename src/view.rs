//! Turns calculator state into the picture on the LCD.

use crate::calc::*;
use crate::editor::Editor;
use crate::eval::{self, Out, Val};
use crate::lcd::{fraction, glyph, hcat, radical, row, text, Bmp, Style, H, W};
use crate::num::*;
use crate::tables;

/// The matrix plus the fixed symbols on the status line.
#[derive(PartialEq, Clone)]
pub struct Lcd {
    pub dots: Bmp,
    pub status: Vec<(&'static str, bool)>,
    pub on: bool,
}

fn digits_len(n: i128) -> usize {
    n.unsigned_abs().to_string().len()
}

/// Split a value into integer numerator terms over one denominator.
struct Parts {
    /// (coefficient, radicand) pairs.
    terms: Vec<(i128, i128)>,
    den: i128,
    pi: bool,
}

/// The exact form of `n`, if it fits what the calculator is willing to show.
fn parts(n: &Num) -> Option<Parts> {
    let t = &n.e.as_ref()?.0;
    if t.is_empty() {
        return Some(Parts { terms: vec![(0, 1)], den: 1, pi: false });
    }
    let pi = t[0].p == 1;
    if t.len() > 2 || (pi && (t.len() > 1 || t[0].r != 1)) {
        return None;
    }
    let mut den = 1i128;
    for x in t {
        den = den.checked_mul(Rat::new(den, x.c.d)?.d)?;
    }
    let mut terms: Vec<_> = t.iter().map(|x| (x.c.n * (den / x.c.d), x.r)).collect();
    // Whole number first; otherwise lead with the positive surd.
    if terms.len() == 2 && terms[0].1 != 1 && terms[0].0 < 0 {
        terms.swap(0, 1);
    }
    let surd = terms.iter().any(|t| t.1 != 1);
    let ok = if surd {
        terms.iter().all(|t| t.0.abs() < 1000 && t.1 < 1000) && den < 1000
    } else {
        let len = digits_len(terms[0].0) + if den > 1 { digits_len(den) + 1 } else { 0 };
        len <= if pi { 8 } else { 10 }
    };
    ok.then_some(Parts { terms, den, pi })
}

fn number(s: &str) -> Bmp {
    text(&s.replace('-', "−"), false)
}

fn exact_bmp(n: &Num, mixed: bool) -> Option<Bmp> {
    let Parts { terms, den, pi } = parts(n)?;
    let surd = terms.iter().any(|t| t.1 != 1);
    if !surd {
        let (mut k, neg) = (terms[0].0.abs(), terms[0].0 < 0);
        let mut b = vec![];
        if neg {
            b.push(number("-"));
        }
        if mixed && den > 1 && k > den {
            b.push(number(&(k / den).to_string()));
            k %= den;
        }
        if den > 1 {
            b.push(fraction(&number(&k.to_string()), &number(&den.to_string())));
        } else if !(pi && k == 1) {
            b.push(number(&k.to_string()));
        }
        if pi {
            b.push(text("π", false));
        }
        return Some(hcat(&b));
    }
    // One negative term keeps its sign in front of the fraction.
    let lead_neg = terms.len() == 1 && terms[0].0 < 0;
    let mut b = vec![];
    for (i, (k, r)) in terms.iter().enumerate() {
        if *k < 0 && !lead_neg {
            b.push(if i == 0 { number("-") } else { text("-", false) });
        } else if i > 0 {
            b.push(text("+", false));
        }
        let k = k.abs();
        if k != 1 || *r == 1 {
            b.push(number(&k.to_string()));
        }
        if *r != 1 {
            b.push(radical(&number(&r.to_string()), None));
        }
    }
    let mut all = hcat(&b);
    if den > 1 {
        all = fraction(&all, &number(&den.to_string()));
    }
    Some(if lead_neg { hcat(&[number("-"), all]) } else { all })
}

fn dec_text(d: &Dec, comma: bool) -> String {
    let m = d.m.replace('-', "−");
    let m = if comma { m.replace('.', ",") } else { m };
    match d.e {
        Some(e) => format!("{m}_{{×10}}^{{{e}}}"),
        None => m,
    }
}

fn dec_bmp(n: &Num, s: &Setup) -> Bmp {
    text(&dec_text(&format_dec(n.v, s.digits), s.comma), false)
}

fn num_bmp(n: &Num, form: Form, mixed: bool, s: &Setup) -> Bmp {
    match form {
        Form::Exact => exact_bmp(n, mixed).filter(|b| b.w < W - 2),
        Form::Dms => format_dms(n.v).map(|t| {
            let t = if s.comma { t.replace('.', ",") } else { t };
            number(&t)
        }),
        Form::Eng(e) => Some(text(&dec_text(&format_eng(n.v, e, s.digits), s.comma), false)),
        Form::Dec => None,
    }
    .unwrap_or_else(|| dec_bmp(n, s))
}

fn values(s: &Shown) -> Vec<&Num> {
    match &s.out {
        Out::One(Val::C(c)) => vec![&c.re, &c.im],
        Out::One(Val::M(m)) => m.d.iter().collect(),
        Out::One(Val::V(v)) => v.iter().collect(),
        Out::Two(_, a, _, b) => vec![a, b],
    }
}

/// Whether the exact form differs from plain decimals at all.
pub fn has_exact(s: &Shown) -> bool {
    values(s).iter().any(|n| parts(n).is_some() && n.as_int().is_none())
}

pub fn any_exact(s: &Shown) -> bool {
    values(s).iter().any(|n| !n.is_zero() && parts(n).is_some()) || values(s).iter().all(|n| n.is_zero())
}

fn stack(a: Bmp, b: Bmp) -> Bmp {
    let w = a.w.max(b.w);
    let mut out = Bmp::new(w, a.h + b.h + 2, a.ax);
    out.blit(&a, w - a.w, 0);
    out.blit(&b, w - b.w, a.h + 2);
    out
}

fn complex_bmp(c: &Cx, form: Form, mixed: bool, polar: bool, s: &Setup) -> Bmp {
    if c.is_real() && !(polar && c.re.v < 0.0) {
        return num_bmp(&c.re, form, mixed, s);
    }
    // Either both parts are exact or neither is.
    let pick = |a: &Num, b: &Num| {
        if form == Form::Exact && (parts(a).is_none() || parts(b).is_none()) {
            Form::Dec
        } else {
            form
        }
    };
    if polar {
        if let (Ok(r), Ok(t)) = (c.abs(), c.arg(s.angle)) {
            let f = pick(&r, &t);
            let a = num_bmp(&r, f, mixed, s);
            let b = hcat(&[text("∠", false), num_bmp(&t, f, mixed, s)]);
            return if a.w + b.w < W - 2 { hcat(&[a, b]) } else { stack(a, b) };
        }
    }
    let f = pick(&c.re, &c.im);
    let one = c.im.abs().as_int() == Some(1) && f == Form::Exact;
    let i = text("ⅈ", false);
    let im = if one { i } else { hcat(&[num_bmp(&c.im.abs(), f, mixed, s), i]) };
    if c.re.is_zero() {
        return if c.im.v < 0.0 { hcat(&[number("-"), im]) } else { im };
    }
    let im = hcat(&[text(if c.im.v < 0.0 { "-" } else { "+" }, false), im]);
    let re = num_bmp(&c.re, f, mixed, s);
    if re.w + im.w < W - 2 {
        hcat(&[re, im])
    } else {
        stack(re, im)
    }
}

/// A value squeezed into `w` characters for a table cell.
fn cell_text(n: &Num, w: usize, comma: bool) -> String {
    let fit = |s: String| (s.chars().count() <= w).then_some(s);
    if let Some(r) = n.as_rat() {
        if r.d == 1 {
            if let Some(s) = fit(r.n.to_string()) {
                return s.replace('-', "−");
            }
        } else if let Some(s) = fit(format!("{}⌟{}", r.n, r.d)) {
            return s.replace('-', "−");
        }
    }
    let mut s = String::from("...");
    for sig in (1..=10).rev() {
        let e = format!("{:.*e}", sig - 1, n.v);
        let v: f64 = e.parse().unwrap_or(n.v);
        let d = format_dec(v, Digits::Norm1);
        let t = match d.e {
            Some(e) => format!("{}E{e}", d.m),
            None => d.m,
        };
        if let Some(t) = fit(t) {
            s = t;
            break;
        }
    }
    let s = s.replace('-', "−");
    if comma {
        s.replace('.', ",")
    } else {
        s
    }
}

struct Canvas<'a> {
    b: Bmp,
    s: &'a Setup,
    blink: bool,
}

impl Canvas<'_> {
    fn put(&mut self, x: i32, y: i32, s: &str) {
        let t = text(s, false);
        self.b.blit(&t, x, y + 3 - t.ax);
    }
    fn right(&mut self, y: i32, b: &Bmp) {
        self.b.blit(b, W - b.w, y);
    }
    /// Draw an expression in a window, scrolled so the cursor is visible.
    fn expr(&mut self, e: &Editor, prefix: &str, y: i32, h: i32, edit: bool) {
        let st = Style { small: false, comma: self.s.comma };
        let r = row(&e.root, st, edit.then_some((&e.path[..], e.pos)));
        let cur = r.cur;
        let p = text(prefix, false);
        let b = hcat(&[p.clone(), r]);
        let mut view = Bmp::new(W, h, 0);
        let (mut ox, mut oy) = (0, 0);
        // Expression baseline shifts when the prefix is taller; hcat keeps the axis.
        if let Some((cx, cy, ch)) = cur.and(b.cur) {
            ox = (cx + 7 - (W - 1)).max(0);
            if b.h > h {
                oy = (cy + ch / 2 - h / 2).clamp(0, b.h - h);
            }
            if self.blink {
                let x = (1 + cx - ox).max(0);
                view.fill(x, cy - oy, 1, ch, true);
            }
        }
        view.cur = None;
        let mut img = b.clone();
        img.cur = None;
        view.blit(&img, 1 - ox, -oy);
        let mid = (b.ax - oy - 3).clamp(0, (h - 7).max(0));
        for (over, x, c) in [(ox > 0, 0, '◀'), (b.w + 1 - ox > W, W - 5, '▶')] {
            if over {
                view.fill(x - 1, mid - 1, 7, 9, false);
                view.blit(&glyph(c, false), x, mid);
            }
        }
        self.b.blit(&view, 0, y);
    }
    /// Input on top, result at the bottom right.
    fn result(&mut self, r: &Bmp) {
        let y = H - r.h;
        self.b.fill(0, y - 1, W, r.h + 1, false);
        self.right(y, r);
    }
    fn prompt(&mut self, label: &str, value: &Num, entry: &Editor) {
        self.put(1, 22, label);
        if entry.is_empty() {
            let b = num_bmp(value, Form::Dec, false, self.s);
            self.right(H - 7 - 3 + (3 - b.ax).min(0), &b);
        } else {
            self.expr(entry, "", 32, 20, true);
        }
    }
}

fn status(c: &Calc) -> Vec<(&'static str, bool)> {
    let s = &c.setup;
    let waiting = |m| matches!(&c.screen, Screen::Menu(x, _) if *x == m);
    vec![
        ("S", c.shift),
        ("A", c.alpha),
        ("M", !c.env.var('M').re.is_zero() || !c.env.var('M').im.is_zero()),
        ("STO", c.sto),
        ("RCL", c.rcl),
        ("STAT", c.mode == Mode::Stat),
        ("CMPLX", c.mode == Mode::Cmplx),
        ("MAT", c.mode == Mode::Matrix),
        ("VCT", c.mode == Mode::Vector),
        ("D", s.angle == Angle::Deg),
        ("R", s.angle == Angle::Rad),
        ("G", s.angle == Angle::Gra),
        ("FIX", matches!(s.digits, Digits::Fix(_)) || waiting(Menu::Fix)),
        ("SCI", matches!(s.digits, Digits::Sci(_)) || waiting(Menu::Sci)),
        ("Math", s.math),
        ("▼", scroll(c).1),
        ("▲", scroll(c).0),
        ("Disp", matches!(c.screen, Screen::Result(_)) && c.stmt.0 + 1 < c.stmt.1),
    ]
}

/// Whether there is more to see above and below.
fn scroll(c: &Calc) -> (bool, bool) {
    match &c.screen {
        Screen::Menu(m, p) => (*p > 0, p + 1 < c.menu_items(*m).len()),
        Screen::Pick(conv, _, p) => (*p > 0, p + 1 < if *conv { 10 } else { 7 }),
        Screen::Roots { list, i, .. } => (*i > 0, i + 1 < list.len()),
        Screen::Result(_) | Screen::Edit => {
            let n = c.history.len();
            let at = match (&c.screen, c.hist_pos) {
                (_, Some(i)) => i,
                (Screen::Result(_), None) => n.saturating_sub(1),
                _ => n,
            };
            (at > 0 && (c.ed.is_empty() || !matches!(c.screen, Screen::Edit)), at + 1 < n)
        }
        _ => (false, false),
    }
}

pub fn render(c: &Calc, blink: bool) -> Lcd {
    let mut v = Canvas { b: Bmp::new(W, H, 0), s: &c.setup, blink };
    let on = !matches!(c.screen, Screen::Off);
    draw(c, &mut v);
    let mut dots = v.b;
    dots.cur = None;
    Lcd { dots, status: if on { status(c) } else { vec![] }, on }
}

fn draw(c: &Calc, v: &mut Canvas) {
    let s = &c.setup;
    let fx = if c.mode == Mode::Table { "f(X)=" } else { "" };
    match &c.screen {
        Screen::Off => {}
        Screen::Edit => {
            let h = if c.mode == Mode::Base { 42 } else { H };
            v.expr(&c.ed, fx, 0, h, true);
            radix_label(c, v);
        }
        Screen::Result(r) => {
            v.expr(&c.ed, "", 0, H, false);
            if !c.suffix.is_empty() {
                let st = Style { small: false, comma: s.comma };
                let e = row(&c.ed.root, st, None);
                let t = text(&c.suffix, false);
                let x = (e.w + 1).min(W - t.w);
                let y = (e.ax - 3).max(0);
                v.b.fill(x, y, t.w, 7, false);
                v.b.blit(&t, x, y);
            }
            shown(c, r, v);
            radix_label(c, v);
        }
        Screen::Solved(var, x, d) => {
            v.expr(&c.ed, "", 0, 26, false);
            v.b.fill(0, 28, W, 24, false);
            v.put(1, 31, &format!("{var}="));
            let b = dec_bmp(x, s);
            v.right(34 - b.ax, &b);
            v.put(1, 44, "L-R=");
            let b = dec_bmp(d, s);
            v.right(47 - b.ax, &b);
        }
        Screen::Error(e, _) => {
            v.put(1, 4, e.text());
            v.put(1, 24, "[AC]  :Cancel");
            v.put(1, 36, "[◀][▶]:Goto");
        }
        Screen::Message(m) => v.put(1, 4, m),
        Screen::Menu(m, page) => menu(c, *m, *page, v),
        Screen::Pick(conv, first, page) => pick(*conv, *first, *page, v),
        Screen::Confirm(k) => {
            let what = match k {
                Clear::Setup => "Clear Setup?",
                Clear::Memory => "Clear Memory?",
                Clear::All => "Clear All?",
            };
            v.put(1, 4, what);
            v.put(1, 24, "[=] :Yes");
            v.put(1, 36, "[AC]:Cancel");
        }
        Screen::Ask(a) => {
            v.expr(&c.ed, "", 0, 20, false);
            v.b.fill(0, 20, W, 32, false);
            let var = a.vars[a.i];
            let label = if a.solve && a.i + 1 == a.vars.len() {
                format!("Solve for {var}")
            } else {
                format!("{var}?")
            };
            v.prompt(&label, &c.env.var(var).re, &a.entry);
        }
        Screen::Range(i, e) => {
            v.expr(&c.ed, fx, 0, 20, false);
            v.b.fill(0, 20, W, 32, false);
            v.prompt(["Start?", "End?", "Step?"][*i], &c.range[*i], e);
        }
        Screen::Grid(g) => grid(c, g, v),
        Screen::Roots { list, i, form } => {
            let (name, x) = &list[*i];
            v.put(1, 4, &format!("{name}="));
            v.result(&complex_bmp(x, *form, s.mixed, s.polar, s));
        }
        Screen::Table { rows, r, c: col } => {
            let cells: Vec<Vec<Option<&Num>>> =
                rows.iter().map(|(x, y)| vec![Some(x), y.as_ref()]).collect();
            cells_view(v, &["X", "F(X)"], &cells, (*r, *col), "ERROR");
            match cells[*r][*col] {
                Some(n) => {
                    let b = dec_bmp(n, s);
                    v.right(H - 7 - (b.ax - 3).max(0), &b);
                }
                None => v.right(H - 7, &text("ERROR", false)),
            }
        }
    }
}

fn radix_label(c: &Calc, v: &mut Canvas) {
    if c.mode == Mode::Base {
        let l = match c.radix {
            2 => "Bin",
            8 => "Oct",
            16 => "Hex",
            _ => "Dec",
        };
        let y = if matches!(c.screen, Screen::Edit) || c.radix != 2 { H - 7 } else { H - 17 };
        v.put(1, y, l);
    }
}

fn shown(c: &Calc, r: &Shown, v: &mut Canvas) {
    let s = &c.setup;
    let form = r.form;
    match &r.out {
        Out::One(Val::C(z)) if r.int => {
            let t = eval::format_int(z.re.v as i128, c.radix).unwrap_or_default();
            v.result(&number(&t));
        }
        Out::One(Val::C(z)) => v.result(&complex_bmp(z, form, r.mixed, r.polar, s)),
        Out::Two(l, a, m, b) => {
            let f = if parts(a).is_some() && parts(b).is_some() { form } else { Form::Dec };
            let one = |l: &str, n: &Num| hcat(&[text(l, false), num_bmp(n, f, r.mixed, s)]);
            let (x, y) = (one(l, a), one(m, b));
            let both = hcat(&[x.clone(), text(", ", false), y.clone()]);
            let mut b = if both.w < W { both } else { stack(x, y) };
            if b.h > H {
                b.h = H;
            }
            v.result(&b);
        }
        Out::One(Val::M(m)) => {
            let cells: Vec<Vec<Option<&Num>>> =
                m.d.chunks(m.c).map(|r| r.iter().map(Some).collect()).collect();
            matrix(v, "Ans", &cells, c.sel, form, s);
        }
        Out::One(Val::V(x)) => {
            matrix(v, "Ans", &[x.iter().map(Some).collect()], c.sel, form, s);
        }
    }
}

/// A bracketed array with the selected cell spelled out below it.
fn matrix(v: &mut Canvas, name: &str, m: &[Vec<Option<&Num>>], sel: (usize, usize), form: Form, s: &Setup) {
    v.b.fill(0, 0, W, H, false);
    let h = m.len() as i32 * 9 + 1;
    let (x0, y0) = (22, 1);
    let w = (W - x0 - 4) / 3;
    v.put(1, y0 + h / 2 - 4, name);
    let x1 = x0 + w * m[0].len() as i32 + 1;
    for (x, d) in [(x0 - 1, 1), (x1, -1)] {
        v.b.fill(x, y0 - 1, 1, h, true);
        v.b.set(x + d, y0 - 1, true);
        v.b.set(x + d, y0 + h - 2, true);
    }
    for (i, r) in m.iter().enumerate() {
        for (j, n) in r.iter().enumerate() {
            let t = text(&cell_text(n.unwrap(), (w / 6) as usize, s.comma), false);
            let (x, y) = (x0 + 1 + w * j as i32, y0 + 9 * i as i32);
            v.b.blit(&t, x + w - 1 - t.w, y);
            if (i, j) == sel {
                v.b.invert(x, y, w - 1, 8);
            }
        }
    }
    if let Some(n) = m[sel.0.min(m.len() - 1)][sel.1.min(m[0].len() - 1)] {
        let b = num_bmp(n, form, false, s);
        let room = H - (y0 + h);
        let b = if b.h > room { dec_bmp(n, s) } else { b };
        v.right(H - b.h, &b);
    }
}

fn menu(c: &Calc, m: Menu, page: usize, v: &mut Canvas) {
    match m {
        Menu::Fix => return v.put(1, 8, "Fix 0~9?"),
        Menu::Sci => return v.put(1, 8, "Sci 0~9?"),
        Menu::Norm => return v.put(1, 8, "Norm 1~2?"),
        Menu::Contrast => {
            v.put(30, 8, "CONTRAST");
            v.put(8, 24, "LIGHT");
            v.put(94, 24, "DARK");
            v.put(8, 36, "[◀]");
            v.put(100, 36, "[▶]");
            let n = c.setup.contrast as i32;
            v.b.fill(38, 37, 52, 5, true);
            v.b.fill(39, 38, 50, 3, false);
            v.b.fill(39, 38, n * 50 / 9, 3, true);
            return;
        }
        Menu::Freq => v.put(1, 0, "Frequency?"),
        Menu::MatPick(size) => v.put(1, 0, if size { "Matrix size of" } else { "Matrix data" }),
        Menu::VctPick(size) => v.put(1, 0, if size { "Vector size of" } else { "Vector data" }),
        Menu::MatDim(i) => v.put(1, 0, &format!("Mat{} (m×n)", (b'A' + i) as char)),
        Menu::VctDim(i) => v.put(1, 0, &format!("Vct{} (m)", (b'A' + i) as char)),
        Menu::Clr => v.put(1, 0, "Clear"),
        _ => {}
    }
    let titled = matches!(
        m,
        Menu::Freq | Menu::MatPick(_) | Menu::VctPick(_) | Menu::MatDim(_) | Menu::VctDim(_) | Menu::Clr
    );
    let top = if titled { 14 } else { 3 };
    let items = &c.menu_items(m)[page];
    let single = m == Menu::Eqn;
    for (i, t) in items.iter().enumerate() {
        let (col, line) = if single { (0, i) } else { (i % 2, i / 2) };
        v.put(1 + 63 * col as i32, top + 12 * line as i32, &format!("{}:{t}", i + 1));
    }
}

fn pick(conv: bool, first: Option<u8>, page: usize, v: &mut Canvas) {
    let f = first.map_or("_".to_string(), |d| d.to_string());
    v.put(1, 0, &format!("{} 01~40[{f}_]", if conv { "CONVERT " } else { "CONSTANT" }));
    if conv {
        for i in 0..4 {
            let code = page * 4 + i + 1;
            v.put(1, 11 + 11 * i as i32, &format!("{code:02}:{}", tables::conversion_label(code as u8)));
        }
    } else {
        for i in 0..6 {
            let code = page * 6 + i + 1;
            if code <= 40 {
                let (x, y) = (1 + 63 * (i % 2) as i32, 14 + 13 * (i / 2) as i32);
                v.put(x, y, &format!("{code:02}:{}", tables::CONSTANTS[code - 1].0));
            }
        }
    }
}

/// A scrolling table with row numbers, headings and an inverted selection.
fn cells_view(v: &mut Canvas, heads: &[&str], cells: &[Vec<Option<&Num>>], sel: (usize, usize), none: &str) {
    let cols = heads.len() as i32;
    let x0 = 11;
    let w = (W - x0) / cols;
    let visible = 4;
    let first = sel.0.saturating_sub(visible - 1);
    for (j, h) in heads.iter().enumerate() {
        let t = text(h, false);
        let x = x0 + w * j as i32;
        v.b.blit(&t, x + (w - t.w) / 2 + 1, 0);
    }
    v.b.fill(x0 - 1, 8, W - x0 + 1, 1, true);
    for j in 0..cols {
        v.b.fill(x0 - 1 + w * j, 0, 1, 43, true);
    }
    for (line, i) in (first..cells.len()).take(visible).enumerate() {
        let y = 10 + 8 * line as i32;
        let n = text(&(i + 1).to_string(), true);
        v.b.blit(&n, 9 - n.w, y + 1);
        for (j, cell) in cells[i].iter().enumerate() {
            let x = x0 + w * j as i32;
            let max = ((w - 2) / 6) as usize;
            let s = match cell {
                Some(n) => cell_text(n, max, v.s.comma),
                None => none.to_string(),
            };
            let t = text(&s, false);
            v.b.blit(&t, x + w - 1 - t.w, y);
            if (i, j) == sel {
                v.b.invert(x, y - 1, w - 1, 9);
            }
        }
    }
}

fn grid(c: &Calc, g: &Grid, v: &mut Canvas) {
    let s = &c.setup;
    let sel = (g.r, g.c);
    let mut cells: Vec<Vec<Option<&Num>>> =
        g.cells.iter().map(|r| r.iter().map(Some).collect()).collect();
    match g.kind {
        GridKind::Mat(i) => matrix(v, ["A", "B", "C"][i as usize], &cells, sel, Form::Dec, s),
        GridKind::Vct(i) => matrix(v, ["A", "B", "C"][i as usize], &cells, sel, Form::Dec, s),
        GridKind::Eqn(k) => {
            let heads: &[&str] = match k {
                1 => &["a", "b", "c"],
                4 | 2 => &["a", "b", "c", "d"],
                _ => &["a", "b", "c"],
            };
            cells_view(v, heads, &cells, sel, "");
        }
        GridKind::Stat => {
            let two = c.env.stats.kind != crate::stat::Reg::OneVar;
            let mut heads = vec!["X"];
            if two {
                heads.push("Y");
            }
            if s.freq {
                heads.push("FREQ");
            }
            cells.push(vec![None; heads.len()]);
            cells_view(v, &heads, &cells, sel, "");
        }
    }
    let array = matches!(g.kind, GridKind::Mat(_) | GridKind::Vct(_));
    if !g.entry.is_empty() {
        let y = if array { 32 } else { H - 9 };
        v.b.fill(0, y, W, H - y, false);
        v.expr(&g.entry, "", y + 1, H - y - 1, true);
    } else if !array {
        if let Some(Some(n)) = cells.get(g.r).and_then(|r| r.get(g.c)) {
            let b = dec_bmp(n, s);
            v.right(H - 7 - (b.ax - 3).max(0), &b);
        }
    }
}

/// Expression and result of a history entry as bitmaps.
pub fn history_entry(h: &Hist, s: &Setup) -> (Bmp, Bmp) {
    let e = row(&h.row, Style { small: false, comma: s.comma }, None);
    let e = hcat(&[e, text(&h.suffix, false)]);
    let r = match &h.shown.out {
        Out::One(Val::C(c)) if !h.shown.int => {
            complex_bmp(c, h.shown.form, h.shown.mixed, h.shown.polar, s)
        }
        Out::One(Val::M(m)) => text(&format!("Mat {}×{}", m.r, m.c), false),
        Out::One(Val::V(v)) => text(&format!("Vct {}", v.len()), false),
        Out::Two(l, a, m, b) => stack(
            hcat(&[text(l, false), num_bmp(a, h.shown.form, false, s)]),
            hcat(&[text(m, false), num_bmp(b, h.shown.form, false, s)]),
        ),
        _ => number(&plain(&h.shown, h.radix, s)),
    };
    (e, r)
}

/// One-line text of a result, for the clipboard and the history panel.
pub fn plain(h: &Shown, radix: u32, s: &Setup) -> String {
    let dec = |n: &Num| {
        let d = format_dec(n.v, s.digits);
        match d.e {
            Some(e) => format!("{}e{e}", d.m),
            None => d.m,
        }
    };
    match &h.out {
        Out::One(Val::C(c)) if h.int => eval::format_int(c.re.v as i128, radix).unwrap_or_default(),
        Out::One(Val::C(c)) if c.is_real() => match h.form {
            Form::Dms => format_dms(c.re.v).unwrap_or_else(|| dec(&c.re)),
            _ => dec(&c.re),
        },
        Out::One(Val::C(c)) => {
            let sign = if c.im.v < 0.0 { "-" } else { "+" };
            format!("{}{sign}{}i", dec(&c.re), dec(&c.im.abs()))
        }
        Out::One(Val::M(m)) => {
            let rows: Vec<String> =
                m.d.chunks(m.c).map(|r| r.iter().map(dec).collect::<Vec<_>>().join("\t")).collect();
            rows.join("\n")
        }
        Out::One(Val::V(v)) => v.iter().map(dec).collect::<Vec<_>>().join("\t"),
        Out::Two(l, a, m, b) => format!("{l}{} {m}{}", dec(a), dec(b)),
    }
}
