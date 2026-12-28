//! Regenerates the icon and the README screenshots:
//! `cargo run --release --example render`

use voidcalc::app::*;
use voidcalc::art::app_icon;
use voidcalc::calc::Key;
use voidcalc::convert::Rates;
use voidcalc::date::Date;
use voidcalc::expr::{F, K, T};
use voidcalc::paint::START;
use voidcalc::setup::{Phase, Setup, SIZE};

const SHOWN: [&str; 10] =
    ["standard", "scientific", "menu", "graphing", "programmer", "length", "wide", "settings", "light", "setup"];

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
    a.paint(true, 576, 1092, 1.5);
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
    shot("trigonometry", Page::Graphing, |a| a.click(Act::Open(Popup::Trig)));
    shot("functions", Page::Graphing, |a| a.click(Act::Open(Popup::Function)));
    shot("variables", Page::Graphing, |a| a.click(Act::Open(Popup::Variables)));
    for (name, held, key) in [
        ("shift", Key::Shift, None),
        ("alpha", Key::Alpha, None),
        ("constants", Key::Shift, Some(Key::N(7))),
        ("conversions", Key::Shift, Some(Key::N(8))),
        ("mode", Key::Alpha, Some(Key::Mode)),
        ("setup-menu", Key::Shift, Some(Key::Mode)),
    ] {
        shot(name, Page::Scientific, |a| {
            a.click(Act::Face(held));
            key.into_iter().for_each(|k| a.click(Act::Face(k)));
        });
    }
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
        a.click(Act::Face(Key::Shift));
        a.click(Act::Face(Key::Calc));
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
    shot("update", Page::Settings, |a| a.checked(Some("9.0.0".into())));
    shot("update-menu", Page::Scientific, |a| {
        a.checked(Some("9.0.0".into()));
        a.click(Act::Drawer);
    });
    for (i, name) in ["appearance", "calculation", "shortcuts", "about"].iter().enumerate() {
        shot(name, Page::Settings, |a| a.click(Act::Tab(i)));
    }
    for (i, l) in voidcalc::lang::LANGS.iter().enumerate() {
        shot(&format!("l-{}", l.0), Page::Scientific, |a| {
            a.lang = i as u8 + 1;
            keys(a, sum);
        });
        shot(&format!("s-{}", l.0), Page::Settings, |a| {
            a.lang = i as u8 + 1;
            a.click(Act::Tab(1));
        });
        shot(&format!("m-{}", l.0), Page::Date, |a| {
            a.lang = i as u8 + 1;
            a.dates.from = [Date::new(2026, 1, 15), Date::new(2026, 12, 28)];
            a.click(Act::Drawer);
        });
        shot(&format!("d-{}", l.0), Page::Date, |a| {
            a.lang = i as u8 + 1;
            a.dates.from = [Date::new(2026, 1, 15), Date::new(2026, 12, 28)];
        });
    }
    for id in ["dracula", "nord", "gruvbox", "tokyonight"] {
        shot(id, Page::Scientific, |a| {
            a.theme = voidcalc::themes::THEMES.iter().position(|t| t.id == id).unwrap_or(0);
            keys(a, sum);
        });
    }
    shot("accent", Page::Scientific, |a| {
        a.accent = 1;
        a.click(Act::Face(Key::Shift));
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
    save(&mut a, "wide", (860.0, 640.0));
    for (name, lang, removing, phase) in [
        ("setup", 1, false, Phase::Ready),
        ("setup-ar", 2, false, Phase::Ready),
        ("setup-de", 6, false, Phase::Ready),
        ("setup-work", 1, false, Phase::Working("Copying voidcalc…", 0.62)),
        ("setup-done", 1, false, Phase::Done),
        ("setup-remove", 1, true, Phase::Ready),
        ("setup-removed", 1, true, Phase::Done),
        ("setup-failed", 1, false, Phase::Failed("voidcalc is still open. Close it and try again.".into())),
    ] {
        let mut a = App::new();
        (a.look, a.lang) = (1, lang);
        a.setup = Some(Setup {
            removing,
            update: false,
            auto: false,
            desktop: true,
            purge: false,
            root: r"C:\Users\you\AppData\Local\Programs\voidcalc".into(),
            phase,
        });
        save(&mut a, name, SIZE);
    }
    let mut b = App::new();
    b.look = 1;
    b.go(Page::Settings);
    b.paint(true, 1440, 960, 1.5);
    save(&mut b, "settings", (960.0, 640.0));
    a.click(Act::Side(true));
    a.down = Act::None;
    save(&mut a, "memory", START);
    a.click(Act::Side(false));
    a.down = Act::None;
    save(&mut a, "history", START);
}
