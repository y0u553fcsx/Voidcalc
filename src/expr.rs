//! The expression tree the editor works on, and the parser that reads it.

use crate::num::{Er, Num, Rat};

/// Functions entered with their opening parenthesis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum F {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
    Log,
    Ln,
    TenP,
    EP,
    Sqrt,
    Cbrt,
    Abs,
    Rnd,
    RanInt,
    Pol,
    Rec,
    Int,
    Diff,
    Sum,
    Arg,
    Conjg,
    Det,
    Trn,
    Not,
    Neg,
    ProbP,
    ProbQ,
    ProbR,
}

/// Statistical variables.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum S {
    SumX2,
    SumX,
    SumY2,
    SumY,
    SumXY,
    SumX3,
    SumX2Y,
    SumX4,
    N,
    MeanX,
    PopX,
    SmpX,
    MeanY,
    PopY,
    SmpY,
    MinX,
    MaxX,
    MinY,
    MaxY,
    RegA,
    RegB,
    RegC,
    RegR,
}

/// Values estimated from a number (`5 x-hat`, `3 >t`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Est {
    X,
    X1,
    X2,
    Y,
    T,
}

/// One key's worth of input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum T {
    Digit(u8),
    Dot,
    Exp,
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    LP,
    RP,
    Comma,
    Eq,
    Colon,
    Sq,
    Cube,
    Inv,
    Fact,
    Pct,
    Dms,
    DegU,
    RadU,
    GraU,
    Npr,
    Ncr,
    Angle,
    DotP,
    FracL,
    PowL,
    RootL,
    Fn(F),
    Var(char),
    Ans,
    Pi,
    E,
    I,
    Ran,
    Const(u8),
    Conv(u8),
    Mat(u8),
    Vct(u8),
    Stat(S),
    Est(Est),
    And,
    Or,
    Xor,
    Xnor,
    Mod,
    Shl,
    Shr,
    Base(char),
    ToRect,
    ToPolar,
}

/// Templates of the natural display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum K {
    Frac,
    Mixed,
    Sqrt,
    Cbrt,
    Root,
    Pow,
    Abs,
    LogB,
    Int,
    Diff,
    Sum,
    TenP,
    EP,
}

impl K {
    pub fn slots(self) -> usize {
        match self {
            K::Mixed | K::Int | K::Sum => 3,
            K::Frac | K::Root | K::LogB | K::Diff => 2,
            _ => 1,
        }
    }
}

pub type Row = Vec<Node>;

#[derive(Clone, PartialEq, Debug)]
pub enum Node {
    T(T),
    B(K, Vec<Row>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    /// `Root(index, value)`
    Root,
    Npr,
    Ncr,
    Angle,
    Dot,
    And,
    Or,
    Xor,
    Xnor,
    Mod,
    Shl,
    Shr,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ex {
    N(Num),
    Var(char),
    Ans,
    I,
    Ran,
    Mat(u8),
    Vct(u8),
    Stat(S),
    Neg(Box<Ex>),
    Fact(Box<Ex>),
    Unit(crate::num::Angle, Box<Ex>),
    Conv(u8, Box<Ex>),
    Est(Est, Box<Ex>),
    Bin(Op, Box<Ex>, Box<Ex>),
    Fn(F, Vec<Ex>),
}

/// A parsed statement.
#[derive(Clone, PartialEq, Debug)]
pub struct Stmt {
    pub ex: Ex,
    /// Right side of an equation, when there is an `=`.
    pub rhs: Option<Ex>,
    pub to_polar: Option<bool>,
    /// Variable to solve for (`equation, Y`).
    pub solve_var: Option<char>,
    pub has_frac: bool,
    pub has_dms: bool,
    pub has_dot: bool,
}

pub struct ParseErr {
    pub er: Er,
    /// Index in the top-level row where parsing stopped.
    pub pos: usize,
}

type P<X> = Result<X, Er>;

struct Parser<'a> {
    n: &'a [Node],
    i: usize,
    /// Radix in BASE-N mode.
    base: Option<u32>,
    f: Flags,
    depth: u32,
    /// `100 + 10%` means 110, as on a simple calculator.
    percent_of: bool,
}

#[derive(Clone, Copy, Default)]
struct Flags {
    frac: bool,
    dms: bool,
    dot: bool,
}

fn bin(op: Op, a: Ex, b: Ex) -> Ex {
    Ex::Bin(op, Box::new(a), Box::new(b))
}

pub fn radix_of(c: char) -> u32 {
    match c {
        'b' => 2,
        'o' => 8,
        'h' => 16,
        _ => 10,
    }
}

impl Parser<'_> {
    fn peek(&self) -> Option<T> {
        match self.n.get(self.i) {
            Some(Node::T(t)) => Some(*t),
            _ => None,
        }
    }
    fn eat(&mut self, t: T) -> bool {
        let hit = self.peek() == Some(t);
        self.i += hit as usize;
        hit
    }
    /// Parse a template slot as a complete expression.
    fn slot(&mut self, row: &Row) -> P<Ex> {
        if self.depth > 24 {
            return Err(Er::Syntax);
        }
        let mut p = Parser { n: row, i: 0, depth: self.depth + 1, ..*self };
        let e = p.expr()?;
        self.f = p.f;
        if p.i < row.len() {
            return Err(Er::Syntax);
        }
        Ok(e)
    }

    fn expr(&mut self) -> P<Ex> {
        let mut a = self.and()?;
        loop {
            let op = match self.peek() {
                Some(T::Or) => Op::Or,
                Some(T::Xor) => Op::Xor,
                Some(T::Xnor) => Op::Xnor,
                _ => return Ok(a),
            };
            self.i += 1;
            a = bin(op, a, self.and()?);
        }
    }
    fn and(&mut self) -> P<Ex> {
        let mut a = self.shift()?;
        while self.eat(T::And) {
            a = bin(Op::And, a, self.shift()?);
        }
        Ok(a)
    }
    fn shift(&mut self) -> P<Ex> {
        let mut a = self.sum()?;
        loop {
            let op = match self.peek() {
                Some(T::Shl) => Op::Shl,
                Some(T::Shr) => Op::Shr,
                _ => return Ok(a),
            };
            self.i += 1;
            a = bin(op, a, self.sum()?);
        }
    }
    fn sum(&mut self) -> P<Ex> {
        let mut a = self.product()?;
        loop {
            let op = match self.peek() {
                Some(T::Add) => Op::Add,
                Some(T::Sub) => Op::Sub,
                _ => return Ok(a),
            };
            self.i += 1;
            let start = self.i;
            let mut b = self.product()?;
            let term = &self.n[start..self.i];
            let simple = !term.iter().any(|n| matches!(n, Node::T(T::Mul | T::Div | T::Mod)));
            if self.percent_of && simple && term.last() == Some(&Node::T(T::Pct)) {
                b = bin(Op::Mul, a.clone(), b);
            }
            a = bin(op, a, b);
        }
    }
    fn product(&mut self) -> P<Ex> {
        let mut a = self.dot()?;
        loop {
            let op = match self.peek() {
                Some(T::Mul) => Op::Mul,
                Some(T::Div) => Op::Div,
                Some(T::Mod) => Op::Mod,
                _ => return Ok(a),
            };
            self.i += 1;
            a = bin(op, a, self.dot()?);
        }
    }
    fn dot(&mut self) -> P<Ex> {
        let mut a = self.choose()?;
        while self.eat(T::DotP) {
            a = bin(Op::Dot, a, self.choose()?);
        }
        Ok(a)
    }
    fn choose(&mut self) -> P<Ex> {
        let mut a = self.implicit()?;
        loop {
            let op = match self.peek() {
                Some(T::Npr) => Op::Npr,
                Some(T::Ncr) => Op::Ncr,
                Some(T::Angle) => Op::Angle,
                _ => return Ok(a),
            };
            self.i += 1;
            a = bin(op, a, self.implicit()?);
        }
    }
    fn starts_operand(&self) -> bool {
        match self.n.get(self.i) {
            Some(Node::B(k, _)) => *k != K::Pow,
            Some(Node::T(t)) => matches!(
                t,
                T::Digit(_)
                    | T::Dot
                    | T::LP
                    | T::Fn(_)
                    | T::Var(_)
                    | T::Ans
                    | T::Pi
                    | T::E
                    | T::I
                    | T::Ran
                    | T::Const(_)
                    | T::Mat(_)
                    | T::Vct(_)
                    | T::Stat(_)
                    | T::Base(_)
            ),
            None => false,
        }
    }
    fn implicit(&mut self) -> P<Ex> {
        let mut a = self.estimate()?;
        while self.starts_operand() {
            a = bin(Op::Mul, a, self.estimate()?);
        }
        Ok(a)
    }
    /// Metric conversions and statistical estimates bind looser than a sign.
    fn estimate(&mut self) -> P<Ex> {
        let mut a = self.sign()?;
        loop {
            a = match self.peek() {
                Some(T::Conv(c)) => Ex::Conv(c, Box::new(a)),
                Some(T::Est(e)) => Ex::Est(e, Box::new(a)),
                _ => return Ok(a),
            };
            self.i += 1;
        }
    }
    fn sign(&mut self) -> P<Ex> {
        if self.eat(T::Neg) || self.eat(T::Sub) {
            self.depth += 1;
            if self.depth > 200 {
                return Err(Er::Syntax);
            }
            let e = self.sign();
            self.depth -= 1;
            return Ok(Ex::Neg(Box::new(e?)));
        }
        if self.eat(T::Add) {
            return self.sign();
        }
        self.fraction()
    }
    /// `a/b` and `a/b/c` written on one line.
    fn fraction(&mut self) -> P<Ex> {
        let a = self.postfix()?;
        if !self.eat(T::FracL) {
            return Ok(a);
        }
        self.f.frac = true;
        let b = self.postfix()?;
        if !self.eat(T::FracL) {
            return Ok(bin(Op::Div, a, b));
        }
        let c = self.postfix()?;
        Ok(bin(Op::Add, a, bin(Op::Div, b, c)))
    }
    fn postfix(&mut self) -> P<Ex> {
        let mut a = self.primary()?;
        loop {
            let n = |v: i128| Ex::N(Num::int(v));
            let t = match self.n.get(self.i) {
                Some(Node::B(K::Pow, s)) => {
                    self.i += 1;
                    let e = self.slot(&s[0])?;
                    a = bin(Op::Pow, a, e);
                    continue;
                }
                Some(Node::T(t)) => *t,
                _ => return Ok(a),
            };
            self.i += 1;
            a = match t {
                T::Sq => bin(Op::Pow, a, n(2)),
                T::Cube => bin(Op::Pow, a, n(3)),
                T::Inv => bin(Op::Pow, a, n(-1)),
                T::Fact => Ex::Fact(Box::new(a)),
                T::Pct => bin(Op::Div, a, n(100)),
                T::DegU => Ex::Unit(crate::num::Angle::Deg, Box::new(a)),
                T::RadU => Ex::Unit(crate::num::Angle::Rad, Box::new(a)),
                T::GraU => Ex::Unit(crate::num::Angle::Gra, Box::new(a)),
                T::PowL => {
                    let e = self.expr()?;
                    self.close()?;
                    bin(Op::Pow, a, e)
                }
                T::RootL => {
                    let e = self.expr()?;
                    self.close()?;
                    bin(Op::Root, a, e)
                }
                T::Exp => {
                    let e = self.exponent()?;
                    let p = bin(Op::Pow, n(10), n(e as i128));
                    bin(Op::Mul, a, p)
                }
                T::Dms => {
                    self.f.dms = true;
                    let mut acc = a;
                    for unit in [60, 3600] {
                        if !matches!(self.peek(), Some(T::Digit(_) | T::Dot)) {
                            break;
                        }
                        let v = self.number()?;
                        if !self.eat(T::Dms) {
                            return Err(Er::Syntax);
                        }
                        acc = bin(Op::Add, acc, bin(Op::Div, v, n(unit)));
                    }
                    acc
                }
                _ => {
                    self.i -= 1;
                    return Ok(a);
                }
            };
        }
    }
    /// A closing parenthesis may be left out at the very end.
    fn close(&mut self) -> P<()> {
        if self.eat(T::RP) || self.i >= self.n.len() || self.peek() == Some(T::Eq) {
            Ok(())
        } else {
            Err(Er::Syntax)
        }
    }
    fn exponent(&mut self) -> P<i32> {
        let mut neg = false;
        while matches!(self.peek(), Some(T::Neg | T::Sub | T::Add)) {
            neg ^= self.peek() != Some(T::Add);
            self.i += 1;
        }
        let (mut e, start) = (0i32, self.i);
        while let Some(T::Digit(d)) = self.peek() {
            e = (e * 10 + d as i32).min(9999);
            self.i += 1;
        }
        if self.i == start {
            return Err(Er::Syntax);
        }
        Ok(if neg { -e } else { e })
    }
    fn number(&mut self) -> P<Ex> {
        if let Some(b) = self.base {
            return self.integer(b);
        }
        let mut s = String::new();
        let mut dots = 0;
        loop {
            match self.peek() {
                Some(T::Digit(d)) if d < 10 => s.push((b'0' + d) as char),
                Some(T::Dot) => {
                    dots += 1;
                    s.push('.');
                }
                _ => break,
            }
            self.i += 1;
        }
        if dots > 1 || s == "." || s.is_empty() {
            return Err(Er::Syntax);
        }
        self.f.dot |= dots > 0;
        let e = if self.eat(T::Exp) { self.exponent()? } else { 0 };
        let n = match Rat::from_dec(&s, e) {
            Some(r) => Num::rat(r),
            None => Num::f(format!("{s}e{e}").parse().map_err(|_| Er::Syntax)?),
        };
        Ok(Ex::N(n.ck()?))
    }
    fn integer(&mut self, radix: u32) -> P<Ex> {
        let (mut v, start) = (0i128, self.i);
        while let Some(T::Digit(d)) = self.peek() {
            if d as u32 >= radix {
                return Err(Er::Syntax);
            }
            v = v.saturating_mul(radix as i128).saturating_add(d as i128);
            self.i += 1;
        }
        if self.i == start {
            return Err(Er::Syntax);
        }
        // Hexadecimal, octal and binary literals carry the sign in the top bit.
        let half = 1i128 << 31;
        if radix != 10 {
            if v >= 2 * half {
                return Err(Er::Math);
            }
            if v >= half {
                v -= 2 * half;
            }
        } else if v > half {
            return Err(Er::Math);
        }
        Ok(Ex::N(Num::int(v)))
    }
    fn args(&mut self, min: usize, max: usize) -> P<Vec<Ex>> {
        let mut v = vec![self.expr()?];
        while self.eat(T::Comma) {
            v.push(self.expr()?);
        }
        self.close()?;
        if v.len() < min || v.len() > max {
            return Err(Er::Syntax);
        }
        Ok(v)
    }
    fn primary(&mut self) -> P<Ex> {
        let Some(node) = self.n.get(self.i) else {
            return Err(Er::Syntax);
        };
        let t = match node {
            Node::T(t) => *t,
            Node::B(k, s) => {
                if self.base.is_some() || *k == K::Pow {
                    return Err(Er::Syntax);
                }
                let mut a = vec![];
                for row in s {
                    a.push(self.slot(row)?);
                }
                self.i += 1;
                return Ok(self.block(*k, a));
            }
        };
        if matches!(t, T::Digit(_) | T::Dot) {
            return self.number();
        }
        self.i += 1;
        Ok(match t {
            T::LP => {
                let e = self.expr()?;
                self.close()?;
                e
            }
            T::Fn(f) => {
                let (min, max) = match f {
                    F::Log => (1, 2),
                    F::Pol | F::Rec | F::RanInt => (2, 2),
                    F::Int => (3, 4),
                    F::Diff => (2, 3),
                    F::Sum => (3, 3),
                    _ => (1, 1),
                };
                Ex::Fn(f, self.args(min, max)?)
            }
            T::Var(c) => Ex::Var(c),
            T::Ans => Ex::Ans,
            T::Pi => Ex::N(Num::pi()),
            T::E => Ex::N(Num::f(std::f64::consts::E)),
            T::I => Ex::I,
            T::Ran => Ex::Ran,
            T::Const(c) => Ex::N(crate::tables::constant(c)),
            T::Mat(m) => Ex::Mat(m),
            T::Vct(m) => Ex::Vct(m),
            T::Stat(s) => Ex::Stat(s),
            T::Base(c) if self.base.is_some() => self.integer(radix_of(c))?,
            _ => {
                self.i -= 1;
                return Err(Er::Syntax);
            }
        })
    }
    fn block(&mut self, k: K, a: Vec<Ex>) -> Ex {
        let mut it = a.into_iter();
        let mut x = || it.next().unwrap();
        match k {
            K::Frac => {
                self.f.frac = true;
                bin(Op::Div, x(), x())
            }
            K::Mixed => {
                self.f.frac = true;
                bin(Op::Add, x(), bin(Op::Div, x(), x()))
            }
            K::Sqrt => Ex::Fn(F::Sqrt, vec![x()]),
            K::Cbrt => Ex::Fn(F::Cbrt, vec![x()]),
            K::Abs => Ex::Fn(F::Abs, vec![x()]),
            K::TenP => Ex::Fn(F::TenP, vec![x()]),
            K::EP => Ex::Fn(F::EP, vec![x()]),
            K::Root => bin(Op::Root, x(), x()),
            K::LogB => Ex::Fn(F::Log, vec![x(), x()]),
            K::Int => Ex::Fn(F::Int, vec![x(), x(), x()]),
            K::Diff => Ex::Fn(F::Diff, vec![x(), x()]),
            K::Sum => Ex::Fn(F::Sum, vec![x(), x(), x()]),
            K::Pow => unreachable!(),
        }
    }
}

/// Parse one statement (a row without `:`).
pub fn parse(row: &[Node], base: Option<u32>) -> Result<Stmt, ParseErr> {
    parse_with(row, base, false)
}

pub fn parse_with(row: &[Node], base: Option<u32>, percent_of: bool) -> Result<Stmt, ParseErr> {
    let mut p = Parser { n: row, i: 0, base, f: Flags::default(), depth: 0, percent_of };
    let mut go = || -> P<Stmt> {
        let ex = p.expr()?;
        let rhs = if p.eat(T::Eq) { Some(p.expr()?) } else { None };
        let mut solve_var = None;
        if p.eat(T::Comma) {
            match p.peek() {
                Some(T::Var(c)) => solve_var = Some(c),
                _ => return Err(Er::Syntax),
            }
            p.i += 1;
        }
        let to_polar = if p.eat(T::ToPolar) {
            Some(true)
        } else if p.eat(T::ToRect) {
            Some(false)
        } else {
            None
        };
        if p.i < row.len() {
            return Err(Er::Syntax);
        }
        let Flags { frac, dms, dot } = p.f;
        Ok(Stmt { ex, rhs, to_polar, solve_var, has_frac: frac, has_dms: dms, has_dot: dot })
    };
    let r = go();
    let pos = p.i.min(row.len());
    r.map_err(|er| ParseErr { er, pos })
}

/// Split a row into its `:`-separated statements.
pub fn statements(row: &[Node]) -> Vec<&[Node]> {
    row.split(|n| *n == Node::T(T::Colon)).collect()
}

/// Variables in order of appearance.
pub fn variables(row: &[Node], out: &mut Vec<char>) {
    for n in row {
        match n {
            Node::T(T::Var(c)) if !out.contains(c) => out.push(*c),
            // X is the bound variable of calculus templates.
            Node::B(K::Int | K::Diff | K::Sum, s) => {
                let had = out.contains(&'X');
                variables(&s[0], out);
                if !had {
                    out.retain(|c| *c != 'X');
                }
                s[1..].iter().for_each(|r| variables(r, out));
            }
            Node::B(_, s) => s.iter().for_each(|r| variables(r, out)),
            _ => {}
        }
    }
}
