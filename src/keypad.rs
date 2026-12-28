//! Where every key sits on the face and what is printed on and above it.
//! Units are design pixels on a 400 x 720 face.

use crate::calc::Key;

pub const FACE_W: f32 = 400.0;
pub const FACE_H: f32 = 720.0;
/// Height of the strip with the menu, history and pin buttons.
pub const BAR_H: f32 = 36.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Shift,
    Alpha,
    Round,
    Function,
    Number,
    Accent,
}

#[derive(Clone, Copy, Debug)]
pub struct Cap {
    pub key: Key,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub look: Look,
    pub label: &'static str,
    pub shift: &'static str,
    pub alpha: &'static str,
    /// Green BASE-N legend.
    pub base: &'static str,
}

pub const PAD_X: f32 = 200.0;
pub const PAD_Y: f32 = 314.0;
pub const PAD_R: f32 = 39.0;

const LEFT: f32 = 18.0;
const WIDE: f32 = FACE_W - 2.0 * LEFT;

pub fn caps() -> Vec<Cap> {
    use Key::*;
    let mut v = vec![];
    let mut add = |col: f32, y: f32, key, look, label, shift, alpha, base| {
        let (w, h) = (51.0, 27.0);
        let x = LEFT + col * (WIDE - w) / 5.0;
        v.push(Cap { key, x, y, w, h, look, label, shift, alpha, base });
    };
    let f = Look::Function;
    let y = 283.0;
    add(0.0, y, Shift, Look::Shift, "SHIFT", "", "", "");
    add(1.0, y, Alpha, Look::Alpha, "ALPHA", "", "", "");
    add(4.0, y, Mode, Look::Round, "MODE", "SETUP", "", "");
    add(5.0, y, On, Look::Round, "ON", "", "", "");
    let y = 328.0;
    add(0.0, y, Calc, f, "CALC", "SOLVE", "=", "");
    add(1.0, y, Integ, f, "∫[]", "d/dx", ":", "");
    add(4.0, y, Inv, f, "x^{-1}", "x!", "", "");
    add(5.0, y, LogB, f, "log_{[]}[]", "∑", "", "");
    let y = 373.0;
    add(0.0, y, Frac, f, "@", "[]@", "", "");
    add(1.0, y, Sqrt, f, "~", "^{3}~", "", "");
    add(2.0, y, Sq, f, "x^{2}", "x^{3}", "", "DEC");
    add(3.0, y, Pow, f, "x^{[]}", "^{[]}~", "", "HEX");
    add(4.0, y, Log, f, "log", "10^{[]}", "", "BIN");
    add(5.0, y, Ln, f, "ln", "e^{[]}", "", "OCT");
    let y = 418.0;
    add(0.0, y, Neg, f, "(−)", "<", "A", "");
    add(1.0, y, Dms, f, "° ′ ″", "", "B", "");
    add(2.0, y, Hyp, f, "hyp", "Abs", "C", "");
    add(3.0, y, Sin, f, "sin", "sin^{-1}", "D", "");
    add(4.0, y, Cos, f, "cos", "cos^{-1}", "E", "");
    add(5.0, y, Tan, f, "tan", "tan^{-1}", "F", "");
    let y = 463.0;
    add(0.0, y, Rcl, f, "RCL", "STO", "", "");
    add(1.0, y, Eng, f, "ENG", "{", "i", "");
    add(2.0, y, LP, f, "(", "%", "", "");
    add(3.0, y, RP, f, ")", ",", "X", "");
    add(4.0, y, SD, f, "S}D", "[]@}@", "Y", "");
    add(5.0, y, MPlus, f, "M+", "M−", "M", "");

    let mut add = |col: f32, line: f32, key, look, label, shift, alpha| {
        let (w, h) = (63.0, 35.0);
        let x = LEFT + col * (WIDE - w) / 4.0;
        let y = 513.0 + 51.0 * line;
        v.push(Cap { key, x, y, w, h, look, label, shift, alpha, base: "" });
    };
    let n = Look::Number;
    add(0.0, 0.0, N(7), n, "7", "CONST", "");
    add(1.0, 0.0, N(8), n, "8", "CONV", "");
    add(2.0, 0.0, N(9), n, "9", "CLR", "");
    add(3.0, 0.0, Del, Look::Accent, "DEL", "INS", "");
    add(4.0, 0.0, Ac, Look::Accent, "AC", "OFF", "");
    add(0.0, 1.0, N(4), n, "4", "MATRIX", "");
    add(1.0, 1.0, N(5), n, "5", "VECTOR", "");
    add(2.0, 1.0, N(6), n, "6", "", "");
    add(3.0, 1.0, Mul, n, "×", "nPr", "");
    add(4.0, 1.0, Div, n, "÷", "nCr", "");
    add(0.0, 2.0, N(1), n, "1", "STAT", "");
    add(1.0, 2.0, N(2), n, "2", "CMPLX", "");
    add(2.0, 2.0, N(3), n, "3", "BASE", "");
    add(3.0, 2.0, Add, n, "+", "Pol", "");
    add(4.0, 2.0, Sub, n, "−", "Rec", "");
    add(0.0, 3.0, N(0), n, "0", "Rnd", "");
    add(1.0, 3.0, Dot, n, ".", "Ran#", "");
    add(2.0, 3.0, Exp, n, "×10^{x}", "π", "e");
    add(3.0, 3.0, Ans, n, "Ans", "DRG>", "");
    add(4.0, 3.0, Eq, n, "=", "", "");
    v
}

/// The key at a point of the face.
pub fn hit(x: f32, y: f32) -> Option<Key> {
    let (dx, dy) = (x - PAD_X, y - PAD_Y);
    let d = dx.hypot(dy);
    if d <= PAD_R {
        if d < 9.0 {
            return None;
        }
        return Some(if dx.abs() > dy.abs() {
            if dx < 0.0 {
                Key::Left
            } else {
                Key::Right
            }
        } else if dy < 0.0 {
            Key::Up
        } else {
            Key::Down
        });
    }
    // A little slack makes the small keys easier to hit.
    let near = |c: &Cap| x >= c.x - 2.0 && x < c.x + c.w + 2.0 && y >= c.y - 2.0 && y < c.y + c.h + 3.0;
    caps().iter().find(|c| near(c)).map(|c| c.key)
}
