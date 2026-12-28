//! Evaluation of parsed expressions.

use crate::expr::{Est, Ex, Op, Stmt, F, S};
use crate::num::*;
use crate::stat::Stats;

#[derive(Clone, PartialEq, Debug)]
pub struct Mat {
    pub r: usize,
    pub c: usize,
    pub d: Vec<Num>,
}

impl Mat {
    pub fn zero(r: usize, c: usize) -> Mat {
        Mat { r, c, d: vec![Num::int(0); r * c] }
    }
    pub fn at(&self, r: usize, c: usize) -> &Num {
        &self.d[r * self.c + c]
    }
    fn map(&self, f: impl Fn(&Num) -> Res<Num>) -> Res<Mat> {
        Ok(Mat { r: self.r, c: self.c, d: self.d.iter().map(f).collect::<Res<_>>()? })
    }
    fn zip(&self, o: &Mat, f: impl Fn(&Num, &Num) -> Res<Num>) -> Res<Mat> {
        if (self.r, self.c) != (o.r, o.c) {
            return Err(Er::Dimension);
        }
        let d = self.d.iter().zip(&o.d).map(|(a, b)| f(a, b)).collect::<Res<_>>()?;
        Ok(Mat { d, ..*self })
    }
    fn mul(&self, o: &Mat) -> Res<Mat> {
        if self.c != o.r {
            return Err(Er::Dimension);
        }
        let mut m = Mat::zero(self.r, o.c);
        for i in 0..self.r {
            for j in 0..o.c {
                let mut s = Num::int(0);
                for k in 0..self.c {
                    s = s.add(&self.at(i, k).mul(o.at(k, j))?)?;
                }
                m.d[i * o.c + j] = s;
            }
        }
        Ok(m)
    }
    fn trn(&self) -> Mat {
        let mut m = Mat::zero(self.c, self.r);
        for i in 0..self.r {
            for j in 0..self.c {
                m.d[j * self.r + i] = self.at(i, j).clone();
            }
        }
        m
    }
    fn minor(&self, r: usize, c: usize) -> Mat {
        let mut d = vec![];
        for i in (0..self.r).filter(|i| *i != r) {
            for j in (0..self.c).filter(|j| *j != c) {
                d.push(self.at(i, j).clone());
            }
        }
        Mat { r: self.r - 1, c: self.c - 1, d }
    }
    pub fn det(&self) -> Res<Num> {
        if self.r != self.c {
            return Err(Er::Dimension);
        }
        if self.r == 1 {
            return Ok(self.d[0].clone());
        }
        let mut s = Num::int(0);
        for j in 0..self.c {
            let t = self.at(0, j).mul(&self.minor(0, j).det()?)?;
            s = if j % 2 == 0 { s.add(&t)? } else { s.sub(&t)? };
        }
        Ok(s)
    }
    fn inv(&self) -> Res<Mat> {
        let det = self.det()?;
        if det.is_zero() {
            return Err(Er::Math);
        }
        if self.r == 1 {
            return Ok(Mat { r: 1, c: 1, d: vec![Num::int(1).div(&det)?] });
        }
        let mut m = Mat::zero(self.r, self.r);
        for i in 0..self.r {
            for j in 0..self.r {
                let c = self.minor(i, j).det()?;
                let c = if (i + j) % 2 == 0 { c } else { c.neg() };
                m.d[j * self.r + i] = c.div(&det)?;
            }
        }
        Ok(m)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    C(Cx),
    M(Mat),
    V(Vec<Num>),
}

impl From<Num> for Val {
    fn from(n: Num) -> Val {
        Val::C(n.into())
    }
}

impl Val {
    pub fn cx(self) -> Res<Cx> {
        match self {
            Val::C(c) => Ok(c),
            _ => Err(Er::Math),
        }
    }
}

/// What a whole statement produced.
#[derive(Clone, PartialEq, Debug)]
pub enum Out {
    One(Val),
    /// `Pol(` and `Rec(` show two labelled values.
    Two(&'static str, Num, &'static str, Num),
}

pub struct Env {
    /// A B C D E F X Y M
    pub vars: Vec<Cx>,
    pub ans: Cx,
    /// MatA, MatB, MatC, MatAns
    pub mats: [Option<Mat>; 4],
    pub vcts: [Option<Vec<Num>>; 4],
    pub stats: Stats,
    pub angle: Angle,
    pub digits: Digits,
    pub complex: bool,
    pub seed: u64,
}

pub const VARS: &str = "ABCDEFXYM";

impl Default for Env {
    fn default() -> Self {
        Env::new()
    }
}

impl Env {
    pub fn new() -> Env {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Env {
            vars: vec![Num::int(0).into(); 9],
            ans: Num::int(0).into(),
            mats: Default::default(),
            vcts: Default::default(),
            stats: Stats::default(),
            angle: Angle::Deg,
            digits: Digits::Norm1,
            complex: false,
            seed: seed | 1,
        }
    }
    pub fn var(&self, c: char) -> &Cx {
        &self.vars[VARS.find(c).unwrap_or(0)]
    }
    pub fn set_var(&mut self, c: char, v: Cx) {
        if let Some(i) = VARS.find(c) {
            self.vars[i] = v;
        }
    }

    pub fn run(&mut self, s: &Stmt) -> Res<Out> {
        if let Ex::Fn(f @ (F::Pol | F::Rec), a) = &s.ex {
            let (p, q) = self.polar_rect(*f, a)?;
            let (l, m) = if *f == F::Pol { ("r=", "θ=") } else { ("X=", "Y=") };
            return Ok(Out::Two(l, p, m, q));
        }
        let v = self.eval(&s.ex)?;
        let nums: Vec<&Num> = match &v {
            Val::C(c) => vec![&c.re, &c.im],
            Val::M(m) => m.d.iter().collect(),
            Val::V(v) => v.iter().collect(),
        };
        if nums.iter().any(|n| !n.v.is_finite() || n.v.abs() >= 1e100) {
            return Err(Er::Math);
        }
        Ok(Out::One(v))
    }

    fn polar_rect(&mut self, f: F, a: &[Ex]) -> Res<(Num, Num)> {
        let (x, y) = (self.real(&a[0])?, self.real(&a[1])?);
        let (p, q) = if f == F::Pol {
            let z = Cx::new(x, y);
            (z.abs()?, z.arg(self.angle)?)
        } else {
            let z = Cx::polar(&x, &y, self.angle)?;
            (z.re, z.im)
        };
        self.set_var('X', p.clone().into());
        self.set_var('Y', q.clone().into());
        Ok((p, q))
    }

    pub fn real(&mut self, e: &Ex) -> Res<Num> {
        Ok(self.eval(e)?.cx()?.real()?.clone())
    }
    /// Evaluate `e` with `var` set to `x`.
    pub fn at(&mut self, e: &Ex, var: char, x: Num) -> Res<Num> {
        let old = self.var(var).clone();
        self.set_var(var, x.into());
        let r = self.real(e);
        self.set_var(var, old);
        r
    }

    pub fn eval(&mut self, e: &Ex) -> Res<Val> {
        Ok(match e {
            Ex::N(n) => n.clone().into(),
            Ex::Var(c) => {
                let v = self.var(*c).clone();
                if !self.complex && !v.is_real() {
                    return Err(Er::Math);
                }
                Val::C(v)
            }
            Ex::Ans => {
                if !self.complex && !self.ans.is_real() {
                    return Err(Er::Math);
                }
                Val::C(self.ans.clone())
            }
            Ex::I => Val::C(Cx::new(Num::int(0), Num::int(1))),
            Ex::Ran => Num::rat(Rat::new(self.random() % 1000, 1000).unwrap()).into(),
            Ex::Mat(i) => Val::M(self.mats[*i as usize].clone().ok_or(Er::Dimension)?),
            Ex::Vct(i) => Val::V(self.vcts[*i as usize].clone().ok_or(Er::Dimension)?),
            Ex::Stat(s) => self.stats.get(*s)?.into(),
            Ex::Neg(a) => match self.eval(a)? {
                Val::C(c) => Val::C(c.neg()),
                Val::M(m) => Val::M(m.map(|n| Ok(n.neg()))?),
                Val::V(v) => Val::V(v.iter().map(Num::neg).collect()),
            },
            Ex::Fact(a) => factorial(&self.real(a)?)?.into(),
            Ex::Unit(u, a) => {
                let to = self.angle;
                self.real(a)?.convert_angle(*u, to)?.into()
            }
            Ex::Conv(c, a) => crate::tables::convert(*c, &self.real(a)?)?.into(),
            Ex::Est(k, a) => {
                let v = self.real(a)?;
                self.estimate(*k, &v)?.into()
            }
            Ex::Bin(op, a, b) => {
                let (a, b) = (self.eval(a)?, self.eval(b)?);
                self.binary(*op, a, b)?
            }
            Ex::Fn(f, a) => self.function(*f, a)?,
        })
    }

    fn estimate(&mut self, k: Est, v: &Num) -> Res<Num> {
        match k {
            Est::T => {
                let (m, s) = (self.stats.get(S::MeanX)?, self.stats.get(S::PopX)?);
                v.sub(&m)?.div(&s)
            }
            _ => self.stats.estimate(k, v),
        }
    }

    fn binary(&mut self, op: Op, a: Val, b: Val) -> Res<Val> {
        use Val::*;
        Ok(match (op, a, b) {
            (Op::Add, C(a), C(b)) => C(a.add(&b)?),
            (Op::Sub, C(a), C(b)) => C(a.sub(&b)?),
            (Op::Mul, C(a), C(b)) => C(a.mul(&b)?),
            (Op::Div, C(a), C(b)) => {
                if b.re.is_zero() && b.im.is_zero() {
                    return Err(Er::Math);
                }
                C(a.div(&b)?)
            }
            (Op::Mod, C(a), C(b)) => remainder(a.real()?, b.real()?)?.into(),
            (Op::Pow, C(a), C(b)) => C(a.pow(&b)?),
            (Op::Root, C(n), C(x)) => {
                let (n, x) = (n.real()?.clone(), x.real()?.clone());
                match n.as_int() {
                    Some(i) => x.root(i)?.into(),
                    None => x.pow(&Num::int(1).div(&n)?)?.into(),
                }
            }
            (Op::Npr, C(n), C(r)) => permute(n.real()?, r.real()?, false)?.into(),
            (Op::Ncr, C(n), C(r)) => permute(n.real()?, r.real()?, true)?.into(),
            (Op::Angle, C(r), C(t)) if self.complex => {
                C(Cx::polar(r.real()?, t.real()?, self.angle)?)
            }

            (Op::Add, M(a), M(b)) => M(a.zip(&b, Num::add)?),
            (Op::Sub, M(a), M(b)) => M(a.zip(&b, Num::sub)?),
            (Op::Mul, M(a), M(b)) => M(a.mul(&b)?),
            (Op::Mul, M(m), C(k)) | (Op::Mul, C(k), M(m)) => {
                let k = k.real()?.clone();
                M(m.map(|n| n.mul(&k))?)
            }
            (Op::Div, M(m), C(k)) => {
                let k = k.real()?.clone();
                M(m.map(|n| n.div(&k))?)
            }
            (Op::Pow, M(m), C(k)) => match k.real()?.as_int() {
                Some(-1) => M(m.inv()?),
                Some(2) => M(m.mul(&m)?),
                Some(3) => M(m.mul(&m)?.mul(&m)?),
                _ => return Err(Er::Math),
            },

            (Op::Add, V(a), V(b)) => V(zip(&a, &b, Num::add)?),
            (Op::Sub, V(a), V(b)) => V(zip(&a, &b, Num::sub)?),
            (Op::Mul, V(v), C(k)) | (Op::Mul, C(k), V(v)) => {
                let k = k.real()?.clone();
                V(v.iter().map(|n| n.mul(&k)).collect::<Res<_>>()?)
            }
            (Op::Div, V(v), C(k)) => {
                let k = k.real()?.clone();
                V(v.iter().map(|n| n.div(&k)).collect::<Res<_>>()?)
            }
            (Op::Dot, V(a), V(b)) => {
                let p = zip(&a, &b, Num::mul)?;
                p.iter().try_fold(Num::int(0), |s, x| s.add(x))?.into()
            }
            // Cross product; plane vectors are treated as lying in z = 0.
            (Op::Mul, V(mut a), V(mut b)) => {
                if a.len() != b.len() {
                    return Err(Er::Dimension);
                }
                a.resize(3, Num::int(0));
                b.resize(3, Num::int(0));
                let c = |i: usize, j: usize| a[i].mul(&b[j])?.sub(&a[j].mul(&b[i])?);
                V(vec![c(1, 2)?, c(2, 0)?, c(0, 1)?])
            }
            _ => return Err(Er::Math),
        })
    }

    /// The next of a long run of random whole numbers.
    fn random(&mut self) -> i128 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 20) as i128
    }

    fn function(&mut self, f: F, a: &[Ex]) -> Res<Val> {
        let u = self.angle;
        // Functions that take something other than one real number.
        match f {
            F::Pol | F::Rec => return Ok(self.polar_rect(f, a)?.0.into()),
            F::RanInt => {
                let ends = [self.real(&a[0])?.as_int(), self.real(&a[1])?.as_int()];
                let [Some(from), Some(to)] = ends else { return Err(Er::Argument) };
                if from >= to || from.abs().max(to.abs()) >= 10_000_000_000 {
                    return Err(Er::Argument);
                }
                return Ok(Num::int(from + self.random() % (to - from + 1)).into());
            }
            F::Int => return Ok(self.integral(a)?.into()),
            F::Diff => return Ok(self.derivative(a)?.into()),
            F::Sum => return Ok(self.summation(a)?.into()),
            F::Log if a.len() == 2 => {
                let (b, x) = (self.real(&a[0])?, self.real(&a[1])?);
                return Ok(x.log_base(&b)?.into());
            }
            F::Det => {
                return match self.eval(&a[0])? {
                    Val::M(m) => Ok(m.det()?.into()),
                    _ => Err(Er::Math),
                }
            }
            F::Trn => {
                return match self.eval(&a[0])? {
                    Val::M(m) => Ok(Val::M(m.trn())),
                    _ => Err(Er::Math),
                }
            }
            F::Abs => {
                return Ok(match self.eval(&a[0])? {
                    Val::C(c) => c.abs()?.into(),
                    Val::M(m) => Val::M(m.map(|n| Ok(n.abs()))?),
                    Val::V(v) => {
                        let mut s = Num::int(0);
                        for n in &v {
                            s = s.add(&n.mul(n)?)?;
                        }
                        s.sqrt()?.into()
                    }
                })
            }
            _ => {}
        }
        let z = self.eval(&a[0])?.cx()?;
        match f {
            F::Arg => return Ok(z.arg(u)?.into()),
            F::Conjg => return Ok(Val::C(z.conj())),
            F::Sqrt if self.complex => return Ok(Val::C(z.sqrt()?)),
            F::Rnd => {
                let d = self.digits;
                return Ok(Val::C(Cx::new(round_display(&z.re, d), round_display(&z.im, d))));
            }
            _ => {}
        }
        let x = z.real()?.clone();
        let num = |v: f64| Num::snap(v).ck();
        Ok(match f {
            F::Sin => x.sin(u)?,
            F::Cos => x.cos(u)?,
            F::Tan => x.tan(u)?,
            F::Asin => x.asin(u)?,
            F::Acos => x.acos(u)?,
            F::Atan => x.atan(u)?,
            F::Sinh => num(x.v.sinh())?,
            F::Cosh => num(x.v.cosh())?,
            F::Tanh => num(x.v.tanh())?,
            F::Asinh => num(x.v.signum() * x.v.abs().asinh())?,
            F::Acosh if x.v >= 1.0 => num(x.v.acosh())?,
            F::Atanh if x.v.abs() < 1.0 => num(x.v.atanh())?,
            F::Log => x.log10()?,
            F::Ln => x.ln()?,
            F::TenP => Num::int(10).pow(&x)?,
            F::EP => x.exp()?,
            F::Sqrt => x.sqrt()?,
            F::Cbrt => x.root(3)?,
            F::ProbP => Num::f(crate::stat::normal_cdf(x.v)),
            F::ProbQ => Num::f((crate::stat::normal_cdf(x.v) - 0.5).abs()),
            F::ProbR => Num::f(crate::stat::normal_cdf(-x.v)),
            _ => return Err(Er::Math),
        }
        .into())
    }

    fn summation(&mut self, a: &[Ex]) -> Res<Num> {
        let lo = self.real(&a[1])?.as_int().ok_or(Er::Argument)?;
        let hi = self.real(&a[2])?.as_int().ok_or(Er::Argument)?;
        if lo > hi || lo.abs() >= 10_000_000_000 || hi.abs() >= 10_000_000_000 {
            return Err(Er::Argument);
        }
        if hi - lo > 5_000_000 {
            return Err(Er::TimeOut);
        }
        let mut s = Num::int(0);
        for k in lo..=hi {
            s = s.add(&self.at(&a[0], 'X', Num::int(k))?)?;
            // Long sums of unlike fractions outgrow exact form quickly.
            if s.as_rat().is_some_and(|r| r.d > 1_000_000_000_000) {
                s = Num::f(s.v);
            }
        }
        Ok(s)
    }

    fn derivative(&mut self, a: &[Ex]) -> Res<Num> {
        let x = self.real(&a[1])?;
        self.at(&a[0], 'X', x.clone())?;
        let x = x.v;
        let mut h = 0.05 * x.abs().max(1.0);
        for _ in 0..8 {
            if let Ok((v, err)) = self.ridders(&a[0], x, h) {
                if err <= 1e-6 * v.abs().max(1e-3) {
                    return Ok(settle(v));
                }
            }
            h /= 8.0;
        }
        Err(Er::Math)
    }
    /// Central differences extrapolated to zero step.
    fn ridders(&mut self, f: &Ex, x: f64, mut h: f64) -> Res<(f64, f64)> {
        let mut diff = |h: f64| -> Res<f64> {
            let (p, q) = (x + h, x - h);
            let hi = self.at(f, 'X', Num::f(p))?.v;
            Ok((hi - self.at(f, 'X', Num::f(q))?.v) / (p - q))
        };
        let mut prev = vec![diff(h)?];
        let (mut best, mut err) = (prev[0], f64::MAX);
        for _ in 1..12 {
            h /= 1.6;
            let mut row = vec![diff(h)?];
            let mut fac = 1.6f64 * 1.6;
            for j in 0..prev.len() {
                let v = (row[j] * fac - prev[j]) / (fac - 1.0);
                fac *= 1.6 * 1.6;
                let e = (v - row[j]).abs().max((v - prev[j]).abs());
                if e <= err {
                    (err, best) = (e, v);
                }
                row.push(v);
            }
            if (row.last().unwrap() - prev.last().unwrap()).abs() >= 2.0 * err {
                break;
            }
            prev = row;
        }
        Ok((best, err))
    }

    /// Globally adaptive Gauss-Kronrod quadrature.
    fn integral(&mut self, a: &[Ex]) -> Res<Num> {
        let (lo, hi) = (self.real(&a[1])?.v, self.real(&a[2])?.v);
        if let Some(t) = a.get(3) {
            if self.real(t)?.v <= 0.0 {
                return Err(Er::Math);
            }
        }
        if lo == hi {
            return Ok(Num::int(0));
        }
        let mut parts = vec![];
        // Uneven first cuts keep a symmetric integrand from fooling the estimate.
        let cuts = [0.0, 0.23, 0.51, 0.78, 1.0];
        for w in cuts.windows(2) {
            let (p, q) = (lo + (hi - lo) * w[0], lo + (hi - lo) * w[1]);
            parts.push(self.kronrod(&a[0], p, q)?);
        }
        for _ in 0..1500 {
            let total: f64 = parts.iter().map(|p| p.2).sum();
            let err: f64 = parts.iter().map(|p| p.3).sum();
            let size: f64 = parts.iter().map(|p| p.2.abs()).sum();
            if err <= 1e-13 * size.max(1e-90) || err <= 1e-12 * total.abs() {
                return Ok(settle_scaled(total, size));
            }
            let i = (0..parts.len()).max_by(|a, b| parts[*a].3.total_cmp(&parts[*b].3)).unwrap();
            let (p, q, v, e) = parts[i];
            let m = 0.5 * (p + q);
            if m <= p.min(q) || m >= p.max(q) || (q - p).abs() < 1e-15 * p.abs().max(q.abs()) {
                parts[i] = (p, q, v, 0.0);
                if e > 1e-7 * size {
                    return Err(Er::TimeOut);
                }
                continue;
            }
            parts[i] = self.kronrod(&a[0], p, m)?;
            let right = self.kronrod(&a[0], m, q)?;
            parts.push(right);
        }
        let total: f64 = parts.iter().map(|p| p.2).sum();
        let err: f64 = parts.iter().map(|p| p.3).sum();
        let size: f64 = parts.iter().map(|p| p.2.abs()).sum();
        if err > 1e-8 * size {
            return Err(Er::TimeOut);
        }
        Ok(settle_scaled(total, size))
    }
    fn kronrod(&mut self, f: &Ex, p: f64, q: f64) -> Res<(f64, f64, f64, f64)> {
        const X: [f64; 8] = [
            0.991_455_371_120_812_6,
            0.949_107_912_342_758_5,
            0.864_864_423_359_769_1,
            0.741_531_185_599_394_4,
            0.586_087_235_467_691_1,
            0.405_845_151_377_397_2,
            0.207_784_955_007_898_47,
            0.0,
        ];
        const K: [f64; 8] = [
            0.022_935_322_010_529_225,
            0.063_092_092_629_978_55,
            0.104_790_010_322_250_18,
            0.140_653_259_715_525_92,
            0.169_004_726_639_267_9,
            0.190_350_578_064_785_4,
            0.204_432_940_075_298_9,
            0.209_482_141_084_727_82,
        ];
        const G: [f64; 4] = [
            0.129_484_966_168_869_7,
            0.279_705_391_489_276_64,
            0.381_830_050_505_118_93,
            0.417_959_183_673_469_4,
        ];
        let (c, h) = (0.5 * (p + q), 0.5 * (q - p));
        let (mut k, mut g) = (0.0, 0.0);
        for i in 0..8 {
            let mut s = self.at(f, 'X', Num::f(c + h * X[i]))?.v;
            if i < 7 {
                s += self.at(f, 'X', Num::f(c - h * X[i]))?.v;
            }
            k += K[i] * s;
            if i % 2 == 1 {
                g += G[i / 2] * s;
            }
        }
        Ok((p, q, k * h, ((k - g) * h).abs()))
    }

    /// `SOLVE`: find a root of `lhs - rhs` near the current value of `var`.
    pub fn solve(&mut self, lhs: &Ex, rhs: Option<&Ex>, var: char, guess: f64) -> Res<(Num, Num)> {
        let mut evals = 0;
        let mut f = |x: f64| -> Res<f64> {
            evals += 1;
            if evals > 60_000 {
                return Err(Er::TimeOut);
            }
            let l = self.at(lhs, var, Num::f(x))?;
            Ok(match rhs {
                Some(r) => l.sub(&self.at(r, var, Num::f(x))?)?.v,
                None => l.v,
            })
        };
        let mut found = None;
        let steps = [0.0, 1.0, -1.0, 0.1, -0.1, 3.0, -3.0, 10.0, -10.0, 40.0, -40.0, 300.0, -300.0];
        for d in steps {
            if let Some(x) = newton(&mut f, guess + d * guess.abs().clamp(1.0, 1e3)) {
                found = Some(x);
                break;
            }
        }
        let x = match found.or_else(|| bracket(&mut f, guess)) {
            Some(x) => x,
            None => return Err(Er::CantSolve),
        };
        // Prefer the tidy value next to the root when it is at least as good.
        let fx = f(x).map_or(f64::MAX, f64::abs);
        let mut best = x;
        for sig in [11, 6] {
            let t: f64 = format!("{:.*e}", sig, x).parse().unwrap_or(x);
            let near = (t - x).abs() <= 1e-9 * x.abs().max(1.0);
            if near && f(t).map_or(f64::MAX, f64::abs) <= fx {
                best = t;
                break;
            }
        }
        if best.abs() < 1e-12 && f(0.0).is_ok_and(|v| v.abs() <= fx) {
            best = 0.0;
        }
        let mut root = Num::snap(best);
        if root.e.is_none() {
            // Terminating decimals such as 2.5 become exact again.
            let d = format_dec(best, Digits::Norm1);
            if let Some(r) = Rat::from_dec(&d.m, d.e.unwrap_or(0)) {
                if r.f() == best {
                    root = Num::rat(r);
                }
            }
        }
        let l = self.at(lhs, var, root.clone())?;
        let diff = match rhs {
            Some(r) => l.sub(&self.at(r, var, root.clone())?)?,
            None => l,
        };
        self.set_var(var, root.clone().into());
        Ok((root, Num::f(diff.v)))
    }
}

fn newton(f: &mut dyn FnMut(f64) -> Res<f64>, start: f64) -> Option<f64> {
    let mut x = start;
    let mut fx = f(x).ok()?;
    let mut small = 0;
    for _ in 0..150 {
        if fx == 0.0 {
            return Some(x);
        }
        let h = 1e-6 * x.abs().max(1e-3);
        let slope = match (f(x + h), f(x - h)) {
            (Ok(a), Ok(b)) => (a - b) / (2.0 * h),
            (Ok(a), _) => (a - fx) / h,
            (_, Ok(b)) => (fx - b) / h,
            _ => return None,
        };
        if slope == 0.0 || !slope.is_finite() {
            return None;
        }
        let mut step = fx / slope;
        // Back off while the step leaves the domain or makes things worse.
        let mut next = None;
        for _ in 0..40 {
            if let Ok(v) = f(x - step) {
                if v.abs() < fx.abs() || (step.abs() <= 1e-13 * x.abs().max(1e-3)) {
                    next = Some((x - step, v));
                    break;
                }
            }
            step *= 0.5;
        }
        let (nx, nf) = next?;
        let tiny = (nx - x).abs() <= 1e-12 * x.abs().max(1e-3);
        // At a true root the unshortened Newton step is tiny as well.
        if tiny && (fx / slope).abs() > 1e-7 * x.abs().max(1e-3) {
            return None;
        }
        if nx.abs() > 1e50 {
            return None;
        }
        (x, fx) = (nx, nf);
        small = if tiny { small + 1 } else { 0 };
        if small >= 2 {
            return Some(x);
        }
    }
    None
}

/// Look for a sign change around the guess and bisect it.
fn bracket(f: &mut dyn FnMut(f64) -> Res<f64>, guess: f64) -> Option<f64> {
    for width in [2.0, 20.0, 200.0, 5000.0] {
        let n = 200;
        let mut last: Option<(f64, f64)> = None;
        for i in 0..=n {
            let x = guess - width + 2.0 * width * i as f64 / n as f64;
            let cur = f(x).ok().map(|v| (x, v));
            if let (Some((a, fa)), Some((b, fb))) = (last, cur) {
                if fa * fb <= 0.0 {
                    let (mut a, mut b, mut fa) = (a, b, fa);
                    let top = fa.abs().max(fb.abs());
                    for _ in 0..200 {
                        let m = 0.5 * (a + b);
                        let Ok(fm) = f(m) else { break };
                        if fa * fm <= 0.0 {
                            b = m;
                        } else {
                            (a, fa) = (m, fm);
                        }
                    }
                    let m = 0.5 * (a + b);
                    // A pole changes sign too, but grows instead of vanishing.
                    if f(m).is_ok_and(|v| v.abs() <= 1e-6 * top) {
                        return Some(m);
                    }
                }
            }
            last = cur;
        }
    }
    None
}

/// Drop the noisy tail of a numeric result.
fn settle(v: f64) -> Num {
    if v.abs() < 1e-11 {
        return Num::int(0);
    }
    let r = v.round();
    if r != 0.0 && (v - r).abs() < 1e-10 * r.abs() && r.abs() < 1e12 {
        return Num::int(r as i128);
    }
    Num::f(v)
}

fn settle_scaled(v: f64, size: f64) -> Num {
    if v.abs() <= 1e-13 * size {
        return Num::int(0);
    }
    let r = v.round();
    if r != 0.0 && (v - r).abs() < 1e-11 * r.abs() && r.abs() < 1e12 {
        return Num::int(r as i128);
    }
    Num::f(v)
}

fn zip(a: &[Num], b: &[Num], f: impl Fn(&Num, &Num) -> Res<Num>) -> Res<Vec<Num>> {
    if a.len() != b.len() {
        return Err(Er::Dimension);
    }
    a.iter().zip(b).map(|(x, y)| f(x, y)).collect()
}

/// Remainder with the sign of the dividend.
fn remainder(a: &Num, b: &Num) -> Res<Num> {
    if b.is_zero() {
        return Err(Er::Math);
    }
    if let (Some(x), Some(y)) = (a.as_rat(), b.as_rat()) {
        let q = y.inv().and_then(|y| x.mul(y)).map(|q| Rat::int(q.n / q.d));
        if let Some(r) = q.and_then(|q| q.mul(y)).and_then(|p| x.add(p.neg())) {
            return Ok(Num::rat(r));
        }
    }
    Num::f(a.v % b.v).ck()
}

fn factorial(n: &Num) -> Res<Num> {
    let n = n.as_int().filter(|n| (0..=69).contains(n)).ok_or(Er::Math)?;
    (1..=n).try_fold(Num::int(1), |a, k| a.mul(&Num::int(k)))
}

fn permute(n: &Num, r: &Num, combine: bool) -> Res<Num> {
    let (n, r) = (n.as_int().ok_or(Er::Math)?, r.as_int().ok_or(Er::Math)?);
    if r < 0 || n < r || n >= 10_000_000_000 {
        return Err(Er::Math);
    }
    let k = if combine { r.min(n - r) } else { r };
    let mut a = Num::int(1);
    for i in 0..k {
        a = a.mul(&Num::int(n - i))?;
        if combine {
            a = a.div(&Num::int(i + 1))?;
        }
    }
    // Beyond exact range the running product is rounded; the answer is whole.
    Ok(if a.e.is_none() && a.v < 1e15 { Num::int(a.v.round() as i128) } else { a })
}

// ------------------------------------------------------------------ BASE-N

fn fit(v: i128) -> Res<i128> {
    let half = 1i128 << 31;
    if v < -half || v >= half {
        return Err(Er::Math);
    }
    Ok(v)
}

/// Integer evaluation for BASE-N mode.
pub fn eval_int(env: &Env, e: &Ex) -> Res<i128> {
    let whole = |c: &Cx| Ok(c.real()?.v.trunc() as i128);
    let v = match e {
        // 2147483648 is only valid right after a minus sign; `fit` rejects it here.
        Ex::N(n) => n.as_int().ok_or(Er::Syntax)?,
        Ex::Var(c) => whole(env.var(*c))?,
        Ex::Ans => whole(&env.ans)?,
        Ex::Neg(a) => match a.as_ref() {
            Ex::N(n) => -n.as_int().ok_or(Er::Syntax)?,
            a => -eval_int(env, a)?,
        },
        Ex::Fn(F::Neg, a) => -eval_int(env, &a[0])?,
        Ex::Fn(F::Not, a) => !eval_int(env, &a[0])?,
        Ex::Bin(op, a, b) => {
            let (a, b) = (eval_int(env, a)?, eval_int(env, b)?);
            match op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
                Op::Div if b == 0 => return Err(Er::Math),
                Op::Div => a / b,
                Op::And => a & b,
                Op::Or => a | b,
                Op::Xor => a ^ b,
                Op::Xnor => !(a ^ b),
                Op::Mod if b == 0 => return Err(Er::Math),
                Op::Mod => a % b,
                Op::Shl | Op::Shr if !(0..32).contains(&b) => return Err(Er::Math),
                // Bits shifted past the top are lost, as in a 32-bit register.
                Op::Shl => ((a as i32) << b) as i128,
                Op::Shr => a >> b,
                _ => return Err(Er::Syntax),
            }
        }
        _ => return Err(Er::Syntax),
    };
    fit(v)
}

/// Text of an integer in the given radix (two's complement below zero).
pub fn format_int(v: i128, radix: u32) -> Res<String> {
    fit(v)?;
    let u = if v < 0 && radix != 10 { v + (1i128 << 32) } else { v };
    Ok(match radix {
        2 => format!("{u:b}"),
        8 => format!("{u:o}"),
        16 => format!("{u:X}"),
        _ => u.to_string(),
    })
}
