//! Lays out textbook notation as positioned glyphs and strokes.
//!
//! Coordinates are relative to the math axis (the height of a minus sign), y downwards.

use crate::art::Type;
use crate::expr::{Est, Node, F, K, S, T};
use crate::tables;

#[derive(Clone, Debug)]
pub enum Ink {
    Glyph { c: char, size: f32, x: f32, base: f32 },
    Line { pts: Vec<(f32, f32)>, w: f32 },
    /// An empty slot.
    Slot { x: f32, y: f32, w: f32, h: f32 },
}

/// A laid-out piece of math.
#[derive(Clone, Default, Debug)]
pub struct Tb {
    pub w: f32,
    /// Extent above and below the axis.
    pub up: f32,
    pub down: f32,
    pub ink: Vec<Ink>,
    /// Text cursor: x, top, height.
    pub cur: Option<(f32, f32, f32)>,
}

const SCRIPT: f32 = 0.68;
/// The axis sits this far above the baseline, per unit of size.
const AXIS: f32 = 0.365;

fn half(size: f32) -> f32 {
    size * 0.52
}

impl Tb {
    pub fn height(&self) -> f32 {
        self.up + self.down
    }
    fn empty(size: f32) -> Tb {
        Tb { up: half(size), down: half(size), ..Default::default() }
    }
    pub fn moved(mut self, dx: f32, dy: f32) -> Tb {
        for i in &mut self.ink {
            match i {
                Ink::Glyph { x, base, .. } => (*x, *base) = (*x + dx, *base + dy),
                Ink::Line { pts, .. } => pts.iter_mut().for_each(|p| *p = (p.0 + dx, p.1 + dy)),
                Ink::Slot { x, y, .. } => (*x, *y) = (*x + dx, *y + dy),
            }
        }
        if let Some(c) = &mut self.cur {
            (c.0, c.1) = (c.0 + dx, c.1 + dy);
        }
        (self.up, self.down) = (self.up - dy, self.down + dy);
        self
    }
    fn absorb(&mut self, o: Tb) {
        self.up = self.up.max(o.up);
        self.down = self.down.max(o.down);
        self.ink.extend(o.ink);
        self.cur = self.cur.or(o.cur);
    }
}

pub fn hcat(items: impl IntoIterator<Item = Tb>) -> Tb {
    let mut out = Tb { up: f32::MIN, down: f32::MIN, ..Default::default() };
    for b in items {
        let w = b.w;
        let x = out.w;
        out.absorb(b.moved(x, 0.0));
        out.w += w;
    }
    if out.up == f32::MIN {
        (out.up, out.down) = (0.0, 0.0);
    }
    out
}

fn stroke(size: f32) -> f32 {
    (size * 0.062).max(0.9)
}

/// One character. A few symbols the typeface lacks are drawn as strokes.
fn glyph(t: &Type, c: char, size: f32) -> Tb {
    let mut b = Tb::empty(size);
    let base = size * AXIS;
    let mut line = |pts: &[(f32, f32)], w: f32| {
        let pts = pts.iter().map(|p| (p.0 * size, base - p.1 * size)).collect();
        b.ink.push(Ink::Line { pts, w: stroke(size) });
        b.w = w * size;
    };
    match c {
        '∠' => line(&[(0.62, 0.68), (0.08, 0.0), (0.7, 0.0)], 0.78),
        '⌟' => line(&[(0.38, 0.42), (0.38, 0.0), (0.08, 0.0)], 0.48),
        // The slots printed on template keys.
        '▫' => line(&[(0.1, 0.02), (0.1, 0.62), (0.58, 0.62), (0.58, 0.02), (0.1, 0.02)], 0.68),
        // Combining bar and hat sit over the previous letter.
        '\u{304}' => line(&[(-0.47, 0.7), (-0.09, 0.7)], 0.0),
        '\u{302}' => line(&[(-0.45, 0.64), (-0.28, 0.78), (-0.11, 0.64)], 0.0),
        _ => {
            b.ink.push(Ink::Glyph { c, size, x: 0.0, base });
            b.w = t.advance(false, c, size);
        }
    }
    b
}

/// Raise a script next to something reaching `up` above the axis.
fn raise(b: Tb, up: f32, size: f32) -> Tb {
    // A plain script ends at the axis of a plain base; taller ones grow upwards.
    let dy = -(up - half(size) + b.down).max(size * 0.34);
    b.moved(size * 0.04, dy)
}

fn lower(b: Tb, size: f32) -> Tb {
    b.moved(size * 0.02, size * 0.34)
}

/// Text with `^{...}` superscripts and `_{...}` subscripts.
pub fn text(t: &Type, s: &str, size: f32) -> Tb {
    let s = &*crate::lang::shape(s);
    let mut items = vec![];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if (c == '^' || c == '_') && it.peek() == Some(&'{') {
            it.next();
            let inner: String = it.by_ref().take_while(|c| *c != '}').collect();
            let b = text(t, &inner, size * SCRIPT);
            items.push(if c == '^' { raise(b, half(size), size) } else { lower(b, size) });
        } else {
            items.push(glyph(t, c, size));
        }
    }
    if items.is_empty() {
        return Tb::empty(size);
    }
    hcat(items)
}

pub fn fraction(n: Tb, d: Tb, size: f32) -> Tb {
    let (pad, gap) = (size * 0.14, size * 0.1);
    let w = n.w.max(d.w) + 2.0 * pad;
    let (nx, dx) = ((w - n.w) / 2.0, (w - d.w) / 2.0);
    let ny = -(n.down + gap);
    let dy = d.up + gap;
    let mut b = Tb { w: w + 2.0 * pad, ..Default::default() };
    b.absorb(n.moved(nx + pad, ny));
    b.absorb(d.moved(dx + pad, dy));
    b.ink.push(Ink::Line { pts: vec![(pad, 0.0), (pad + w, 0.0)], w: stroke(size) });
    b
}

pub fn radical(x: Tb, index: Option<Tb>, size: f32) -> Tb {
    let lead = index.as_ref().map_or(0.0, |i| (i.w - size * 0.22).max(0.0));
    let (top, bottom) = (-(x.up + size * 0.12), x.down - size * 0.04);
    let arm = lead + size * 0.62;
    let end = arm + x.w + size * 0.1;
    let mut b = Tb { w: end + size * 0.1, up: -top + size * 0.04, down: bottom, ..Default::default() };
    let mid = bottom - (bottom - top).min(size * 1.2) * 0.42;
    let pts = vec![
        (lead + size * 0.06, mid + size * 0.06),
        (lead + size * 0.18, mid),
        (lead + size * 0.36, bottom),
        (arm - size * 0.04, top),
        (end, top),
    ];
    b.ink.push(Ink::Line { pts, w: stroke(size) });
    if let Some(i) = index {
        let dy = mid - size * 0.08 - i.down;
        b.absorb(i.moved(0.0, dy));
    }
    b.absorb(x.moved(arm, 0.0));
    b
}

fn paren(t: &Type, open: bool, up: f32, down: f32, size: f32) -> Tb {
    if up <= half(size) * 1.25 && down <= half(size) * 1.25 {
        return glyph(t, if open { '(' } else { ')' }, size);
    }
    let w = size * 0.4;
    let bulge = size * 0.2;
    let pts = (0..=12)
        .map(|i| {
            let a = i as f32 / 12.0;
            let x = bulge * (a * std::f32::consts::PI).sin();
            let x = if open { w * 0.8 - x } else { w * 0.2 + x };
            (x, -up + (up + down) * a)
        })
        .collect();
    Tb { w, up, down, ink: vec![Ink::Line { pts, w: stroke(size) * 1.1 }], cur: None }
}

fn wrap(t: &Type, x: Tb, size: f32) -> Tb {
    let (l, r) = (paren(t, true, x.up, x.down, size), paren(t, false, x.up, x.down, size));
    hcat([l, x, r])
}

#[derive(Clone, Copy)]
pub struct Style {
    pub size: f32,
    /// Comma as decimal mark, with `;` separating arguments.
    pub comma: bool,
}

type Cursor<'a> = Option<(&'a [(usize, usize)], usize)>;

/// Lay out a row of nodes, optionally with the text cursor in it.
pub fn row(t: &Type, nodes: &[Node], st: Style, cur: Cursor) -> Tb {
    let h = half(st.size);
    let here = match cur {
        Some(([], p)) => Some(p),
        _ => None,
    };
    let mut out = vec![Tb::default(); nodes.len()];
    sequence(t, nodes, 0, nodes.len(), st, cur, &mut out);
    let x = here.map(|p| out[..p.min(out.len())].iter().map(|b| b.w).sum::<f32>());
    let mut b = if nodes.is_empty() { Tb::empty(st.size) } else { hcat(out) };
    if let Some(x) = x {
        b.cur = Some((x, -h, 2.0 * h));
    }
    b
}

/// A template slot: like `row`, but an empty one shows a box.
fn slot(t: &Type, nodes: &[Node], st: Style, cur: Cursor) -> Tb {
    if !nodes.is_empty() {
        return row(t, nodes, st, cur);
    }
    let s = st.size;
    let mut b = Tb::empty(s);
    b.w = s * 0.62;
    b.ink.push(Ink::Slot { x: s * 0.06, y: -s * 0.36, w: s * 0.5, h: s * 0.72 });
    if cur.is_some() {
        b.cur = Some((s * 0.31, -half(s) * 0.62, half(s) * 1.24));
    }
    b
}

fn opens(n: &Node) -> bool {
    matches!(n, Node::T(T::LP | T::Fn(_) | T::PowL | T::RootL))
}

/// Whether a sign at `i` joins two operands (and so gets space around it).
fn binary(n: &[Node], i: usize) -> bool {
    i > 0
        && !matches!(
            &n[i - 1],
            Node::T(
                T::Add | T::Sub | T::Mul | T::Div | T::Neg | T::LP | T::Comma | T::Eq | T::Exp | T::Fn(_) | T::PowL | T::RootL
            )
        )
}

fn sequence(t: &Type, n: &[Node], from: usize, to: usize, st: Style, cur: Cursor, out: &mut [Tb]) {
    let size = st.size;
    let mut i = from;
    while i < to {
        let up = if i > 0 { out[i - 1].up } else { 0.0 }.max(half(size));
        match &n[i] {
            node if opens(node) => {
                let mut depth = 1;
                let mut j = i + 1;
                while j < to {
                    depth += opens(&n[j]) as i32 - (n[j] == Node::T(T::RP)) as i32;
                    if depth == 0 {
                        break;
                    }
                    j += 1;
                }
                sequence(t, n, i + 1, j, st, cur, out);
                let (u, d) = out[i + 1..j]
                    .iter()
                    .fold((0.0f32, 0.0f32), |a, b| (a.0.max(b.up), a.1.max(b.down)));
                let Node::T(tok) = node else { unreachable!() };
                let name = token(*tok);
                let name = name.strip_suffix('(').unwrap_or("");
                let open = paren(t, true, u, d, size);
                out[i] = if name.is_empty() { open } else { hcat([text(t, name, size), open]) };
                if j < to {
                    out[j] = paren(t, false, u, d, size);
                }
                i = j;
            }
            Node::T(k @ (T::Sq | T::Cube | T::Inv)) => {
                let s = match k {
                    T::Sq => "2",
                    T::Cube => "3",
                    _ => "−1",
                };
                out[i] = raise(text(t, s, size * SCRIPT), up, size);
            }
            Node::T(T::Exp) => out[i] = text(t, "×10^{ }", size),
            Node::T(T::Dot) => out[i] = glyph(t, if st.comma { ',' } else { '.' }, size),
            Node::T(T::Comma) => out[i] = text(t, if st.comma { "; " } else { ", " }, size),
            Node::T(k @ (T::Add | T::Sub)) if !binary(n, i) => {
                out[i] = text(t, token(*k).trim(), size);
            }
            // Digits after the ten are its exponent.
            Node::T(k @ (T::Digit(_) | T::Neg | T::Sub)) if in_exponent(n, i) => {
                out[i] = raise(text(t, token(*k).trim(), size * SCRIPT), half(size), size);
            }
            Node::T(k) => out[i] = text(t, &token(*k), size),
            Node::B(k, s) => {
                let sub = |j: usize| match cur {
                    Some((path, p)) if !path.is_empty() && path[0] == (i, j) => Some((&path[1..], p)),
                    _ => None,
                };
                let part = |j: usize, k: f32| slot(t, &s[j], Style { size: (size * k).max(7.0), ..st }, sub(j));
                out[i] = match k {
                    K::Pow => raise(part(0, SCRIPT), up, size),
                    _ => template(t, *k, size, &part),
                };
            }
        }
        i += 1;
    }
}

/// Whether node `i` belongs to the power of ten started by an `Exp` token.
fn in_exponent(n: &[Node], i: usize) -> bool {
    let mut j = i;
    while j > 0 {
        j -= 1;
        match n[j] {
            Node::T(T::Exp) => return true,
            Node::T(T::Digit(_)) if !matches!(n[i], Node::T(T::Neg | T::Sub)) => {}
            Node::T(T::Neg | T::Sub) if j > 0 && n[j - 1] == Node::T(T::Exp) => {}
            _ => return false,
        }
    }
    false
}

fn template(t: &Type, k: K, size: f32, part: &dyn Fn(usize, f32) -> Tb) -> Tb {
    let small = size * SCRIPT;
    match k {
        K::Frac => fraction(part(0, 0.86), part(1, 0.86), size),
        K::Mixed => hcat([part(0, 1.0), fraction(part(1, 0.86), part(2, 0.86), size)]),
        K::Sqrt => radical(part(0, 1.0), None, size),
        K::Cbrt => radical(part(0, 1.0), Some(text(t, "3", small * 0.85)), size),
        K::Root => radical(part(1, 1.0), Some(part(0, SCRIPT * 0.85)), size),
        K::Abs => {
            let x = part(0, 1.0);
            let (u, d) = (x.up, x.down);
            let bar = || Tb {
                w: size * 0.3,
                up: u,
                down: d,
                ink: vec![Ink::Line { pts: vec![(size * 0.15, -u), (size * 0.15, d)], w: stroke(size) }],
                cur: None,
            };
            hcat([bar(), x, bar()])
        }
        K::Pow => part(0, SCRIPT),
        K::TenP => hcat([text(t, "10", size), raise(part(0, SCRIPT), half(size), size)]),
        K::EP => hcat([text(t, "e", size), raise(part(0, SCRIPT), half(size), size)]),
        K::LogB => hcat([text(t, "log", size), lower(part(0, SCRIPT), size), wrap(t, part(1, 1.0), size)]),
        K::Diff => {
            let x = wrap(t, part(0, 1.0), size);
            let (u, d) = (x.up, x.down + size * 0.2);
            let bar = Tb {
                w: size * 0.2,
                up: u,
                down: d,
                ink: vec![Ink::Line { pts: vec![(size * 0.1, -u), (size * 0.1, d)], w: stroke(size) }],
                cur: None,
            };
            let at = hcat([text(t, "x=", small), part(1, SCRIPT)]);
            let dy = d - at.down;
            let ratio = fraction(text(t, "d", size * 0.86), text(t, "dx", size * 0.86), size);
            hcat([ratio, x, bar, at.moved(0.0, dy)])
        }
        K::Int => {
            let (f, lo, hi) = (part(0, 1.0), part(1, SCRIPT), part(2, SCRIPT));
            let (u, d) = (f.up.max(size * 0.8), f.down.max(size * 0.8));
            let r = size * 0.14;
            let x = size * 0.3;
            let pts = vec![
                (x + 1.9 * r, -u + 0.5 * r),
                (x + 1.4 * r, -u),
                (x + 0.8 * r, -u + 0.2 * r),
                (x + 0.4 * r, -u + 1.3 * r),
                (x - 0.4 * r, d - 1.3 * r),
                (x - 0.8 * r, d - 0.2 * r),
                (x - 1.4 * r, d),
                (x - 1.9 * r, d - 0.5 * r),
            ];
            let mut sign = Tb { w: size * 0.42, up: u, down: d, ..Default::default() };
            sign.ink.push(Ink::Line { pts, w: stroke(size) * 1.1 });
            let (hy, ly) = (-u + hi.down * 0.3, d - lo.up * 0.3);
            let w = (hi.w + size * 0.2).max(lo.w) + size * 0.12;
            let mut lim = Tb { w, ..Default::default() };
            lim.absorb(hi.moved(size * 0.2, hy));
            lim.absorb(lo.moved(0.0, ly));
            hcat([sign, lim, f, text(t, " dx", size)])
        }
        K::Sum => {
            let (lo, hi) = (hcat([text(t, "x=", small), part(1, SCRIPT)]), part(2, SCRIPT));
            let sign = text(t, "∑", size * 1.35);
            let w = lo.w.max(hi.w).max(sign.w);
            let mut b = Tb { w: w + size * 0.08, ..Default::default() };
            let (hy, ly) = (-(sign.up * 0.92 + hi.down), sign.down * 0.92 + lo.up);
            let (hx, lx, sx) = ((w - hi.w) / 2.0, (w - lo.w) / 2.0, (w - sign.w) / 2.0);
            b.absorb(hi.moved(hx, hy));
            b.absorb(lo.moved(lx, ly));
            b.absorb(sign.moved(sx, 0.0));
            hcat([b, wrap(t, part(0, 1.0), size)])
        }
    }
}

/// Variables X and Y are written small, as in textbooks.
pub fn var_name(c: char) -> char {
    match c {
        'X' => 'x',
        'Y' => 'y',
        c => c,
    }
}

/// Display text of a token, in `text` markup.
pub fn token(t: T) -> String {
    let s = match t {
        T::Digit(d) => return char::from_digit(d as u32, 16).unwrap().to_ascii_uppercase().into(),
        T::Var(c) => return var_name(c).into(),
        T::Base(c) => return c.into(),
        T::Const(c) => tables::CONSTANTS[c as usize - 1].0,
        T::Conv(c) => return tables::conversion_label(c),
        T::Mat(i) => ["MatA", "MatB", "MatC", "MatAns"][i as usize],
        T::Vct(i) => ["VctA", "VctB", "VctC", "VctAns"][i as usize],
        T::Dot => ".",
        T::Exp => "×10^",
        T::Add => " + ",
        T::Sub => " − ",
        T::Mul => " × ",
        T::Div => " ÷ ",
        T::Neg => "−",
        T::LP => "(",
        T::RP => ")",
        T::Comma => ", ",
        T::Eq => " = ",
        T::Colon => " : ",
        T::Sq => "^{2}",
        T::Cube => "^{3}",
        T::Inv => "^{−1}",
        T::Fact => "!",
        T::Pct => "%",
        T::Dms | T::DegU => "°",
        T::RadU => "^{r}",
        T::GraU => "^{g}",
        T::Npr => " P ",
        T::Ncr => " C ",
        T::Angle => "∠",
        T::DotP => " · ",
        T::FracL => "⌟",
        T::PowL => "^(",
        T::RootL => "^{x}√(",
        T::Ans => "Ans",
        T::Pi => "π",
        T::E => "e",
        T::I => "i",
        T::Ran => "Ran#",
        T::And => " and ",
        T::Or => " or ",
        T::Xor => " xor ",
        T::Xnor => " xnor ",
        T::Mod => " mod ",
        T::Shl => " << ",
        T::Shr => " >> ",
        T::ToRect => "▶a+bi",
        T::ToPolar => "▶r∠θ",
        T::Est(e) => match e {
            Est::X => "x\u{302}",
            Est::X1 => "x\u{302}_{1}",
            Est::X2 => "x\u{302}_{2}",
            Est::Y => "y\u{302}",
            Est::T => "▶t",
        },
        T::Stat(s) => match s {
            S::SumX2 => "Σx^{2}",
            S::SumX => "Σx",
            S::SumY2 => "Σy^{2}",
            S::SumY => "Σy",
            S::SumXY => "Σxy",
            S::SumX3 => "Σx^{3}",
            S::SumX2Y => "Σx^{2}y",
            S::SumX4 => "Σx^{4}",
            S::N => "n",
            S::MeanX => "x\u{304}",
            S::PopX => "xσ_{n}",
            S::SmpX => "xσ_{n−1}",
            S::MeanY => "y\u{304}",
            S::PopY => "yσ_{n}",
            S::SmpY => "yσ_{n−1}",
            S::MinX => "minX",
            S::MaxX => "maxX",
            S::MinY => "minY",
            S::MaxY => "maxY",
            S::RegA => "A",
            S::RegB => "B",
            S::RegC => "C",
            S::RegR => "r",
        },
        T::Fn(f) => match f {
            F::Sin => "sin(",
            F::Cos => "cos(",
            F::Tan => "tan(",
            F::Asin => "sin^{−1}(",
            F::Acos => "cos^{−1}(",
            F::Atan => "tan^{−1}(",
            F::Sinh => "sinh(",
            F::Cosh => "cosh(",
            F::Tanh => "tanh(",
            F::Asinh => "sinh^{−1}(",
            F::Acosh => "cosh^{−1}(",
            F::Atanh => "tanh^{−1}(",
            F::Log => "log(",
            F::Ln => "ln(",
            F::TenP => "10^(",
            F::EP => "e^(",
            F::Sqrt => "√(",
            F::Cbrt => "^{3}√(",
            F::Abs => "Abs(",
            F::Rnd => "Rnd(",
            F::RanInt => "RanInt#(",
            F::Pol => "Pol(",
            F::Rec => "Rec(",
            F::Int => "∫(",
            F::Diff => "d/dx(",
            F::Sum => "Σ(",
            F::Arg => "arg(",
            F::Conjg => "Conjg(",
            F::Det => "det(",
            F::Trn => "Trn(",
            F::Not => "Not(",
            F::Neg => "Neg(",
            F::ProbP => "P(",
            F::ProbQ => "Q(",
            F::ProbR => "R(",
        },
    };
    s.into()
}
