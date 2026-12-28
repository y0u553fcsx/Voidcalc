//! The calculator itself: keys in, state out. Knows nothing about windows.

use crate::editor::Editor;
use crate::eval::{self, Env, Mat, Out, Val, VARS};
use crate::expr::*;
use crate::num::*;
use crate::stat::{self, Reg, Solution};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Key {
    Shift,
    Alpha,
    Left,
    Right,
    Up,
    Down,
    Mode,
    On,
    Calc,
    Integ,
    Inv,
    LogB,
    Frac,
    Sqrt,
    Sq,
    Pow,
    Log,
    Ln,
    Neg,
    Dms,
    Hyp,
    Sin,
    Cos,
    Tan,
    Rcl,
    Eng,
    LP,
    RP,
    SD,
    MPlus,
    N(u8),
    Dot,
    Exp,
    Ans,
    Eq,
    Add,
    Sub,
    Mul,
    Div,
    Del,
    Ac,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Comp,
    Cmplx,
    Stat,
    Base,
    Eqn,
    Matrix,
    Table,
    Vector,
}

pub const MODES: [(Mode, &str); 8] = [
    (Mode::Comp, "COMP"),
    (Mode::Cmplx, "CMPLX"),
    (Mode::Stat, "STAT"),
    (Mode::Base, "BASE-N"),
    (Mode::Eqn, "EQN"),
    (Mode::Matrix, "MATRIX"),
    (Mode::Table, "TABLE"),
    (Mode::Vector, "VECTOR"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    Mode,
    Setup,
    Fix,
    Sci,
    Norm,
    CxForm,
    Freq,
    Disp,
    Contrast,
    Hyp,
    Drg,
    Clr,
    Cmplx,
    Base,
    StatType,
    Stat,
    StatEdit,
    StatSum,
    StatVar,
    StatMinMax,
    StatDistr,
    StatReg,
    Eqn,
    Matrix,
    /// Pick a matrix; `true` sets its size first.
    MatPick(bool),
    MatDim(u8),
    Vector,
    VctPick(bool),
    VctDim(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clear {
    Setup,
    Memory,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Exact,
    Dec,
    Dms,
    Eng(i32),
}

/// A result together with how it is being shown.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
    pub out: Out,
    pub form: Form,
    pub mixed: bool,
    pub polar: bool,
    /// Computed in BASE-N mode.
    pub int: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GridKind {
    Stat,
    Eqn(u8),
    Mat(u8),
    Vct(u8),
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub kind: GridKind,
    pub r: usize,
    pub c: usize,
    pub cells: Vec<Vec<Num>>,
    pub entry: Editor,
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub vars: Vec<char>,
    pub i: usize,
    pub solve: bool,
    pub entry: Editor,
}

#[derive(Clone, Debug)]
pub enum Screen {
    Edit,
    Result(Shown),
    /// Result of SOLVE: variable, root, left minus right.
    Solved(char, Num, Num),
    Error(Er, usize),
    Menu(Menu, usize),
    /// Constant (`false`) or conversion (`true`) picker: first digit, list page.
    Pick(bool, Option<u8>, usize),
    Confirm(Clear),
    Message(&'static str),
    Ask(Ask),
    Grid(Grid),
    Roots { list: Vec<(String, Cx)>, i: usize, form: Form },
    /// Start, end, step prompts for TABLE.
    Range(usize, Editor),
    Table { rows: Vec<(Num, Option<Num>)>, r: usize, c: usize },
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Setup {
    pub math: bool,
    pub angle: Angle,
    pub digits: Digits,
    pub mixed: bool,
    pub polar: bool,
    pub freq: bool,
    pub comma: bool,
    pub contrast: u8,
}

pub const DEFAULT: Setup = Setup {
    math: true,
    angle: Angle::Deg,
    digits: Digits::Norm1,
    mixed: false,
    polar: false,
    freq: false,
    comma: false,
    contrast: 5,
};

#[derive(Clone, Debug)]
pub struct Hist {
    pub row: Row,
    pub shown: Shown,
    pub mode: Mode,
    pub suffix: String,
    pub radix: u32,
}

pub struct Calc {
    pub env: Env,
    pub setup: Setup,
    pub mode: Mode,
    pub screen: Screen,
    pub ed: Editor,
    pub shift: bool,
    pub alpha: bool,
    pub sto: bool,
    pub rcl: bool,
    ins: bool,
    /// Text after the expression on the result screen, such as `→A`.
    pub suffix: String,
    /// Statement being shown and how many there are.
    pub stmt: (usize, usize),
    /// `=` on a CALC or SOLVE result asks for values again.
    again: Option<bool>,
    pub history: Vec<Hist>,
    pub hist_pos: Option<usize>,
    pub radix: u32,
    /// Selected cell of a matrix or vector result.
    pub sel: (usize, usize),
    pub range: [Num; 3],
    /// Standard mode: decimal results, and `100 + 10%` is 110.
    pub simple: bool,
    eqn_kind: u8,
    /// Coefficients to return to after viewing the roots.
    eqn_cells: Option<Grid>,
    /// A menu was opened on top of a result: the token that stands for it.
    from_result: Option<T>,
    /// A menu to open over a prompt or data table, and that screen while the menu is open.
    over: Option<Screen>,
    under: Option<Screen>,
}

impl Default for Calc {
    fn default() -> Self {
        Calc::new()
    }
}

/// Tokens that continue from the previous answer.
fn continues(t: T) -> bool {
    matches!(
        t,
        T::Add
            | T::Sub
            | T::Mul
            | T::Div
            | T::Exp
            | T::Sq
            | T::Cube
            | T::Inv
            | T::Fact
            | T::Pct
            | T::DegU
            | T::RadU
            | T::GraU
            | T::Npr
            | T::Ncr
            | T::Angle
            | T::DotP
            | T::FracL
            | T::PowL
            | T::RootL
            | T::Conv(_)
            | T::Est(_)
            | T::And
            | T::Or
            | T::Xor
            | T::Xnor
            | T::Mod
            | T::Shl
            | T::Shr
            | T::ToRect
            | T::ToPolar
    )
}

impl Calc {
    pub fn new() -> Calc {
        Calc {
            env: Env::new(),
            setup: DEFAULT,
            mode: Mode::Comp,
            screen: Screen::Edit,
            ed: Editor::default(),
            shift: false,
            alpha: false,
            sto: false,
            rcl: false,
            ins: false,
            suffix: String::new(),
            stmt: (0, 1),
            again: None,
            history: vec![],
            hist_pos: None,
            radix: 10,
            sel: (0, 0),
            range: [Num::int(1), Num::int(5), Num::int(1)],
            simple: false,
            eqn_kind: 1,
            eqn_cells: None,
            from_result: None,
            over: None,
            under: None,
        }
    }

    fn sync(&mut self) {
        self.env.angle = self.setup.angle;
        self.env.digits = self.setup.digits;
        self.env.complex = self.mode == Mode::Cmplx;
    }
    fn base(&self) -> Option<u32> {
        (self.mode == Mode::Base).then_some(self.radix)
    }

    /// Whether the text cursor should blink.
    pub fn editing(&self) -> bool {
        match &self.screen {
            Screen::Edit => !self.ed.is_empty() || self.mode == Mode::Table,
            Screen::Ask(a) => !a.entry.is_empty(),
            Screen::Range(_, e) => !e.is_empty(),
            Screen::Grid(g) => !g.entry.is_empty(),
            _ => false,
        }
    }

    // ---------------------------------------------------------------- input

    pub fn press(&mut self, key: Key) {
        self.sync();
        if matches!(self.screen, Screen::Off) {
            if key == Key::On {
                self.screen = Screen::Edit;
                self.ed = Editor::default();
            }
            return;
        }
        match key {
            Key::Shift => {
                self.shift = !self.shift;
                self.alpha = false;
                return;
            }
            Key::Alpha => {
                self.alpha = !self.alpha;
                self.shift = false;
                return;
            }
            _ => {}
        }
        let (sh, al) = (std::mem::take(&mut self.shift), std::mem::take(&mut self.alpha));
        let (sto, rcl) = (std::mem::take(&mut self.sto), std::mem::take(&mut self.rcl));
        if key == Key::On || key == Key::Ac {
            if key == Key::Ac && sh {
                self.screen = Screen::Off;
                return;
            }
            return self.cancel();
        }
        if key == Key::Mode {
            self.under = None;
            self.screen = Screen::Menu(if sh { Menu::Setup } else { Menu::Mode }, 0);
            return;
        }
        if sto || rcl {
            if let Some(c) = var_key(key) {
                if sto {
                    self.store(c);
                } else {
                    self.recall(c);
                }
                return;
            }
        }
        match std::mem::replace(&mut self.screen, Screen::Edit) {
            Screen::Menu(m, page) => self.menu_key(m, page, key),
            Screen::Pick(conv, first, page) => self.pick_key(conv, first, page, key),
            Screen::Confirm(c) => {
                if key == Key::Eq {
                    self.clear(c);
                } else {
                    self.screen = Screen::Confirm(c);
                }
            }
            Screen::Message(m) => {
                if key == Key::Eq {
                    self.cancel();
                } else {
                    self.screen = Screen::Message(m);
                }
            }
            Screen::Error(e, pos) => match key {
                Key::Left | Key::Right => {
                    self.ed.path.clear();
                    self.ed.pos = pos.min(self.ed.root.len());
                }
                _ => self.screen = Screen::Error(e, pos),
            },
            Screen::Ask(a) => self.ask_key(a, key, sh, al),
            Screen::Grid(g) => self.grid_key(g, key, sh, al),
            Screen::Roots { list, i, form } => self.roots_key(list, i, form, key, sh),
            Screen::Range(i, e) => self.range_key(i, e, key, sh, al),
            Screen::Table { rows, r, c } => self.table_key(rows, r, c, key),
            s => {
                self.screen = s;
                self.main_key(key, sh, al);
            }
        }
        if let Some(menu) = self.over.take() {
            self.under = Some(std::mem::replace(&mut self.screen, menu));
        }
    }

    /// AC: clear the entry, or step back out of a special screen.
    pub fn cancel(&mut self) {
        self.sto = false;
        self.rcl = false;
        self.ins = false;
        self.from_result = None;
        self.again = None;
        self.suffix.clear();
        self.stmt = (0, 1);
        self.hist_pos = None;
        if let Some(s) = self.under.take() {
            self.screen = s;
            return;
        }
        match std::mem::replace(&mut self.screen, Screen::Edit) {
            // The expression survives leaving a menu, an error or a prompt.
            Screen::Menu(..) | Screen::Pick(..) | Screen::Confirm(_) if self.mode != Mode::Eqn => {}
            Screen::Table { .. } | Screen::Range(..) | Screen::Ask(_) => {}
            _ if self.mode == Mode::Eqn => {
                let kind = self.eqn_kind;
                self.open_eqn(kind);
            }
            _ => self.ed = Editor::default(),
        }
    }

    /// Start over from a result, or continue from it with `Ans`.
    fn begin(&mut self, cont: bool) {
        if matches!(self.screen, Screen::Edit) {
            if cont && self.ed.is_empty() && self.mode != Mode::Table {
                // The simple calculator shows, and continues from, a zero.
                self.ed.insert(if self.simple { T::Digit(0) } else { self.ans_token() });
            }
            return;
        }
        let ans = self.ans_token();
        self.screen = Screen::Edit;
        self.ed = Editor::default();
        self.suffix.clear();
        self.stmt = (0, 1);
        self.again = None;
        self.hist_pos = None;
        if cont && self.mode != Mode::Table {
            self.ed.insert(ans);
        }
    }
    fn ans_token(&self) -> T {
        match &self.screen {
            Screen::Result(Shown { out: Out::One(Val::M(_)), .. }) => T::Mat(3),
            Screen::Result(Shown { out: Out::One(Val::V(_)), .. }) => T::Vct(3),
            _ => T::Ans,
        }
    }

    pub fn input(&mut self, t: T) {
        self.begin(continues(t));
        self.ed.insert(t);
    }

    fn block(&mut self, k: K) {
        let (on_result, ins) = (!matches!(self.screen, Screen::Edit), std::mem::take(&mut self.ins));
        self.begin(k == K::Pow);
        put_block(&mut self.ed, k, ins && !on_result);
    }

    /// Text typed on the keyboard or pasted: anything that maps to a token.
    pub fn type_minus(&mut self) {
        let ed = match &self.screen {
            Screen::Edit => &self.ed,
            Screen::Ask(Ask { entry, .. }) | Screen::Range(_, entry) => entry,
            Screen::Grid(g) => &g.entry,
            _ => return self.press(Key::Sub),
        };
        let sign = match ed.before() {
            None => true,
            Some(Node::T(t)) => matches!(
                t,
                T::Add | T::Sub | T::Mul | T::Div | T::LP | T::Comma | T::Exp | T::Eq | T::Colon | T::Fn(_) | T::PowL
            ),
            _ => false,
        };
        if sign && self.mode != Mode::Base {
            self.shift = false;
            self.alpha = false;
            self.press(Key::Neg);
        } else {
            self.press(Key::Sub);
        }
    }

    // ----------------------------------------------------- the main screens

    fn main_key(&mut self, key: Key, sh: bool, al: bool) {
        let editing = matches!(self.screen, Screen::Edit);
        // Matrix and vector results have their own cell cursor.
        if let Screen::Result(Shown { out: Out::One(v), .. }) = &self.screen {
            let size = match v {
                Val::M(m) => Some((m.r, m.c)),
                Val::V(v) => Some((1, v.len())),
                _ => None,
            };
            if let Some((r, c)) = size {
                let s = &mut self.sel;
                match key {
                    Key::Left => return s.1 = s.1.saturating_sub(1),
                    Key::Right => return s.1 = (s.1 + 1).min(c - 1),
                    Key::Up => return s.0 = s.0.saturating_sub(1),
                    Key::Down => return s.0 = (s.0 + 1).min(r - 1),
                    _ => {}
                }
            }
        }
        match key {
            Key::Left | Key::Right if editing => {
                if key == Key::Left {
                    if !self.ed.left() {
                        self.ed.end();
                    }
                } else if !self.ed.right() {
                    self.ed.home();
                }
                return;
            }
            Key::Left | Key::Right | Key::Del if !editing => {
                self.screen = Screen::Edit;
                self.suffix.clear();
                self.stmt = (0, 1);
                self.again = None;
                self.hist_pos = None;
                if key == Key::Right {
                    self.ed.home();
                } else {
                    self.ed.end();
                }
                if key == Key::Del {
                    self.ed.delete();
                }
                return;
            }
            Key::Up | Key::Down => {
                if editing && self.ed.vertical(key == Key::Up) {
                    return;
                }
                if !editing || self.ed.is_empty() {
                    self.replay(key == Key::Up);
                }
                return;
            }
            Key::Eq if al => {}
            Key::Eq => return self.equals(sh),
            Key::Del if sh => {
                self.ins = !self.ins;
                return;
            }
            Key::Del => return self.ed.delete(),
            _ => {}
        }
        if self.mode == Mode::Base && self.base_key(key, sh, al) {
            return;
        }
        match (key, sh, al) {
            (Key::Rcl, false, false) => self.rcl = true,
            (Key::Rcl, true, _) => self.sto = true,
            (Key::MPlus, _, false) => self.memory_add(sh),
            (Key::Calc, false, false) => self.ask(false),
            (Key::Calc, true, _) if self.mode == Mode::Comp => self.ask(true),
            (Key::SD, sh, false) if !editing => self.toggle_form(sh),
            (Key::SD, ..) if !al => {}
            (Key::Eng, sh, _) => self.eng(sh),
            (Key::Dms, _, false) if !editing => self.toggle_dms(),
            (Key::Hyp, false, false) => self.menu_over(Menu::Hyp),
            (Key::Ans, true, _) => self.menu_over(Menu::Drg),
            (Key::N(d), true, _) if (1..=9).contains(&d) => self.shift_digit(d),
            _ => {
                if let Some(i) = self.typed(key, sh, al) {
                    match i {
                        In::T(t) => self.input(t),
                        In::B(k) => self.block(k),
                    }
                }
            }
        }
    }

    /// What an entry key puts into an expression.
    fn typed(&self, key: Key, sh: bool, al: bool) -> Option<In> {
        let math = self.setup.math;
        let f = |f| Some(In::T(T::Fn(f)));
        let t = |t| Some(In::T(t));
        let b = |k, line| Some(if math { In::B(k) } else { In::T(line) });
        if al {
            return match key {
                Key::Calc => t(T::Eq),
                Key::Integ => t(T::Colon),
                Key::Exp => t(T::E),
                Key::Dot => f(F::RanInt),
                _ => var_key(key).map(|c| In::T(T::Var(c))),
            };
        }
        match (key, sh) {
            (Key::N(d), false) => t(T::Digit(d)),
            (Key::N(0), true) => f(F::Rnd),
            (Key::Dot, false) => t(T::Dot),
            (Key::Dot, true) => t(T::Ran),
            (Key::Exp, false) => t(T::Exp),
            (Key::Exp, true) => t(T::Pi),
            (Key::Ans, false) => t(T::Ans),
            (Key::Add, false) => t(T::Add),
            (Key::Add, true) => f(F::Pol),
            (Key::Sub, false) => t(T::Sub),
            (Key::Sub, true) => f(F::Rec),
            (Key::Mul, false) => t(T::Mul),
            (Key::Mul, true) => t(T::Npr),
            (Key::Div, false) => t(T::Div),
            (Key::Div, true) => t(T::Ncr),
            (Key::LP, false) => t(T::LP),
            (Key::LP, true) => t(T::Pct),
            (Key::RP, false) => t(T::RP),
            (Key::RP, true) => t(T::Comma),
            (Key::Frac, false) => b(K::Frac, T::FracL),
            (Key::Frac, true) => b(K::Mixed, T::FracL),
            (Key::Sqrt, false) => b(K::Sqrt, T::Fn(F::Sqrt)),
            (Key::Sqrt, true) => b(K::Cbrt, T::Fn(F::Cbrt)),
            (Key::Sq, false) => t(T::Sq),
            (Key::Sq, true) => t(T::Cube),
            (Key::Inv, false) => t(T::Inv),
            (Key::Inv, true) => t(T::Fact),
            (Key::Pow, false) => b(K::Pow, T::PowL),
            (Key::Pow, true) => b(K::Root, T::RootL),
            (Key::Log, false) => f(F::Log),
            (Key::Log, true) => b(K::TenP, T::Fn(F::TenP)),
            (Key::Ln, false) => f(F::Ln),
            (Key::Ln, true) => b(K::EP, T::Fn(F::EP)),
            (Key::LogB, false) => b(K::LogB, T::Fn(F::Log)),
            (Key::LogB, true) => b(K::Sum, T::Fn(F::Sum)),
            (Key::Integ, false) => b(K::Int, T::Fn(F::Int)),
            (Key::Integ, true) => b(K::Diff, T::Fn(F::Diff)),
            (Key::Neg, false) => t(T::Neg),
            (Key::Neg, true) => (self.mode == Mode::Cmplx).then_some(In::T(T::Angle)),
            (Key::Dms, false) => t(T::Dms),
            (Key::Hyp, true) => b(K::Abs, T::Fn(F::Abs)),
            (Key::Sin, false) => f(F::Sin),
            (Key::Cos, false) => f(F::Cos),
            (Key::Tan, false) => f(F::Tan),
            (Key::Sin, true) => f(F::Asin),
            (Key::Cos, true) => f(F::Acos),
            (Key::Tan, true) => f(F::Atan),
            (Key::Eng, false) if self.mode == Mode::Cmplx => t(T::I),
            _ => None,
        }
    }

    /// Open a menu whose choice is inserted into the current expression.
    pub fn menu_over(&mut self, m: Menu) {
        self.from_result = (!matches!(self.screen, Screen::Edit)).then(|| self.ans_token());
        self.screen = Screen::Menu(m, 0);
    }

    fn shift_digit(&mut self, d: u8) {
        let m = match (d, self.mode) {
            (7 | 8, Mode::Base) => return,
            (7, _) => {
                self.menu_over(Menu::Hyp);
                self.screen = Screen::Pick(false, None, 0);
                return;
            }
            (8, _) => {
                self.menu_over(Menu::Hyp);
                self.screen = Screen::Pick(true, None, 0);
                return;
            }
            (9, _) => Menu::Clr,
            (1, Mode::Stat) => Menu::Stat,
            (2, Mode::Cmplx) => Menu::Cmplx,
            (3, Mode::Base) => Menu::Base,
            (4, Mode::Matrix) => Menu::Matrix,
            (5, Mode::Vector) => Menu::Vector,
            _ => return,
        };
        self.menu_over(m);
    }

    /// Insert a menu choice, honouring the result it was opened from.
    fn choose(&mut self, t: T) {
        if let Some(s) = self.under.take() {
            self.screen = s;
            return self.enter(t);
        }
        self.screen = Screen::Edit;
        if let Some(ans) = self.from_result.take() {
            self.ed = Editor::default();
            self.suffix.clear();
            self.stmt = (0, 1);
            self.again = None;
            self.hist_pos = None;
            if continues(t) {
                self.ed.insert(ans);
            }
            self.ed.insert(t);
        } else {
            self.input(t);
        }
    }

    // --------------------------------------------------------- BASE-N keys

    /// Returns true when the key was used up.
    fn base_key(&mut self, key: Key, sh: bool, al: bool) -> bool {
        if al {
            // Variables only; no equations or multi-statements beyond `:`.
            return !(var_key(key).is_some() || key == Key::Integ);
        }
        if !sh {
            let radix = match key {
                Key::Sq => 10,
                Key::Pow => 16,
                Key::Log => 2,
                Key::Ln => 8,
                _ => 0,
            };
            if radix > 0 {
                self.set_radix(radix);
                return true;
            }
            if self.radix == 16 {
                let d = match key {
                    Key::Neg => 10,
                    Key::Dms => 11,
                    Key::Hyp => 12,
                    Key::Sin => 13,
                    Key::Cos => 14,
                    Key::Tan => 15,
                    _ => 0,
                };
                if d > 0 {
                    self.input(T::Digit(d));
                    return true;
                }
            }
            if let Key::N(d) = key {
                // Digits of the other systems stay available after a d/h/b/o prefix.
                let radix = self.typing_radix();
                return d as u32 >= radix;
            }
            return !matches!(
                key,
                Key::Neg
                    | Key::Add
                    | Key::Sub
                    | Key::Mul
                    | Key::Div
                    | Key::LP
                    | Key::RP
                    | Key::Ans
                    | Key::Rcl
                    | Key::MPlus
            );
        }
        !matches!(key, Key::N(3 | 9) | Key::Rcl | Key::MPlus)
    }
    fn typing_radix(&self) -> u32 {
        let row = self.ed.row();
        let mut i = self.ed.pos;
        if !matches!(self.screen, Screen::Edit) {
            return self.radix;
        }
        while i > 0 {
            i -= 1;
            match row[i] {
                Node::T(T::Digit(_)) => {}
                Node::T(T::Base(c)) => return radix_of(c),
                _ => break,
            }
        }
        self.radix
    }
    pub fn set_radix(&mut self, r: u32) {
        if matches!(self.screen, Screen::Edit) && r != self.radix {
            // Keep the numbers being typed; only their notation changes.
            let row = rebase(&self.ed.root, self.radix, r);
            self.ed = Editor::from_row(row, true);
        }
        self.radix = r;
        if let Screen::Result(Shown { out: Out::One(Val::C(c)), .. }) = &self.screen {
            if eval::format_int(c.re.v as i128, r).is_err() {
                self.screen = Screen::Error(Er::Math, 0);
            }
        }
    }

    // ----------------------------------------------------------- execution

    fn equals(&mut self, decimal: bool) {
        if let Some(solve) = self.again {
            if self.stmt.0 + 1 >= self.stmt.1 {
                return self.ask(solve);
            }
        }
        match &self.screen {
            Screen::Result(_) if self.stmt.0 + 1 < self.stmt.1 => self.stmt.0 += 1,
            Screen::Result(_) | Screen::Solved(..) => self.stmt.0 = 0,
            _ => {
                if self.ed.is_empty() {
                    return;
                }
                self.stmt.0 = 0;
            }
        }
        self.hist_pos = None;
        self.suffix.clear();
        if self.mode == Mode::Table {
            if let Err(e) = parse(&self.ed.root, None) {
                self.screen = Screen::Error(e.er, e.pos);
                return;
            }
            self.screen = Screen::Range(0, Editor::default());
            return;
        }
        self.execute(decimal);
    }

    /// Run the current statement. Returns true when it produced a value.
    fn execute(&mut self, decimal: bool) -> bool {
        self.sync();
        let all = statements(&self.ed.root);
        self.stmt.1 = all.len();
        let i = self.stmt.0.min(all.len() - 1);
        let start: usize = all[..i].iter().map(|s| s.len() + 1).sum();
        let stmt = match parse_with(all[i], self.base(), self.simple) {
            Ok(s) => s,
            Err(e) => {
                self.screen = Screen::Error(e.er, start + e.pos);
                return false;
            }
        };
        match self.evaluate(&stmt) {
            Ok(out) => {
                let mut shown = self.present(out, &stmt);
                if decimal && shown.form == Form::Exact {
                    shown.form = Form::Dec;
                }
                self.finish(shown);
                true
            }
            Err(e) => {
                self.screen = Screen::Error(e, self.ed.root.len());
                false
            }
        }
    }

    fn evaluate(&mut self, s: &Stmt) -> Res<Out> {
        if s.solve_var.is_some() {
            return Err(Er::Syntax);
        }
        if self.base().is_some() {
            if s.rhs.is_some() || s.to_polar.is_some() {
                return Err(Er::Syntax);
            }
            let v = eval::eval_int(&self.env, &s.ex)?;
            return Ok(Out::One(Num::int(v).into()));
        }
        if let Some(rhs) = &s.rhs {
            // `Y = expression` is only meaningful with CALC.
            return match (&s.ex, self.again) {
                (Ex::Var(_), Some(false)) => Ok(Out::One(self.env.eval(rhs)?)),
                _ => Err(Er::Syntax),
            };
        }
        if s.to_polar.is_some() && self.mode != Mode::Cmplx {
            return Err(Er::Syntax);
        }
        self.env.run(s)
    }

    fn present(&self, out: Out, s: &Stmt) -> Shown {
        let int = self.mode == Mode::Base;
        let real = matches!(&out, Out::One(Val::C(c)) if c.is_real());
        let form = if int || self.simple {
            Form::Dec
        } else if s.has_dms && real {
            Form::Dms
        } else if self.mode == Mode::Stat {
            Form::Dec
        } else if self.setup.math || (s.has_frac && !s.has_dot) {
            Form::Exact
        } else {
            Form::Dec
        };
        let polar = s.to_polar.unwrap_or(self.setup.polar);
        let mut shown = Shown { out, form, mixed: self.setup.mixed, polar, int };
        // Purely numeric results start out as decimals, so S-D can look for an exact form.
        if form == Form::Exact && !crate::view::any_exact(&shown) {
            shown.form = Form::Dec;
        }
        shown
    }

    fn finish(&mut self, shown: Shown) {
        match &shown.out {
            Out::One(Val::C(c)) => self.env.ans = c.clone(),
            Out::One(Val::M(m)) => self.env.mats[3] = Some(m.clone()),
            Out::One(Val::V(v)) => self.env.vcts[3] = Some(v.clone()),
            Out::Two(_, a, ..) => self.env.ans = a.clone().into(),
        }
        self.sel = (0, 0);
        self.history.push(Hist {
            row: self.ed.root.clone(),
            shown: shown.clone(),
            mode: self.mode,
            suffix: self.suffix.clone(),
            radix: self.radix,
        });
        if self.history.len() > 200 {
            self.history.remove(0);
        }
        self.screen = Screen::Result(shown);
    }

    /// The scalar currently on display, computing the expression first if needed.
    pub fn current(&mut self) -> Option<Cx> {
        if matches!(self.screen, Screen::Edit) && !self.ed.is_empty() {
            self.stmt.0 = 0;
            if !self.execute(false) {
                return None;
            }
        }
        match &self.screen {
            Screen::Result(Shown { out: Out::One(Val::C(c)), .. }) => Some(c.clone()),
            Screen::Result(Shown { out: Out::Two(_, a, ..), .. }) => Some(a.clone().into()),
            Screen::Result(_) => {
                self.screen = Screen::Error(Er::Math, self.ed.root.len());
                None
            }
            Screen::Solved(_, x, _) => Some(x.clone().into()),
            _ => Some(self.env.ans.clone()),
        }
    }
    fn tag(&mut self, s: String) {
        self.suffix = s.clone();
        if matches!(self.screen, Screen::Edit) {
            // Nothing was typed: act on, and show, the last answer.
            self.ed.insert(T::Ans);
            if !self.execute(false) {
                return;
            }
        }
        if let Some(h) = self.history.last_mut() {
            if h.row == self.ed.root {
                h.suffix = s;
            }
        }
    }
    fn store(&mut self, c: char) {
        if let Some(v) = self.current() {
            self.env.set_var(c, v);
            self.tag(format!("→{}", crate::typeset::var_name(c)));
        }
    }
    fn memory_add(&mut self, minus: bool) {
        if self.mode == Mode::Table {
            return;
        }
        let Some(v) = self.current() else { return };
        let m = self.env.var('M').clone();
        match if minus { m.sub(&v) } else { m.add(&v) } {
            Ok(r) => {
                self.env.set_var('M', r);
                self.tag(if minus { "M-" } else { "M+" }.into());
            }
            Err(e) => self.screen = Screen::Error(e, self.ed.root.len()),
        }
    }
    fn recall(&mut self, c: char) {
        match &mut self.screen {
            Screen::Edit if !self.ed.is_empty() || self.mode == Mode::Table => self.ed.insert(T::Var(c)),
            Screen::Ask(Ask { entry, .. }) | Screen::Range(_, entry) => entry.insert(T::Var(c)),
            Screen::Grid(g) => g.entry.insert(T::Var(c)),
            Screen::Edit | Screen::Result(_) | Screen::Solved(..) => {
                self.suffix.clear();
                self.again = None;
                self.hist_pos = None;
                self.stmt = (0, 1);
                self.ed = Editor::from_row(vec![Node::T(T::Var(c))], true);
                self.execute(false);
            }
            _ => {}
        }
    }

    fn replay(&mut self, up: bool) {
        let n = self.history.len();
        let on_last = matches!(self.screen, Screen::Result(_)) && self.hist_pos.is_none();
        let cur = self.hist_pos.unwrap_or(if on_last { n.saturating_sub(1) } else { n });
        let to = if up { cur.checked_sub(1) } else { Some(cur + 1).filter(|i| *i < n) };
        if let Some(i) = to.filter(|i| *i < n) {
            self.show_history(i);
        }
    }
    /// Bring back a history entry, switching mode if it came from another one.
    pub fn show_history(&mut self, i: usize) {
        let Some(h) = self.history.get(i).cloned() else { return };
        self.mode = h.mode;
        self.under = None;
        self.radix = h.radix;
        self.ed = Editor::from_row(h.row, true);
        self.suffix = h.suffix;
        self.stmt = (0, 1);
        self.again = None;
        self.sel = (0, 0);
        self.hist_pos = Some(i);
        self.screen = Screen::Result(h.shown);
        self.sync();
    }

    // ------------------------------------------------------ result display

    fn toggle_form(&mut self, mixed: bool) {
        let Screen::Result(s) = &mut self.screen else { return };
        if s.int {
            return;
        }
        if mixed {
            if s.form == Form::Exact {
                s.mixed = !s.mixed;
            } else {
                s.form = Form::Exact;
            }
            return;
        }
        s.form = match s.form {
            Form::Exact => Form::Dec,
            _ => Form::Exact,
        };
        // A plain decimal may still be a recognisable fraction or multiple of pi.
        if s.form == Form::Exact {
            if let Out::One(Val::C(c)) = &mut s.out {
                for n in [&mut c.re, &mut c.im] {
                    if n.e.is_none() {
                        if let Some(e) = recognise(n.v) {
                            *n = e;
                        }
                    }
                }
            }
            if !crate::view::has_exact(s) {
                s.form = Form::Dec;
            }
        }
    }
    fn eng(&mut self, back: bool) {
        if let Screen::Result(s) = &mut self.screen {
            if let (Out::One(Val::C(c)), false) = (&s.out, s.int) {
                if self.mode == Mode::Cmplx {
                    return self.input(T::I);
                }
                let e = match s.form {
                    Form::Eng(e) => e + if back { 3 } else { -3 },
                    _ => eng_exp(c.re.v) + if back { 3 } else { 0 },
                };
                // Stop before the mantissa outgrows the display.
                let room = format_eng(c.re.v, e, Digits::Norm1).m.len() <= 13;
                if room && e.abs() < 100 {
                    s.form = Form::Eng(e);
                }
            }
        } else if self.mode == Mode::Cmplx && !back {
            self.input(T::I);
        }
    }
    fn toggle_dms(&mut self) {
        if let Screen::Result(s) = &mut self.screen {
            if let Out::One(Val::C(c)) = &s.out {
                if c.is_real() && !s.int && format_dms(c.re.v).is_some() {
                    s.form = if s.form == Form::Dms { Form::Dec } else { Form::Dms };
                }
            }
        }
    }

    // -------------------------------------------------------- CALC / SOLVE

    fn ask(&mut self, solve: bool) {
        if self.mode == Mode::Base || self.mode == Mode::Table || self.ed.is_empty() {
            return;
        }
        self.suffix.clear();
        self.hist_pos = None;
        self.stmt = (0, 1);
        let mut vars = vec![];
        if solve {
            let s = match parse(&self.ed.root, None) {
                Ok(s) => s,
                Err(e) => {
                    self.screen = Screen::Error(e.er, e.pos);
                    return;
                }
            };
            let target = s.solve_var.unwrap_or('X');
            variables(&self.ed.root, &mut vars);
            let end = self.ed.root.len();
            if !vars.contains(&target) {
                self.screen = Screen::Error(Er::Variable, end);
                return;
            }
            vars.retain(|c| *c != target);
            vars.push(target);
        } else {
            for (i, s) in statements(&self.ed.root).iter().enumerate() {
                // The left side of `Y = ...` is only a name.
                let named = i == 0
                    && matches!(s, [Node::T(T::Var(_)), Node::T(T::Eq), ..]);
                variables(if named { &s[2..] } else { s }, &mut vars);
            }
        }
        self.again = Some(solve);
        let a = Ask { vars, i: 0, solve, entry: Editor::default() };
        if a.vars.is_empty() {
            self.again = None;
            self.execute(false);
        } else {
            self.screen = Screen::Ask(a);
        }
    }
    fn ask_key(&mut self, mut a: Ask, key: Key, sh: bool, al: bool) {
        match key {
            Key::Eq if !al => {
                if !a.entry.is_empty() {
                    match self.entry_value(&a.entry) {
                        Ok(v) => self.env.set_var(a.vars[a.i], v),
                        Err((e, _)) => {
                            self.again = None;
                            self.screen = Screen::Error(e, self.ed.root.len());
                            return;
                        }
                    }
                }
                a.entry = Editor::default();
                a.i += 1;
                if a.i < a.vars.len() {
                    self.screen = Screen::Ask(a);
                } else if a.solve {
                    self.solve(*a.vars.last().unwrap());
                } else {
                    self.stmt = (0, 1);
                    self.execute(false);
                }
            }
            Key::Up if a.entry.is_empty() => {
                a.i = a.i.saturating_sub(1);
                self.screen = Screen::Ask(a);
            }
            Key::Down if a.entry.is_empty() => {
                a.i = (a.i + 1).min(a.vars.len() - 1);
                self.screen = Screen::Ask(a);
            }
            _ => {
                self.entry_key(&mut a.entry, key, sh, al);
                self.screen = Screen::Ask(a);
            }
        }
    }
    fn solve(&mut self, var: char) {
        let r = parse(&self.ed.root, None).map_err(|e| e.er).and_then(|s| {
            let guess = self.env.var(var).re.v;
            self.env.solve(&s.ex, s.rhs.as_ref(), var, guess)
        });
        match r {
            Ok((x, d)) => {
                self.env.ans = x.clone().into();
                self.screen = Screen::Solved(var, x, d);
            }
            Err(e) => {
                self.again = None;
                self.screen = Screen::Error(e, self.ed.root.len());
            }
        }
    }

    /// Editing keys inside a prompt or table cell.
    fn entry_key(&mut self, e: &mut Editor, key: Key, sh: bool, al: bool) {
        match key {
            Key::Left => {
                e.left();
            }
            Key::Right => {
                e.right();
            }
            Key::Up | Key::Down => {
                e.vertical(key == Key::Up);
            }
            Key::Del => e.delete(),
            Key::Rcl => self.rcl = !sh,
            Key::Hyp if !sh && !al => self.over = Some(Screen::Menu(Menu::Hyp, 0)),
            Key::Ans if sh => self.over = Some(Screen::Menu(Menu::Drg, 0)),
            Key::N(d @ (7 | 8)) if sh => self.over = Some(Screen::Pick(d == 8, None, 0)),
            _ => match self.typed(key, sh, al) {
                Some(In::T(t)) if !matches!(t, T::Eq | T::Colon) => {
                    if continues(t) && e.is_empty() {
                        e.insert(T::Ans);
                    }
                    e.insert(t);
                }
                Some(In::B(k)) => put_block(e, k, false),
                _ => {}
            },
        }
    }
    fn entry_value(&mut self, e: &Editor) -> Result<Cx, (Er, usize)> {
        let s = parse(&e.root, None).map_err(|x| (x.er, x.pos))?;
        let end = e.root.len();
        if s.rhs.is_some() || s.solve_var.is_some() || s.to_polar.is_some() {
            return Err((Er::Syntax, end));
        }
        match self.env.run(&s) {
            Ok(Out::One(Val::C(c))) => Ok(c),
            Ok(Out::Two(_, a, ..)) => Ok(a.into()),
            Ok(_) => Err((Er::Math, end)),
            Err(e) => Err((e, end)),
        }
    }

    // --------------------------------------------------------------- grids

    pub fn open_eqn(&mut self, kind: u8) {
        self.eqn_kind = kind;
        let (r, c) = eqn_size(kind);
        self.screen = Screen::Grid(Grid {
            kind: GridKind::Eqn(kind),
            r: 0,
            c: 0,
            cells: vec![vec![Num::int(0); c]; r],
            entry: Editor::default(),
        });
    }
    fn open_stat(&mut self) {
        let two = self.env.stats.kind != Reg::OneVar;
        let freq = self.setup.freq;
        let cells = self
            .env
            .stats
            .rows
            .iter()
            .map(|[x, y, w]| {
                let mut v = vec![x.clone()];
                if two {
                    v.push(y.clone());
                }
                if freq {
                    v.push(w.clone());
                }
                v
            })
            .collect();
        self.screen =
            Screen::Grid(Grid { kind: GridKind::Stat, r: 0, c: 0, cells, entry: Editor::default() });
    }
    fn open_mat(&mut self, i: u8) {
        let m = self.env.mats[i as usize].clone().unwrap_or_else(|| Mat::zero(3, 3));
        let cells = m.d.chunks(m.c).map(<[Num]>::to_vec).collect();
        self.env.mats[i as usize] = Some(m);
        self.screen =
            Screen::Grid(Grid { kind: GridKind::Mat(i), r: 0, c: 0, cells, entry: Editor::default() });
    }
    fn open_vct(&mut self, i: u8) {
        let v = self.env.vcts[i as usize].clone().unwrap_or_else(|| vec![Num::int(0); 3]);
        self.env.vcts[i as usize] = Some(v.clone());
        self.screen = Screen::Grid(Grid {
            kind: GridKind::Vct(i),
            r: 0,
            c: 0,
            cells: vec![v],
            entry: Editor::default(),
        });
    }
    /// Columns of the statistics table.
    fn stat_cols(&self) -> usize {
        1 + (self.env.stats.kind != Reg::OneVar) as usize + self.setup.freq as usize
    }
    /// Write the edited cells back to where they belong.
    fn commit(&mut self, g: &Grid) {
        match g.kind {
            GridKind::Mat(i) => {
                let (r, c) = (g.cells.len(), g.cells[0].len());
                self.env.mats[i as usize] = Some(Mat { r, c, d: g.cells.concat() });
            }
            GridKind::Vct(i) => self.env.vcts[i as usize] = Some(g.cells[0].clone()),
            GridKind::Stat => {
                let two = self.env.stats.kind != Reg::OneVar;
                let freq = self.setup.freq;
                self.env.stats.rows = g
                    .cells
                    .iter()
                    .map(|v| {
                        let y = if two { v[1].clone() } else { Num::int(0) };
                        let w = if freq { v[v.len() - 1].clone() } else { Num::int(1) };
                        [v[0].clone(), y, w]
                    })
                    .collect();
            }
            GridKind::Eqn(_) => {}
        }
    }
    fn grid_key(&mut self, mut g: Grid, key: Key, sh: bool, al: bool) {
        let stat = g.kind == GridKind::Stat;
        let cols = if stat { self.stat_cols() } else { g.cells[0].len() };
        // Statistics always offers one empty row below the data.
        let limit = [80, 40, 26][cols.min(3) - 1];
        let rows = if stat { (g.cells.len() + 1).min(limit) } else { g.cells.len() };
        if g.entry.is_empty() {
            match key {
                Key::Up => g.r = g.r.saturating_sub(1),
                Key::Down => g.r = (g.r + 1).min(rows - 1),
                Key::Left => {
                    if g.c > 0 {
                        g.c -= 1
                    } else if g.r > 0 {
                        (g.r, g.c) = (g.r - 1, cols - 1)
                    }
                }
                Key::Right => {
                    if g.c + 1 < cols {
                        g.c += 1
                    } else if g.r + 1 < rows {
                        (g.r, g.c) = (g.r + 1, 0)
                    }
                }
                Key::Eq if !al => {
                    if let GridKind::Eqn(k) = g.kind {
                        return self.solve_eqn(k, g);
                    }
                    advance(&mut g, stat, rows, cols);
                }
                Key::Del if stat && !sh => {
                    if g.r < g.cells.len() {
                        g.cells.remove(g.r);
                        self.commit(&g);
                    }
                }
                Key::Del => {}
                Key::N(d) if sh && matches!((d, g.kind), (1, GridKind::Stat) | (4, GridKind::Mat(_)) | (5, GridKind::Vct(_))) => {
                    self.ed = Editor::default();
                    return self.shift_digit(d);
                }
                _ => self.entry_key(&mut g.entry, key, sh, al),
            }
        } else if key == Key::Eq && !al {
            let v = self.entry_value(&g.entry).and_then(|c| {
                c.real().cloned().map_err(|e| (e, 0))
            });
            match v {
                Ok(v) => {
                    if g.r == g.cells.len() {
                        let mut row = vec![Num::int(0); cols];
                        if self.setup.freq {
                            row[cols - 1] = Num::int(1);
                        }
                        g.cells.push(row);
                    }
                    g.cells[g.r][g.c] = v;
                    g.entry = Editor::default();
                    self.commit(&g);
                    let rows = if stat { (g.cells.len() + 1).min(limit) } else { rows };
                    advance(&mut g, stat, rows, cols);
                }
                Err((_, pos)) => {
                    // Stay in the cell with the cursor at the problem.
                    g.entry.path.clear();
                    g.entry.pos = pos.min(g.entry.root.len());
                }
            }
        } else {
            self.entry_key(&mut g.entry, key, sh, al);
        }
        self.screen = Screen::Grid(g);
    }

    fn solve_eqn(&mut self, kind: u8, g: Grid) {
        self.eqn_cells = Some(g.clone());
        let r = if kind <= 2 {
            stat::linear(g.cells.clone()).map(|s| match s {
                Solution::One(v) => {
                    let names = ["X", "Y", "Z"];
                    Ok(v.into_iter().zip(names).map(|(n, l)| (l.to_string(), n.into())).collect())
                }
                Solution::None => Err("No-Solution"),
                Solution::Infinite => Err("Infinite Sol"),
            })
        } else {
            stat::polynomial(&g.cells[0]).map(|r| {
                let one = r.len() == 1;
                Ok(r.into_iter()
                    .enumerate()
                    .map(|(i, c)| (if one { "X".into() } else { format!("X_{{{}}}", i + 1) }, c))
                    .collect())
            })
        };
        let form = if self.setup.math { Form::Exact } else { Form::Dec };
        self.screen = match r {
            Ok(Ok(list)) => Screen::Roots { list, i: 0, form },
            Ok(Err(m)) => Screen::Message(m),
            Err(e) => Screen::Error(e, 0),
        };
    }
    fn roots_key(&mut self, list: Vec<(String, Cx)>, mut i: usize, mut form: Form, key: Key, sh: bool) {
        match key {
            Key::Eq | Key::Down if i + 1 < list.len() => i += 1,
            Key::Eq => {
                if let Some(mut g) = self.eqn_cells.take() {
                    (g.r, g.c) = (0, 0);
                    self.screen = Screen::Grid(g);
                    return;
                }
            }
            Key::Up => i = i.saturating_sub(1),
            Key::SD => form = if form == Form::Exact { Form::Dec } else { Form::Exact },
            _ => {}
        }
        let _ = sh;
        self.env.ans = list[i].1.clone();
        self.screen = Screen::Roots { list, i, form };
    }

    // --------------------------------------------------------------- TABLE

    fn range_key(&mut self, i: usize, mut e: Editor, key: Key, sh: bool, al: bool) {
        if key != Key::Eq || al {
            self.entry_key(&mut e, key, sh, al);
            self.screen = Screen::Range(i, e);
            return;
        }
        if !e.is_empty() {
            match self.entry_value(&e).and_then(|c| c.real().cloned().map_err(|x| (x, 0))) {
                Ok(v) => self.range[i] = v,
                Err((er, _)) => {
                    self.screen = Screen::Error(er, self.ed.root.len());
                    return;
                }
            }
        }
        if i < 2 {
            self.screen = Screen::Range(i + 1, Editor::default());
            return;
        }
        self.build_table();
    }
    fn build_table(&mut self) {
        let [a, b, s] = self.range.clone();
        let end = self.ed.root.len();
        let steps = (b.v - a.v) / s.v;
        let bad = if s.v == 0.0 || steps < 0.0 {
            Some(Er::Math)
        } else if steps + 1e-9 >= 30.0 {
            // The real calculator reports "Insufficient MEM" past 30 rows.
            self.screen = Screen::Message("Insufficient MEM");
            return;
        } else {
            None
        };
        let stmt = match (bad, parse(&self.ed.root, None)) {
            (Some(e), _) => {
                self.screen = Screen::Error(e, end);
                return;
            }
            (_, Err(e)) => {
                self.screen = Screen::Error(e.er, e.pos);
                return;
            }
            (_, Ok(s)) => s,
        };
        if stmt.rhs.is_some() || stmt.solve_var.is_some() {
            self.screen = Screen::Error(Er::Syntax, end);
            return;
        }
        let mut rows = vec![];
        for k in 0..=(steps + 1e-9).floor() as i128 {
            let x = s.mul(&Num::int(k)).and_then(|d| a.add(&d));
            let Ok(x) = x else { break };
            let y = self.env.at(&stmt.ex, 'X', x.clone()).ok();
            rows.push((x, y));
        }
        self.screen = Screen::Table { rows, r: 0, c: 0 };
    }
    fn table_key(&mut self, rows: Vec<(Num, Option<Num>)>, mut r: usize, mut c: usize, key: Key) {
        match key {
            Key::Up => r = r.saturating_sub(1),
            Key::Down => r = (r + 1).min(rows.len() - 1),
            Key::Left => c = 0,
            Key::Right => c = 1,
            Key::Eq => {
                self.screen = Screen::Range(0, Editor::default());
                return;
            }
            _ => {}
        }
        self.screen = Screen::Table { rows, r, c };
    }

    // --------------------------------------------------------------- menus

    /// Entries of a menu, page by page.
    pub fn menu_items(&self, m: Menu) -> Vec<Vec<String>> {
        let list = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let two = self.env.stats.kind != Reg::OneVar;
        let quad = self.env.stats.kind == Reg::Quad;
        let tok = |s: S| crate::typeset::token(T::Stat(s));
        let est = |e: Est| crate::typeset::token(T::Est(e));
        vec![match m {
            Menu::Mode => MODES.iter().map(|m| m.1.to_string()).collect(),
            Menu::Setup => {
                return vec![
                    list(&["MthIO", "LineIO", "Deg", "Rad", "Gra", "Fix", "Sci", "Norm"]),
                    list(&["ab/c", "d/c", "CMPLX", "STAT", "Disp", "◀CONT▶"]),
                ]
            }
            Menu::CxForm => list(&["a+bi", "r∠θ"]),
            Menu::Freq => list(&["ON", "OFF"]),
            Menu::Disp => list(&["Dot", "Comma"]),
            Menu::Hyp => list(&["sinh", "cosh", "tanh", "sinh^{−1}", "cosh^{−1}", "tanh^{−1}"]),
            Menu::Drg => list(&["°", "^{r}", "^{g}"]),
            Menu::Clr => list(&["Setup", "Memory", "All"]),
            Menu::Cmplx => list(&["arg", "Conjg", "▶r∠θ", "▶a+bi"]),
            Menu::Base => {
                return vec![list(&["and", "or", "xor", "xnor", "Not", "Neg"]), list(&["d", "h", "b", "o"])]
            }
            Menu::StatType => list(&[
                "1-VAR", "A+BX", "_+CX^{2}", "ln X", "e^X", "A·B^X", "A·X^B", "1/X",
            ]),
            Menu::Stat => list(&[
                "Type",
                "Data",
                "Edit",
                "Sum",
                "Var",
                "MinMax",
                if two { "Reg" } else { "Distr" },
            ]),
            Menu::StatEdit => list(&["Ins", "Del-A"]),
            Menu::StatSum => self.stat_items(m).into_iter().map(tok).collect(),
            Menu::StatVar | Menu::StatMinMax => self.stat_items(m).into_iter().map(tok).collect(),
            Menu::StatDistr => list(&["P(", "Q(", "R(", "▶t"]),
            Menu::StatReg => {
                let mut v = list(&["A", "B", if quad { "C" } else { "r" }]);
                let e: &[Est] = if quad { &[Est::X1, Est::X2, Est::Y] } else { &[Est::X, Est::Y] };
                v.extend(e.iter().map(|e| est(*e)));
                v
            }
            Menu::Eqn => list(&[
                "a_{n}X+b_{n}Y=c_{n}",
                "a_{n}X+b_{n}Y+c_{n}Z=d_{n}",
                "aX^{2}+bX+c=0",
                "aX^{3}+bX^{2}+cX+d=0",
            ]),
            Menu::Matrix => list(&["Dim", "Data", "MatA", "MatB", "MatC", "MatAns", "det", "Trn"]),
            Menu::MatPick(_) => list(&["MatA", "MatB", "MatC"]),
            Menu::MatDim(_) => {
                return vec![
                    list(&["3×3", "3×2", "3×1", "2×3", "2×2", "2×1"]),
                    list(&["1×3", "1×2", "1×1"]),
                ]
            }
            Menu::Vector => list(&["Dim", "Data", "VctA", "VctB", "VctC", "VctAns", "Dot"]),
            Menu::VctPick(_) => list(&["VctA", "VctB", "VctC"]),
            Menu::VctDim(_) => list(&["3", "2"]),
            Menu::Fix | Menu::Sci | Menu::Norm | Menu::Contrast => vec![],
        }]
    }
    fn stat_items(&self, m: Menu) -> Vec<S> {
        use S::*;
        let two = self.env.stats.kind != Reg::OneVar;
        let (mut v, more): (Vec<S>, &[S]) = match m {
            Menu::StatSum => (vec![SumX2, SumX], &[SumY2, SumY, SumXY, SumX3, SumX2Y, SumX4]),
            Menu::StatVar => (vec![N, MeanX, PopX, SmpX], &[MeanY, PopY, SmpY]),
            _ => (vec![MinX, MaxX], &[MinY, MaxY]),
        };
        if two {
            v.extend(more);
        }
        v
    }

    fn menu_key(&mut self, m: Menu, page: usize, key: Key) {
        let pages = self.menu_items(m);
        self.screen = Screen::Menu(m, page);
        let digit = match key {
            Key::Down if page + 1 < pages.len() => {
                self.screen = Screen::Menu(m, page + 1);
                return;
            }
            Key::Up if page > 0 => {
                self.screen = Screen::Menu(m, page - 1);
                return;
            }
            Key::Left | Key::Right if m == Menu::Contrast => {
                let c = &mut self.setup.contrast;
                *c = if key == Key::Left { c.saturating_sub(1) } else { (*c + 1).min(9) };
                return;
            }
            Key::N(d) => d,
            _ => return,
        };
        match m {
            Menu::Fix => return self.set_digits(Digits::Fix(digit)),
            Menu::Sci => return self.set_digits(Digits::Sci(digit)),
            Menu::Norm => match digit {
                1 => return self.set_digits(Digits::Norm1),
                2 => return self.set_digits(Digits::Norm2),
                _ => return,
            },
            _ => {}
        }
        let n = digit as usize;
        if n == 0 || n > pages[page].len() {
            return;
        }
        self.pick_menu(m, page, n);
    }
    fn set_digits(&mut self, d: Digits) {
        self.setup.digits = d;
        self.leave_menu();
    }
    /// Back from a settings menu to a clean screen.
    fn leave_menu(&mut self) {
        self.sync();
        self.from_result = None;
        self.screen = Screen::Edit;
        self.cancel();
    }

    fn pick_menu(&mut self, m: Menu, page: usize, n: usize) {
        let sub = |s: &mut Calc, m| s.screen = Screen::Menu(m, 0);
        match m {
            Menu::Mode => self.set_mode(MODES[n - 1].0),
            Menu::Setup => {
                match (page, n) {
                    (0, 1) => self.setup.math = true,
                    (0, 2) => self.setup.math = false,
                    (0, 3) => self.setup.angle = Angle::Deg,
                    (0, 4) => self.setup.angle = Angle::Rad,
                    (0, 5) => self.setup.angle = Angle::Gra,
                    (0, 6) => return sub(self, Menu::Fix),
                    (0, 7) => return sub(self, Menu::Sci),
                    (0, 8) => return sub(self, Menu::Norm),
                    (1, 1) => self.setup.mixed = true,
                    (1, 2) => self.setup.mixed = false,
                    (1, 3) => return sub(self, Menu::CxForm),
                    (1, 4) => return sub(self, Menu::Freq),
                    (1, 5) => return sub(self, Menu::Disp),
                    _ => return sub(self, Menu::Contrast),
                }
                self.leave_menu();
            }
            Menu::CxForm => {
                self.setup.polar = n == 2;
                self.leave_menu();
            }
            Menu::Freq => {
                self.setup.freq = n == 1;
                self.leave_menu();
            }
            Menu::Disp => {
                self.setup.comma = n == 2;
                self.leave_menu();
            }
            Menu::Hyp => {
                let f = [F::Sinh, F::Cosh, F::Tanh, F::Asinh, F::Acosh, F::Atanh][n - 1];
                self.choose(T::Fn(f));
            }
            Menu::Drg => self.choose([T::DegU, T::RadU, T::GraU][n - 1]),
            Menu::Clr => {
                self.screen = Screen::Confirm([Clear::Setup, Clear::Memory, Clear::All][n - 1])
            }
            Menu::Cmplx => {
                self.choose([T::Fn(F::Arg), T::Fn(F::Conjg), T::ToPolar, T::ToRect][n - 1])
            }
            Menu::Base => {
                let first = [T::And, T::Or, T::Xor, T::Xnor, T::Fn(F::Not), T::Fn(F::Neg)];
                let second = [T::Base('d'), T::Base('h'), T::Base('b'), T::Base('o')];
                self.choose(if page == 0 { first[n - 1] } else { second[n - 1] });
            }
            Menu::StatType => {
                use Reg::*;
                let kind = [OneVar, Linear, Quad, Log, Exp, AbExp, Power, Inverse][n - 1];
                // Switching between one and two variables starts a new data set.
                if (kind == OneVar) != (self.env.stats.kind == OneVar) {
                    self.env.stats.rows.clear();
                }
                self.env.stats.kind = kind;
                self.from_result = None;
                self.ed = Editor::default();
                self.open_stat();
            }
            Menu::Stat => {
                let two = self.env.stats.kind != Reg::OneVar;
                match n {
                    2 => {
                        self.from_result = None;
                        self.ed = Editor::default();
                        self.open_stat();
                    }
                    1 => sub(self, Menu::StatType),
                    3 => sub(self, Menu::StatEdit),
                    4 => sub(self, Menu::StatSum),
                    5 => sub(self, Menu::StatVar),
                    6 => sub(self, Menu::StatMinMax),
                    _ => sub(self, if two { Menu::StatReg } else { Menu::StatDistr }),
                }
            }
            Menu::StatEdit => {
                if n == 2 {
                    self.env.stats.rows.clear();
                } else {
                    let zero = Num::int(0);
                    self.env.stats.rows.insert(0, [zero.clone(), zero, Num::int(1)]);
                }
                self.from_result = None;
                self.ed = Editor::default();
                self.open_stat();
            }
            Menu::StatSum | Menu::StatVar | Menu::StatMinMax => {
                let s = self.stat_items(m)[n - 1];
                self.choose(T::Stat(s));
            }
            Menu::StatDistr => {
                self.choose([T::Fn(F::ProbP), T::Fn(F::ProbQ), T::Fn(F::ProbR), T::Est(Est::T)][n - 1])
            }
            Menu::StatReg => {
                let quad = self.env.stats.kind == Reg::Quad;
                let t = if quad {
                    [
                        T::Stat(S::RegA),
                        T::Stat(S::RegB),
                        T::Stat(S::RegC),
                        T::Est(Est::X1),
                        T::Est(Est::X2),
                        T::Est(Est::Y),
                    ][n - 1]
                } else {
                    [
                        T::Stat(S::RegA),
                        T::Stat(S::RegB),
                        T::Stat(S::RegR),
                        T::Est(Est::X),
                        T::Est(Est::Y),
                    ][n - 1]
                };
                self.choose(t);
            }
            Menu::Eqn => self.open_eqn(n as u8),
            Menu::Matrix => match n {
                1 | 2 => sub(self, Menu::MatPick(n == 1)),
                7 => self.choose(T::Fn(F::Det)),
                8 => self.choose(T::Fn(F::Trn)),
                _ => self.choose(T::Mat(n as u8 - 3)),
            },
            Menu::MatPick(size) => {
                let i = n as u8 - 1;
                self.from_result = None;
                self.ed = Editor::default();
                if size || self.env.mats[i as usize].is_none() {
                    sub(self, Menu::MatDim(i));
                } else {
                    self.open_mat(i);
                }
            }
            Menu::MatDim(i) => {
                let k = page * 6 + n - 1;
                self.env.mats[i as usize] = Some(Mat::zero(3 - k / 3, 3 - k % 3));
                self.open_mat(i);
            }
            Menu::Vector => match n {
                1 | 2 => sub(self, Menu::VctPick(n == 1)),
                7 => self.choose(T::DotP),
                _ => self.choose(T::Vct(n as u8 - 3)),
            },
            Menu::VctPick(size) => {
                let i = n as u8 - 1;
                self.from_result = None;
                self.ed = Editor::default();
                if size || self.env.vcts[i as usize].is_none() {
                    sub(self, Menu::VctDim(i));
                } else {
                    self.open_vct(i);
                }
            }
            Menu::VctDim(i) => {
                self.env.vcts[i as usize] = Some(vec![Num::int(0); 4 - n]);
                self.open_vct(i);
            }
            Menu::Fix | Menu::Sci | Menu::Norm | Menu::Contrast => {}
        }
    }

    pub fn set_mode(&mut self, m: Mode) {
        self.mode = m;
        self.under = None;
        self.from_result = None;
        self.sync();
        self.screen = Screen::Edit;
        self.ed = Editor::default();
        self.suffix.clear();
        self.stmt = (0, 1);
        self.again = None;
        self.hist_pos = None;
        self.ins = false;
        (self.shift, self.alpha, self.sto, self.rcl) = (false, false, false, false);
        match m {
            Mode::Stat => self.screen = Screen::Menu(Menu::StatType, 0),
            Mode::Eqn => self.screen = Screen::Menu(Menu::Eqn, 0),
            Mode::Matrix => self.screen = Screen::Menu(Menu::MatPick(true), 0),
            Mode::Vector => self.screen = Screen::Menu(Menu::VctPick(true), 0),
            Mode::Base => self.radix = 10,
            _ => {}
        }
    }

    pub fn clear(&mut self, c: Clear) {
        if c != Clear::Memory {
            self.setup = DEFAULT;
        }
        if c != Clear::Setup {
            self.env.vars = vec![Num::int(0).into(); VARS.len()];
            self.env.ans = Num::int(0).into();
        }
        if c == Clear::All {
            self.env.mats = Default::default();
            self.env.vcts = Default::default();
            self.env.stats = Default::default();
            self.history.clear();
            self.range = [Num::int(1), Num::int(5), Num::int(1)];
        }
        if c == Clear::Memory {
            self.leave_menu();
            self.ed = Editor::default();
        } else {
            self.set_mode(Mode::Comp);
        }
    }

    fn pick_key(&mut self, conv: bool, first: Option<u8>, page: usize, key: Key) {
        let pages = if conv { 10 } else { 7 };
        self.screen = match key {
            Key::Up => Screen::Pick(conv, first, page.saturating_sub(1)),
            Key::Down => Screen::Pick(conv, first, (page + 1).min(pages - 1)),
            Key::Del => Screen::Pick(conv, None, page),
            Key::N(d) => match first {
                None if d <= 4 => Screen::Pick(conv, Some(d), page),
                Some(f) if (1..=40).contains(&(f * 10 + d)) => {
                    let code = f * 10 + d;
                    return self.choose(if conv { T::Conv(code) } else { T::Const(code) });
                }
                _ => Screen::Pick(conv, first, page),
            },
            _ => Screen::Pick(conv, first, page),
        };
    }

    // ------------------------------------------------- entry from the window

    /// Put a token into whatever is being edited.
    pub fn enter(&mut self, t: T) {
        self.sync();
        match &mut self.screen {
            Screen::Edit | Screen::Result(_) | Screen::Solved(..) => self.input(t),
            Screen::Ask(Ask { entry: e, .. }) | Screen::Range(_, e) => enter_cell(e, t),
            Screen::Grid(g) => enter_cell(&mut g.entry, t),
            _ => {}
        }
    }
    /// The same for a template, or its one-line form.
    pub fn enter_block(&mut self, k: K) {
        self.sync();
        if !self.setup.math {
            return self.enter(line_form(k));
        }
        match &mut self.screen {
            Screen::Edit | Screen::Result(_) | Screen::Solved(..) => self.block(k),
            Screen::Ask(Ask { entry: e, .. }) | Screen::Range(_, e) => put_block(e, k, false),
            Screen::Grid(g) => put_block(&mut g.entry, k, false),
            _ => {}
        }
    }
    /// The editor receiving input, if any.
    pub fn active(&mut self) -> Option<&mut Editor> {
        match &mut self.screen {
            Screen::Edit => Some(&mut self.ed),
            Screen::Ask(Ask { entry: e, .. }) | Screen::Range(_, e) => Some(e),
            Screen::Grid(g) => Some(&mut g.entry),
            _ => None,
        }
    }
    /// Take the square root of the operand before the cursor, as a simple calculator does.
    pub fn root_of_entry(&mut self) {
        self.sync();
        let on_result = !matches!(self.screen, Screen::Edit);
        if on_result {
            self.begin(true);
        }
        let inner = if on_result { std::mem::take(&mut self.ed).root } else { self.ed.take_before() };
        if inner.is_empty() {
            return self.block(K::Sqrt);
        }
        self.ed.insert_nodes(vec![Node::B(K::Sqrt, vec![inner])]);
    }
    /// Change the sign of the number before the cursor.
    pub fn negate(&mut self) {
        if matches!(self.screen, Screen::Result(_) | Screen::Solved(..)) {
            let ans = self.ans_token();
            self.begin(false);
            self.ed.insert(T::Neg);
            self.ed.insert(ans);
            return;
        }
        if let Some(e) = self.active() {
            e.toggle_sign();
        }
    }
    /// CE: remove the last operand, or everything on a result.
    pub fn clear_entry(&mut self) {
        match self.active() {
            Some(e) if !e.is_empty() => {
                if e.take_before().is_empty() {
                    e.delete();
                }
            }
            _ => self.press(Key::Ac),
        }
    }
    pub fn store_in(&mut self, c: char) {
        if matches!(self.screen, Screen::Edit | Screen::Result(_) | Screen::Solved(..)) {
            self.sync();
            self.store(c);
        }
    }
    /// Show a menu, leaving a data table first if one is open.
    pub fn open_menu(&mut self, m: Menu) {
        if !matches!(self.screen, Screen::Edit | Screen::Result(_)) {
            self.cancel();
            self.screen = Screen::Edit;
        }
        self.menu_over(m);
    }
    /// The integer on display in Programmer mode, computed live while typing.
    pub fn live_int(&self) -> i128 {
        match &self.screen {
            Screen::Result(Shown { out: Out::One(Val::C(c)), .. }) => c.re.v as i128,
            Screen::Edit => {
                let eval = |r: &[Node]| {
                    let s = parse(r, Some(self.radix)).ok()?;
                    eval::eval_int(&self.env, &s.ex).ok()
                };
                let r = &self.ed.root;
                eval(r)
                    .or_else(|| {
                        // Unfinished: show the number being typed.
                        let digit = |n: &Node| matches!(n, Node::T(T::Digit(_)));
                        let end = r.iter().rposition(digit)? + 1;
                        let start = r[..end].iter().rposition(|n| !digit(n)).map_or(0, |i| i + 1);
                        eval(&r[start..end])
                    })
                    .unwrap_or(0)
            }
            _ => 0,
        }
    }

    // ----------------------------------------------------------- clipboard

    pub fn copy_text(&self) -> Option<String> {
        let plain = |out| {
            let s = Shown { out, form: Form::Dec, mixed: false, polar: false, int: false };
            crate::view::plain(&s, self.radix, &self.setup)
        };
        match &self.screen {
            Screen::Result(s) => Some(crate::view::plain(s, self.radix, &self.setup)),
            Screen::Solved(_, x, _) => Some(plain(Out::One(x.clone().into()))),
            Screen::Roots { list, i, .. } => Some(plain(Out::One(Val::C(list[*i].1.clone())))),
            Screen::Grid(g) if g.entry.is_empty() => {
                let n = g.cells.get(g.r)?.get(g.c)?;
                Some(plain(Out::One(n.clone().into())))
            }
            Screen::Table { rows, r, c } => {
                let n = if *c == 0 { rows[*r].0.clone() } else { rows[*r].1.clone()? };
                Some(plain(Out::One(n.into())))
            }
            _ => None,
        }
    }
    /// Insert plain text such as `2*(3+4)^2`. Characters without a meaning are skipped.
    pub fn paste(&mut self, s: &str) {
        let hex = self.mode == Mode::Base && self.radix == 16;
        let chars: Vec<char> = s.trim().chars().take(150).collect();
        let mut nodes = pasted(&chars, self.setup.math && self.mode != Mode::Base, hex);
        if self.mode == Mode::Base {
            nodes.retain(|n| !matches!(n, Node::T(T::Dot | T::Exp | T::Pct | T::Fact | T::Comma | T::Pi)));
        }
        if nodes.is_empty() {
            return;
        }
        let ed = match &mut self.screen {
            Screen::Edit => &mut self.ed,
            Screen::Result(_) | Screen::Solved(..) => {
                self.begin(false);
                &mut self.ed
            }
            Screen::Ask(Ask { entry, .. }) | Screen::Range(_, entry) => entry,
            Screen::Grid(g) => &mut g.entry,
            _ => return,
        };
        ed.insert_nodes(nodes);
    }

    // --------------------------------------------------------- persistence

    /// Setup, variables and Ans as plain text.
    pub fn save(&self) -> String {
        let num = |n: &Num| match n.as_rat() {
            Some(r) => format!("{}/{}", r.n, r.d),
            None => format!("{:e}", n.v),
        };
        let s = &self.setup;
        let (dk, dn) = match s.digits {
            Digits::Norm1 => ("norm", 1),
            Digits::Norm2 => ("norm", 2),
            Digits::Fix(n) => ("fix", n),
            Digits::Sci(n) => ("sci", n),
        };
        let mut out = format!(
            "math {}\nangle {}\n{dk} {dn}\nmixed {}\npolar {}\nfreq {}\ncomma {}\ncontrast {}\n",
            s.math as u8,
            s.angle as u8,
            s.mixed as u8,
            s.polar as u8,
            s.freq as u8,
            s.comma as u8,
            s.contrast
        );
        let mut var = |name: &str, c: &Cx| {
            out += &format!("var {name} {} {}\n", num(&c.re), num(&c.im));
        };
        for (i, c) in VARS.chars().enumerate() {
            var(&c.to_string(), &self.env.vars[i]);
        }
        var("Ans", &self.env.ans);
        out
    }
    /// Restore `save` output; anything unreadable is skipped.
    pub fn load(&mut self, text: &str) {
        let num = |s: &str| -> Option<Num> {
            let n = match s.split_once('/') {
                Some((a, b)) => Num::rat(Rat::new(a.parse().ok()?, b.parse().ok()?)?),
                None => Num::f(s.parse().ok()?),
            };
            n.ck().ok()
        };
        for line in text.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            match w.as_slice() {
                ["var", name, re, im] => {
                    if let (Some(re), Some(im)) = (num(re), num(im)) {
                        let v = Cx::new(re, im);
                        if *name == "Ans" {
                            self.env.ans = v;
                        } else if let Some(c) = name.chars().next() {
                            self.env.set_var(c, v);
                        }
                    }
                }
                [k, v] => {
                    let Ok(n) = v.parse::<u8>() else { continue };
                    let s = &mut self.setup;
                    match *k {
                        "math" => s.math = n == 1,
                        "angle" => s.angle = [Angle::Deg, Angle::Rad, Angle::Gra][n.min(2) as usize],
                        "norm" => s.digits = if n == 2 { Digits::Norm2 } else { Digits::Norm1 },
                        "fix" => s.digits = Digits::Fix(n.min(9)),
                        "sci" => s.digits = Digits::Sci(n.min(9)),
                        "mixed" => s.mixed = n == 1,
                        "polar" => s.polar = n == 1,
                        "freq" => s.freq = n == 1,
                        "comma" => s.comma = n == 1,
                        "contrast" => s.contrast = n.min(9),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        self.sync();
    }
}

enum In {
    T(T),
    B(K),
}

fn enter_cell(e: &mut Editor, t: T) {
    if matches!(t, T::Eq | T::Colon) {
        return;
    }
    if continues(t) && e.is_empty() {
        e.insert(T::Ans);
    }
    e.insert(t);
}

fn line_form(k: K) -> T {
    T::Fn(match k {
        K::Frac | K::Mixed => return T::FracL,
        K::Pow => return T::PowL,
        K::Root => return T::RootL,
        K::Sqrt => F::Sqrt,
        K::Cbrt => F::Cbrt,
        K::Abs => F::Abs,
        K::LogB => F::Log,
        K::Int => F::Int,
        K::Diff => F::Diff,
        K::Sum => F::Sum,
        K::TenP => F::TenP,
        K::EP => F::EP,
    })
}

/// Rewrite the plain numbers of a row in another radix.
fn rebase(row: &[Node], from: u32, to: u32) -> Row {
    let mut out = Row::new();
    let mut i = 0;
    while i < row.len() {
        let start = i;
        while i < row.len() && matches!(row[i], Node::T(T::Digit(_))) {
            i += 1;
        }
        if i == start {
            out.push(row[i].clone());
            i += 1;
            continue;
        }
        let marked = start > 0 && matches!(row[start - 1], Node::T(T::Base(_)));
        let value = parse(&row[start..i], Some(from)).ok().and_then(|s| match s.ex {
            Ex::N(n) => n.as_int(),
            _ => None,
        });
        match value.and_then(|v| eval::format_int(v, to).ok()) {
            Some(s) if !marked => out.extend(s.chars().map(|c| {
                Node::T(c.to_digit(16).map_or(T::Neg, |d| T::Digit(d as u8)))
            })),
            _ => out.extend_from_slice(&row[start..i]),
        }
    }
    out
}

fn put_block(e: &mut Editor, k: K, ins: bool) {
    let first = if ins && k != K::Pow {
        e.take_after()
    } else if k == K::Frac {
        e.take_before()
    } else {
        vec![]
    };
    e.insert_block(k, first);
}

fn advance(g: &mut Grid, stat: bool, rows: usize, cols: usize) {
    if stat {
        g.r = (g.r + 1).min(rows - 1);
    } else if g.c + 1 < cols {
        g.c += 1;
    } else if g.r + 1 < rows {
        (g.r, g.c) = (g.r + 1, 0);
    }
}

/// Rows and columns of an equation's coefficient table.
pub fn eqn_size(kind: u8) -> (usize, usize) {
    match kind {
        1 => (2, 3),
        2 => (3, 4),
        3 => (1, 3),
        _ => (1, 4),
    }
}

/// The variable printed in red above a key.
pub fn var_key(k: Key) -> Option<char> {
    Some(match k {
        Key::Neg => 'A',
        Key::Dms => 'B',
        Key::Hyp => 'C',
        Key::Sin => 'D',
        Key::Cos => 'E',
        Key::Tan => 'F',
        Key::RP => 'X',
        Key::SD => 'Y',
        Key::MPlus => 'M',
        _ => return None,
    })
}

/// A simple fraction or multiple of pi equal to `v` within working precision.
fn recognise(v: f64) -> Option<Num> {
    let ratio = |v: f64| -> Option<Rat> {
        let (mut x, mut p, mut q) = (v.abs(), (1i128, 0i128), (0i128, 1i128));
        for _ in 0..24 {
            let a = x.floor();
            if a > 1e9 {
                return None;
            }
            p = (a as i128 * p.0 + p.1, p.0);
            q = (a as i128 * q.0 + q.1, q.0);
            if q.0 > 9999 || p.0 > 999_999 {
                return None;
            }
            if (p.0 as f64 / q.0 as f64 - v.abs()).abs() <= 1e-13 * v.abs() {
                return Rat::new(if v < 0.0 { -p.0 } else { p.0 }, q.0);
            }
            x = 1.0 / (x - a);
        }
        None
    };
    ratio(v)
        .map(Num::rat)
        .or_else(|| ratio(v / std::f64::consts::PI).map(|r| Num::ex(Exact::term(r, 1, 1))))
}

fn pasted(c: &[char], math: bool, hex: bool) -> Row {
    let mut out = Row::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        i += 1;
        let after_operand = matches!(
            out.last(),
            Some(Node::B(..) | Node::T(T::Digit(_) | T::RP | T::Fact | T::Pct | T::Pi | T::Var(_)))
        );
        let t = match ch {
            '0'..='9' => T::Digit(ch as u8 - b'0'),
            'a'..='f' | 'A'..='F' if hex => T::Digit(ch.to_digit(16).unwrap() as u8),
            '.' => T::Dot,
            'e' | 'E' if matches!(out.last(), Some(Node::T(T::Digit(_) | T::Dot))) => T::Exp,
            '+' => T::Add,
            '-' | '−' | '–' => {
                if after_operand || hex {
                    T::Sub
                } else {
                    T::Neg
                }
            }
            '*' | '×' | '·' => T::Mul,
            '/' | '÷' => T::Div,
            '(' => T::LP,
            ')' => T::RP,
            ',' | ';' => T::Comma,
            '!' => T::Fact,
            '%' => T::Pct,
            '²' => T::Sq,
            '³' => T::Cube,
            'π' => T::Pi,
            'x' | 'X' => T::Var('X'),
            'y' | 'Y' => T::Var('Y'),
            '^' => {
                // The exponent is a bracketed group or a signed number.
                let start = i;
                if c.get(i) == Some(&'(') {
                    let mut depth = 0;
                    while i < c.len() {
                        depth += (c[i] == '(') as i32 - (c[i] == ')') as i32;
                        i += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                } else {
                    i += c.get(i).is_some_and(|c| "+-−".contains(*c)) as usize;
                    while c.get(i).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                        i += 1;
                    }
                }
                let mut e = pasted(&c[start..i], math, hex);
                if math {
                    out.push(Node::B(K::Pow, vec![e]));
                } else {
                    out.push(Node::T(T::PowL));
                    out.append(&mut e);
                    out.push(Node::T(T::RP));
                }
                continue;
            }
            _ => continue,
        };
        out.push(Node::T(t));
    }
    out
}
