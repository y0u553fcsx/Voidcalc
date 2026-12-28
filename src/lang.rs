//! The interface in ten languages. `t` gives the current language's text for an English
//! string, from the columns of `assets/languages.txt`, or the English itself.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Code, name in the language itself, and Windows' primary language number.
pub const LANGS: [(&str, &str, u16); 10] = [
    ("en", "English", 0x09),
    ("ar", "العربية", 0x01),
    ("zh", "中文（简体）", 0x04),
    ("es", "Español", 0x0a),
    ("fr", "Français", 0x0c),
    ("de", "Deutsch", 0x07),
    ("pt", "Português", 0x16),
    ("ru", "Русский", 0x19),
    ("ja", "日本語", 0x11),
    ("tr", "Türkçe", 0x1f),
];
const ARABIC: usize = 1;
const TABLE: &str = include_str!("../assets/languages.txt");
/// English for the entries that are patterns rather than text.
const PATTERNS: [(&str, &str); 8] = [
    ("#year", "{n} year/{n} years"),
    ("#month", "{n} month/{n} months"),
    ("#week", "{n} week/{n} weeks"),
    ("#day", "{n} day/{n} days"),
    ("#list", ", "),
    ("#long", "{w}, {d} {m} {y}"),
    ("#short", "{d} {m} {y}"),
    ("#title", "{m} {y}"),
];

type Map = HashMap<&'static str, &'static str>;

thread_local! {
    static CURRENT: Cell<usize> = const { Cell::new(0) };
}

/// Show the interface in this language from now on, on this thread.
pub fn set(lang: usize) {
    CURRENT.with(|c| c.set(lang.min(LANGS.len() - 1)));
}
pub fn get() -> usize {
    CURRENT.with(Cell::get)
}
pub fn rtl() -> bool {
    get() == ARABIC
}

fn map(lang: usize) -> &'static Map {
    static MAPS: [OnceLock<Map>; LANGS.len()] = [const { OnceLock::new() }; LANGS.len()];
    MAPS[lang].get_or_init(|| {
        if lang == 0 {
            return PATTERNS.into_iter().collect();
        }
        let line = |l: &'static str| Some((l.split('|').next()?, l.split('|').nth(lang)?));
        TABLE.lines().filter_map(line).collect()
    })
}

/// `s` in the current language.
pub fn t(s: &'static str) -> &'static str {
    map(get()).get(s).copied().unwrap_or(s)
}
/// The translation of a text that may not have one.
pub fn find(s: &str) -> &str {
    map(get()).get(s).copied().unwrap_or(s)
}
/// `t` with the placeholders filled in.
pub fn tf(s: &'static str, with: &[(&str, &str)]) -> String {
    let mut out = t(s).to_string();
    for (k, v) in with {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}
/// The form of a counted noun that goes with `n`.
pub fn count(what: &'static str, n: i64) -> String {
    let i = match LANGS[get()].0 {
        "ar" => match (n, n % 100) {
            (1, _) => 0,
            (2, _) => 1,
            (_, 3..=10) => 2,
            _ => 3,
        },
        "ru" => match (n % 10, n % 100) {
            (_, 11..=14) => 2,
            (1, _) => 0,
            (2..=4, _) => 1,
            _ => 2,
        },
        "fr" => (n > 1) as usize,
        _ => (n != 1) as usize,
    };
    let forms: Vec<&str> = t(what).split('/').collect();
    forms[i.min(forms.len() - 1)].replace("{n}", &n.to_string())
}
/// A month's name on its own, or inside a date where some languages change it.
pub fn month(name: &'static str, in_date: bool) -> &'static str {
    let mut forms = t(name).split('/');
    let first = forms.next().unwrap_or(name);
    if in_date {
        forms.next().unwrap_or(first)
    } else {
        first
    }
}

/// Every English string with its translations, for the tests.
pub fn table() -> impl Iterator<Item = Vec<&'static str>> {
    TABLE.lines().map(|l| l.split('|').collect())
}

// ------------------------------------------------------------------ Arabic

fn arabic(c: char) -> bool {
    matches!(c, '\u{600}'..='\u{6ff}')
}

/// First presentation form of a letter and how many it has.
fn forms(c: char) -> Option<(u32, u32)> {
    const LETTERS: &str = "ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوىي";
    const TWO: &str = "آأؤإاةدذرزوى";
    let mut at = 0xfe80;
    for l in LETTERS.chars() {
        let n = match l {
            'ء' => 1,
            l if TWO.contains(l) => 2,
            _ => 4,
        };
        if l == c {
            return Some((at, n));
        }
        at += n;
    }
    None
}

/// Joined letter shapes, still in reading order. Vowel marks are left out.
fn join(s: &str) -> Vec<char> {
    let s: Vec<char> = s.chars().filter(|c| !matches!(c, '\u{64b}'..='\u{652}')).collect();
    let both = |c: Option<&char>| c.and_then(|c| forms(*c)).is_some_and(|f| f.1 == 4);
    let any = |c: Option<&char>| c.and_then(|c| forms(*c)).is_some_and(|f| f.1 > 1);
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        let before = i > 0 && both(s.get(i - 1));
        let ligature = match (s[i], s.get(i + 1)) {
            ('ل', Some('آ')) => 0xfef5,
            ('ل', Some('أ')) => 0xfef7,
            ('ل', Some('إ')) => 0xfef9,
            ('ل', Some('ا')) => 0xfefb,
            _ => 0,
        };
        let code = if ligature > 0 {
            i += 1;
            ligature + before as u32
        } else {
            match forms(s[i]) {
                Some((at, 4)) => at + before as u32 + 2 * any(s.get(i + 1)) as u32,
                Some((at, 2)) => at + before as u32,
                Some((at, _)) => at,
                None => s[i] as u32,
            }
        };
        out.extend(char::from_u32(code));
        i += 1;
    }
    out
}

/// Text ready to draw from left to right: Arabic letters joined and put in visual order.
/// Anything without Arabic comes back unchanged.
pub fn shape(s: &str) -> Cow<'_, str> {
    if !s.chars().any(arabic) {
        return Cow::Borrowed(s);
    }
    let s = join(s);
    let strong = |c: char| c.is_alphanumeric() && !arabic(c) && !matches!(c, '\u{fe70}'..='\u{feff}');
    let mut runs: Vec<String> = vec![];
    let mut i = 0;
    while i < s.len() {
        if !strong(s[i]) {
            // One character at a time puts the whole stretch in reverse.
            runs.push(match s[i] {
                '(' => ')',
                ')' => '(',
                c => c,
            }.to_string());
            i += 1;
            continue;
        }
        // Latin letters and digits, with whatever stands between them, keep their order.
        let next = |i: usize| (i..s.len()).find(|j| s[*j] != ' ' && !".,:/×-°(".contains(s[*j]));
        let mut end = i + 1;
        while let Some(j) = next(end).filter(|j| strong(s[*j])) {
            end = j + 1;
        }
        let open = s[i..end].iter().filter(|c| **c == '(').count();
        if open > 0 && s.get(end) == Some(&')') {
            end += 1;
        }
        runs.push(s[i..end].iter().collect());
        i = end;
    }
    runs.reverse();
    Cow::Owned(runs.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_is_joined_and_reversed() {
        // seen-initial, lam-alef-final, meem-isolated, read from the right.
        assert_eq!(shape("سلام"), "\u{fee1}\u{fefc}\u{feb3}");
        assert_eq!(shape("في 12/5"), "12/5 \u{fef2}\u{fed3}");
        assert_eq!(shape("د f(x)"), "f(x) \u{fea9}");
        assert_eq!(shape("(MIT) د"), "\u{fea9} (MIT)");
        assert_eq!(shape("plain"), "plain");
    }
    #[test]
    fn counted_nouns() {
        set(7);
        assert_eq!([1, 3, 5, 11, 21].map(|n| count("#day", n)), ["1 день", "3 дня", "5 дней", "11 дней", "21 день"]);
        set(0);
        assert_eq!(count("#day", 1) + &count("#list", 1) + &count("#day", 2), "1 day, 2 days");
        assert_eq!(month("May", true), "May");
    }
}
