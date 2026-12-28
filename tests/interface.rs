//! Keyboard, clipboard and pointer handling.

use voidcalc::calc::*;
use voidcalc::keypad;
use voidcalc::ui::{Hit, Ui};
use voidcalc::{input, view};

fn typed(s: &str) -> Calc {
    let mut c = Calc::new();
    s.chars().for_each(|ch| {
        input::typed(&mut c, ch);
    });
    c
}

#[test]
fn typing() {
    for (s, want) in [
        ("2+3*4=", "14"),
        ("-5+3=", "-2"),
        ("2*-3=", "-6"),
        ("5-3=", "2"),
        ("1.5e-3*2=", "3e-3"),
        ("s30)=", "0.5"),
        ("5!=", "120"),
        ("50%=", "0.5"),
        ("p=", "3.141592654"),
    ] {
        assert_eq!(typed(s).copy_text().as_deref(), Some(want), "{s}");
    }
}

#[test]
fn pasting() {
    for math in [true, false] {
        for (s, want) in [
            ("2*(3+4)^2", "98"),
            ("2^3+1", "9"),
            ("2^(1+2)*2", "16"),
            ("2^-1", "0.5"),
            (" 1,234 ", ""),
            ("-7.5e2/3", "-250"),
            ("hello 6×7 =", "42"),
        ] {
            let mut c = Calc::new();
            c.setup.math = math;
            c.paste(s);
            c.press(Key::Eq);
            assert_eq!(c.copy_text().unwrap_or_default(), want, "{s}");
        }
    }
}

#[test]
fn every_key_can_be_clicked() {
    let ui = Ui::new();
    for (w, h) in [(400u32, 720u32), (1000, 1800), (1400, 700), (230, 414)] {
        let k = (w as f32 / 400.0).min(h as f32 / 720.0);
        let ox = ((w as f32 - 400.0 * k) / 2.0).round();
        let oy = ((h as f32 - 720.0 * k) / 2.0).round();
        for cap in keypad::caps() {
            let (x, y) = (cap.x + cap.w / 2.0, cap.y + cap.h / 2.0);
            assert_eq!(ui.hit(x * k + ox, y * k + oy, w, h), Hit::Key(cap.key), "{cap:?}");
        }
    }
}

#[test]
fn paints_at_any_size() {
    let mut c = typed("1f3");
    c.press(Key::Eq);
    let mut ui = Ui::new();
    for (w, h) in [(1, 1), (37, 900), (900, 37), (400, 720), (1300, 720)] {
        for open in [false, true] {
            ui.panel = open;
            ui.nav = open;
            assert!(ui.paint(&c, true, w, h).is_some());
            ui.hit(w as f32 / 2.0, h as f32 / 2.0, w, h);
        }
    }
}

#[test]
fn every_menu_and_mode_renders() {
    for mode in 1..=8 {
        for keys in ["", "1", "2", "11", "12"] {
            let mut c = Calc::new();
            c.press(Key::Mode);
            c.press(Key::N(mode));
            for d in keys.chars() {
                input::typed(&mut c, d);
            }
            view::render(&c, true);
            for d in 1..=9 {
                c.press(Key::Shift);
                c.press(Key::N(d));
                view::render(&c, true);
                c.press(Key::Down);
                view::render(&c, false);
                c.press(Key::Ac);
            }
        }
    }
}
