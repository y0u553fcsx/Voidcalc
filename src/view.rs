//! Results as textbook math and as plain text.

use crate::art::Type;
use crate::calc::*;
use crate::eval::{self, Out, Val};
use crate::num::*;
use crate::typeset::{fraction, hcat, radical, row, text, Style, Tb};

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

/// Digits in groups of three, with the chosen decimal mark.
pub fn group(s: &str, comma: bool) -> String {
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => ("−", r),
        None => ("", s),
    };
    let (whole, frac) = match s.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    let (sep, mark) = if comma { ('.', ',') } else { (',', '.') };
    let mut out = String::from(neg);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(c);
    }
    if let Some(f) = frac {
        out.push(mark);
        out += f;
    }
    out
}

fn int(t: &Type, n: i128, z: f32, s: &Setup) -> Tb {
    text(t, &group(&n.to_string(), s.comma), z)
}

fn exact(t: &Type, n: &Num, mixed: bool, z: f32, s: &Setup) -> Option<Tb> {
    let Parts { terms, den, pi } = parts(n)?;
    let small = z * 0.86;
    let minus = || text(t, "−", z);
    if !terms.iter().any(|t| t.1 != 1) {
        let mut k = terms[0].0.abs();
        let mut b = vec![];
        if terms[0].0 < 0 {
            b.push(minus());
        }
        if mixed && den > 1 && k > den {
            b.push(int(t, k / den, z, s));
            k %= den;
        }
        if den > 1 {
            b.push(fraction(int(t, k, small, s), int(t, den, small, s), z));
        } else if !(pi && k == 1) {
            b.push(int(t, k, z, s));
        }
        if pi {
            b.push(text(t, "π", z));
        }
        return Some(hcat(b));
    }
    // One negative term keeps its sign in front of the fraction.
    let lead = terms.len() == 1 && terms[0].0 < 0;
    let q = if den > 1 { small } else { z };
    let mut b = vec![];
    for (i, (k, r)) in terms.iter().enumerate() {
        if *k < 0 && !lead {
            b.push(text(t, if i == 0 { "−" } else { " − " }, q));
        } else if i > 0 {
            b.push(text(t, " + ", q));
        }
        let k = k.abs();
        if k != 1 || *r == 1 {
            b.push(int(t, k, q, s));
        }
        if *r != 1 {
            b.push(radical(int(t, *r, q, s), None, q));
        }
    }
    let mut all = hcat(b);
    if den > 1 {
        all = fraction(all, int(t, den, small, s), z);
    }
    Some(if lead { hcat([minus(), all]) } else { all })
}

fn dec(t: &Type, d: &Dec, z: f32, s: &Setup) -> Tb {
    let m = group(&d.m, s.comma);
    match d.e {
        Some(e) => text(t, &format!("{m}×10^{{{}}}", e.to_string().replace('-', "−")), z),
        None => text(t, &m, z),
    }
}

pub fn decimal(t: &Type, n: &Num, z: f32, s: &Setup) -> Tb {
    dec(t, &format_dec(n.v, s.digits), z, s)
}

pub fn number(t: &Type, n: &Num, form: Form, mixed: bool, z: f32, s: &Setup) -> Tb {
    match form {
        Form::Exact => exact(t, n, mixed, z, s),
        Form::Dms => format_dms(n.v).map(|x| {
            let x = if s.comma { x.replace('.', ",") } else { x };
            text(t, &x.replace('-', "−").replace('\'', "′").replace('"', "″"), z)
        }),
        Form::Eng(e) => Some(dec(t, &format_eng(n.v, e, s.digits), z, s)),
        Form::Dec => None,
    }
    .unwrap_or_else(|| decimal(t, n, z, s))
}

pub fn complex(t: &Type, c: &Cx, form: Form, mixed: bool, polar: bool, z: f32, s: &Setup) -> Tb {
    if c.is_real() && !(polar && c.re.v < 0.0) {
        return number(t, &c.re, form, mixed, z, s);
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
        if let (Ok(r), Ok(th)) = (c.abs(), c.arg(s.angle)) {
            let f = pick(&r, &th);
            return hcat([number(t, &r, f, mixed, z, s), text(t, "∠", z), number(t, &th, f, mixed, z, s)]);
        }
    }
    let f = pick(&c.re, &c.im);
    let one = c.im.abs().as_int() == Some(1) && f == Form::Exact;
    let mut im = if one { vec![] } else { vec![number(t, &c.im.abs(), f, mixed, z, s)] };
    im.push(text(t, "i", z));
    let neg = c.im.v < 0.0;
    if c.re.is_zero() {
        if neg {
            im.insert(0, text(t, "−", z));
        }
        return hcat(im);
    }
    let sign = text(t, if neg { " − " } else { " + " }, z);
    hcat([number(t, &c.re, f, mixed, z, s), sign, hcat(im)])
}

/// A result at text size `z`. Arrays are summarised; the display draws them as tables.
pub fn result(t: &Type, r: &Shown, radix: u32, z: f32, s: &Setup) -> Tb {
    match &r.out {
        Out::One(Val::C(c)) if r.int => {
            let v = eval::format_int(c.re.v as i128, radix).unwrap_or_default();
            text(t, &group_int(&v, radix), z)
        }
        Out::One(Val::C(c)) => complex(t, c, r.form, r.mixed, r.polar, z, s),
        Out::One(Val::M(m)) => text(t, &crate::lang::tf("{r}×{c} matrix", &[("r", &m.r.to_string()), ("c", &m.c.to_string())]), z),
        Out::One(Val::V(v)) => {
            let mut b = vec![text(t, "(", z)];
            for (i, n) in v.iter().enumerate() {
                if i > 0 {
                    b.push(text(t, if s.comma { "; " } else { ", " }, z));
                }
                b.push(number(t, n, r.form, r.mixed, z, s));
            }
            b.push(text(t, ")", z));
            hcat(b)
        }
        Out::Two(l, a, m, b) => {
            let exact = parts(a).is_some() && parts(b).is_some();
            let f = if exact { r.form } else { Form::Dec };
            hcat([
                text(t, l, z),
                number(t, a, f, r.mixed, z, s),
                text(t, if s.comma { ";  " } else { ",  " }, z),
                text(t, m, z),
                number(t, b, f, r.mixed, z, s),
            ])
        }
    }
}

/// Integers grouped the way programmers read them.
pub fn group_int(s: &str, radix: u32) -> String {
    let (n, sep) = match radix {
        2 | 16 => (4, ' '),
        8 => (3, ' '),
        _ => return group(s, false),
    };
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(n) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// The expression of a history entry.
pub fn entry(t: &Type, h: &Hist, z: f32, s: &Setup) -> Tb {
    hcat([row(t, &h.row, Style { size: z, comma: s.comma }, None), text(t, &h.suffix, z)])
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

/// A value squeezed into `w` characters for a table cell.
pub fn cell_text(n: &Num, w: usize, comma: bool) -> String {
    let fit = |s: String| (s.chars().count() <= w).then_some(s);
    if let Some(r) = n.as_rat() {
        if r.d == 1 {
            if let Some(s) = fit(r.n.to_string()) {
                return s.replace('-', "−");
            }
        } else if let Some(s) = fit(format!("{}/{}", r.n, r.d)) {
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
