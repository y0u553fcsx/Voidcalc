//! End-to-end tests: every case presses keys and reads the display.

use voidcalc::calc::*;
use voidcalc::eval::{Out, Val};
use voidcalc::expr::{Node, T};
use voidcalc::num::*;
use voidcalc::view;

/// Keys by name; `s:` is SHIFT, `a:` is ALPHA. Digit runs may be written together.
fn keys(c: &mut Calc, seq: &str) {
    for w in seq.split_whitespace() {
        let w = if let Some(r) = w.strip_prefix("s:") {
            c.press(Key::Shift);
            r
        } else if let Some(r) = w.strip_prefix("a:") {
            c.press(Key::Alpha);
            r
        } else {
            w
        };
        let k = match w {
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "mode" => Key::Mode,
            "on" => Key::On,
            "calc" => Key::Calc,
            "int" => Key::Integ,
            "inv" => Key::Inv,
            "logb" => Key::LogB,
            "frac" => Key::Frac,
            "sqrt" => Key::Sqrt,
            "sq" => Key::Sq,
            "pow" => Key::Pow,
            "log" => Key::Log,
            "ln" => Key::Ln,
            "neg" => Key::Neg,
            "dms" => Key::Dms,
            "hyp" => Key::Hyp,
            "sin" => Key::Sin,
            "cos" => Key::Cos,
            "tan" => Key::Tan,
            "rcl" => Key::Rcl,
            "eng" => Key::Eng,
            "(" => Key::LP,
            ")" => Key::RP,
            "sd" => Key::SD,
            "m+" => Key::MPlus,
            "exp" => Key::Exp,
            "ans" => Key::Ans,
            "=" => Key::Eq,
            "+" => Key::Add,
            "-" => Key::Sub,
            "*" => Key::Mul,
            "/" => Key::Div,
            "del" => Key::Del,
            "ac" => Key::Ac,
            n => {
                for ch in n.chars() {
                    c.press(match ch {
                        '.' => Key::Dot,
                        d => Key::N(d.to_digit(10).unwrap_or_else(|| panic!("key {n}")) as u8),
                    });
                }
                continue;
            }
        };
        c.press(k);
    }
}

/// Put the calculator's display on a pixel buffer.
fn draw(c: &Calc) {
    use voidcalc::art::{rect, Art, Theme, Type};
    thread_local!(static TYPE: std::cell::RefCell<Type> = Type::new().into());
    TYPE.with_borrow_mut(|t| {
        let mut px = tiny_skia::Pixmap::new(320, 150).unwrap();
        let mut a = Art::new(&mut px, t, Theme::new(0, true, 0), 1.0);
        let r = rect(8.0, 4.0, 304.0, 142.0);
        voidcalc::display::draw(&mut a, c, r, true, voidcalc::app::Act::None, &mut vec![]);
    });
}

fn run(seq: &str) -> Calc {
    let mut c = Calc::new();
    keys(&mut c, seq);
    // Rendering must never panic, whatever the state.
    draw(&c);
    c
}

/// Exact text such as `(1+1√5)/2`, or the decimal shown.
fn show(n: &Num, form: Form, d: Digits) -> String {
    if form == Form::Exact {
        if let Some(e) = &n.e {
            if e.0.is_empty() {
                return "0".into();
            }
            let t: Vec<String> = e
                .0
                .iter()
                .map(|t| {
                    let mut s = if t.c.d == 1 { t.c.n.to_string() } else { format!("{}/{}", t.c.n, t.c.d) };
                    if t.r != 1 {
                        s += &format!("√{}", t.r);
                    }
                    if t.p == 1 {
                        s += "π";
                    }
                    s
                })
                .collect();
            return t.join(" ");
        }
    }
    match form {
        Form::Dms => return format_dms(n.v).unwrap(),
        Form::Eng(e) => {
            let x = format_eng(n.v, e, d);
            return format!("{}e{}", x.m, e);
        }
        _ => {}
    }
    let x = format_dec(n.v, d);
    match x.e {
        Some(e) => format!("{}e{e}", x.m),
        None => x.m,
    }
}

fn read(c: &Calc) -> String {
    let d = c.setup.digits;
    match &c.screen {
        Screen::Result(s) if s.int => view::plain(s, c.radix, &c.setup),
        Screen::Result(s) => match &s.out {
            Out::One(Val::C(z)) if z.is_real() => show(&z.re, s.form, d),
            Out::One(Val::C(z)) => format!("{} , {}i", show(&z.re, s.form, d), show(&z.im, s.form, d)),
            Out::One(Val::M(m)) => m
                .d
                .chunks(m.c)
                .map(|r| r.iter().map(|n| show(n, s.form, d)).collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("; "),
            Out::One(Val::V(v)) => v.iter().map(|n| show(n, s.form, d)).collect::<Vec<_>>().join(" "),
            Out::Two(l, a, m, b) => format!("{l}{} {m}{}", show(a, s.form, d), show(b, s.form, d)),
        },
        Screen::Solved(v, x, r) => format!("{v}={} L-R={}", show(x, Form::Dec, d), show(r, Form::Dec, d)),
        Screen::Error(e, _) => e.text().into(),
        Screen::Message(m) => m.to_string(),
        Screen::Roots { list, form, .. } => list
            .iter()
            .map(|(n, z)| {
                let re = show(&z.re, *form, d);
                if z.is_real() {
                    format!("{n}={re}")
                } else {
                    format!("{n}={re},{}i", show(&z.im, *form, d))
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        s => format!("{s:?}"),
    }
}

#[track_caller]
fn check(cases: &[(&str, &str)]) {
    let mut bad = String::new();
    for (seq, want) in cases {
        let got = read(&run(seq));
        if got != *want {
            bad += &format!("\n  {seq}\n    want {want}\n    got  {got}");
        }
    }
    assert!(bad.is_empty(), "{bad}");
}

const LINE: &str = "s:mode 2 ";

#[test]
fn arithmetic_and_precedence() {
    check(&[
        ("1 + 2 * 3 =", "7"),
        ("7 * 8 - 4 * 5 =", "36"),
        ("neg 2 sq =", "-4"),
        ("( neg 2 ) sq =", "4"),
        ("1 / 2 s:exp s:= ", "0.1591549431"),
        ("6 / 2 ( 1 + 2 ) =", "1"),
        ("2 pow 3 right pow 2 =", "64"),
        ("2 pow 3 pow 2 =", "512"),
        ("5 s:inv =", "120"),
        ("69 s:inv =", "1.711224524e98"),
        ("70 s:inv =", "Math ERROR"),
        ("150 * 20 s:( =", "30"),
        ("10 s:* 4 =", "5040"),
        ("10 s:/ 4 =", "210"),
        (".1 + .2 - .3 =", "0"),
        ("1 exp 99 * 10 =", "Math ERROR"),
        ("1.5 exp neg 3 s:=", "1.5e-3"),
        ("2 + =", "Syntax ERROR"),
        ("1 / 0 =", "Math ERROR"),
        ("0 pow 0 =", "Math ERROR"),
        ("( 1 + 2 ) ( 3 + 4 =", "21"),
        ("5 = + 3 =", "8"),
        ("5 = sq =", "25"),
        ("5 = 3 =", "3"),
        ("12345678901 * 1 =", "1.23456789e10"),
        ("2 s:pow 1024 =", "Syntax ERROR"),
        ("s:pow 10 right 1024 =", "2"),
        ("s:hyp 2 - 7 right =", "5"),
        ("neg 8 =  s:sqrt ans =", "-2"),
    ]);
}

#[test]
fn natural_display_exact_results() {
    check(&[
        ("frac 2 down 3 right + frac 1 down 2 =", "7/6"),
        ("2 frac 3 =", "2/3"),
        ("s:frac 3 right 1 right 4 right + s:frac 1 right 2 right 3 =", "59/12"),
        ("sqrt 2 right + sqrt 8 =", "3√2"),
        ("sqrt 12 =", "2√3"),
        ("1 / sqrt 2 =", "1/2√2"),
        ("sin 30 =", "1/2"),
        ("sin 15 =", "-1/4√2 1/4√6"),
        ("tan 15 =", "2 -1√3"),
        ("tan 90 =", "Math ERROR"),
        ("cos 90 =", "0"),
        ("sin 36000 =", "0"),
        ("s:sin .5 =", "30"),
        ("s:cos neg 1 =", "180"),
        ("s:mode 4 sin s:exp / 3 =", "1/2√3"),
        ("s:mode 4 s:tan 1 =", "1/4π"),
        ("s:mode 4 s:cos ( sqrt 2 right / 2 =", "1/4π"),
        ("s:exp + 2 s:exp =", "3π"),
        ("log 1000 =", "3"),
        ("logb 2 right 8 =", "3"),
        ("logb 4 right 8 =", "3/2"),
        ("ln a:exp =", "1"),
        ("s:ln 1 right s:= ", "2.718281828"),
        ("s:log 3 =", "1000"),
        ("8 pow frac 1 down 3 =", "2"),
        ("( neg 8 ) pow frac 1 down 3 =", "-2"),
        ("( 1 + sqrt 2 right ) sq =", "3 2√2"),
        ("1 / ( 1 + sqrt 2 right ) =", "-1 1√2"),
        (".5 =", "1/2"),
        ("1 / 3 = sd", "0.3333333333"),
        ("1 / 3 = sd sd", "1/3"),
        ("1 / 3 s:=", "0.3333333333"),
    ]);
}

#[test]
fn line_io() {
    let cases = [
        ("1 / 2 =", "0.5"),
        ("1 frac 2 + 1 frac 3 =", "5/6"),
        ("3 frac 1 frac 4 =", "13/4"),
        ("sqrt 2 =", "1.414213562"),
        ("2 pow 10 ) =", "1024"),
        ("logb 2 s:) 16 =", "4"),
        ("int a:) sq s:) 0 s:) 3 ) =", "9"),
        ("s:int a:) pow 3 ) s:) 2 ) =", "12"),
        ("s:logb a:) s:) 1 s:) 100 ) =", "5050"),
        ("3 s:pow 27 ) =", "3"),
        ("s:hyp neg 4 =", "4"),
    ];
    for (k, want) in cases {
        assert_eq!(read(&run(&format!("{LINE}{k}"))), want, "{k}");
    }
}

#[test]
fn calculus() {
    check(&[
        ("int a:) sq right 0 right 1 = ", "0.3333333333"),
        ("int a:) sq right 0 right 1 = sd", "1/3"),
        ("s:mode 4 int sin a:) ) right 0 right s:exp =", "2"),
        ("int 1 / sqrt a:) right right 0 right 1 =", "2"),
        ("int ln a:) ) right 0 right 1 =", "-1"),
        ("int s:ln neg a:) sq right right neg 5 right 5 =", "1.772453851"),
        ("int 1 / a:) right 1 right a:exp =", "1"),
        ("s:int a:) pow 3 right right 2 =", "12"),
        ("s:mode 4 s:int sin a:) ) right 0 =", "1"),
        ("s:int ln a:) ) right 2 =", "0.5"),
        ("s:int s:ln a:) right right 1 =", "2.718281828"),
        ("s:logb a:) sq right 1 right 10 =", "385"),
        ("s:logb 1 / a:) right 1 right 5 =", "137/60"),
        ("s:logb a:) right 5 right 1 =", "Argument ERROR"),
        ("int 1 / a:) right neg 1 right 1 =", "Math ERROR"),
    ]);
}

#[test]
fn angles_coordinates_and_sexagesimal() {
    check(&[
        ("2 dms 30 dms 30 dms =", "2°30'30\""),
        ("2 dms 20 dms 30 dms + 39 dms 30 dms = ", "41°50'30\""),
        ("2.255 = sd dms", "2°15'18\""),
        ("s:+ sqrt 2 right s:) sqrt 2 =", "r=2 θ=45"),
        ("s:- 2 s:) 30 =", "X=1√3 Y=1"),
        ("s:+ neg 1 s:) 0 =", "r=1 θ=180"),
        ("s:mode 4 180 s:ans 1 =", "1π"),
        ("50 s:ans 3 =", "45"),
        ("s:exp s:ans 2 =", "180"),
        ("1234 = eng", "1.234e3"),
        ("1234 = eng eng", "1234e0"),
        ("123 = s:eng", "0.123e3"),
        ("hyp 1 1 ) =", "1.175201194"),
        ("hyp 5 1 ) =", "0"),
        ("hyp 6 1 ) =", "Math ERROR"),
        ("hyp 4 1 ) =", "0.881373587"),
    ]);
}

#[test]
fn number_formats() {
    check(&[
        ("s:mode 6 3 1 / 7 s:=", "0.143"),
        ("s:mode 7 5 1 / 7 s:=", "1.4286e-1"),
        ("s:mode 6 2 1.005 s:=", "1.01"),
        ("s:mode 6 3 200 / 7 * 14 =", "400"),
        ("s:mode 6 3 s:0 200 / 7 ) * 14 s:=", "399.994"),
        ("1 / 200 s:=", "5e-3"),
        ("s:mode 8 2 1 / 200 s:=", "0.005"),
        ("9999999999 + 1 s:=", "1e10"),
        ("2 / 3 s:=", "0.6666666667"),
        ("s:mode 6 0 2.5 s:=", "3"),
        ("s:mode 6 2 .001 s:=", "0.00"),
    ]);
}

#[test]
fn memory_and_history() {
    check(&[
        ("3 + 5 s:rcl neg ac rcl neg =", "8"),
        ("7 s:rcl ) ac 2 a:) + 1 =", "15"),
        ("23 + 9 m+ 53 - 6 m+ 45 * 2 s:m+ 99 / 3 m+ rcl m+", "22"),
        ("1 + 1 = 2 + 2 = 3 + 3 = up up", "2"),
        ("1 + 1 = 2 + 2 = up down", "4"),
        ("4 * 3 + 2.5 = left del del 7.1 =", "391/10"),
        ("5 = s:rcl dms ac 1 =  rcl dms", "5"),
        ("4 + 4 = s:9 2 = rcl neg", "0"),
    ]);
    let c = run("9 + 9 = ac 1 + 1");
    assert_eq!(c.ed.root.len(), 3);
}

#[test]
fn calc_and_solve() {
    check(&[
        ("3 a:neg + a:dms calc 5 = 10 =", "25"),
        ("3 a:neg + a:dms calc 5 = 10 = = 7 = 20 =", "41"),
        ("a:sd a:calc a:) sq + 1 calc 3 =", "10"),
        ("a:) sq a:calc 2 s:calc 1 = ", "X=1.414213562 L-R=0"),
        ("a:) sq - 5 a:) + 6 s:calc 0 =", "X=2 L-R=0"),
        ("a:) sq + 1 s:calc 1 =", "Can't Solve"),
        ("a:) pow 3 right - 27 s:calc 1 =", "X=3 L-R=0"),
        ("a:) sq s:calc 1 =", "X=0 L-R=0"),
        ("a:sd a:calc a:neg a:) sq + a:dms s:calc 4 = 1 = 0 = 1 =", "X=2 L-R=0"),
        ("ln a:) ) a:calc 2 s:calc 1 =", "X=7.389056099 L-R=0"),
        ("5 + 3 s:calc", "Variable ERROR"),
        ("a:neg + a:dms a:int a:neg - a:dms calc 5 = 3 =", "8"),
    ]);
    let c = run("s:mode 4 cos a:) ) a:calc a:) s:calc 1 =");
    match &c.screen {
        Screen::Solved('X', x, _) => assert!((x.v - 0.7390851332151607).abs() < 1e-13, "{x:?}"),
        s => panic!("{s:?}"),
    }
}

#[test]
fn multi_statement() {
    check(&[
        ("3 + 3 a:int 3 * 3 =", "6"),
        ("3 + 3 a:int 3 * 3 = =", "9"),
        ("3 + 3 a:int ans * 3 = =", "18"),
    ]);
}

#[test]
fn complex_numbers() {
    let m = "mode 2 ";
    let cases = [
        ("( 1 + 3 eng ) / ( 2 eng ) =", "3/2 , -1/2i"),
        ("( 2 + 6 eng ) / ( 2 eng ) =", "3 , -1i"),
        ("2 s:neg 45 =", "1√2 , 1√2i"),
        ("( 1 + eng ) pow 4 right =", "-4"),
        ("( 1 - eng ) inv =", "1/2 , 1/2i"),
        ("s:2 2 2 + 3 eng ) =", "2 , -3i"),
        ("s:2 1 1 + eng ) =", "45"),
        ("s:hyp 3 + 4 eng =", "5"),
        ("sqrt neg 4 =", "0 , 2i"),
        ("sqrt 3 + 4 eng =", "2 , 1i"),
        ("eng sq =", "-1"),
    ];
    for (k, want) in cases {
        assert_eq!(read(&run(&format!("{m}{k}"))), want, "{k}");
    }
}

#[test]
fn base_n() {
    let m = "mode 4 ";
    let cases = [
        ("log 11 + 1 =", "100"),
        ("pow 1 sin + 1 =", "1E"),
        ("10 = pow", "A"),
        ("10 = log", "1010"),
        ("10 = ln", "12"),
        ("log 1010 s:3 1 1100 =", "1000"),
        ("log 1010 s:3 2 1100 =", "1110"),
        ("log 1010 s:3 3 1100 =", "110"),
        ("log 1111 s:3 4 101 =", "11111111111111111111111111110101"),
        ("log s:3 5 1010 ) =", "11111111111111111111111111110101"),
        ("pow s:3 6 1 ) =", "FFFFFFFF"),
        ("pow tan tan tan tan tan tan tan tan = sq", "-1"),
        ("7 / 2 =", "3"),
        ("2147483647 + 1 =", "Math ERROR"),
        ("neg 2147483648 =", "-2147483648"),
        ("s:3 down 2 10 + 1 =", "17"),
        ("log 2", "Edit"),
        ("5 / 0 =", "Math ERROR"),
    ];
    for (k, want) in cases {
        assert_eq!(read(&run(&format!("{m}{k}"))), want, "{k}");
    }
}

#[test]
fn equations() {
    check(&[
        ("mode 5 1 1 = 2 = 3 = 2 = 3 = 4 = =", "X=-1 Y=2"),
        ("mode 5 1 1 = 2 = 3 = 2 = 4 = 6 = =", "Infinite Sol"),
        ("mode 5 1 1 = 2 = 3 = 2 = 4 = 7 = =", "No-Solution"),
        (
            "mode 5 2 1 = neg 1 = 1 = 2 = 1 = 1 = neg 1 = 0 = neg 1 = 1 = 1 = 4 = =",
            "X=1 Y=2 Z=3",
        ),
        ("mode 5 3 1 = 2 = neg 2 = =", "X_{1}=-1 1√3 X_{2}=-1 -1√3"),
        ("mode 5 3 1 = neg 2 sqrt 2 right = 2 = =", "X=1√2"),
        ("mode 5 3 1 = 0 = 4 = =", "X_{1}=0,2i X_{2}=0,-2i"),
        ("mode 5 3 0 = 1 = 4 = =", "Math ERROR"),
        ("mode 5 4 1 = neg 2 = neg 1 = 2 = =", "X_{1}=2 X_{2}=1 X_{3}=-1"),
        ("mode 5 4 1 = 0 = 0 = neg 1 = =", "X_{1}=1 X_{2}=-1/2,1/2√3i X_{3}=-1/2,-1/2√3i"),
        ("mode 5 4 1 = neg 3 = 3 = neg 1 = =", "X=1"),
        ("mode 5 4 2 = neg 3 = neg 3 = 2 = =", "X_{1}=2 X_{2}=1/2 X_{3}=-1"),
    ]);
}

#[test]
fn matrices_and_vectors() {
    let a = "mode 6 1 5 2 = 1 = 1 = 1 = ac s:4 1 2 5 2 = neg 1 = neg 1 = 2 = ac ";
    let cases = [
        ("s:4 3 * s:4 4 =", "3 0; 1 1"),
        ("s:4 3 + s:4 4 =", "4 0; 0 3"),
        ("s:4 7 s:4 3 ) =", "1"),
        ("s:4 8 s:4 4 ) =", "2 -1; -1 2"),
        ("s:4 3 inv =", "1 -1; -1 2"),
        ("s:4 3 sq =", "5 3; 3 2"),
        ("s:4 3 s:sq =", "13 8; 8 5"),
        ("2 s:4 3 =", "4 2; 2 2"),
        ("s:4 3 = * 2 =", "4 2; 2 2"),
        ("s:4 3 + s:4 5 =", "Dimension ERROR"),
        ("s:4 4 inv =", "2/3 1/3; 1/3 2/3"),
        ("s:hyp s:4 4 =", "2 1; 1 2"),
    ];
    for (k, want) in cases {
        assert_eq!(read(&run(&format!("{a}{k}"))), want, "{k}");
    }
    let v = "mode 8 1 1 1 = 2 = 3 = ac s:5 1 2 1 4 = 5 = 6 = ac s:5 1 3 2 3 = 4 = ac ";
    let cases = [
        ("s:5 3 s:5 7 s:5 4 =", "32"),
        ("s:5 3 * s:5 4 =", "-3 6 -3"),
        ("s:5 3 + s:5 4 =", "5 7 9"),
        ("s:hyp s:5 5 =", "5"),
        ("s:5 3 + s:5 5 =", "Dimension ERROR"),
        ("3 s:5 3 =", "3 6 9"),
    ];
    for (k, want) in cases {
        assert_eq!(read(&run(&format!("{v}{k}"))), want, "{k}");
    }
}

#[test]
fn statistics() {
    let one = "mode 3 1 55 = 57 = 59 = 61 = 63 = 65 = 67 = 69 = ac ";
    let two = "mode 3 2 1 = 2 = 3 = 4 = up up up up right 2 = 4 = 5 = 4 = ac ";
    let quad = "mode 3 3 1 = 2 = 3 = 4 = up up up up right 3 = 7 = 13 = 21 = ac ";
    let cases = [
        (one, "s:1 5 1 =", "8"),
        (one, "s:1 5 2 =", "62"),
        (one, "s:1 5 3 =", "4.582575695"),
        (one, "s:1 5 4 =", "4.898979486"),
        (one, "s:1 4 1 =", "30920"),
        (one, "s:1 4 2 =", "496"),
        (one, "s:1 6 1 =", "55"),
        (one, "s:1 6 2 =", "69"),
        (one, "s:1 7 1 1.96 ) =", "0.9750021049"),
        (one, "s:1 7 3 0 ) =", "0.5"),
        (one, "s:1 7 2 1 ) =", "0.3413447461"),
        (one, "62 s:1 7 4 =", "0"),
        (two, "s:1 7 1 =", "2"),
        (two, "s:1 7 2 =", "0.7"),
        (two, "s:1 7 3 =", "0.7181848465"),
        (two, "10 s:1 7 5 =", "9"),
        (two, "9 s:1 7 4 =", "10"),
        (two, "s:1 4 5 =", "41"),
        (quad, "s:1 7 1 =", "1"),
        (quad, "s:1 7 2 =", "1"),
        (quad, "s:1 7 3 =", "1"),
        (quad, "5 s:1 7 6 =", "31"),
        (quad, "31 s:1 7 4 =", "5"),
        (quad, "31 s:1 7 5 =", "-6"),
    ];
    for (setup, k, want) in cases {
        assert_eq!(read(&run(&format!("{setup}{k}"))), want, "{k}");
    }
    // Frequencies weight the data.
    let f = run("s:mode down 4 1 mode 3 1 1 = 2 = up up right 3 = 1 = ac s:1 5 2 =");
    assert_eq!(read(&f), "1.25");
    // y = 2 e^(0.5 x), y = 3 x^2, y = 2 * 3^x, y = 1 + 2/x, y = 1 + 2 ln x
    let e = "up up up right ";
    let fits = [
        ("5", "2 s:ln .5 right = 2 s:ln 1 right = 2 s:ln 1.5 right =", "2", "0.5"),
        ("7", "3 = 12 = 27 =", "3", "2"),
        ("6", "6 = 18 = 54 =", "2", "3"),
        ("8", "3 = 2 = 5 / 3 =", "1", "2"),
        ("4", "1 = 1 + 2 ln 2 ) = 1 + 2 ln 3 ) =", "1", "2"),
    ];
    for (kind, ys, a, b) in fits {
        for (n, want) in [("1", a), ("2", b), ("3", "1")] {
            let k = format!("mode 3 {kind} 1 = 2 = 3 = {e}{ys} ac s:1 7 {n} =");
            assert_eq!(read(&run(&k)), want, "{k}");
        }
    }
}

#[test]
fn tables() {
    let c = run("mode 7 a:) sq + frac 1 down 2 = 1 = 5 = 1 =");
    let Screen::Table { rows, .. } = &c.screen else { panic!("{:?}", c.screen) };
    let y: Vec<f64> = rows.iter().map(|r| r.1.as_ref().unwrap().v).collect();
    assert_eq!(y, [1.5, 4.5, 9.5, 16.5, 25.5]);
    let c = run("mode 7 1 / a:) = neg 1 = 1 = 1 =");
    let Screen::Table { rows, .. } = &c.screen else { panic!() };
    assert!(rows[1].1.is_none());
    assert_eq!(read(&run("mode 7 a:) = 1 = 100 = 1 =")), "Insufficient MEM");
    assert_eq!(read(&run("mode 7 a:) = 1 = 5 = 0 =")), "Math ERROR");
}

#[test]
fn constants_and_conversions() {
    check(&[
        ("s:7 28 =", "299792458"),
        ("s:7 06 =", "6.62607015e-34"),
        ("5 s:8 01 s:=", "12.7"),
        ("100 s:8 38 =", "212"),
        ("neg 40 s:8 37 =", "-40"),
        ("100 s:8 19 = sd", "27.77777778"),
        ("5 = s:8 01 = sd", "12.7"),
    ]);
}

#[test]
fn editing() {
    // DEL steps into templates and dissolves them without losing input.
    let c = run("frac 1 down 2 right del del del");
    assert_eq!(c.ed.root, vec![Node::T(T::Digit(1))]);
    check(&[
        ("12 left s:del sqrt = ", "1√2"),
        ("1 + 2 left left left 5 =", "53"),
        ("369 * 13 = left del 2 =", "4428"),
        ("5 / 0 = left left del 1 =", "510"),
    ]);
}

#[test]
fn state_survives_a_restart() {
    let mut a = run("s:mode 4 s:mode 6 3 2.5 s:rcl neg 1 / 3 s:rcl ) ");
    a.setup.comma = true;
    let mut b = Calc::new();
    b.load(&a.save());
    assert_eq!(b.setup, a.setup);
    assert_eq!(b.env.vars, a.env.vars);
    b.load("garbage\nvar\nfix 300\nvar A x y\nangle 77\n\u{0}");
}

/// Random key mashing must not panic, hang or corrupt the display.
#[test]
fn survives_random_keys() {
    let all = [
        Key::Shift, Key::Alpha, Key::Left, Key::Right, Key::Up, Key::Down, Key::Mode, Key::On,
        Key::Calc, Key::Integ, Key::Inv, Key::LogB, Key::Frac, Key::Sqrt, Key::Sq, Key::Pow,
        Key::Log, Key::Ln, Key::Neg, Key::Dms, Key::Hyp, Key::Sin, Key::Cos, Key::Tan, Key::Rcl,
        Key::Eng, Key::LP, Key::RP, Key::SD, Key::MPlus, Key::Dot, Key::Exp, Key::Ans, Key::Eq,
        Key::Add, Key::Sub, Key::Mul, Key::Div, Key::Del, Key::Ac,
    ];
    let mashers: Vec<_> = (0..8u64)
        .map(|t| {
            std::thread::spawn(move || {
                let mut s = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(t + 1);
                let mut rnd = move |n: usize| {
                    s ^= s << 13;
                    s ^= s >> 7;
                    s ^= s << 17;
                    (s >> 11) as usize % n
                };
                let mut c = Calc::new();
                let start = std::time::Instant::now();
                let mut n = 0;
                while start.elapsed().as_secs() < 8 {
                    let i = rnd(all.len() + 24);
                    let k = if i < all.len() { all[i] } else { Key::N((i % 10) as u8) };
                    let before = c.ed.root.clone();
                    let one = std::time::Instant::now();
                    c.press(k);
                    let took = one.elapsed().as_secs();
                    assert!(took < 6, "{k:?} took {took}s on {before:?}");
                    draw(&c);
                    n += 1;
                }
                assert!(n > 1000);
            })
        })
        .collect();
    for m in mashers {
        m.join().unwrap();
    }
}
