//! Keyboard, clipboard, pages and pointer handling.

use voidcalc::calc::*;
use voidcalc::app::*;
use voidcalc::convert::{self, Rates, CATEGORIES};
use voidcalc::date::{self, Date};
use voidcalc::expr::{F, K, T};
use voidcalc::input;
use voidcalc::update::{self, Update, VERSION};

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

fn on(p: Page) -> App {
    let mut a = App::new();
    a.go(p);
    a
}
/// Type into a page; `=` is Enter and `>` the right arrow.
fn keys(a: &mut App, s: &str) {
    for c in s.chars() {
        match c {
            '=' => a.nav(Nav::Enter, false),
            '>' => a.nav(Nav::Right, false),
            c => a.typed(c),
        }
    }
}
fn result(a: &App) -> String {
    a.copy_text().unwrap_or_else(|| format!("{:?}", a.calc.screen))
}
fn all_pages() -> Vec<Page> {
    let units = (0..CATEGORIES.len()).map(Page::Convert);
    PAGES.iter().map(|p| p.0).chain(units).chain([Page::Settings]).collect()
}
fn rates() -> Rates {
    Rates::parse(
        r#"{"result":"success","time_last_update_unix":1798416151,
        "time_last_update_utc":"Mon, 28 Dec 2026 00:02:31 +0000",
        "rates":{"USD":1,"EUR":0.8,"EGP":50}}"#,
    )
    .unwrap()
}

#[test]
fn simple_calculator() {
    for (s, want) in [
        ("2+3*4=", "14"),
        ("1/3=", "0.3333333333"),
        ("100+10%=", "110"),
        ("200-25%=", "150"),
        ("50*10%=", "5"),
        ("100+10%*2=", "100.2"),
        ("5+*3=", "15"),
        ("5*-3=", "-15"),
        ("-5+3=", "-2"),
        ("r9+16=", "19"),
        ("9r+1=", "4"),
        ("5=+2=", "7"),
        ("0.1+0.2=", "0.3"),
        ("8q=", "64"),
    ] {
        let mut a = on(Page::Standard);
        keys(&mut a, s);
        assert_eq!(result(&a), want, "{s}");
    }
    // By mouse: after C the calculation starts from zero, not from the last answer.
    let mut a = on(Page::Standard);
    keys(&mut a, "7=");
    for act in [Act::Key(Key::Ac), Act::T(T::Add), Act::T(T::Digit(5)), Act::Key(Key::Eq)] {
        a.click(act);
    }
    assert_eq!(result(&a), "5");
    for act in [Act::T(T::Digit(9)), Act::Root, Act::Negate, Act::Key(Key::Eq)] {
        a.click(act);
    }
    assert_eq!(result(&a), "-3");
    keys(&mut a, "16=");
    a.click(Act::Root);
    a.click(Act::Key(Key::Eq));
    assert_eq!(result(&a), "4");
    keys(&mut a, "12+34");
    a.click(Act::ClearEntry);
    keys(&mut a, "5=");
    assert_eq!(result(&a), "17");
}

#[test]
fn simple_to_scientific_and_back() {
    let mut a = on(Page::Standard);
    keys(&mut a, "1/3");
    a.go(Page::Scientific);
    keys(&mut a, "=");
    let Screen::Result(r) = &a.calc.screen else { panic!() };
    assert_eq!(r.form, Form::Exact);
    a.go(Page::Standard);
    keys(&mut a, "*3=");
    assert_eq!(result(&a), "1");
    // Looking at another page does not disturb the calculation.
    keys(&mut a, "5+6");
    a.go(Page::Settings);
    a.go(Page::Convert(2));
    a.go(Page::Standard);
    keys(&mut a, "=");
    assert_eq!(result(&a), "11");
}

#[test]
fn scientific_keys() {
    let n = |d| Act::T(T::Digit(d));
    let eq = Act::Key(Key::Eq);
    for (acts, want) in [
        (vec![n(1), n(7), Act::T(T::Mod), n(5), eq], "2"),
        (vec![n(5), Act::T(T::Fact), eq], "120"),
        (vec![n(2), Act::B(K::Pow), n(8), eq], "256"),
        (vec![Act::TwoPow, n(5), eq], "32"),
        (vec![Act::B(K::TenP), n(3), eq], "1000"),
        (vec![n(3), Act::T(T::Exp), n(2), eq], "300"),
        (vec![Act::B(K::Abs), Act::T(T::Sub), n(4), eq], "4"),
        (vec![n(4), Act::Negate, eq, Act::T(T::Sq), eq], "16"),
        (vec![Act::T(T::Fn(F::Sin)), n(3), n(0), Act::T(T::RP), eq], "0.5"),
        (vec![Act::CycleAngle, Act::T(T::Fn(F::Cos)), Act::T(T::Pi), Act::T(T::RP), eq], "-1"),
        (vec![Act::SciNotation, n(1), n(2), n(3), n(4), eq], "1.234e3"),
        (vec![Act::T(T::Const(28)), eq], "299792458"),
        (vec![n(1), n(0), Act::T(T::Conv(1)), eq], "25.4"),
    ] {
        let mut a = on(Page::Scientific);
        acts.iter().for_each(|x| a.click(*x));
        assert_eq!(result(&a), want, "{acts:?}");
    }
}

#[test]
fn errors_do_not_trap() {
    let mut a = on(Page::Scientific);
    keys(&mut a, "1/0=7=");
    assert_eq!(result(&a), "7");
    keys(&mut a, "2+=");
    assert!(matches!(a.calc.screen, Screen::Error(..)));
    keys(&mut a, "5=");
    assert_eq!(result(&a), "7");
    keys(&mut a, "4+=");
    a.click(Act::Key(Key::Del));
    keys(&mut a, "=");
    assert_eq!(result(&a), "4");
}

#[test]
fn memory() {
    let mut a = on(Page::Standard);
    keys(&mut a, "5=");
    a.click(Act::MemStore);
    keys(&mut a, "3=");
    a.click(Act::MemAdd(0, false));
    keys(&mut a, "2=");
    a.click(Act::MemAdd(0, true));
    a.click(Act::Key(Key::Ac));
    a.click(Act::MemRecall(0));
    assert_eq!(result(&a), "6");
    keys(&mut a, "40=");
    a.click(Act::MemStore);
    assert_eq!(a.memory.len(), 2);
    keys(&mut a, "4=");
    a.click(Act::MemAdd(1, false));
    a.click(Act::MemRecall(1));
    assert_eq!(result(&a), "10");
    assert_eq!(a.memory.len(), 2);
    let mut b = App::new();
    b.load(&a.save());
    assert_eq!(b.memory, a.memory);
    assert_eq!(b.page, Page::Standard);
    b.click(Act::MemDelete(0));
    b.click(Act::MemRecall(0));
    assert_eq!(result(&b), "40");
    b.click(Act::MemClear);
    assert!(b.memory.is_empty());
}

#[test]
fn programmer() {
    for (s, want) in [
        ("202&15=", "10"),
        ("12|3=", "15"),
        ("12^10=", "6"),
        ("~0=", "-1"),
        ("1<4=", "16"),
        ("17%5=", "2"),
        ("7/2=", "3"),
        ("-5+3=", "-2"),
        ("2147483647=", "2147483647"),
    ] {
        let mut a = on(Page::Programmer);
        keys(&mut a, s);
        assert_eq!(result(&a), want, "{s}");
    }
    let mut a = on(Page::Programmer);
    "256>4=".chars().for_each(|c| a.typed(c));
    assert_eq!(result(&a), "16");
    keys(&mut a, "255");
    assert_eq!(a.calc.live_int(), 255);
    a.nav(Nav::F(5), false);
    keys(&mut a, "+1=");
    assert_eq!(result(&a), "100");
    keys(&mut a, "ff=");
    assert_eq!(result(&a), "FF");
    a.click(Act::Radix(2));
    assert_eq!(result(&a), "11111111");
    // Digits that do not exist in the system are ignored.
    keys(&mut a, "1201");
    assert_eq!(a.calc.live_int(), 5);
}

#[test]
fn graphing() {
    let mut a = on(Page::Graphing);
    keys(&mut a, "xq=s");
    a.click(Act::T(T::Var('X')));
    assert_eq!(a.graph.rows[0].len(), 2);
    assert_eq!(a.graph.rows[1].len(), 2);
    assert!(a.paint(true, 400, 700, 1.0).is_some());
    a.go(Page::Scientific);
    keys(&mut a, "1+1=");
    a.go(Page::Graphing);
    assert_eq!(a.graph.rows[1].len(), 2);
    a.click(Act::Key(Key::Ac));
    assert!(a.graph.rows[1].is_empty() && !a.graph.rows[0].is_empty());
    let before = a.graph.scale;
    a.wheel(200.0, 100.0, 1.0);
    assert!(a.graph.scale < before);
    a.click(Act::Zoom(0));
    assert_eq!(a.graph.scale, before);
}

#[test]
fn unit_conversion() {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
    let find = |c: &str, u: &str| {
        let i = CATEGORIES.iter().position(|x| x.name == c).unwrap();
        (i, CATEGORIES[i].units.iter().position(|x| x.name == u).unwrap())
    };
    for (cat, from, to, v, want) in [
        ("Length", "Miles", "Kilometers", 1.0, 1.609344),
        ("Length", "Feet", "Inches", 1.0, 12.0),
        ("Weight and mass", "Pounds", "Ounces", 1.0, 16.0),
        ("Volume", "Gallons (US)", "Cubic inches", 1.0, 231.0),
        ("Volume", "Gallons (UK)", "Pints (UK)", 1.0, 8.0),
        ("Temperature", "Celsius", "Fahrenheit", 100.0, 212.0),
        ("Temperature", "Fahrenheit", "Kelvin", 32.0, 273.15),
        ("Temperature", "Celsius", "Fahrenheit", -40.0, -40.0),
        ("Area", "Acres", "Square feet", 1.0, 43560.0),
        ("Area", "Feddans", "Square meters", 6.0, 25205.0),
        ("Speed", "Kilometers per hour", "Meters per second", 36.0, 10.0),
        ("Time", "Weeks", "Hours", 1.0, 168.0),
        ("Data", "Gibibytes", "Mebibytes", 1.0, 1024.0),
        ("Data", "Megabytes", "Megabits", 1.0, 8.0),
        ("Angle", "Degrees", "Gradians", 90.0, 100.0),
        ("Energy", "Kilowatt-hours", "Kilojoules", 1.0, 3600.0),
        ("Pressure", "Atmospheres", "Kilopascals", 1.0, 101.325),
        ("Fuel use", "Liters per 100 km", "Kilometers per liter", 5.0, 20.0),
    ] {
        let ((c, a), (_, b)) = (find(cat, from), find(cat, to));
        assert!(near(convert::convert(c, a, b, v), want), "{v} {from} in {to}");
        assert!(near(convert::convert(c, b, a, want), v), "{want} {to} in {from}");
    }
    let mil = convert::convert(13, 0, 1, 10.0);
    assert!((mil - 23.5214583).abs() < 1e-6);

    let mut a = on(Page::Convert(2));
    keys(&mut a, "2.54");
    assert_eq!(result(&a), "1");
    a.click(Act::Swap);
    assert_eq!(result(&a), "6.4516");
    a.click(Act::Value(1));
    keys(&mut a, "2.54");
    assert_eq!(result(&a), "1");
    a.nav(Nav::Back, false);
    a.nav(Nav::Back, false);
    a.nav(Nav::Back, false);
    assert_eq!(a.conv.text, "2");
}

#[test]
fn currency() {
    let mut a = on(Page::Convert(0));
    assert_eq!(a.effects, [Effect::Fetch]);
    a.fetched(None);
    assert_eq!(a.fetch, Fetch::Failed);
    a.click(Act::Refresh);
    a.fetched(Some(rates()));
    a.click(Act::Digit('C'));
    keys(&mut a, "10");
    assert_eq!(result(&a), "8.00");
    let egp = a.rates.codes().iter().position(|c| c == "EGP").unwrap();
    a.click(Act::Open(Popup::Unit(1)));
    a.click(Act::Unit(egp));
    assert_eq!(result(&a), "500.00");
    assert_eq!(a.rates.date, "28 Dec 2026");
    for bad in ["", "{}", "<html>", r#"{"result":"error"}"#, r#"{"result":"success","rates":{"USD":1"#] {
        assert!(Rates::parse(bad).is_none());
    }
}

#[test]
fn updates() {
    for (a, b, want) in [
        ("0.3.0", "0.2.9", true),
        ("0.10.0", "0.9.0", true),
        ("1.0.0", "0.99.99", true),
        ("0.3.0", "0.3.0", false),
        ("0.2.0", "0.3.0", false),
        ("junk", "0.3.0", false),
        ("1.0.0-beta", "0.3.0", false),
    ] {
        assert_eq!(update::newer(a, b), want, "{a} {b}");
    }
    assert_eq!(update::parse(r#"{"id":1,"tag_name": "v1.2.3","name":"x"}"#).as_deref(), Some("1.2.3"));
    for bad in ["", "{}", r#"{"tag_name":"v1"}"#, r#"{"tag_name":"v1.2.3"#, r#"{"tag_name":"+1.2.3"}"#] {
        assert_eq!(update::parse(bad), None, "{bad}");
    }
    // Checks when it starts, then not again that day.
    let mut a = App::new();
    a.start();
    assert_eq!(a.effects, [Effect::Check]);
    a.checked(Some(VERSION.into()));
    assert_eq!(a.update, Update::Current);
    let mut b = App::new();
    b.load(&a.save());
    b.start();
    assert!(b.effects.is_empty());
    // A failed check is tried again at the next start.
    let mut a = App::new();
    a.checked(None);
    let mut b = App::new();
    b.load(&a.save());
    b.start();
    assert_eq!(b.effects, [Effect::Check]);
    // A found version is remembered, and the button opens the download page.
    b.checked(Some("99.0.0".into()));
    let mut c = App::new();
    c.load(&b.save());
    assert_eq!(c.update, Update::Ready("99.0.0".into()));
    c.click(Act::GetUpdate);
    assert_eq!(c.effects, [Effect::OpenDownload]);
    // Switched off, it only checks when asked.
    let mut a = App::new();
    a.click(Act::Set(Opt::Updates, 0));
    let mut b = App::new();
    b.load(&a.save());
    b.start();
    assert!(b.effects.is_empty());
    b.click(Act::CheckUpdate);
    assert_eq!(b.effects, [Effect::Check]);
}

#[test]
fn dates() {
    let d = Date::new;
    assert_eq!(d(1970, 1, 1).number(), 0);
    assert_eq!(d(2000, 3, 1).number(), 11017);
    assert_eq!(d(2026, 12, 28).long(), "Monday, 28 December 2026");
    for n in (-130_000..2_900_000).step_by(97) {
        assert_eq!(Date::from_number(n).number(), n);
    }
    for (a, b, want) in [
        (d(2026, 1, 15), d(2026, 12, 28), "11 months, 1 week, 6 days"),
        (d(2024, 2, 29), d(2025, 2, 28), "1 year"),
        (d(2024, 1, 31), d(2024, 3, 1), "1 month, 1 day"),
        (d(2026, 5, 5), d(2026, 5, 5), "Same dates"),
        (d(2026, 5, 6), d(2026, 5, 5), "1 day"),
    ] {
        assert_eq!(date::difference_text(a, b), want);
        assert_eq!(date::difference_text(b, a), want);
    }
    assert_eq!(d(2026, 1, 31).shift(0, 1, 0), d(2026, 2, 28));
    assert_eq!(d(2026, 12, 28).shift(0, 0, 100), d(2027, 4, 7));
    let mut a = on(Page::Date);
    a.dates.from[0] = d(2026, 12, 28);
    a.click(Act::DateMode(true));
    keys(&mut a, "4");
    assert_eq!(result(&a), "Friday, 1 January 2027");
    a.click(Act::Subtract(true));
    assert_eq!(result(&a), "Thursday, 24 December 2026");
    a.click(Act::Open(Popup::Calendar(0)));
    a.click(Act::Months(1));
    a.click(Act::Day(d(2027, 1, 5).number()));
    assert_eq!(a.dates.from[0], d(2027, 1, 5));
}

#[test]
fn settings_survive_a_restart() {
    let mut a = on(Page::Convert(3));
    for (o, v) in [(Opt::Look, 2), (Opt::Accent, 3), (Opt::Pin, 1), (Opt::Angle, 1), (Opt::Mark, 1), (Opt::Format, 2)] {
        a.click(Act::Set(o, v));
    }
    a.click(Act::SciNotation);
    let mut b = App::new();
    b.load(&a.save());
    assert_eq!((b.page, b.look, b.accent, b.pinned), (Page::Convert(3), 2, 3, true));
    // The temporary notation toggle is not kept.
    assert_eq!(b.calc.setup, Setup { digits: a.sci.unwrap(), ..a.calc.setup });
    b.click(Act::Set(Opt::Clear, 0));
    assert_eq!(b.calc.setup.angle, voidcalc::num::Angle::Rad);
    b.click(Act::Set(Opt::Clear, 0));
    assert_eq!(b.calc.setup, DEFAULT);
    // Files from version 0.1 and damaged ones load too.
    for s in ["", "math 1\nangle 1\nvar A 1/2 0/1\n", "page 999\naccent 77\nmemory x y\nlook 9\n\u{0}"] {
        let mut c = App::new();
        c.load(s);
        assert!(c.paint(true, 380, 700, 1.0).is_some());
    }
}

/// Click everything on every page and in every panel, painting after each click.
#[test]
fn everything_can_be_clicked() {
    let mut openers = vec![Act::None, Act::Drawer, Act::Side(false), Act::Side(true), Act::Second];
    openers.extend(
        [Popup::Trig, Popup::Function, Popup::Variables, Popup::Constants, Popup::Conversions].map(Act::Open),
    );
    openers.extend([Popup::Unit(0), Popup::Unit(1), Popup::Calendar(0), Popup::Calendar(1)].map(Act::Open));
    let pages = all_pages();
    std::thread::scope(|s| {
        for part in pages.chunks(3) {
            let openers = &openers;
            s.spawn(move || {
                for page in part {
                    let mut a = on(*page);
                    a.fetched(Some(rates()));
                    a.paint(true, 376, 684, 1.0);
                    let popups: Vec<Act> = a.spots().iter().map(|s| s.2).filter(|x| matches!(x, Act::Open(_))).collect();
                    for o in openers {
                        // Only what this page offers, plus lists opened from other lists.
                        let nested = matches!(o, Act::Open(Popup::Constants | Popup::Conversions))
                            && popups.contains(&Act::Open(Popup::Function));
                        if matches!(o, Act::Open(_)) && !popups.contains(o) && !nested {
                            continue;
                        }
                        let mut a = on(*page);
                        a.fetched(Some(rates()));
                        a.click(*o);
                        a.paint(true, 376, 684, 1.0);
                        for (x, y, act) in a.spots() {
                            let mut b = on(*page);
                            b.fetched(Some(rates()));
                            b.click(*o);
                            b.click(act);
                            assert!(b.paint(true, 376, 684, 1.0).is_some());
                            // What is on top gets the click; covered spots are not reachable.
                            if *o == Act::None && act != Act::None {
                                assert_eq!(a.hit(x, y), act, "{page:?}");
                            }
                        }
                    }
                }
            });
        }
    });
}

#[test]
fn paints_at_any_size() {
    for page in all_pages() {
        let mut a = on(page);
        for (w, h) in [(1, 1), (37, 900), (900, 37), (320, 520), (1300, 720)] {
            for act in [Act::None, Act::Drawer, Act::Drawer, Act::Side(false), Act::Away] {
                a.click(act);
                assert!(a.paint(true, w, h, 1.0).is_some());
                a.wheel(w as f32 / 2.0, h as f32 / 2.0, -3.0);
                a.hit(w as f32 / 2.0, h as f32 / 2.0);
            }
        }
    }
}

#[test]
fn random_use() {
    // Same sequence every run, so a failure can be repeated.
    std::thread::scope(|s| {
        for seed in 1..=6u64 {
            s.spawn(move || {
                let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                let mut next = |n: usize| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    (x % n as u64) as usize
                };
                let mut a = App::new();
                let chars: Vec<char> = "0123456789.+-*/()=^%!,:'sctlnrqfepaxymABCDEFhgi&|<>~".chars().collect();
                let start = std::time::Instant::now();
                while start.elapsed().as_secs() < 8 {
                    a.paint(true, 340 + next(400) as u32, 520 + next(300) as u32, 1.0);
                    for _ in 0..4 {
                        match next(10) {
                            0..=5 => {
                                let spots = a.spots();
                                a.click(spots[next(spots.len())].2);
                            }
                            6 | 7 => a.typed(chars[next(chars.len())]),
                            8 => {
                                let n = [
                                    Nav::Enter, Nav::Back, Nav::Escape, Nav::Delete, Nav::Left, Nav::Right,
                                    Nav::Up, Nav::Down, Nav::Tab, Nav::Home, Nav::End, Nav::F(9), Nav::F(5),
                                ][next(13)];
                                a.nav(n, next(5) == 0);
                            }
                            _ => a.wheel(100.0, 200.0, next(5) as f32 - 2.0),
                        }
                    }
                }
            });
        }
    });
}
