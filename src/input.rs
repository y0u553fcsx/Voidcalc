//! Computer keyboard to calculator keys.

use crate::calc::{Calc, Key, Mode, Screen};

/// Press `key` with the given modifier, ignoring a pending one.
fn with(c: &mut Calc, shift: bool, alpha: bool, key: Key) -> Key {
    c.shift = shift;
    c.alpha = alpha;
    c.press(key);
    key
}

/// Handle a typed character. Returns the key to flash on the face.
pub fn typed(c: &mut Calc, ch: char) -> Option<Key> {
    if matches!(c.screen, Screen::Off) {
        c.press(Key::On);
        return Some(Key::On);
    }
    let hex = c.mode == Mode::Base && c.radix == 16;
    if hex {
        if let Some(d) = ch.to_digit(16).filter(|d| *d >= 10) {
            let k = [Key::Neg, Key::Dms, Key::Hyp, Key::Sin, Key::Cos, Key::Tan][d as usize - 10];
            return Some(with(c, false, false, k));
        }
    }
    // These keep a SHIFT or ALPHA that was pressed first.
    let plain = match ch {
        '0'..='9' => Some(Key::N(ch as u8 - b'0')),
        '.' => Some(Key::Dot),
        '+' => Some(Key::Add),
        '*' | '×' => Some(Key::Mul),
        '/' | '÷' => Some(Key::Div),
        '(' => Some(Key::LP),
        ')' => Some(Key::RP),
        '=' => Some(Key::Eq),
        _ => None,
    };
    if let Some(k) = plain {
        c.press(k);
        return Some(k);
    }
    if ch == '-' {
        if c.shift || c.alpha {
            c.press(Key::Sub);
        } else {
            c.type_minus();
        }
        return Some(Key::Sub);
    }
    // Calculators with a decimal comma get one from the comma key.
    if ch == ',' && c.setup.comma {
        return Some(with(c, false, false, Key::Dot));
    }
    let (s, a, k) = match ch {
        '^' => (false, false, Key::Pow),
        '%' => (true, false, Key::LP),
        '!' => (true, false, Key::Inv),
        ',' | ';' => (true, false, Key::RP),
        ':' => (false, true, Key::Integ),
        '\'' | '°' => (false, false, Key::Dms),
        's' => (false, false, Key::Sin),
        'c' => (false, false, Key::Cos),
        't' => (false, false, Key::Tan),
        'h' => (false, false, Key::Hyp),
        'l' => (false, false, Key::Log),
        'n' => (false, false, Key::Ln),
        'r' => (false, false, Key::Sqrt),
        'q' => (false, false, Key::Sq),
        'f' => (false, false, Key::Frac),
        'e' => (false, false, Key::Exp),
        'p' => (true, false, Key::Exp),
        'g' | 'i' => (false, false, Key::Eng),
        'a' => (false, false, Key::Ans),
        'x' | 'X' => (false, true, Key::RP),
        'y' | 'Y' => (false, true, Key::SD),
        'm' | 'M' => (false, true, Key::MPlus),
        'A' => (false, true, Key::Neg),
        'B' => (false, true, Key::Dms),
        'C' => (false, true, Key::Hyp),
        'D' => (false, true, Key::Sin),
        'E' => (false, true, Key::Cos),
        'F' => (false, true, Key::Tan),
        _ => return None,
    };
    Some(with(c, s, a, k))
}
