//! Numbers: exact values (fractions, surds, multiples of pi) backed by `f64`.

use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Er {
    Math,
    Syntax,
    Argument,
    Dimension,
    Variable,
    CantSolve,
    TimeOut,
}

impl Er {
    pub fn text(self) -> &'static str {
        match self {
            Er::Math => "Math ERROR",
            Er::Syntax => "Syntax ERROR",
            Er::Argument => "Argument ERROR",
            Er::Dimension => "Dimension ERROR",
            Er::Variable => "Variable ERROR",
            Er::CantSolve => "Can't Solve",
            Er::TimeOut => "Time Out",
        }
    }
}

pub type Res<T> = Result<T, Er>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Angle {
    Deg,
    Rad,
    Gra,
}

// ---------------------------------------------------------------- rationals

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a as i128
}

/// A reduced fraction with a positive denominator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rat {
    pub n: i128,
    pub d: i128,
}

impl Rat {
    pub const ZERO: Rat = Rat { n: 0, d: 1 };
    pub const ONE: Rat = Rat { n: 1, d: 1 };

    pub fn new(n: i128, d: i128) -> Option<Rat> {
        if d == 0 || n == i128::MIN || d == i128::MIN {
            return None;
        }
        let g = gcd(n, d).max(1) * d.signum();
        Some(Rat { n: n / g, d: d / g })
    }
    pub fn int(n: i128) -> Rat {
        Rat { n, d: 1 }
    }
    pub fn f(self) -> f64 {
        self.n as f64 / self.d as f64
    }
    pub fn neg(self) -> Rat {
        Rat { n: -self.n, d: self.d }
    }
    pub fn add(self, o: Rat) -> Option<Rat> {
        let g = gcd(self.d, o.d);
        let l = (self.d / g).checked_mul(o.d)?;
        let a = self.n.checked_mul(o.d / g)?;
        let b = o.n.checked_mul(self.d / g)?;
        Rat::new(a.checked_add(b)?, l)
    }
    pub fn mul(self, o: Rat) -> Option<Rat> {
        let g1 = gcd(self.n, o.d).max(1);
        let g2 = gcd(o.n, self.d).max(1);
        Rat::new(
            (self.n / g1).checked_mul(o.n / g2)?,
            (self.d / g2).checked_mul(o.d / g1)?,
        )
    }
    pub fn inv(self) -> Option<Rat> {
        Rat::new(self.d, self.n)
    }
    pub fn powi(self, e: u32) -> Option<Rat> {
        Some(Rat { n: self.n.checked_pow(e)?, d: self.d.checked_pow(e)? })
    }
    /// Parse plain decimal text with a power of ten.
    pub fn from_dec(s: &str, e: i32) -> Option<Rat> {
        let (neg, s) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let (a, b) = s.split_once('.').unwrap_or((s, ""));
        let b = b.trim_end_matches('0');
        let mut n: i128 = 0;
        for c in a.chars().chain(b.chars()) {
            n = n.checked_mul(10)?.checked_add(c.to_digit(10)? as i128)?;
        }
        let e = e.checked_sub(b.len() as i32)?;
        if n == 0 {
            return Some(Rat::ZERO);
        }
        let p = 10i128.checked_pow(e.unsigned_abs())?;
        let r = if e >= 0 { Rat::int(n.checked_mul(p)?) } else { Rat::new(n, p)? };
        Some(if neg { r.neg() } else { r })
    }
}

// ------------------------------------------------------------- exact values

/// `c * sqrt(r) * pi^p`, with `r` square-free.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Term {
    pub c: Rat,
    pub r: i128,
    pub p: u8,
}

/// A short sum of terms; an empty sum is zero.
#[derive(Clone, PartialEq, Debug)]
pub struct Exact(pub Vec<Term>);

/// Split `n` into `(k, r)` with `n = k^2 * r` and `r` square-free.
fn square_part(mut n: i128) -> Option<(i128, i128)> {
    if n > 1_000_000_000_000 {
        let s = (n as f64).sqrt().round() as i128;
        return (s.checked_mul(s)? == n).then_some((s, 1));
    }
    let (mut k, mut r, mut p) = (1, 1, 2);
    while p * p <= n {
        while n % (p * p) == 0 {
            n /= p * p;
            k *= p;
        }
        if n % p == 0 {
            n /= p;
            r *= p;
        }
        p += 1;
    }
    Some((k, r * n))
}

impl Exact {
    pub fn rat(c: Rat) -> Exact {
        Exact::term(c, 1, 0)
    }
    pub fn term(c: Rat, r: i128, p: u8) -> Exact {
        Exact(if c.n == 0 { vec![] } else { vec![Term { c, r, p }] })
    }
    pub fn as_rat(&self) -> Option<Rat> {
        match self.0.as_slice() {
            [] => Some(Rat::ZERO),
            [Term { c, r: 1, p: 0 }] => Some(*c),
            _ => None,
        }
    }
    fn norm(mut v: Vec<Term>) -> Option<Exact> {
        v.sort_by_key(|t| (t.p, t.r));
        let mut out: Vec<Term> = Vec::new();
        for t in v {
            match out.last_mut() {
                Some(l) if l.r == t.r && l.p == t.p => l.c = l.c.add(t.c)?,
                _ => out.push(t),
            }
        }
        out.retain(|t| t.c.n != 0);
        (out.len() <= 4).then_some(Exact(out))
    }
    fn add(&self, o: &Exact) -> Option<Exact> {
        Exact::norm(self.0.iter().chain(&o.0).copied().collect())
    }
    fn neg(&self) -> Exact {
        Exact(self.0.iter().map(|t| Term { c: t.c.neg(), ..*t }).collect())
    }
    fn mul(&self, o: &Exact) -> Option<Exact> {
        let mut v = vec![];
        for a in &self.0 {
            for b in &o.0 {
                if a.p + b.p > 1 {
                    return None;
                }
                let (k, r) = square_part(a.r.checked_mul(b.r)?)?;
                v.push(Term { c: a.c.mul(b.c)?.mul(Rat::int(k))?, r, p: a.p + b.p });
            }
        }
        Exact::norm(v)
    }
    fn div(&self, o: &Exact) -> Option<Exact> {
        match o.0.as_slice() {
            [t] => {
                let mut v = vec![];
                for a in &self.0 {
                    if a.p < t.p {
                        return None;
                    }
                    let (k, r) = square_part(a.r.checked_mul(t.r)?)?;
                    let c = a.c.mul(t.c.inv()?)?.mul(Rat::new(k, t.r)?)?;
                    v.push(Term { c, r, p: a.p - t.p });
                }
                Exact::norm(v)
            }
            [a, b] if a.p == 0 && b.p == 0 => {
                let conj = Exact(vec![*a, Term { c: b.c.neg(), ..*b }]);
                let den = o.mul(&conj)?;
                den.as_rat()?;
                self.mul(&conj)?.div(&den)
            }
            _ => None,
        }
    }
    fn f(&self) -> f64 {
        let one = |t: &Term| t.c.f() * (t.r as f64).sqrt() * if t.p == 1 { PI } else { 1.0 };
        if let [a, b] = self.0.as_slice() {
            let (x, y) = (one(a), one(b));
            // Avoid cancellation: x + y = (x^2 - y^2) / (x - y), with an exact numerator.
            if a.p == 0 && b.p == 0 && x * y < 0.0 {
                let sq = |t: &Term| t.c.mul(t.c)?.mul(Rat::int(t.r));
                if let (Some(p), Some(q)) = (sq(a), sq(b)) {
                    if let Some(d) = p.add(q.neg()) {
                        return d.f() / (x - y);
                    }
                }
            }
            return x + y;
        }
        self.0.iter().map(one).sum()
    }
}

// ------------------------------------------------------------- real numbers

#[derive(Clone, Debug, PartialEq)]
pub struct Num {
    pub v: f64,
    pub e: Option<Exact>,
}

impl Num {
    pub fn f(v: f64) -> Num {
        Num { v, e: if v == 0.0 { Some(Exact(vec![])) } else { None } }
    }
    pub fn int(n: i128) -> Num {
        Num::rat(Rat::int(n))
    }
    pub fn rat(r: Rat) -> Num {
        Num { v: r.f(), e: Some(Exact::rat(r)) }
    }
    pub fn ex(e: Exact) -> Num {
        Num { v: e.f(), e: Some(e) }
    }
    pub fn pi() -> Num {
        Num::ex(Exact::term(Rat::ONE, 1, 1))
    }
    pub fn as_rat(&self) -> Option<Rat> {
        self.e.as_ref()?.as_rat()
    }
    pub fn is_zero(&self) -> bool {
        self.v == 0.0
    }
    /// The value as an integer, if it is one.
    pub fn as_int(&self) -> Option<i128> {
        if let Some(r) = self.as_rat() {
            return (r.d == 1).then_some(r.n);
        }
        let r = self.v.round();
        ((self.v - r).abs() <= 1e-13 * r.abs() && r.abs() < 1e15).then_some(r as i128)
    }
    /// Enforce the calculator's range.
    pub fn ck(self) -> Res<Num> {
        if !self.v.is_finite() || self.v.abs() >= 1e100 {
            return Err(Er::Math);
        }
        Ok(if self.v.abs() < 1e-99 { Num::int(0) } else { self })
    }
    /// A result of a numeric routine: snap to an integer lost to rounding.
    pub fn snap(v: f64) -> Num {
        let r = v.round();
        if r != 0.0 && r.abs() < 1e12 && (v - r).abs() <= 2e-14 * r.abs() {
            Num::int(r as i128)
        } else {
            Num::f(v)
        }
    }
    fn both<'a>(&'a self, o: &'a Num) -> Option<(&'a Exact, &'a Exact)> {
        Some((self.e.as_ref()?, o.e.as_ref()?))
    }
    pub fn neg(&self) -> Num {
        Num { v: -self.v, e: self.e.as_ref().map(|e| e.neg()) }
    }
    pub fn add(&self, o: &Num) -> Res<Num> {
        if let Some(e) = self.both(o).and_then(|(a, b)| a.add(b)) {
            return Num::ex(e).ck();
        }
        let v = self.v + o.v;
        // The calculator works with 15 digits, so rounding residue is zero.
        if v.abs() <= 1.5e-15 * self.v.abs().max(o.v.abs()) {
            return Ok(Num::int(0));
        }
        Num::f(v).ck()
    }
    pub fn sub(&self, o: &Num) -> Res<Num> {
        self.add(&o.neg())
    }
    pub fn mul(&self, o: &Num) -> Res<Num> {
        if let Some(e) = self.both(o).and_then(|(a, b)| a.mul(b)) {
            return Num::ex(e).ck();
        }
        Num::f(self.v * o.v).ck()
    }
    pub fn div(&self, o: &Num) -> Res<Num> {
        if o.is_zero() {
            return Err(Er::Math);
        }
        if let Some(e) = self.both(o).and_then(|(a, b)| a.div(b)) {
            return Num::ex(e).ck();
        }
        Num::f(self.v / o.v).ck()
    }
    pub fn abs(&self) -> Num {
        if self.v < 0.0 {
            self.neg()
        } else {
            self.clone()
        }
    }
    pub fn sqrt(&self) -> Res<Num> {
        if self.v < 0.0 {
            return Err(Er::Math);
        }
        let exact = || {
            let r = self.as_rat()?;
            let (k, s) = square_part(r.n.checked_mul(r.d)?)?;
            Some(Exact::term(Rat::new(k, r.d)?, s, 0))
        };
        Ok(exact().map(Num::ex).unwrap_or_else(|| Num::f(self.v.sqrt())))
    }
    /// The real `n`-th root; odd roots accept negative values.
    pub fn root(&self, n: i128) -> Res<Num> {
        if n == 0 {
            return Err(Er::Math);
        }
        if n < 0 {
            return Num::int(1).div(&self.root(-n)?);
        }
        if n == 2 {
            return self.sqrt();
        }
        if self.v < 0.0 {
            if n % 2 == 0 {
                return Err(Er::Math);
            }
            return Ok(self.neg().root(n)?.neg());
        }
        let exact = || {
            let r = self.as_rat()?;
            let e = u32::try_from(n).ok()?;
            let side = |x: i128| {
                let g = (x as f64).powf(1.0 / n as f64).round() as i128;
                (g.checked_pow(e)? == x).then_some(g)
            };
            Rat::new(side(r.n)?, side(r.d)?)
        };
        if let Some(r) = exact() {
            return Ok(Num::rat(r));
        }
        let v = if n == 3 { self.v.cbrt() } else { self.v.powf(1.0 / n as f64) };
        Num::f(v).ck()
    }
    pub fn powi(&self, n: i128) -> Res<Num> {
        if self.is_zero() {
            return if n > 0 { Ok(Num::int(0)) } else { Err(Er::Math) };
        }
        if n < 0 {
            return Num::int(1).div(&self.powi(-n)?);
        }
        if n <= 400 {
            if let Some(e) = &self.e {
                let mut acc = Some(Exact::rat(Rat::ONE));
                if let Some(r) = e.as_rat() {
                    acc = r.powi(n as u32).map(Exact::rat);
                } else {
                    for _ in 0..n {
                        acc = acc.and_then(|a| a.mul(e));
                    }
                }
                if let Some(a) = acc {
                    return Num::ex(a).ck();
                }
            }
        }
        Num::f(self.v.powf(n as f64)).ck()
    }
    pub fn pow(&self, o: &Num) -> Res<Num> {
        if let Some(n) = o.as_int() {
            return self.powi(n);
        }
        if self.is_zero() {
            return if o.v > 0.0 { Ok(Num::int(0)) } else { Err(Er::Math) };
        }
        if let Some(r) = o.as_rat() {
            if r.d <= 1000 && r.n.abs() <= 1000 {
                let root = self.root(r.d)?;
                if root.e.is_some() {
                    return root.powi(r.n);
                }
                let sign = if self.v < 0.0 && r.n % 2 != 0 { -1.0 } else { 1.0 };
                return Num::snap(sign * self.v.abs().powf(o.v)).ck();
            }
        }
        if self.v < 0.0 {
            return Err(Er::Math);
        }
        Num::snap(self.v.powf(o.v)).ck()
    }
    pub fn ln(&self) -> Res<Num> {
        if self.v <= 0.0 {
            return Err(Er::Math);
        }
        Ok(Num::snap(self.v.ln()))
    }
    pub fn log10(&self) -> Res<Num> {
        if self.v <= 0.0 {
            return Err(Er::Math);
        }
        Ok(Num::snap(self.v.log10()))
    }
    pub fn log_base(&self, b: &Num) -> Res<Num> {
        if self.v <= 0.0 || b.v <= 0.0 || b.v == 1.0 {
            return Err(Er::Math);
        }
        // log_b(x) = p/q exactly when x^q = b^p for a small q.
        if let (Some(x), Some(y)) = (self.as_rat(), b.as_rat()) {
            let v = self.v.ln() / b.v.ln();
            for q in 1..=6i128 {
                let p = (v * q as f64).round() as i128;
                if (v * q as f64 - p as f64).abs() < 1e-10 && p.abs() <= 120 {
                    let y = if p < 0 { y.inv() } else { Some(y) };
                    let l = x.powi(q as u32);
                    let r = y.and_then(|y| y.powi(p.unsigned_abs() as u32));
                    if l.is_some() && l == r {
                        return Ok(Num::rat(Rat::new(p, q).unwrap()));
                    }
                }
            }
        }
        Ok(Num::snap(self.v.ln() / b.v.ln()))
    }
    pub fn exp(&self) -> Res<Num> {
        if self.is_zero() {
            return Ok(Num::int(1));
        }
        Num::snap(self.v.exp()).ck()
    }

    // ------------------------------------------------------- trigonometry

    /// The angle in degrees, when it is an exact rational number of degrees.
    fn exact_deg(&self, u: Angle) -> Option<Rat> {
        match u {
            Angle::Deg => self.as_rat(),
            Angle::Gra => self.as_rat()?.mul(Rat { n: 9, d: 10 }),
            Angle::Rad => match self.e.as_ref()?.0.as_slice() {
                [] => Some(Rat::ZERO),
                [Term { c, r: 1, p: 1 }] => c.mul(Rat::int(180)),
                _ => None,
            },
        }
    }
    /// Degrees back into the unit `u`.
    fn from_deg(d: Rat, u: Angle) -> Option<Num> {
        Some(match u {
            Angle::Deg => Num::rat(d),
            Angle::Gra => Num::rat(d.mul(Rat { n: 10, d: 9 })?),
            Angle::Rad => Num::ex(Exact::term(d.mul(Rat { n: 1, d: 180 })?, 1, 1)),
        })
    }
    pub fn from_rad(v: f64, u: Angle) -> Num {
        Num::f(match u {
            Angle::Deg => v.to_degrees(),
            Angle::Rad => v,
            Angle::Gra => v / PI * 200.0,
        })
    }
    /// Convert an angle between units (used by the DRG marks).
    pub fn convert_angle(&self, from: Angle, to: Angle) -> Res<Num> {
        if from == to {
            return Ok(self.clone());
        }
        if let Some(n) = self.exact_deg(from).and_then(|d| Num::from_deg(d, to)) {
            return Ok(n);
        }
        let rad = match from {
            Angle::Deg => self.v.to_radians(),
            Angle::Rad => self.v,
            Angle::Gra => self.v / 200.0 * PI,
        };
        Num::from_rad(rad, to).ck()
    }
    fn trig_range(&self, u: Angle) -> Res<()> {
        let max = match u {
            Angle::Deg => 9e9,
            Angle::Rad => 157_079_632.7,
            Angle::Gra => 1e10,
        };
        if self.v.abs() >= max {
            Err(Er::Math)
        } else {
            Ok(())
        }
    }
    /// Either an exact multiple of 15 degrees (mod 24) or a reduced radian value.
    fn split_angle(&self, u: Angle) -> Result<usize, f64> {
        if let Some(d) = self.exact_deg(u) {
            if d.d == 1 && d.n % 15 == 0 {
                return Ok((d.n / 15).rem_euclid(24) as usize);
            }
            if let Some(m) = d.d.checked_mul(360) {
                return Err((d.n.rem_euclid(m) as f64 / d.d as f64).to_radians());
            }
        }
        Err(match u {
            Angle::Deg => (self.v % 360.0).to_radians(),
            Angle::Rad => self.v,
            Angle::Gra => (self.v % 400.0) / 200.0 * PI,
        })
    }
    pub fn sin(&self, u: Angle) -> Res<Num> {
        self.trig_range(u)?;
        Ok(match self.split_angle(u) {
            Ok(k) => sin15(k),
            Err(r) => tidy(r.sin()),
        })
    }
    pub fn cos(&self, u: Angle) -> Res<Num> {
        self.trig_range(u)?;
        Ok(match self.split_angle(u) {
            Ok(k) => sin15(k + 6),
            Err(r) => tidy(r.cos()),
        })
    }
    pub fn tan(&self, u: Angle) -> Res<Num> {
        self.trig_range(u)?;
        match self.split_angle(u) {
            Ok(k) => sin15(k).div(&sin15(k + 6)),
            Err(r) => {
                if r.cos().abs() < 1e-15 {
                    return Err(Er::Math);
                }
                Ok(tidy(r.tan()))
            }
        }
    }
    fn inverse(&self, rad: f64, u: Angle, check: fn(&Num, Angle) -> Res<Num>) -> Res<Num> {
        if self.e.is_some() {
            let k = (rad.to_degrees() / 15.0).round();
            if (rad.to_degrees() - 15.0 * k).abs() < 1e-9 {
                let d = Rat::int(15 * k as i128);
                if let Ok(back) = check(&Num::rat(d), Angle::Deg) {
                    if back.e == self.e {
                        if let Some(n) = Num::from_deg(d, u) {
                            return Ok(n);
                        }
                    }
                }
            }
        }
        Num::from_rad(rad, u).ck()
    }
    pub fn asin(&self, u: Angle) -> Res<Num> {
        if self.v.abs() > 1.0 {
            return Err(Er::Math);
        }
        self.inverse(self.v.asin(), u, Num::sin)
    }
    pub fn acos(&self, u: Angle) -> Res<Num> {
        if self.v.abs() > 1.0 {
            return Err(Er::Math);
        }
        self.inverse(self.v.acos(), u, Num::cos)
    }
    pub fn atan(&self, u: Angle) -> Res<Num> {
        self.inverse(self.v.atan(), u, Num::tan)
    }
    /// `atan2(self, x)` in the unit `u`.
    pub fn atan2(&self, x: &Num, u: Angle) -> Res<Num> {
        let half = |s: i128| Num::from_deg(Rat::int(s), u).ok_or(Er::Math);
        if x.is_zero() {
            return if self.v > 0.0 {
                half(90)
            } else if self.v < 0.0 {
                half(-90)
            } else {
                half(0)
            };
        }
        let a = self.div(x)?.atan(u)?;
        if x.v > 0.0 {
            Ok(a)
        } else if self.v >= 0.0 {
            a.add(&half(180)?)
        } else {
            a.sub(&half(180)?)
        }
    }
}

/// Values such as `cos(pi / 2)` computed numerically leave residue near zero.
fn tidy(v: f64) -> Num {
    if v.abs() < 1e-15 {
        Num::int(0)
    } else {
        Num::snap(v)
    }
}

/// sin(15 k degrees), exactly.
fn sin15(k: usize) -> Num {
    let k = k % 24;
    if k >= 12 {
        return sin15(k - 12).neg();
    }
    let k = if k > 6 { 12 - k } else { k };
    let q = |n| Rat { n, d: 4 };
    let h = Rat { n: 1, d: 2 };
    Num::ex(match k {
        0 => Exact(vec![]),
        1 => Exact(vec![Term { c: q(-1), r: 2, p: 0 }, Term { c: q(1), r: 6, p: 0 }]),
        2 => Exact::rat(h),
        3 => Exact::term(h, 2, 0),
        4 => Exact::term(h, 3, 0),
        5 => Exact(vec![Term { c: q(1), r: 2, p: 0 }, Term { c: q(1), r: 6, p: 0 }]),
        _ => Exact::rat(Rat::ONE),
    })
}

// ---------------------------------------------------------- complex numbers

#[derive(Clone, Debug, PartialEq)]
pub struct Cx {
    pub re: Num,
    pub im: Num,
}

impl From<Num> for Cx {
    fn from(re: Num) -> Cx {
        Cx { re, im: Num::int(0) }
    }
}

impl Cx {
    pub fn new(re: Num, im: Num) -> Cx {
        Cx { re, im }
    }
    pub fn is_real(&self) -> bool {
        self.im.is_zero()
    }
    pub fn real(&self) -> Res<&Num> {
        if self.is_real() {
            Ok(&self.re)
        } else {
            Err(Er::Math)
        }
    }
    pub fn neg(&self) -> Cx {
        Cx::new(self.re.neg(), self.im.neg())
    }
    pub fn conj(&self) -> Cx {
        Cx::new(self.re.clone(), self.im.neg())
    }
    pub fn add(&self, o: &Cx) -> Res<Cx> {
        Ok(Cx::new(self.re.add(&o.re)?, self.im.add(&o.im)?))
    }
    pub fn sub(&self, o: &Cx) -> Res<Cx> {
        self.add(&o.neg())
    }
    pub fn mul(&self, o: &Cx) -> Res<Cx> {
        if self.is_real() && o.is_real() {
            return Ok(self.re.mul(&o.re)?.into());
        }
        Ok(Cx::new(
            self.re.mul(&o.re)?.sub(&self.im.mul(&o.im)?)?,
            self.re.mul(&o.im)?.add(&self.im.mul(&o.re)?)?,
        ))
    }
    pub fn div(&self, o: &Cx) -> Res<Cx> {
        if o.is_real() {
            return Ok(Cx::new(self.re.div(&o.re)?, self.im.div(&o.re)?));
        }
        let d = o.re.mul(&o.re)?.add(&o.im.mul(&o.im)?)?;
        let n = self.mul(&o.conj())?;
        Ok(Cx::new(n.re.div(&d)?, n.im.div(&d)?))
    }
    pub fn abs(&self) -> Res<Num> {
        if self.is_real() {
            return Ok(self.re.abs());
        }
        self.re.mul(&self.re)?.add(&self.im.mul(&self.im)?)?.sqrt()
    }
    pub fn arg(&self, u: Angle) -> Res<Num> {
        self.im.atan2(&self.re, u)
    }
    pub fn polar(r: &Num, t: &Num, u: Angle) -> Res<Cx> {
        Ok(Cx::new(r.mul(&t.cos(u)?)?, r.mul(&t.sin(u)?)?))
    }
    pub fn sqrt(&self) -> Res<Cx> {
        if self.is_real() {
            return Ok(if self.re.v >= 0.0 {
                self.re.sqrt()?.into()
            } else {
                Cx::new(Num::int(0), self.re.neg().sqrt()?)
            });
        }
        let r = self.abs()?;
        let two = Num::int(2);
        let a = r.add(&self.re)?.div(&two)?.sqrt()?;
        let b = r.sub(&self.re)?.div(&two)?.sqrt()?;
        Ok(Cx::new(a, if self.im.v < 0.0 { b.neg() } else { b }))
    }
    pub fn powi(&self, n: i128) -> Res<Cx> {
        if self.is_real() {
            return Ok(self.re.powi(n)?.into());
        }
        if n.abs() > 1000 {
            return Err(Er::Math);
        }
        let mut acc = Cx::from(Num::int(1));
        for _ in 0..n.abs() {
            acc = acc.mul(self)?;
        }
        if n < 0 {
            acc = Cx::from(Num::int(1)).div(&acc)?;
        }
        Ok(acc)
    }
    pub fn pow(&self, o: &Cx) -> Res<Cx> {
        let e = o.real()?;
        if self.is_real() {
            return Ok(self.re.pow(e)?.into());
        }
        self.powi(e.as_int().ok_or(Er::Math)?)
    }
}

// ------------------------------------------------------- decimal formatting

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Digits {
    Norm1,
    Norm2,
    Fix(u8),
    Sci(u8),
}

/// A decimal ready for the display: `m` or `m x 10^e`.
#[derive(Clone, PartialEq, Debug)]
pub struct Dec {
    pub m: String,
    pub e: Option<i32>,
}

/// Round `|v|` to `sig` digits, half up, working from 15 digits like the real thing.
fn round_digits(v: f64, sig: i32) -> (Vec<u8>, i32) {
    let s = format!("{:.14e}", v.abs());
    let (m, e) = s.split_once('e').unwrap();
    let mut d: Vec<u8> = m.bytes().filter(|b| *b != b'.').map(|b| b - b'0').collect();
    let mut e: i32 = e.parse().unwrap();
    if sig >= 15 {
        return (d, e);
    }
    if sig < 0 {
        return (vec![0], 0);
    }
    let up = d[sig as usize] >= 5;
    d.truncate(sig as usize);
    if up {
        let mut i = d.len();
        loop {
            if i == 0 {
                d.insert(0, 1);
                e += 1;
                break;
            }
            i -= 1;
            if d[i] == 9 {
                d[i] = 0;
            } else {
                d[i] += 1;
                break;
            }
        }
    }
    if d.is_empty() {
        return (vec![0], 0);
    }
    (d, e)
}

/// Place the decimal point after position `point` of the digit string.
fn place(d: &[u8], point: i32, decimals: Option<usize>) -> String {
    let mut s = String::new();
    if point <= 0 {
        s.push('0');
    }
    for i in 0..point.max(0) {
        s.push((b'0' + d.get(i as usize).copied().unwrap_or(0)) as char);
    }
    let mut frac = String::new();
    for _ in point..0 {
        frac.push('0');
    }
    for x in d.iter().skip(point.max(0) as usize) {
        frac.push((b'0' + x) as char);
    }
    match decimals {
        Some(n) => {
            while frac.len() < n {
                frac.push('0');
            }
            frac.truncate(n);
        }
        None => frac = frac.trim_end_matches('0').to_string(),
    }
    if !frac.is_empty() {
        s.push('.');
        s += &frac;
    }
    s
}

pub fn format_dec(v: f64, f: Digits) -> Dec {
    let neg = if v < 0.0 { "-" } else { "" };
    let sci = |sig: i32, keep: bool| {
        let (d, e) = round_digits(v, sig);
        let m = place(&d, 1, keep.then_some(sig as usize - 1));
        Dec { m: format!("{neg}{m}"), e: Some(e) }
    };
    if v == 0.0 {
        return match f {
            Digits::Fix(n) => Dec { m: place(&[0], 1, Some(n as usize)), e: None },
            Digits::Sci(n) if n > 9 => Dec { m: "0".into(), e: Some(0) },
            Digits::Sci(n) => {
                let sig = if n == 0 { 10 } else { n as usize };
                Dec { m: place(&[0], 1, Some(sig - 1)), e: Some(0) }
            }
            _ => Dec { m: "0".into(), e: None },
        };
    }
    match f {
        Digits::Norm1 | Digits::Norm2 => {
            let (d, e) = round_digits(v, 10);
            let low = if f == Digits::Norm1 { -2 } else { -9 };
            if e >= low && e < 10 {
                Dec { m: format!("{neg}{}", place(&d, e + 1, None)), e: None }
            } else {
                sci(10, false)
            }
        }
        Digits::Fix(n) => {
            let (_, e) = round_digits(v, 15);
            if e >= 10 {
                return sci(10, false);
            }
            // The display holds ten digits.
            let n = (n as i32).min(if e >= 0 { 9 - e } else { 9 });
            let sig = e + 1 + n;
            let (d, e2) = round_digits(v, sig);
            let m = place(&d, if d == [0] { 1 } else { e2 + 1 }, Some(n as usize));
            let zero = m.bytes().all(|b| b == b'0' || b == b'.');
            Dec { m: if zero { m } else { format!("{neg}{m}") }, e: None }
        }
        // The F-E key: all digits, without trailing zeros.
        Digits::Sci(n) if n > 9 => sci(10, false),
        Digits::Sci(n) => sci(if n == 0 { 10 } else { n as i32 }, true),
    }
}

/// Engineering notation with the exponent `e` (a multiple of three).
pub fn format_eng(v: f64, e: i32, f: Digits) -> Dec {
    if v == 0.0 {
        return Dec { m: "0".into(), e: Some(e) };
    }
    let neg = if v < 0.0 { "-" } else { "" };
    let sig = match f {
        Digits::Sci(n) if (1..=9).contains(&n) => n as i32,
        _ => 10,
    };
    let (d, x) = round_digits(v, sig);
    Dec { m: format!("{neg}{}", place(&d, x + 1 - e, None)), e: Some(e) }
}

/// The natural engineering exponent of `v`.
pub fn eng_exp(v: f64) -> i32 {
    if v == 0.0 {
        return 0;
    }
    round_digits(v, 10).1.div_euclid(3) * 3
}

/// `Rnd(`: round to what the display shows.
pub fn round_display(n: &Num, f: Digits) -> Num {
    let d = format_dec(n.v, f);
    match Rat::from_dec(&d.m, d.e.unwrap_or(0)) {
        Some(r) => Num::rat(r),
        None => Num::f(format!("{}e{}", d.m, d.e.unwrap_or(0)).parse().unwrap_or(n.v)),
    }
}

/// Degrees, minutes, seconds text for a decimal-degree value.
pub fn format_dms(v: f64) -> Option<String> {
    if v.abs() >= 1e7 {
        return None;
    }
    let t = (v.abs() * 360_000.0).round() as i64;
    let (d, m, cs) = (t / 360_000, t / 6000 % 60, t % 6000);
    let mut s = format!("{}", cs / 100);
    if cs % 100 != 0 {
        s += &format!(".{:02}", cs % 100);
        s = s.trim_end_matches('0').to_string();
    }
    let neg = if v < 0.0 && t != 0 { "-" } else { "" };
    Some(format!("{neg}{d}°{m}'{s}\""))
}
