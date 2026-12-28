//! Regenerates the icon and the README screenshots:
//! `cargo run --release --example render`

use voidcalc::app::*;
use voidcalc::art::app_icon;
use voidcalc::calc::Key;
use voidcalc::convert::Rates;
use voidcalc::date::Date;
use voidcalc::expr::{F, K, T};
use voidcalc::paint::START;

const SHOWN: [&str; 7] =
    ["standard", "scientific", "menu", "graphing", "programmer", "length", "wide"];

fn keys(a: &mut App, s: &str) {
    for c in s.chars() {
        match c {
            '=' => a.nav(Nav::Enter, false),
            '>' => a.nav(Nav::Right, false),
            c => a.typed(c),
        }
    }
}

fn save(a: &mut App, name: &str, size: (f32, f32)) {
    let k = 1.5;
    let px = a.paint(true, (size.0 * k) as u32, (size.1 * k) as u32, k).unwrap();
    // Pictures the README does not use are only for looking at.
    let dir = if SHOWN.contains(&name) { "docs/screenshots" } else { "target/shots" };
    px.save_png(format!("{dir}/{name}.png")).unwrap();
}

/// A fresh app on a page, set up by `f`.
fn shot(name: &str, page: Page, f: impl FnOnce(&mut App)) {
    let mut a = App::new();
    a.look = 1;
    a.go(page);
    f(&mut a);
    a.hover = Act::None;
    a.down = Act::None;
    // The first paint measures the scrollable parts.
    a.paint(true, 564, 1026, 1.5);
    save(&mut a, name, START);
}

fn main() {
    std::fs::create_dir_all("docs/screenshots").unwrap();
    std::fs::create_dir_all("target/shots").unwrap();
    app_icon(256).save_png("docs/icon.png").unwrap();
    // An .ico file is a small directory followed by PNG images.
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let images: Vec<Vec<u8>> = sizes.iter().map(|s| app_icon(*s).encode_png().unwrap()).collect();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len() as u32;
    for (s, img) in sizes.iter().zip(&images) {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((img.len() as u32).to_le_bytes());
        ico.extend(at.to_le_bytes());
        at += img.len() as u32;
    }
    ico.extend(images.concat());
    std::fs::write("assets/icon.ico", ico).unwrap();


    let sum = "(1+r5>)f2>+r20>=";
    shot("standard", Page::Standard, |a| keys(a, "1250*3+15%="));
    shot("scientific", Page::Scientific, |a| keys(a, sum));
    shot("integral", Page::Scientific, |a| {
        a.click(Act::B(K::Int));
        keys(a, "1f1+xq>>0>1=");
    });
    shot("menu", Page::Scientific, |a| a.click(Act::Drawer));
    shot("trigonometry", Page::Scientific, |a| a.click(Act::Open(Popup::Trig)));
    shot("functions", Page::Scientific, |a| a.click(Act::Open(Popup::Function)));
    shot("variables", Page::Scientific, |a| a.click(Act::Open(Popup::Variables)));
    shot("constants", Page::Scientific, |a| a.click(Act::Open(Popup::Constants)));
    shot("second", Page::Scientific, |a| a.click(Act::Second));
    shot("graphing", Page::Graphing, |a| {
        keys(a, "2s2x)=xqf4>-2=1f");
        a.click(Act::T(T::Var('X')));
    });
    shot("programmer", Page::Programmer, |a| {
        keys(a, "202&15=");
    });
    shot("equation", Page::Equation, |a| {
        a.click(Act::Eqn(3));
        keys(a, "1=2=-2==");
    });
    shot("matrix", Page::Matrix, |a| {
        keys(a, "151=2=3=4=");
        a.nav(Nav::Escape, false);
        a.click(Act::T(T::Mat(0)));
        a.click(Act::T(T::Inv));
        keys(a, "=");
    });
    shot("matrix-edit", Page::Matrix, |a| keys(a, "151=2=3=4"));
    shot("table", Page::Table, |a| keys(a, "xq+1f2=1=5=1="));
    shot("statistics", Page::Stats, |a| keys(a, "21=2=3=4="));
    shot("statistics-menu", Page::Stats, |a| {
        keys(a, "21=2=3=4=");
        a.click(Act::Menu(voidcalc::calc::Menu::StatVar));
    });
    shot("solve", Page::Scientific, |a| {
        keys(a, "xq-5x+6");
        a.click(Act::T(T::Eq));
        keys(a, "0");
        a.click(Act::Solve);
        keys(a, "0=");
    });
    shot("complex", Page::Complex, |a| {
        keys(a, "(1+i)/(2-3i)=");
    });
    shot("date", Page::Date, |a| {
        a.dates.from = [Date::new(2026, 1, 15), Date::new(2026, 12, 28)];
    });
    shot("date-add", Page::Date, |a| {
        a.dates.from[0] = Date::new(2026, 12, 28);
        a.click(Act::DateMode(true));
        keys(a, "100");
    });
    shot("calendar", Page::Date, |a| {
        a.dates.from = [Date::new(2026, 1, 15), Date::new(2026, 12, 28)];
        a.click(Act::Open(Popup::Calendar(0)));
    });
    shot("length", Page::Convert(2), |a| keys(a, "80"));
    shot("units", Page::Convert(2), |a| a.click(Act::Open(Popup::Unit(0))));
    shot("currency", Page::Convert(0), |a| {
        let r = r#"{"result":"success","time_last_update_unix":1798416151,"time_last_update_utc":"Mon, 28 Dec 2026 00:02:31 +0000","rates":{"USD":1,"EUR":0.9347,"GBP":0.79}}"#;
        a.fetched(Rates::parse(r));
        keys(a, "50");
    });
    shot("settings", Page::Settings, |_| {});
    shot("update", Page::Settings, |a| a.checked(Some("9.0.0".into())));
    shot("update-menu", Page::Scientific, |a| {
        a.checked(Some("9.0.0".into()));
        a.click(Act::Drawer);
    });
    shot("light", Page::Scientific, |a| {
        a.look = 2;
        keys(a, sum);
    });
    shot("error", Page::Scientific, |a| keys(a, "1/0="));
    let wide = |a: &mut App| {
        a.look = 1;
        a.go(Page::Scientific);
        keys(a, "2f3>+1f4>=s60)=");
        a.click(Act::MemStore);
        a.click(Act::B(K::Int));
        a.click(Act::T(T::Fn(F::Sin)));
        keys(a, "x)>0>p=");
        a.click(Act::Key(Key::Ac));
        keys(a, sum);
        a.down = Act::None;
    };
    let mut a = App::new();
    wide(&mut a);
    save(&mut a, "wide", (760.0, 660.0));
    a.click(Act::Side(true));
    a.down = Act::None;
    save(&mut a, "memory", START);
    a.click(Act::Side(false));
    a.down = Act::None;
    save(&mut a, "history", START);
}
