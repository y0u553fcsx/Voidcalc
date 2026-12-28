//! Statistics, regression, equations.

use crate::expr::{Est, S};
use crate::num::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Reg {
    #[default]
    OneVar,
    Linear,
    Quad,
    Log,
    Exp,
    AbExp,
    Power,
    Inverse,
}

#[derive(Clone, Default, Debug)]
pub struct Stats {
    pub kind: Reg,
    /// x, y, frequency
    pub rows: Vec<[Num; 3]>,
}

type N = Num;

impl Stats {
    fn sum(&self, f: impl Fn(&N, &N) -> Res<N>) -> Res<N> {
        let mut s = N::int(0);
        for [x, y, w] in &self.rows {
            if w.v != 0.0 {
                s = s.add(&f(x, y)?.mul(w)?)?;
            }
        }
        Ok(s)
    }
    fn n(&self) -> Res<N> {
        let n = self.sum(|_, _| Ok(N::int(1)))?;
        if n.v <= 0.0 || self.rows.iter().any(|r| r[2].v < 0.0) {
            return Err(Er::Math);
        }
        Ok(n)
    }
    fn deviation(&self, i: usize, sample: bool) -> Res<N> {
        let n = self.n()?;
        let pick = |x: &N, y: &N| if i == 0 { x.clone() } else { y.clone() };
        let mean = self.sum(|x, y| Ok(pick(x, y)))?.div(&n)?;
        let ss = self.sum(|x, y| pick(x, y).sub(&mean)?.powi(2))?;
        let d = if sample { n.sub(&N::int(1))? } else { n };
        ss.div(&d)?.sqrt()
    }
    fn extreme(&self, i: usize, max: bool) -> Res<N> {
        let it = self.rows.iter().filter(|r| r[2].v > 0.0).map(|r| &r[i]);
        let cmp = |a: &&N, b: &&N| a.v.total_cmp(&b.v);
        if max { it.max_by(cmp) } else { it.min_by(cmp) }.cloned().ok_or(Er::Math)
    }
    pub fn get(&self, s: S) -> Res<N> {
        let paired = matches!(
            s,
            S::SumY2 | S::SumY | S::SumXY | S::SumX3 | S::SumX2Y | S::SumX4 | S::MeanY | S::PopY
                | S::SmpY | S::MinY | S::MaxY | S::RegA | S::RegB | S::RegC | S::RegR
        );
        if paired && self.kind == Reg::OneVar {
            return Err(Er::Syntax);
        }
        match s {
            S::N => self.n(),
            S::SumX => self.sum(|x, _| Ok(x.clone())),
            S::SumX2 => self.sum(|x, _| x.mul(x)),
            S::SumX3 => self.sum(|x, _| x.powi(3)),
            S::SumX4 => self.sum(|x, _| x.powi(4)),
            S::SumY => self.sum(|_, y| Ok(y.clone())),
            S::SumY2 => self.sum(|_, y| y.mul(y)),
            S::SumXY => self.sum(|x, y| x.mul(y)),
            S::SumX2Y => self.sum(|x, y| x.mul(x)?.mul(y)),
            S::MeanX => self.get(S::SumX)?.div(&self.n()?),
            S::MeanY => self.get(S::SumY)?.div(&self.n()?),
            S::PopX => self.deviation(0, false),
            S::SmpX => self.deviation(0, true),
            S::PopY => self.deviation(1, false),
            S::SmpY => self.deviation(1, true),
            S::MinX => self.extreme(0, false),
            S::MaxX => self.extreme(0, true),
            S::MinY => self.extreme(1, false),
            S::MaxY => self.extreme(1, true),
            S::RegA => Ok(self.fit()?.0),
            S::RegB => Ok(self.fit()?.1),
            S::RegC if self.kind == Reg::Quad => Ok(self.fit()?.2),
            S::RegR if self.kind != Reg::Quad => Ok(self.fit()?.2),
            S::RegC | S::RegR => Err(Er::Syntax),
        }
    }
    /// Coefficients A, B and either C (quadratic) or r.
    fn fit(&self) -> Res<(N, N, N)> {
        let n = self.n()?;
        if self.kind == Reg::Quad {
            let g = |s| self.get(s);
            let (x1, x2, x3, x4) = (g(S::SumX)?, g(S::SumX2)?, g(S::SumX3)?, g(S::SumX4)?);
            let m = vec![
                vec![n, x1.clone(), x2.clone(), g(S::SumY)?],
                vec![x1, x2.clone(), x3.clone(), g(S::SumXY)?],
                vec![x2, x3, x4, g(S::SumX2Y)?],
            ];
            let Solution::One(v) = linear(m)? else { return Err(Er::Math) };
            return Ok((v[0].clone(), v[1].clone(), v[2].clone()));
        }
        let tx = |x: &N| match self.kind {
            Reg::Log | Reg::Power => x.ln(),
            Reg::Inverse => N::int(1).div(x),
            _ => Ok(x.clone()),
        };
        let ty = |y: &N| match self.kind {
            Reg::Exp | Reg::AbExp | Reg::Power => y.ln(),
            _ => Ok(y.clone()),
        };
        let mx = self.sum(|x, _| tx(x))?.div(&n)?;
        let my = self.sum(|_, y| ty(y))?.div(&n)?;
        let sxx = self.sum(|x, _| tx(x)?.sub(&mx)?.powi(2))?;
        let syy = self.sum(|_, y| ty(y)?.sub(&my)?.powi(2))?;
        let sxy = self.sum(|x, y| tx(x)?.sub(&mx)?.mul(&ty(y)?.sub(&my)?))?;
        let b = sxy.div(&sxx)?;
        let a = my.sub(&b.mul(&mx)?)?;
        let r = if syy.is_zero() { N::int(0) } else { sxy.div(&sxx.mul(&syy)?.sqrt()?)? };
        Ok(match self.kind {
            Reg::Exp | Reg::Power => (a.exp()?, b, r),
            Reg::AbExp => (a.exp()?, b.exp()?, r),
            _ => (a, b, r),
        })
    }
    pub fn estimate(&self, k: Est, v: &N) -> Res<N> {
        if self.kind == Reg::OneVar {
            return Err(Er::Syntax);
        }
        let (a, b, c) = self.fit()?;
        let one = N::int(1);
        if k == Est::Y {
            return match self.kind {
                Reg::Quad => a.add(&b.mul(v)?)?.add(&c.mul(&v.mul(v)?)?),
                Reg::Log => a.add(&b.mul(&v.ln()?)?),
                Reg::Exp => a.mul(&b.mul(v)?.exp()?),
                Reg::AbExp => a.mul(&b.pow(v)?),
                Reg::Power => a.mul(&v.pow(&b)?),
                Reg::Inverse => a.add(&b.div(v)?),
                _ => a.add(&b.mul(v)?),
            };
        }
        if self.kind == Reg::Quad {
            let r = polynomial(&[c, b, a.sub(v)?])?;
            let i = if k == Est::X2 { r.len() - 1 } else { 0 };
            return Ok(r[i].real()?.clone());
        }
        if k != Est::X {
            return Err(Er::Syntax);
        }
        match self.kind {
            Reg::Log => v.sub(&a)?.div(&b)?.exp(),
            Reg::Exp => v.div(&a)?.ln()?.div(&b),
            Reg::AbExp => v.div(&a)?.ln()?.div(&b.ln()?),
            Reg::Power => v.div(&a)?.pow(&one.div(&b)?),
            Reg::Inverse => b.div(&v.sub(&a)?),
            _ => v.sub(&a)?.div(&b),
        }
    }
}

/// Standard normal distribution function.
pub fn normal_cdf(x: f64) -> f64 {
    let z = x.abs();
    let pdf = (-0.5 * z * z).exp() / (2.0 * std::f64::consts::PI).sqrt();
    let tail = if z < 3.0 {
        // Phi(z) - 1/2 = pdf * (z + z^3/3 + z^5/15 + ...)
        let (mut t, mut s, mut k) = (z, z, 1.0);
        while t > 1e-18 * s {
            k += 2.0;
            t *= z * z / k;
            s += t;
        }
        0.5 - pdf * s
    } else {
        let mut c = z;
        for k in (1..=120).rev() {
            c = z + k as f64 / c;
        }
        pdf / c
    };
    if x > 0.0 {
        1.0 - tail
    } else {
        tail
    }
}

// --------------------------------------------------------------- equations

#[derive(Clone, PartialEq, Debug)]
pub enum Solution {
    One(Vec<Num>),
    None,
    Infinite,
}

/// Gaussian elimination on an augmented matrix.
pub fn linear(mut m: Vec<Vec<Num>>) -> Res<Solution> {
    let n = m.len();
    let mut row = 0;
    let mut pivots = vec![];
    for col in 0..n {
        let best = (row..n).max_by(|a, b| m[*a][col].v.abs().total_cmp(&m[*b][col].v.abs()));
        let Some(p) = best.filter(|p| !m[*p][col].is_zero()) else { continue };
        m.swap(row, p);
        for i in (0..n).filter(|i| *i != row) {
            if m[i][col].is_zero() {
                continue;
            }
            let k = m[i][col].div(&m[row][col])?;
            for j in 0..=n {
                m[i][j] = if j == col { Num::int(0) } else { m[i][j].sub(&k.mul(&m[row][j])?)? };
            }
        }
        pivots.push(col);
        row += 1;
    }
    if row < n {
        let bad = (row..n).any(|i| !m[i][n].is_zero());
        return Ok(if bad { Solution::None } else { Solution::Infinite });
    }
    let v = (0..n).map(|i| m[i][n].div(&m[i][i])).collect::<Res<_>>()?;
    Ok(Solution::One(v))
}

/// Roots of a quadratic or cubic, highest coefficient first. Repeated roots appear once.
pub fn polynomial(c: &[Num]) -> Res<Vec<Cx>> {
    if c[0].is_zero() {
        return Err(Er::Math);
    }
    let mut r = if c.len() == 3 { quadratic(&c[0], &c[1], &c[2])? } else { cubic(c)? };
    let mut out: Vec<Cx> = vec![];
    for x in r.drain(..) {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    Ok(out)
}

fn quadratic(a: &N, b: &N, c: &N) -> Res<Vec<Cx>> {
    let two_a = a.add(a)?;
    let d = b.mul(b)?.sub(&N::int(4).mul(&a.mul(c)?)?)?;
    let mid = b.neg().div(&two_a)?;
    let half = d.abs().sqrt()?.div(&two_a)?;
    if d.v < 0.0 {
        return Ok(vec![Cx::new(mid.clone(), half.clone()), Cx::new(mid, half.neg())]);
    }
    if half.e.is_some() && mid.e.is_some() {
        return Ok(vec![mid.add(&half)?.into(), mid.sub(&half)?.into()]);
    }
    // Numerically, get the larger root first and the other from the product.
    let s = if b.v < 0.0 { -1.0 } else { 1.0 };
    let q = -0.5 * (b.v + s * d.v.sqrt());
    if q == 0.0 {
        return Ok(vec![N::int(0).into(); 2]);
    }
    let (p, q) = (N::snap(q / a.v), N::snap(c.v / q));
    let first_plus = if s < 0.0 { [p, q] } else { [q, p] };
    Ok(first_plus.map(Cx::from).to_vec())
}

fn cubic(k: &[Num]) -> Res<Vec<Cx>> {
    let eval = |x: &N| k.iter().try_fold(N::int(0), |s, c| s.mul(x)?.add(c));
    let (a, b, c, d) = (k[0].v, k[1].v, k[2].v, k[3].v);
    let (b1, c1, d1) = (b / a, c / a, d / a);
    let p = c1 - b1 * b1 / 3.0;
    let q = 2.0 * b1.powi(3) / 27.0 - b1 * c1 / 3.0 + d1;
    let disc = q * q / 4.0 + p.powi(3) / 27.0;
    let mut real = if disc > 0.0 {
        let s = disc.sqrt();
        let u = if q > 0.0 { (-q / 2.0 - s).cbrt() } else { (-q / 2.0 + s).cbrt() };
        vec![u - if u == 0.0 { 0.0 } else { p / (3.0 * u) } - b1 / 3.0]
    } else if p == 0.0 {
        vec![-b1 / 3.0]
    } else {
        let m = 2.0 * (-p / 3.0).sqrt();
        let t = (3.0 * q / (p * m)).clamp(-1.0, 1.0).acos() / 3.0;
        let third = 2.0 * std::f64::consts::PI / 3.0;
        (0..3).map(|i| m * (t - third * i as f64).cos() - b1 / 3.0).collect()
    };
    for x in &mut real {
        for _ in 0..4 {
            let f = ((a * *x + b) * *x + c) * *x + d;
            let g = (3.0 * a * *x + 2.0 * b) * *x + c;
            if g != 0.0 && (f / g).abs() < 1e-3 * x.abs().max(1.0) {
                *x -= f / g;
            }
        }
    }
    // A rational root p/q (q divides the leading coefficient) lets the rest stay exact.
    let rats: Option<Vec<Rat>> = k.iter().map(|n| n.as_rat()).collect();
    if let Some(rats) = rats {
        let lcm = rats.iter().try_fold(1i128, |l, r| {
            let g = Rat::new(l, r.d)?;
            g.n.checked_mul(r.d)
        });
        if let Some(lead) = lcm.and_then(|l| rats[0].n.checked_mul(l / rats[0].d)) {
            let lead = lead.abs();
            for x in &real {
                let n = (x * lead as f64).round();
                if n.abs() > 1e15 || (x * lead as f64 - n).abs() > 1e-3 {
                    continue;
                }
                let Some(r) = Rat::new(n as i128, lead).map(N::rat) else { continue };
                if eval(&r)?.is_zero() {
                    let b2 = k[0].mul(&r)?.add(&k[1])?;
                    let c2 = b2.mul(&r)?.add(&k[2])?;
                    let mut out = vec![Cx::from(r)];
                    out.extend(quadratic(&k[0], &b2, &c2)?);
                    return Ok(out);
                }
            }
        }
    }
    if real.len() == 1 {
        let x = real[0];
        let (b2, c2) = (b1 + x, (b1 + x) * x + c1);
        let mut out = vec![Cx::from(N::snap(x))];
        out.extend(quadratic(&N::int(1), &N::f(b2), &N::f(c2))?);
        return Ok(out);
    }
    Ok(real.into_iter().map(|x| N::snap(x).into()).collect())
}
