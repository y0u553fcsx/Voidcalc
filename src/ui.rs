//! Paints the calculator into a pixel buffer and maps points back to controls.

use std::collections::HashMap;

use fontdue::{Font, FontSettings};
use tiny_skia::*;

use crate::calc::{Calc, Key, MODES};
use crate::keypad::{self, Cap, Look, BAR_H, FACE_H, FACE_W, PAD_R, PAD_X, PAD_Y};
use crate::lcd::{Bmp, H as DOTS_H, W as DOTS_W};
use crate::view::{self, Lcd};

pub const PANEL_W: f32 = 270.0;
const LCD_X: f32 = 32.0;
const LCD_Y: f32 = 92.0;
const LCD_W: f32 = 336.0;
const LCD_H: f32 = 166.0;
const NAV_W: f32 = 236.0;
const NAV_ROW: f32 = 38.0;
const PANEL_TOP: f32 = 44.0;

/// Names in the mode menu, in the order of the MODE key.
const NAV: [&str; 8] =
    ["Calculation", "Complex", "Statistics", "Base-N", "Equation", "Matrix", "Table", "Vector"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hit {
    #[default]
    None,
    Key(Key),
    Menu,
    History,
    Pin,
    Nav(usize),
    /// Outside the open mode menu.
    Away,
    Entry(usize),
    ClearHistory,
}

type Rgb = [u8; 3];
const GOLD: Rgb = [245, 190, 72];
const CORAL: Rgb = [255, 122, 112];
const GREEN: Rgb = [112, 214, 158];
const INK: Rgb = [24, 32, 28];
const WHITE: Rgb = [240, 243, 247];

fn color(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

struct Glyph {
    x: i32,
    y: i32,
    w: usize,
    px: Vec<u8>,
}

struct Type {
    fonts: [Font; 2],
    cache: HashMap<(usize, char, u32), Glyph>,
}

impl Type {
    fn new() -> Type {
        let load = |b: &[u8]| Font::from_bytes(b, FontSettings::default()).expect("embedded font");
        Type {
            fonts: [
                load(include_bytes!("../assets/Barlow-Medium.ttf")),
                load(include_bytes!("../assets/Barlow-SemiBold.ttf")),
            ],
            cache: HashMap::new(),
        }
    }
    fn advance(&self, f: usize, c: char, size: f32) -> f32 {
        self.fonts[f].metrics(c, size).advance_width
    }
}

/// Drawing surface in design units.
struct Art<'a> {
    px: &'a mut Pixmap,
    t: &'a mut Type,
    k: f32,
    ox: f32,
    oy: f32,
}

fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let c = r * 0.447_715_25;
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - c, y, x + w, y + c, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - c, x + w - c, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + c, y + h, x, y + h - c, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + c, x + c, y, x + r, y);
    p.close();
    p.finish()
}

impl Art<'_> {
    fn at(&self) -> Transform {
        Transform::from_scale(self.k, self.k).post_translate(self.ox, self.oy)
    }
    fn fill(&mut self, p: &Path, shader: Shader) {
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        self.px.fill_path(p, &paint, FillRule::Winding, self.at(), None);
    }
    fn stroke(&mut self, p: &Path, c: Color, w: f32) {
        let paint = Paint { shader: Shader::SolidColor(c), anti_alias: true, ..Default::default() };
        let s = Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        self.px.stroke_path(p, &paint, &s, self.at(), None);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        if let Some(p) = round_rect(x, y, w, h, r) {
            self.fill(&p, Shader::SolidColor(c));
        }
    }
    /// Rounded rectangle with a vertical gradient.
    #[allow(clippy::too_many_arguments)]
    fn shade(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bottom: Color) {
        let Some(p) = round_rect(x, y, w, h, r) else { return };
        let stops = vec![GradientStop::new(0.0, top), GradientStop::new(1.0, bottom)];
        let (a, b) = (Point::from_xy(x, y), Point::from_xy(x, y + h));
        let g = LinearGradient::new(a, b, stops, SpreadMode::Pad, Transform::identity());
        self.fill(&p, g.unwrap_or(Shader::SolidColor(top)));
    }
    fn line(&mut self, pts: &[(f32, f32)], c: Color, w: f32) {
        let mut p = PathBuilder::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                p.move_to(*x, *y)
            } else {
                p.line_to(*x, *y)
            }
        }
        if let Some(p) = p.finish() {
            self.stroke(&p, c, w);
        }
    }
    fn poly(&mut self, pts: &[(f32, f32)], c: Color) {
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0, pts[0].1);
        pts[1..].iter().for_each(|(x, y)| p.line_to(*x, *y));
        p.close();
        if let Some(p) = p.finish() {
            self.fill(&p, Shader::SolidColor(c));
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn char(&mut self, f: usize, c: char, size: f32, x: f32, base: f32, col: Rgb, a: f32) {
        let size = size * self.k;
        let font = &self.t.fonts[f];
        let g = self.t.cache.entry((f, c, size.to_bits())).or_insert_with(|| {
            let (m, px) = font.rasterize(c, size);
            Glyph { x: m.xmin, y: -(m.height as i32) - m.ymin, w: m.width, px }
        });
        if g.w == 0 {
            return;
        }
        let x0 = (x * self.k + self.ox).round() as i32 + g.x;
        let y0 = (base * self.k + self.oy).round() as i32 + g.y;
        let (w, h) = (self.px.width() as i32, self.px.height() as i32);
        let data = self.px.data_mut();
        for (i, cov) in g.px.iter().enumerate() {
            let (px, py) = (x0 + (i % g.w) as i32, y0 + (i / g.w) as i32);
            if *cov > 0 && px >= 0 && py >= 0 && px < w && py < h {
                let o = ((py * w + px) * 4) as usize;
                blend(&mut data[o..o + 3], col, *cov as f32 / 255.0 * a);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn plain(&mut self, f: usize, s: &str, size: f32, mut x: f32, base: f32, col: Rgb, a: f32) -> f32 {
        for c in s.chars() {
            self.char(f, c, size, x, base, col, a);
            x += self.t.advance(f, c, size);
        }
        x
    }
    fn width(&self, f: usize, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.t.advance(f, c, size)).sum()
    }

    /// Key legends. Besides text: `^{}` and `_{}`, `[]` an empty box, `@` a fraction of
    /// boxes, `~` a root over a box, `<` angle, `{` left arrow, `}` double arrow, `>` marker.
    /// Returns the width; draws only when `ink` is set.
    fn legend(&mut self, s: &str, size: f32, x0: f32, base: f32, ink: Option<Rgb>) -> f32 {
        let f = 1;
        let mut x = x0;
        let ch: Vec<char> = s.chars().collect();
        let mut i = 0;
        let lw = (size * 0.085).max(0.8);
        while i < ch.len() {
            let c = ch[i];
            i += 1;
            let next = ch.get(i).copied();
            match c {
                '^' | '_' if next == Some('{') => {
                    let end = i + ch[i..].iter().position(|c| *c == '}').unwrap_or(0);
                    let inner: String = ch[i + 1..end].iter().collect();
                    i = end + 1;
                    let dy = if c == '^' { -0.38 } else { 0.18 } * size;
                    x += self.legend(&inner, size * 0.66, x + size * 0.03, base + dy, ink) + size * 0.05;
                }
                '[' => {
                    i += 1;
                    let (w, h) = (size * 0.42, size * 0.56);
                    if let Some(k) = ink {
                        self.square(x + size * 0.08, base - h, w, h, k, lw);
                    }
                    x += w + size * 0.16;
                }
                '@' => {
                    let (w, h) = (size * 0.38, size * 0.38);
                    if let Some(k) = ink {
                        let mid = base - size * 0.34;
                        self.square(x + size * 0.11, mid - h - size * 0.13, w, h, k, lw);
                        self.square(x + size * 0.11, mid + size * 0.13, w, h, k, lw);
                        self.line(&[(x + size * 0.04, mid), (x + size * 0.56, mid)], color(k, 1.0), lw);
                    }
                    x += size * 0.62;
                }
                '~' => {
                    if let Some(k) = ink {
                        let c = color(k, 1.0);
                        let top = base - size * 0.8;
                        self.line(
                            &[
                                (x, base - size * 0.32),
                                (x + size * 0.12, base - size * 0.38),
                                (x + size * 0.26, base),
                                (x + size * 0.44, top),
                                (x + size * 1.0, top),
                            ],
                            c,
                            lw * 1.15,
                        );
                        self.square(x + size * 0.52, base - size * 0.58, size * 0.38, size * 0.5, k, lw);
                    }
                    x += size * 1.02;
                }
                '<' => {
                    if let Some(k) = ink {
                        let p = [(x + size * 0.55, base - size * 0.65), (x, base), (x + size * 0.7, base)];
                        self.line(&p, color(k, 1.0), lw * 1.1);
                    }
                    x += size * 0.72;
                }
                '>' => {
                    if let Some(k) = ink {
                        let (a, b) = (base - size * 0.62, base - size * 0.02);
                        let p = [(x + 1.0, a), (x + size * 0.45, (a + b) / 2.0), (x + 1.0, b)];
                        self.poly(&p, color(k, 1.0));
                    }
                    x += size * 0.5;
                }
                '{' | '}' => {
                    let w = size * if c == '{' { 0.85 } else { 0.8 };
                    if let Some(k) = ink {
                        let k = color(k, 1.0);
                        let (y, a) = (base - size * 0.33, size * 0.2);
                        let (l, r) = (x + size * 0.08, x + w - size * 0.08);
                        if c == '{' {
                            self.line(&[(l, y), (r, y)], k, lw * 1.1);
                        } else {
                            self.line(&[(l + a * 0.5, y - a * 0.45), (r - a * 0.5, y - a * 0.45)], k, lw);
                            self.line(&[(l + a * 0.5, y + a * 0.45), (r - a * 0.5, y + a * 0.45)], k, lw);
                            self.line(&[(r - a, y - a * 1.1), (r, y), (r - a, y + a * 1.1)], k, lw);
                        }
                        self.line(&[(l + a, y - a * 1.1), (l, y), (l + a, y + a * 1.1)], k, lw);
                    }
                    x += w;
                }
                c => {
                    if let Some(k) = ink {
                        self.char(f, c, size, x, base, k, 1.0);
                    }
                    x += self.t.advance(f, c, size);
                }
            }
        }
        x - x0
    }
    fn square(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, lw: f32) {
        self.line(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)], color(c, 0.95), lw * 0.9);
    }
    /// Draw a dot-matrix bitmap in one colour, `d` design units per dot.
    fn dots(&mut self, b: &Bmp, x: f32, y: f32, d: f32, max_w: f32, col: Rgb) {
        for j in 0..b.h {
            for i in 0..b.w {
                let dx = i as f32 * d;
                if b.get(i, j) && dx + d <= max_w {
                    self.rect(x + dx, y + j as f32 * d, d * 0.92, d * 0.92, 0.0, color(col, 1.0));
                }
            }
        }
    }
}

fn blend(px: &mut [u8], c: Rgb, a: f32) {
    for i in 0..3 {
        px[i] = (px[i] as f32 + (c[i] as f32 - px[i] as f32) * a).round() as u8;
    }
}

pub struct Ui {
    t: Type,
    caps: Vec<Cap>,
    pub panel: bool,
    pub nav: bool,
    pub pinned: bool,
    pub hover: Hit,
    pub down: Option<Key>,
    /// Scroll offset of the history panel in design units.
    pub scroll: f32,
    /// The face without anything that moves, for one window size.
    face: Option<(u32, u32, bool, Pixmap)>,
    /// Vertical extents of the visible history entries.
    entries: Vec<(usize, f32, f32)>,
    content: f32,
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

impl Ui {
    pub fn new() -> Ui {
        Ui {
            t: Type::new(),
            caps: keypad::caps(),
            panel: false,
            nav: false,
            pinned: false,
            hover: Hit::None,
            down: None,
            scroll: 0.0,
            face: None,
            entries: vec![],
            content: 0.0,
        }
    }
    /// Size in design units.
    pub fn size(&self) -> (f32, f32) {
        (FACE_W + if self.panel { PANEL_W } else { 0.0 }, FACE_H)
    }
    fn fit(&self, w: u32, h: u32) -> (f32, f32, f32) {
        let (dw, dh) = self.size();
        let k = (w as f32 / dw).min(h as f32 / dh).max(0.1);
        (k, ((w as f32 - dw * k) / 2.0).round(), ((h as f32 - dh * k) / 2.0).round())
    }

    pub fn hit(&self, px: f32, py: f32, w: u32, h: u32) -> Hit {
        let (k, ox, oy) = self.fit(w, h);
        let (x, y) = ((px - ox) / k, (py - oy) / k);
        if self.nav {
            let i = ((y - BAR_H - 6.0) / NAV_ROW).floor();
            if (6.0..NAV_W - 6.0).contains(&x) && i >= 0.0 && (i as usize) < NAV.len() {
                return Hit::Nav(i as usize);
            }
            let inside = x < NAV_W && y > BAR_H;
            return if inside { Hit::None } else { Hit::Away };
        }
        if x >= FACE_W && self.panel {
            if y < BAR_H + 4.0 {
                return if x > FACE_W + PANEL_W - 64.0 { Hit::ClearHistory } else { Hit::None };
            }
            let e = self.entries.iter().find(|e| y >= e.1 && y < e.2 && y >= PANEL_TOP);
            return e.map_or(Hit::None, |e| Hit::Entry(e.0));
        }
        if (0.0..BAR_H).contains(&y) {
            return match x {
                x if (4.0..160.0).contains(&x) => Hit::Menu,
                x if (FACE_W - 40.0..FACE_W - 4.0).contains(&x) => Hit::History,
                x if (FACE_W - 76.0..FACE_W - 40.0).contains(&x) => Hit::Pin,
                _ => Hit::None,
            };
        }
        keypad::hit(x, y).map_or(Hit::None, Hit::Key)
    }
    pub fn wheel(&mut self, lines: f32) {
        let max = (self.content - (FACE_H - PANEL_TOP)).max(0.0);
        self.scroll = (self.scroll - lines * 40.0).clamp(0.0, max);
    }

    /// Paint everything at the given pixel size.
    pub fn paint(&mut self, c: &Calc, blink: bool, w: u32, h: u32) -> Option<Pixmap> {
        let (k, ox, oy) = self.fit(w, h);
        if !matches!(&self.face, Some((a, b, p, _)) if (*a, *b, *p) == (w, h, self.panel)) {
            self.t.cache.clear();
            let mut px = Pixmap::new(w, h)?;
            let mut a = Art { px: &mut px, t: &mut self.t, k, ox, oy };
            face(&mut a, w, h);
            for cap in &self.caps {
                legends(&mut a, cap);
                key(&mut a, cap, false, false);
            }
            pad(&mut a, None, None);
            self.face = Some((w, h, self.panel, px));
        }
        let mut px = self.face.as_ref()?.3.clone();
        let mut a = Art { px: &mut px, t: &mut self.t, k, ox, oy };

        let hover = match self.hover {
            Hit::Key(k) => Some(k),
            _ => None,
        };
        for cap in &self.caps {
            let lit = (cap.key == Key::Shift && c.shift) || (cap.key == Key::Alpha && c.alpha);
            let down = self.down == Some(cap.key);
            if lit || down || hover == Some(cap.key) {
                key(&mut a, cap, hover == Some(cap.key) || lit, down);
            }
        }
        let arrow = |k: &Key| matches!(k, Key::Left | Key::Right | Key::Up | Key::Down);
        if hover.filter(arrow).is_some() || self.down.filter(arrow).is_some() {
            pad(&mut a, hover, self.down);
        }
        screen(&mut a, &view::render(c, blink), c.setup.contrast);
        bar(&mut a, c, self.hover, self.panel, self.pinned);
        if self.panel {
            (self.entries, self.content) = panel(&mut a, c, self.hover, &mut self.scroll);
        }
        if self.nav {
            nav(&mut a, c, self.hover);
        }
        Some(px)
    }
}

/// Body, brand, solar cells and display frame.
fn face(a: &mut Art, w: u32, h: u32) {
    let grey = |v: u8| Color::from_rgba8(v, v + 4, v + 12, 255);
    a.px.fill(grey(0x2c));
    let (x, y) = (-a.ox / a.k, -a.oy / a.k);
    let (fw, fh) = (w as f32 / a.k, h as f32 / a.k);
    a.shade(x, y, fw, fh, 0.0, grey(0x4a), grey(0x26));
    // The display sits in a darker, glossy upper panel.
    a.shade(x, y, fw, 268.0 - y, 0.0, grey(0x23), grey(0x18));
    a.rect(x, 267.0, fw, 1.0, 0.0, Color::from_rgba8(0, 0, 0, 120));
    a.rect(x, 268.0, fw, 1.0, 0.0, Color::from_rgba8(255, 255, 255, 34));

    a.plain(1, "voidcalc", 21.0, 24.0, 64.0, WHITE, 1.0);
    a.plain(1, "fx-991ES", 11.5, 25.0, 79.0, [170, 180, 196], 1.0);
    a.plain(0, "NATURAL DISPLAY", 8.5, 79.0, 79.0, [122, 132, 148], 1.0);

    // Solar cells.
    let (sx, sy, sw, sh) = (244.0, 46.0, 132.0, 34.0);
    a.rect(sx - 2.0, sy - 2.0, sw + 4.0, sh + 4.0, 5.0, Color::from_rgba8(0, 0, 0, 150));
    a.shade(sx, sy, sw, sh, 3.5, Color::from_rgba8(70, 44, 44, 255), Color::from_rgba8(38, 22, 26, 255));
    for i in 1..4 {
        a.rect(sx + sw / 4.0 * i as f32 - 0.6, sy, 1.2, sh, 0.0, Color::from_rgba8(150, 120, 112, 150));
    }
    a.poly(
        &[(sx + 8.0, sy), (sx + 52.0, sy), (sx + 30.0, sy + sh), (sx + 1.0, sy + sh), (sx + 1.0, sy + 10.0)],
        Color::from_rgba8(255, 255, 255, 14),
    );

    // Display frame.
    a.rect(LCD_X - 11.0, LCD_Y - 7.0, LCD_W + 22.0, LCD_H + 14.0, 10.0, Color::from_rgba8(0, 0, 0, 255));
    a.rect(LCD_X - 11.0, LCD_Y + LCD_H + 6.0, LCD_W + 22.0, 1.0, 0.5, Color::from_rgba8(255, 255, 255, 26));
}

/// The gold, red and green print above a key.
fn legends(a: &mut Art, c: &Cap) {
    let size = if matches!(c.look, Look::Number | Look::Accent) { 10.5 } else { 10.0 };
    let base = c.y - 4.0;
    let parts = [(c.shift, GOLD), (c.alpha, CORAL), (c.base, GREEN)];
    let used: Vec<_> = parts.iter().filter(|p| !p.0.is_empty()).collect();
    let gap = 6.0;
    let mut widths = vec![];
    for p in &used {
        let s = if p.0.contains('@') { size * 0.9 } else { size };
        widths.push((a.legend(p.0, s, 0.0, 0.0, None), s));
    }
    let total: f32 = widths.iter().map(|w| w.0).sum::<f32>() + gap * used.len().saturating_sub(1) as f32;
    let mut x = c.x + (c.w - total) / 2.0;
    for (p, (w, s)) in used.iter().zip(widths) {
        a.legend(p.0, s, x, base, Some(p.1));
        x += w + gap;
    }
}

fn key(a: &mut Art, c: &Cap, hover: bool, down: bool) {
    let rgb = |v: Rgb, d: i32| {
        let f = |x: u8| (x as i32 + d).clamp(0, 255) as u8;
        Color::from_rgba8(f(v[0]), f(v[1]), f(v[2]), 255)
    };
    let (top, bottom, ink): (Rgb, Rgb, Rgb) = match c.look {
        Look::Shift => ([247, 200, 92], [214, 156, 40], [48, 34, 6]),
        Look::Alpha => ([240, 112, 100], [196, 66, 60], [255, 244, 240]),
        Look::Round => ([92, 99, 114], [62, 68, 80], WHITE),
        Look::Function => ([50, 54, 63], [27, 29, 35], WHITE),
        Look::Number => ([244, 246, 249], [205, 210, 218], [26, 29, 36]),
        Look::Accent => ([242, 132, 66], [208, 90, 32], [255, 250, 244]),
    };
    let light = matches!(c.look, Look::Number);
    let lift = match (down, hover) {
        (true, _) => {
            if light {
                -34
            } else {
                -14
            }
        }
        (_, true) => {
            if light {
                10
            } else {
                20
            }
        }
        _ => 0,
    };
    let r = match c.look {
        Look::Shift | Look::Alpha | Look::Round => 13.5,
        Look::Function => 6.5,
        _ => 8.0,
    };
    let dy = if down { 1.6 } else { 0.0 };
    // Skirt first: it is what the cap travels into.
    a.rect(c.x - 0.8, c.y - 0.6, c.w + 1.6, c.h + 3.6, r + 0.8, Color::from_rgba8(10, 11, 14, 255));
    a.shade(c.x, c.y + dy, c.w, c.h, r, rgb(top, lift), rgb(bottom, lift));
    a.rect(c.x + r * 0.7, c.y + dy + 0.7, c.w - r * 1.4, 1.0, 0.5, color([255; 3], if light { 0.9 } else { 0.2 }));
    let size = match (c.look, c.label) {
        (Look::Shift | Look::Alpha | Look::Round, _) => 11.5,
        (Look::Function, "∫[]" | "~") => 15.0,
        (Look::Function, "@") => 15.0,
        (Look::Function, "log_{[]}[]") => 13.0,
        (Look::Function, _) => 14.0,
        (Look::Accent, _) => 16.0,
        (_, "Ans" | "×10^{x}") => 16.5,
        (_, "+" | "−" | "×" | "÷" | "=") => 24.0,
        _ => 22.0,
    };
    let w = a.legend(c.label, size, 0.0, 0.0, None);
    let mut base = c.y + dy + c.h / 2.0 + size * 0.35;
    if c.label == "@" {
        base = c.y + dy + c.h / 2.0 + size * 0.34;
    }
    a.legend(c.label, size, c.x + (c.w - w) / 2.0, base, Some(ink));
}

/// The round replay pad.
fn pad(a: &mut Art, hover: Option<Key>, down: Option<Key>) {
    let circle = |r: f32| PathBuilder::from_circle(PAD_X, PAD_Y, r);
    let disc = |a: &mut Art, r: f32, top: Color, bottom: Color| {
        a.shade(PAD_X - r, PAD_Y - r, 2.0 * r, 2.0 * r, r, top, bottom);
    };
    if let Some(p) = circle(PAD_R + 2.4) {
        a.fill(&p, Shader::SolidColor(Color::from_rgba8(10, 11, 14, 255)));
    }
    let g = |r, g, b| Color::from_rgba8(r, g, b, 255);
    disc(a, PAD_R, g(208, 214, 223), g(138, 146, 160));
    disc(a, PAD_R - 2.0, g(176, 183, 195), g(152, 160, 174));
    let dirs = [
        (Key::Left, -1.0, 0.0),
        (Key::Right, 1.0, 0.0),
        (Key::Up, 0.0, -1.0),
        (Key::Down, 0.0, 1.0),
    ];
    for (k, x, y) in dirs {
        let state = if down == Some(k) {
            0.42
        } else if hover == Some(k) {
            0.2
        } else {
            0.0
        };
        if state > 0.0 {
            let c = PathBuilder::from_circle(PAD_X + x * 27.0, PAD_Y + y * 27.0, 12.5);
            if let Some(c) = c {
                a.fill(&c, Shader::SolidColor(color([30, 34, 44], state)));
            }
        }
        let (cx, cy, s) = (PAD_X + x * 28.0, PAD_Y + y * 28.0, 5.6);
        let tip = (cx + x * s, cy + y * s);
        let (bx, by) = (cx - x * s * 0.7, cy - y * s * 0.7);
        a.poly(&[tip, (bx + y * s, by + x * s), (bx - y * s, by - x * s)], color([34, 38, 48], 1.0));
    }
    disc(a, 15.0, g(140, 148, 162), g(178, 186, 198));
    let w = a.width(1, "REPLAY", 7.0);
    a.plain(1, "REPLAY", 7.0, PAD_X - w / 2.0, PAD_Y + 2.5, [44, 50, 62], 1.0);
}

fn screen(a: &mut Art, l: &Lcd, contrast: u8) {
    let (hi, lo) = (Color::from_rgba8(206, 218, 196, 255), Color::from_rgba8(188, 202, 180, 255));
    a.shade(LCD_X - 4.0, LCD_Y - 1.0, LCD_W + 8.0, LCD_H + 2.0, 5.0, hi, lo);
    let ink = 0.45 + 0.055 * contrast as f32;
    let ghost = 0.012 + 0.006 * contrast as f32;
    // Fixed symbols on the top line.
    let mut x = LCD_X;
    let base = LCD_Y + 11.0;
    for (s, on) in &l.status {
        let op = if *on { ink } else { ghost * 1.2 };
        let size = 9.0;
        if *s == "▲" || *s == "▼" {
            let (t, b) = (base - 6.0, base - 0.5);
            let (tip, flat) = if *s == "▲" { (t, b) } else { (b, t) };
            a.poly(&[(x + 3.5, tip), (x, flat), (x + 7.0, flat)], color(INK, op));
            x += 11.0;
            continue;
        }
        let w = a.width(1, s, size);
        if *s == "S" || *s == "A" {
            // These two are drawn as lit boxes.
            a.rect(x - 0.5, base - 8.4, w + 5.0, 10.2, 1.5, color(INK, op));
            let c = if *on { [206, 218, 196] } else { [198, 211, 189] };
            a.plain(1, s, size, x + 2.0, base - 0.3, c, 1.0);
            x += w + 9.0;
        } else {
            a.plain(1, s, size, x, base - 0.3, INK, op);
            x += w + 6.0;
        }
    }
    if !l.on {
        return;
    }
    // Dots, with exact pixel coverage so every dot has the same weight.
    let d = LCD_W / DOTS_W as f32 * a.k;
    let x0 = LCD_X * a.k + a.ox;
    let y0 = (LCD_Y + LCD_H - 5.0) * a.k + a.oy - d * DOTS_H as f32;
    let cover = |origin: f32, n: i32, limit: u32| -> Vec<(usize, i32, f32)> {
        let mut v = vec![];
        for i in 0..n {
            let (s, e) = (origin + i as f32 * d + 0.05 * d, origin + (i as f32 + 1.0) * d - 0.05 * d);
            for p in s.floor().max(0.0) as i32..(e.ceil() as i32).min(limit as i32) {
                let c = (e.min(p as f32 + 1.0) - s.max(p as f32)).max(0.0);
                v.push((p as usize, i, c));
            }
        }
        v
    };
    let (xs, ys) = (cover(x0, DOTS_W, a.px.width()), cover(y0, DOTS_H, a.px.height()));
    let stride = a.px.width() as usize;
    let data = a.px.data_mut();
    for (py, j, cy) in &ys {
        for (px, i, cx) in &xs {
            let op = if l.dots.get(*i, *j) { ink } else { ghost };
            let o = (py * stride + px) * 4;
            blend(&mut data[o..o + 3], INK, cx * cy * op);
        }
    }
}

fn bar(a: &mut Art, c: &Calc, hover: Hit, panel: bool, pinned: bool) {
    let glow = |a: &mut Art, x: f32, w: f32, on: bool| {
        a.rect(x, 5.0, w, BAR_H - 9.0, 6.0, color([255; 3], if on { 0.15 } else { 0.08 }));
    };
    let name = MODES.iter().position(|m| m.0 == c.mode).map_or("", |i| NAV[i]);
    let end = 40.0 + a.width(1, name, 14.5);
    if hover == Hit::Menu {
        glow(a, 8.0, end, false);
    }
    let ink = color(WHITE, 0.95);
    for i in 0..3 {
        let y = 14.5 + 4.6 * i as f32;
        a.line(&[(17.0, y), (30.0, y)], ink, 1.4);
    }
    a.plain(1, name, 14.5, 41.0, 24.0, WHITE, 1.0);

    // Keep on top: a pushpin.
    let (px, py) = (FACE_W - 57.0, 18.5);
    if pinned || hover == Hit::Pin {
        glow(a, px - 16.0, 32.0, pinned);
    }
    let tint = if pinned { color(GOLD, 1.0) } else { ink };
    a.line(&[(px - 3.5, py - 7.0), (px + 3.5, py - 7.0)], tint, 1.5);
    a.line(&[(px - 2.3, py - 7.0), (px - 2.3, py - 1.5), (px - 5.0, py + 1.5), (px + 5.0, py + 1.5), (px + 2.3, py - 1.5), (px + 2.3, py - 7.0)], tint, 1.4);
    a.line(&[(px, py + 1.5), (px, py + 7.0)], tint, 1.4);

    // History: a clock.
    let (hx, hy) = (FACE_W - 22.0, 18.5);
    if panel || hover == Hit::History {
        glow(a, hx - 16.0, 32.0, panel);
    }
    if let Some(p) = PathBuilder::from_circle(hx, hy, 7.0) {
        a.stroke(&p, ink, 1.4);
    }
    a.line(&[(hx, hy - 4.0), (hx, hy + 0.3), (hx + 3.2, hy + 2.0)], ink, 1.4);
}

fn panel(a: &mut Art, c: &Calc, hover: Hit, scroll: &mut f32) -> (Vec<(usize, f32, f32)>, f32) {
    let (x, top) = (FACE_W, -a.oy / a.k);
    let full = a.px.height() as f32 / a.k;
    let right = (a.px.width() as f32 - a.ox) / a.k - x;
    let bg = Color::from_rgba8(24, 27, 34, 255);
    a.rect(x, top, right, full, 0.0, bg);
    let mut out = vec![];
    let d = 1.5;
    let inner = PANEL_W - 32.0;
    let mut y = PANEL_TOP;
    let sizes: Vec<_> = c
        .history
        .iter()
        .enumerate()
        .rev()
        .map(|(i, h)| (i, view::history_entry(h, &c.setup)))
        .collect();
    let content: f32 = sizes.iter().map(|(_, (e, r))| (e.h + r.h) as f32 * d + 28.0).sum::<f32>() + 8.0;
    *scroll = scroll.min((content - (FACE_H - PANEL_TOP)).max(0.0));
    y -= *scroll;
    for (i, (e, r)) in &sizes {
        let h = (e.h + r.h) as f32 * d + 28.0;
        if y + h > PANEL_TOP - 60.0 && y < FACE_H + 60.0 {
            if hover == Hit::Entry(*i) {
                a.rect(x + 6.0, y, PANEL_W - 12.0, h - 2.0, 7.0, color([255; 3], 0.07));
            }
            let end = x + PANEL_W - 16.0;
            let ew = (e.w as f32 * d).min(inner);
            a.dots(e, end - ew, y + 9.0, d, inner, [150, 160, 178]);
            let rw = (r.w as f32 * d).min(inner);
            a.dots(r, end - rw, y + 17.0 + e.h as f32 * d, d, inner, WHITE);
            out.push((*i, y, y + h));
        }
        y += h;
    }
    // The heading covers whatever scrolled underneath it.
    a.rect(x, top, right, PANEL_TOP - 4.0 - top, 0.0, bg);
    a.rect(x, top, 1.0, full, 0.0, Color::from_rgba8(0, 0, 0, 255));
    a.plain(1, "History", 14.5, x + 16.0, 24.0, WHITE, 1.0);
    if c.history.is_empty() {
        a.plain(0, "Nothing here yet.", 13.0, x + 16.0, 64.0, [140, 150, 166], 1.0);
    } else {
        let on = hover == Hit::ClearHistory;
        let ink = if on { CORAL } else { [160, 170, 186] };
        let w = a.width(1, "Clear", 12.5);
        a.plain(1, "Clear", 12.5, x + PANEL_W - 16.0 - w, 23.5, ink, 1.0);
    }
    (out, content)
}

fn nav(a: &mut Art, c: &Calc, hover: Hit) {
    let h = NAV_ROW * NAV.len() as f32 + 50.0;
    a.rect(0.0, BAR_H, NAV_W, h, 9.0, Color::from_rgba8(0, 0, 0, 110));
    a.rect(1.0, BAR_H, NAV_W - 2.0, h - 2.0, 8.0, Color::from_rgba8(36, 40, 49, 255));
    for (i, name) in NAV.iter().enumerate() {
        let y = BAR_H + 6.0 + NAV_ROW * i as f32;
        let cur = MODES[i].0 == c.mode;
        if cur || hover == Hit::Nav(i) {
            a.rect(7.0, y + 1.0, NAV_W - 14.0, NAV_ROW - 2.0, 6.0, color([255; 3], 0.09));
        }
        if cur {
            a.rect(7.0, y + 11.0, 3.0, NAV_ROW - 22.0, 1.5, color(GOLD, 1.0));
        }
        a.plain(1, name, 14.5, 22.0, y + 24.0, WHITE, 1.0);
        let n = (i + 1).to_string();
        a.plain(0, &n, 12.5, NAV_W - 26.0, y + 23.5, [140, 150, 166], 1.0);
    }
    let y = BAR_H + 6.0 + NAV_ROW * NAV.len() as f32;
    a.rect(16.0, y + 5.0, NAV_W - 32.0, 1.0, 0.0, color([255; 3], 0.1));
    let about = concat!("voidcalc ", env!("CARGO_PKG_VERSION"), " by y0u553fcsx");
    a.plain(0, about, 12.0, 22.0, y + 26.0, [140, 150, 166], 1.0);
}

/// The application icon.
pub fn icon(size: u32) -> Pixmap {
    let mut px = Pixmap::new(size, size).expect("icon size");
    let mut t = Type::new();
    let mut a = Art { px: &mut px, t: &mut t, k: size as f32 / 64.0, ox: 0.0, oy: 0.0 };
    let g = |r, g, b| Color::from_rgba8(r, g, b, 255);
    a.rect(9.0, 2.0, 46.0, 60.0, 8.0, g(12, 13, 17));
    a.shade(10.0, 3.0, 44.0, 58.0, 7.0, g(84, 91, 106), g(40, 44, 54));
    a.rect(14.0, 7.0, 36.0, 18.0, 3.5, g(10, 11, 14));
    a.shade(16.0, 9.0, 32.0, 14.0, 2.0, g(210, 222, 200), g(186, 200, 178));
    // A root sign and a box on the display.
    let ink = color(INK, 1.0);
    a.line(&[(27.0, 17.0), (29.0, 16.0), (31.5, 20.5), (34.5, 11.5), (45.0, 11.5)], ink, 1.7);
    a.rect(37.5, 14.4, 5.0, 6.0, 0.6, ink);
    for row in 0..3 {
        for col in 0..4 {
            let (x, y) = (14.0 + 9.4 * col as f32, 29.5 + 9.6 * row as f32);
            let c = match (row, col) {
                (0, 0) => g(245, 190, 72),
                (0, 1) => g(232, 96, 86),
                (0, _) => g(26, 28, 34),
                (2, 3) => g(236, 118, 52),
                _ => g(232, 235, 240),
            };
            a.rect(x, y, 7.8, 7.4, 2.0, c);
        }
    }
    px
}
