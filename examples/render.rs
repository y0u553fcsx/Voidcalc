//! Regenerates the icon and the README screenshots:
//! `cargo run --release --example render`

use voidcalc::calc::{Calc, Key, Mode};
use voidcalc::input::typed;
use voidcalc::ui::{icon, Ui};

/// Small key language: characters are typed, words in `<>` are keys.
fn play(c: &mut Calc, s: &str) {
    let mut it = s.chars();
    while let Some(ch) = it.next() {
        if ch != '<' {
            typed(c, ch);
            continue;
        }
        let name: String = it.by_ref().take_while(|c| *c != '>').collect();
        c.press(match name.as_str() {
            "S" => Key::Shift,
            "A" => Key::Alpha,
            "R" => Key::Right,
            "L" => Key::Left,
            "U" => Key::Up,
            "D" => Key::Down,
            "int" => Key::Integ,
            "logb" => Key::LogB,
            "calc" => Key::Calc,
            "mode" => Key::Mode,
            "ac" => Key::Ac,
            "sd" => Key::SD,
            "hyp" => Key::Hyp,
            "neg" => Key::Neg,
            "inv" => Key::Inv,
            k => panic!("key {k}"),
        });
    }
}

fn shot(name: &str, mode: Mode, seq: &str, panel: bool) {
    let mut c = Calc::new();
    c.set_mode(mode);
    play(&mut c, seq);
    let mut ui = Ui::new();
    ui.panel = panel;
    let (w, h) = ui.size();
    let k = 1.5;
    let px = ui.paint(&c, true, (w * k) as u32, (h * k) as u32).unwrap();
    px.save_png(format!("docs/screenshots/{name}.png")).unwrap();
}

fn main() {
    std::fs::create_dir_all("docs/screenshots").unwrap();
    icon(256).save_png("docs/icon.png").unwrap();
    // An .ico file is a small directory followed by PNG images.
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let images: Vec<Vec<u8>> = sizes.iter().map(|s| icon(*s).encode_png().unwrap()).collect();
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

    let sum = "(1+r5<R>)f2<R>+r20<R>=";
    shot("main", Mode::Comp, sum, false);
    shot(
        "history",
        Mode::Comp,
        &format!("2f3<R>+1f4<R>=<S><mode>4<int>sx)<R>0<R>p=<S><logb>xq<R>1<R>10=<S><mode>3s60)={sum}"),
        true,
    );
    shot("integral", Mode::Comp, "<int>1f1+xq<R><R>0<R>1=", false);
    shot("menu", Mode::Comp, "<mode>", false);
    shot("equation", Mode::Eqn, "31=2=-2==", false);
    shot("matrix", Mode::Matrix, "151=2=3=4=<ac><S>43<inv>=", false);
    shot("table", Mode::Table, "xq+1f2=1=5=1=", false);
    shot("stat", Mode::Stat, "21=2=3=4=", false);
    shot("solve", Mode::Comp, "xq-5x+6<A><calc>0<S><calc>0=", false);
    shot("complex", Mode::Cmplx, "(1+i)/(2-3i)=", false);
    shot("base", Mode::Base, "255=^", false);
}
