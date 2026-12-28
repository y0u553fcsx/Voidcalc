//! Dot-matrix rendering: fonts, text markup and natural-display layout.

use crate::expr::{Est, Node, F, K, S, T};
use crate::tables;

pub const W: i32 = 126;
pub const H: i32 = 52;

/// Characters outside Unicode's convenience: x-bar, y-bar, x-hat, y-hat, empty slot.
pub const XBAR: char = '\u{E000}';
pub const YBAR: char = '\u{E001}';
pub const XHAT: char = '\u{E002}';
pub const YHAT: char = '\u{E003}';
const SLOT: char = '\u{E004}';
const PERMUTE: char = '\u{E005}';
const COMBINE: char = '\u{E006}';

/// A bitmap with a horizontal math axis, `ax` rows below its top.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Bmp {
    pub w: i32,
    pub h: i32,
    pub ax: i32,
    pub px: Vec<bool>,
    /// Text cursor: x, y, height.
    pub cur: Option<(i32, i32, i32)>,
}

impl Bmp {
    pub fn new(w: i32, h: i32, ax: i32) -> Bmp {
        Bmp { w, h, ax, px: vec![false; (w.max(0) * h.max(0)) as usize], cur: None }
    }
    pub fn get(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.px[(y * self.w + x) as usize]
    }
    pub fn set(&mut self, x: i32, y: i32, on: bool) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = on;
        }
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        for j in y..y + h {
            for i in x..x + w {
                self.set(i, j, on);
            }
        }
    }
    pub fn invert(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for j in y..y + h {
            for i in x..x + w {
                self.set(i, j, !self.get(i, j));
            }
        }
    }
    pub fn blit(&mut self, s: &Bmp, x: i32, y: i32) {
        for j in 0..s.h {
            for i in 0..s.w {
                if s.get(i, j) {
                    self.set(x + i, y + j, true);
                }
            }
        }
        if let Some((cx, cy, ch)) = s.cur {
            self.cur = Some((cx + x, cy + y, ch));
        }
    }
}

/// Classic 5x7 font, one byte per column, least significant bit on top.
const FONT: [[u8; 5]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00],
    [0x00, 0x00, 0x5F, 0x00, 0x00],
    [0x00, 0x07, 0x00, 0x07, 0x00],
    [0x14, 0x7F, 0x14, 0x7F, 0x14],
    [0x24, 0x2A, 0x7F, 0x2A, 0x12],
    [0x23, 0x13, 0x08, 0x64, 0x62],
    [0x36, 0x49, 0x56, 0x20, 0x50],
    [0x00, 0x04, 0x03, 0x00, 0x00],
    [0x00, 0x1C, 0x22, 0x41, 0x00],
    [0x00, 0x41, 0x22, 0x1C, 0x00],
    [0x2A, 0x1C, 0x7F, 0x1C, 0x2A],
    [0x08, 0x08, 0x3E, 0x08, 0x08],
    [0x00, 0x50, 0x30, 0x00, 0x00],
    [0x08, 0x08, 0x08, 0x08, 0x08],
    [0x00, 0x60, 0x60, 0x00, 0x00],
    [0x20, 0x10, 0x08, 0x04, 0x02],
    [0x3E, 0x41, 0x41, 0x41, 0x3E],
    [0x00, 0x42, 0x7F, 0x40, 0x00],
    [0x42, 0x61, 0x51, 0x49, 0x46],
    [0x22, 0x41, 0x49, 0x49, 0x36],
    [0x18, 0x14, 0x12, 0x7F, 0x10],
    [0x27, 0x45, 0x45, 0x45, 0x39],
    [0x3E, 0x49, 0x49, 0x49, 0x32],
    [0x01, 0x71, 0x09, 0x05, 0x03],
    [0x36, 0x49, 0x49, 0x49, 0x36],
    [0x26, 0x49, 0x49, 0x49, 0x3E],
    [0x00, 0x36, 0x36, 0x00, 0x00],
    [0x00, 0x56, 0x36, 0x00, 0x00],
    [0x08, 0x14, 0x22, 0x41, 0x00],
    [0x14, 0x14, 0x14, 0x14, 0x14],
    [0x00, 0x41, 0x22, 0x14, 0x08],
    [0x02, 0x01, 0x51, 0x09, 0x06],
    [0x32, 0x49, 0x79, 0x41, 0x3E],
    [0x7E, 0x11, 0x11, 0x11, 0x7E],
    [0x7F, 0x49, 0x49, 0x49, 0x36],
    [0x3E, 0x41, 0x41, 0x41, 0x22],
    [0x7F, 0x41, 0x41, 0x22, 0x1C],
    [0x7F, 0x49, 0x49, 0x49, 0x41],
    [0x7F, 0x09, 0x09, 0x09, 0x01],
    [0x3E, 0x41, 0x49, 0x49, 0x7A],
    [0x7F, 0x08, 0x08, 0x08, 0x7F],
    [0x00, 0x41, 0x7F, 0x41, 0x00],
    [0x20, 0x40, 0x41, 0x3F, 0x01],
    [0x7F, 0x08, 0x14, 0x22, 0x41],
    [0x7F, 0x40, 0x40, 0x40, 0x40],
    [0x7F, 0x02, 0x0C, 0x02, 0x7F],
    [0x7F, 0x04, 0x08, 0x10, 0x7F],
    [0x3E, 0x41, 0x41, 0x41, 0x3E],
    [0x7F, 0x09, 0x09, 0x09, 0x06],
    [0x3E, 0x41, 0x51, 0x21, 0x5E],
    [0x7F, 0x09, 0x19, 0x29, 0x46],
    [0x46, 0x49, 0x49, 0x49, 0x31],
    [0x01, 0x01, 0x7F, 0x01, 0x01],
    [0x3F, 0x40, 0x40, 0x40, 0x3F],
    [0x1F, 0x20, 0x40, 0x20, 0x1F],
    [0x3F, 0x40, 0x38, 0x40, 0x3F],
    [0x63, 0x14, 0x08, 0x14, 0x63],
    [0x07, 0x08, 0x70, 0x08, 0x07],
    [0x61, 0x51, 0x49, 0x45, 0x43],
    [0x00, 0x7F, 0x41, 0x41, 0x00],
    [0x02, 0x04, 0x08, 0x10, 0x20],
    [0x00, 0x41, 0x41, 0x7F, 0x00],
    [0x04, 0x02, 0x01, 0x02, 0x04],
    [0x40, 0x40, 0x40, 0x40, 0x40],
    [0x00, 0x01, 0x02, 0x04, 0x00],
    [0x20, 0x54, 0x54, 0x54, 0x78],
    [0x7F, 0x48, 0x44, 0x44, 0x38],
    [0x38, 0x44, 0x44, 0x44, 0x20],
    [0x38, 0x44, 0x44, 0x48, 0x7F],
    [0x38, 0x54, 0x54, 0x54, 0x18],
    [0x08, 0x7E, 0x09, 0x01, 0x02],
    [0x0C, 0x52, 0x52, 0x52, 0x3E],
    [0x7F, 0x08, 0x04, 0x04, 0x78],
    [0x00, 0x44, 0x7D, 0x40, 0x00],
    [0x20, 0x40, 0x44, 0x3D, 0x00],
    [0x7F, 0x10, 0x28, 0x44, 0x00],
    [0x00, 0x41, 0x7F, 0x40, 0x00],
    [0x7C, 0x04, 0x18, 0x04, 0x78],
    [0x7C, 0x08, 0x04, 0x04, 0x78],
    [0x38, 0x44, 0x44, 0x44, 0x38],
    [0x7C, 0x14, 0x14, 0x14, 0x08],
    [0x08, 0x14, 0x14, 0x18, 0x7C],
    [0x7C, 0x08, 0x04, 0x04, 0x08],
    [0x48, 0x54, 0x54, 0x54, 0x20],
    [0x04, 0x3F, 0x44, 0x40, 0x20],
    [0x3C, 0x40, 0x40, 0x20, 0x7C],
    [0x1C, 0x20, 0x40, 0x20, 0x1C],
    [0x3C, 0x40, 0x30, 0x40, 0x3C],
    [0x44, 0x28, 0x10, 0x28, 0x44],
    [0x0C, 0x50, 0x50, 0x50, 0x3C],
    [0x44, 0x64, 0x54, 0x4C, 0x44],
    [0x00, 0x08, 0x36, 0x41, 0x00],
    [0x00, 0x00, 0x7F, 0x00, 0x00],
    [0x00, 0x41, 0x36, 0x08, 0x00],
    [0x08, 0x04, 0x08, 0x10, 0x08],
];

/// 5x7 symbols, one 5-bit number per row.
fn symbol(c: char) -> Option<[u8; 7]> {
    Some(match c {
        '×' => [0, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0],
        '÷' => [0, 0b00100, 0, 0b11111, 0, 0b00100, 0],
        '−' => [0, 0, 0, 0b01110, 0, 0, 0],
        'π' => [0, 0b11111, 0b01010, 0b01010, 0b01010, 0b01010, 0b10011],
        'θ' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b01110],
        'σ' => [0, 0, 0b01111, 0b10010, 0b10001, 0b10001, 0b01110],
        'Σ' => [0b11111, 0b10000, 0b01000, 0b00100, 0b01000, 0b10000, 0b11111],
        '√' => [0b00111, 0b00100, 0b00100, 0b00100, 0b10100, 0b01100, 0b00100],
        '∫' => [0b00110, 0b00101, 0b00100, 0b00100, 0b00100, 0b10100, 0b01100],
        '°' => [0b01100, 0b10010, 0b10010, 0b01100, 0, 0, 0],
        '∠' => [0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111, 0],
        '▶' => [0b10000, 0b11000, 0b11100, 0b11110, 0b11100, 0b11000, 0b10000],
        '◀' => [0b00001, 0b00011, 0b00111, 0b01111, 0b00111, 0b00011, 0b00001],
        '▲' => [0, 0, 0b00100, 0b01110, 0b11111, 0, 0],
        '▼' => [0, 0, 0b11111, 0b01110, 0b00100, 0, 0],
        'μ' => [0, 0b10001, 0b10001, 0b10011, 0b11101, 0b10000, 0b10000],
        'ħ' => [0b01000, 0b11100, 0b01000, 0b01110, 0b01001, 0b01001, 0b01001],
        'α' => [0, 0, 0b01101, 0b10010, 0b10010, 0b10010, 0b01101],
        'λ' => [0b01000, 0b00100, 0b00100, 0b01010, 0b01010, 0b10001, 0b10001],
        'ε' => [0, 0, 0b01110, 0b10000, 0b01100, 0b10000, 0b01110],
        'φ' => [0b00100, 0b01110, 0b10101, 0b10101, 0b10101, 0b01110, 0b00100],
        'γ' => [0, 0b10001, 0b01010, 0b01010, 0b00100, 0b00100, 0b00100],
        '∞' => [0, 0, 0b01010, 0b10101, 0b10101, 0b01010, 0],
        '⌟' => [0, 0, 0b00001, 0b00001, 0b00001, 0b11111, 0],
        '·' => [0, 0, 0b00100, 0b01110, 0b00100, 0, 0],
        '→' => [0, 0b00100, 0b00010, 0b11111, 0b00010, 0b00100, 0],
        'ⅈ' => [0b00011, 0, 0b01110, 0b00110, 0b01100, 0b01100, 0b01110],
        'ℯ' => [0, 0, 0b01110, 0b10011, 0b11110, 0b10000, 0b01110],
        XBAR => [0b11111, 0, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
        YBAR => [0b11111, 0, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110],
        XHAT => [0b00100, 0b01010, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
        YHAT => [0b00100, 0b01010, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110],
        SLOT => [0b10101, 0, 0b10001, 0, 0b10001, 0, 0b10101],
        PERMUTE => [0b11110, 0b11011, 0b11011, 0b11110, 0b11000, 0b11000, 0b11000],
        COMBINE => [0b01111, 0b11001, 0b11000, 0b11000, 0b11000, 0b11001, 0b01111],
        _ => return None,
    })
}

/// 3x5 glyphs, one octal digit per row.
fn tiny(c: char) -> Option<u32> {
    Some(match c {
        '0' => 0o75557,
        '1' => 0o26227,
        '2' => 0o71747,
        '3' => 0o71717,
        '4' => 0o55711,
        '5' => 0o74717,
        '6' => 0o74757,
        '7' => 0o71122,
        '8' => 0o75757,
        '9' => 0o75717,
        'A' => 0o25755,
        'B' => 0o65656,
        'C' => 0o34443,
        'D' => 0o65556,
        'E' => 0o74647,
        'F' => 0o74644,
        'G' => 0o34553,
        'H' => 0o55755,
        'I' => 0o72227,
        'J' => 0o11152,
        'K' => 0o55655,
        'L' => 0o44447,
        'M' => 0o57755,
        'N' => 0o65555,
        'O' => 0o25552,
        'P' | PERMUTE => 0o65644,
        'Q' => 0o25563,
        'R' => 0o65655,
        'S' => 0o34216,
        'T' => 0o72222,
        'U' => 0o55557,
        'V' => 0o55522,
        'W' => 0o55775,
        'X' => 0o55255,
        'Y' => 0o55222,
        'Z' => 0o71247,
        COMBINE => 0o34443,
        'a' => 0o03553,
        'b' => 0o44656,
        'c' => 0o03443,
        'd' => 0o11353,
        'e' | 'ℯ' => 0o02743,
        'f' => 0o12722,
        'g' => 0o35316,
        'h' => 0o44655,
        'i' | 'ⅈ' => 0o20222,
        'j' => 0o10152,
        'k' => 0o45665,
        'l' => 0o62227,
        'm' => 0o07755,
        'n' => 0o06555,
        'o' => 0o02552,
        'p' => 0o06564,
        'q' => 0o03531,
        'r' => 0o05644,
        's' => 0o03636,
        't' => 0o27223,
        'u' => 0o05557,
        'v' => 0o05552,
        'w' => 0o05577,
        'x' => 0o05225,
        'y' => 0o05316,
        'z' => 0o07247,
        '+' => 0o02720,
        '-' | '−' => 0o00700,
        '×' => 0o05250,
        '÷' => 0o20702,
        '.' => 0o00002,
        ',' => 0o00024,
        '(' => 0o12221,
        ')' => 0o42224,
        '=' => 0o07070,
        '°' => 0o25200,
        '!' => 0o22202,
        ':' => 0o02020,
        ';' => 0o02024,
        '/' => 0o11244,
        '%' => 0o51245,
        '\'' => 0o22000,
        '"' => 0o55000,
        '^' => 0o25000,
        '√' => 0o11152,
        'π' => 0o07555,
        '∠' => 0o01247,
        '·' => 0o00200,
        '▶' => 0o46764,
        '#' => 0o57575,
        '∞' => 0o07570,
        ' ' => 0,
        SLOT => 0o50505,
        _ => return None,
    })
}

pub fn glyph(c: char, small: bool) -> Bmp {
    if small {
        if let Some(g) = tiny(c) {
            let mut b = Bmp::new(4, 5, 2);
            for y in 0..5 {
                let row = g >> (3 * (4 - y)) & 7;
                for x in 0..3 {
                    b.set(x, y, row >> (2 - x) & 1 == 1);
                }
            }
            return b;
        }
    }
    let mut b = Bmp::new(6, 7, 3);
    if let Some(rows) = symbol(c) {
        for (y, r) in rows.iter().enumerate() {
            for x in 0..5 {
                b.set(x, y as i32, r >> (4 - x) & 1 == 1);
            }
        }
    } else {
        let i = (c as usize).checked_sub(0x20).filter(|i| *i < FONT.len()).unwrap_or(31);
        for (x, col) in FONT[i].iter().enumerate() {
            for y in 0..7 {
                b.set(x as i32, y, col >> y & 1 == 1);
            }
        }
    }
    b
}

/// Place bitmaps side by side, aligned on their axes.
pub fn hcat(items: &[Bmp]) -> Bmp {
    let up = items.iter().map(|b| b.ax).max().unwrap_or(0).max(0);
    let h = items.iter().map(|b| up - b.ax + b.h).max().unwrap_or(0).max(up + 1);
    let mut out = Bmp::new(items.iter().map(|b| b.w).sum(), h, up);
    let mut x = 0;
    for b in items {
        out.blit(b, x, up - b.ax);
        x += b.w;
    }
    out
}

/// Raise `b` as a superscript next to something `up` rows above the axis.
fn raise(mut b: Bmp, up: i32) -> Bmp {
    b.ax = up - 3 + b.h;
    b
}

/// Text with `^{...}` superscripts and `_{...}` subscripts.
pub fn text(s: &str, small: bool) -> Bmp {
    let mut items = vec![];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if (c == '^' || c == '_') && it.peek() == Some(&'{') {
            it.next();
            let inner: String = it.by_ref().take_while(|c| *c != '}').collect();
            let mut b = text(&inner, true);
            if c == '^' {
                b = raise(b, if small { 2 } else { 3 });
            } else {
                b.ax = 0;
            }
            items.push(b);
        } else {
            items.push(glyph(c, small));
        }
    }
    if items.is_empty() {
        return Bmp::new(0, if small { 5 } else { 7 }, if small { 2 } else { 3 });
    }
    hcat(&items)
}

pub fn fraction(n: &Bmp, d: &Bmp) -> Bmp {
    let w = n.w.max(d.w) + 1;
    let mut b = Bmp::new(w + 1, n.h + d.h + 3, n.h + 1);
    b.blit(n, (w - n.w + 1) / 2, 0);
    b.fill(0, n.h + 1, w, 1, true);
    b.blit(d, (w - d.w + 1) / 2, n.h + 3);
    b
}

pub fn radical(x: &Bmp, index: Option<&Bmp>) -> Bmp {
    let lead = index.map_or(0, |i| (i.w - 2).max(0));
    // The index sits above the short arm of the sign.
    let rise = index.map_or(0, |i| (i.h + 3 - (x.h + 2)).max(0));
    let mut b = Bmp::new(lead + x.w + 6, x.h + 2 + rise, x.ax + 2 + rise);
    let (l, t, bot) = (lead, rise, rise + x.h + 1);
    b.fill(l + 3, t, 1, x.h + 2, true);
    b.set(l + 2, bot - 1, true);
    b.set(l + 1, bot - 2, true);
    b.set(l, bot - 1, true);
    b.fill(l + 3, t, x.w + 2, 1, true);
    b.blit(x, l + 5, t + 2);
    if let Some(i) = index {
        b.blit(i, 0, bot - 3 - i.h);
    }
    b
}

/// A parenthesis covering `up` rows above and `down` rows below the axis.
fn paren(open: bool, up: i32, down: i32, small: bool) -> Bmp {
    let (min, c) = (if small { 2 } else { 3 }, if open { '(' } else { ')' });
    if up <= min && down <= min {
        return glyph(c, small);
    }
    let h = up + down + 1;
    let mut b = Bmp::new(4, h, up);
    let (stem, tip) = if open { (0, 1) } else { (2, 1) };
    b.fill(stem, 1, 1, h - 2, true);
    b.set(tip, 0, true);
    b.set(tip, h - 1, true);
    b
}

pub fn bars(x: &Bmp) -> Bmp {
    let mut b = Bmp::new(x.w + 5, x.h, x.ax);
    b.fill(1, 0, 1, x.h, true);
    b.fill(x.w + 3, 0, 1, x.h, true);
    b.blit(x, 3, 0);
    b
}

fn wrap(x: Bmp, small: bool) -> [Bmp; 3] {
    let down = x.h - x.ax - 1;
    [paren(true, x.ax, down, small), x.clone(), paren(false, x.ax, down, small)]
}

#[derive(Clone, Copy)]
pub struct Style {
    pub small: bool,
    /// Comma as decimal mark, with `;` separating arguments.
    pub comma: bool,
}

type Cursor<'a> = Option<(&'a [(usize, usize)], usize)>;

/// Lay out a row of nodes, optionally with the text cursor in it.
pub fn row(nodes: &[Node], st: Style, cur: Cursor) -> Bmp {
    let half = if st.small { 2 } else { 3 };
    let here = match cur {
        Some(([], p)) => Some(p),
        _ => None,
    };
    if nodes.is_empty() {
        let mut b = Bmp::new(0, 2 * half + 1, half);
        if here.is_some() {
            b.cur = Some((0, 0, b.h));
        }
        return b;
    }
    let mut out = vec![Bmp::default(); nodes.len()];
    sequence(nodes, 0, nodes.len(), st, cur, &mut out);
    let mut b = hcat(&out);
    if let Some(p) = here {
        let x: i32 = out[..p.min(out.len())].iter().map(|b| b.w).sum();
        b.cur = Some((x - 1, b.ax - half, 2 * half + 1));
    }
    b
}

/// A template slot: like `row`, but an empty one shows a dotted box.
fn slot(nodes: &[Node], st: Style, cur: Cursor) -> Bmp {
    if !nodes.is_empty() {
        return row(nodes, st, cur);
    }
    let mut b = glyph(SLOT, st.small);
    if cur.is_some() {
        b.cur = Some((1, 0, b.h));
    }
    b
}

fn opens(n: &Node) -> bool {
    matches!(n, Node::T(T::LP | T::Fn(_) | T::PowL | T::RootL))
}

fn sequence(n: &[Node], from: usize, to: usize, st: Style, cur: Cursor, out: &mut [Bmp]) {
    let mut i = from;
    while i < to {
        let up = if i > 0 { out[i - 1].ax } else { 0 }.max(if st.small { 2 } else { 3 });
        match &n[i] {
            node if opens(node) => {
                let mut depth = 1;
                let mut j = i + 1;
                while j < to {
                    depth += opens(&n[j]) as i32 - (n[j] == Node::T(T::RP)) as i32;
                    if depth == 0 {
                        break;
                    }
                    j += 1;
                }
                sequence(n, i + 1, j, st, cur, out);
                let inner = hcat(&out[i + 1..j]);
                let (u, d) = (inner.ax, inner.h - inner.ax - 1);
                let Node::T(t) = node else { unreachable!() };
                let name = token(*t);
                let mut head = text(name.strip_suffix('(').unwrap_or(""), st.small);
                if name == "(" {
                    head.w = 0;
                    head.px.clear();
                }
                out[i] = hcat(&[head, paren(true, u, d, st.small)]);
                if j < to {
                    out[j] = paren(false, u, d, st.small);
                }
                i = j;
            }
            Node::T(t @ (T::Sq | T::Cube | T::Inv)) => {
                let s = match t {
                    T::Sq => "2",
                    T::Cube => "3",
                    _ => "-1",
                };
                out[i] = raise(text(s, true), up);
            }
            Node::T(T::Dot) => out[i] = glyph(if st.comma { ',' } else { '.' }, st.small),
            Node::T(T::Comma) => out[i] = glyph(if st.comma { ';' } else { ',' }, st.small),
            Node::T(t) => out[i] = text(&token(*t), st.small),
            Node::B(k, s) => {
                let sub = |j: usize| match cur {
                    Some((path, p)) if !path.is_empty() && path[0] == (i, j) => Some((&path[1..], p)),
                    _ => None,
                };
                let part = |j: usize, small: bool| slot(&s[j], Style { small, ..st }, sub(j));
                out[i] = match k {
                    K::Pow => raise(part(0, true), up),
                    _ => template(*k, st.small, &part),
                };
            }
        }
        i += 1;
    }
}

fn template(k: K, small: bool, part: &dyn Fn(usize, bool) -> Bmp) -> Bmp {
    let up = if small { 2 } else { 3 };
    match k {
        K::Frac => fraction(&part(0, small), &part(1, small)),
        K::Mixed => hcat(&[part(0, small), fraction(&part(1, small), &part(2, small))]),
        K::Sqrt => radical(&part(0, small), None),
        K::Cbrt => radical(&part(0, small), Some(&glyph('3', true))),
        K::Root => radical(&part(1, small), Some(&part(0, true))),
        K::Abs => bars(&part(0, small)),
        K::Pow => part(0, true),
        K::TenP => hcat(&[text("10", small), raise(part(0, true), up)]),
        K::EP => hcat(&[text("ℯ", small), raise(part(0, true), up)]),
        K::LogB => {
            let mut base = part(0, true);
            base.ax = 0;
            let [l, x, r] = wrap(part(1, small), small);
            hcat(&[text("log", small), base, l, x, r])
        }
        K::Diff => {
            let [l, x, r] = wrap(part(0, small), small);
            let mut at = hcat(&[text("x=", true), part(1, true)]);
            let down = x.h - x.ax - 1;
            at.ax = -(down - 2).max(0);
            let mut bar = Bmp::new(2, x.h + 3, x.ax);
            bar.fill(0, 0, 1, x.h + 3, true);
            hcat(&[fraction(&text("d", true), &text("dx", true)), l, x, r, bar, at])
        }
        K::Int => {
            let (f, lo, hi) = (part(0, small), part(1, true), part(2, true));
            let (u, d) = (f.ax.max(5), (f.h - f.ax - 1).max(5));
            let mut sign = Bmp::new(5, u + d + 1, u);
            sign.fill(2, 1, 1, u + d - 1, true);
            sign.set(3, 0, true);
            sign.set(4, 1, true);
            sign.set(1, u + d, true);
            sign.set(0, u + d - 1, true);
            // Limits hang to the right of the sign's ends.
            let mut lim = Bmp::new(lo.w.max(hi.w + 1), u + d + 1 + hi.h, u + hi.h);
            lim.h += (lo.h - 2).max(0);
            lim.px.resize((lim.w * lim.h) as usize, false);
            lim.blit(&hi, 1, 1);
            lim.blit(&lo, 0, hi.h + u + d - 1);
            hcat(&[sign, lim, f, text("dx", small)])
        }
        K::Sum => {
            let (lo, hi) = (hcat(&[text("x=", true), part(1, true)]), part(2, true));
            let sign = glyph('Σ', false);
            let w = lo.w.max(hi.w).max(sign.w);
            let mut b = Bmp::new(w, hi.h + lo.h + 9, hi.h + 4);
            b.blit(&hi, (w - hi.w) / 2, 0);
            b.blit(&sign, (w - sign.w) / 2, hi.h + 1);
            b.blit(&lo, (w - lo.w) / 2, hi.h + 9);
            let [l, x, r] = wrap(part(0, small), small);
            hcat(&[b, l, x, r])
        }
    }
}

/// Display text of a token, in `text` markup.
pub fn token(t: T) -> String {
    let s = match t {
        T::Digit(d) => return char::from_digit(d as u32, 16).unwrap().to_ascii_uppercase().into(),
        T::Var(c) | T::Base(c) => return c.into(),
        T::Const(c) => tables::CONSTANTS[c as usize - 1].0,
        T::Conv(c) => return tables::conversion_label(c),
        T::Mat(i) => ["MatA", "MatB", "MatC", "MatAns"][i as usize],
        T::Vct(i) => ["VctA", "VctB", "VctC", "VctAns"][i as usize],
        T::Dot => ".",
        T::Exp => "_{×10}",
        T::Add => "+",
        T::Sub => "-",
        T::Mul => "×",
        T::Div => "÷",
        T::Neg => "−",
        T::LP => "(",
        T::RP => ")",
        T::Comma => ",",
        T::Eq => "=",
        T::Colon => ":",
        T::Sq => "^{2}",
        T::Cube => "^{3}",
        T::Inv => "^{-1}",
        T::Fact => "!",
        T::Pct => "%",
        T::Dms | T::DegU => "°",
        T::RadU => "^{r}",
        T::GraU => "^{g}",
        T::Npr => return PERMUTE.into(),
        T::Ncr => return COMBINE.into(),
        T::Angle => "∠",
        T::DotP => "·",
        T::FracL => "⌟",
        T::PowL => "^(",
        T::RootL => "^{x}√(",
        T::Ans => "Ans",
        T::Pi => "π",
        T::E => "ℯ",
        T::I => "ⅈ",
        T::Ran => "Ran#",
        T::And => " and ",
        T::Or => " or ",
        T::Xor => " xor ",
        T::Xnor => " xnor ",
        T::ToRect => "▶a+bⅈ",
        T::ToPolar => "▶r∠θ",
        T::Est(e) => match e {
            Est::X => return XHAT.into(),
            Est::X1 => return format!("{XHAT}_{{1}}"),
            Est::X2 => return format!("{XHAT}_{{2}}"),
            Est::Y => return YHAT.into(),
            Est::T => "▶t",
        },
        T::Stat(s) => match s {
            S::SumX2 => "Σx^{2}",
            S::SumX => "Σx",
            S::SumY2 => "Σy^{2}",
            S::SumY => "Σy",
            S::SumXY => "Σxy",
            S::SumX3 => "Σx^{3}",
            S::SumX2Y => "Σx^{2}y",
            S::SumX4 => "Σx^{4}",
            S::N => "n",
            S::MeanX => return XBAR.into(),
            S::PopX => "xσ_{n}",
            S::SmpX => "xσ_{n-1}",
            S::MeanY => return YBAR.into(),
            S::PopY => "yσ_{n}",
            S::SmpY => "yσ_{n-1}",
            S::MinX => "minX",
            S::MaxX => "maxX",
            S::MinY => "minY",
            S::MaxY => "maxY",
            S::RegA => "A",
            S::RegB => "B",
            S::RegC => "C",
            S::RegR => "r",
        },
        T::Fn(f) => match f {
            F::Sin => "sin(",
            F::Cos => "cos(",
            F::Tan => "tan(",
            F::Asin => "sin^{-1}(",
            F::Acos => "cos^{-1}(",
            F::Atan => "tan^{-1}(",
            F::Sinh => "sinh(",
            F::Cosh => "cosh(",
            F::Tanh => "tanh(",
            F::Asinh => "sinh^{-1}(",
            F::Acosh => "cosh^{-1}(",
            F::Atanh => "tanh^{-1}(",
            F::Log => "log(",
            F::Ln => "ln(",
            F::TenP => "10^(",
            F::EP => "ℯ^(",
            F::Sqrt => "√(",
            F::Cbrt => "^{3}√(",
            F::Abs => "Abs(",
            F::Rnd => "Rnd(",
            F::Pol => "Pol(",
            F::Rec => "Rec(",
            F::Int => "∫(",
            F::Diff => "d/dx(",
            F::Sum => "Σ(",
            F::Arg => "arg(",
            F::Conjg => "Conjg(",
            F::Det => "det(",
            F::Trn => "Trn(",
            F::Not => "Not(",
            F::Neg => "Neg(",
            F::ProbP => "P(",
            F::ProbQ => "Q(",
            F::ProbR => "R(",
        },
    };
    s.into()
}
