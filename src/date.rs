//! Calendar arithmetic for the date calculator (proleptic Gregorian).

use crate::lang::{count, month, t, tf};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];
const DAYS: [&str; 7] =
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

pub const MIN_YEAR: i32 = 1601;
pub const MAX_YEAR: i32 = 9999;

pub fn month_len(y: i32, m: u32) -> u32 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    pub fn new(y: i32, m: u32, d: u32) -> Date {
        let y = y.clamp(MIN_YEAR, MAX_YEAR);
        Date { y, m, d: d.clamp(1, month_len(y, m)) }
    }
    /// Days since 1970-01-01.
    pub fn number(self) -> i64 {
        let y = self.y as i64 - (self.m <= 2) as i64;
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let doy = (153 * ((self.m as i64 + 9) % 12) + 2) / 5 + self.d as i64 - 1;
        era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
    }
    pub fn from_number(n: i64) -> Date {
        let z = n + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + (m <= 2) as i64;
        Date { y: y as i32, m: m as u32, d: (doy - (153 * mp + 2) / 5 + 1) as u32 }
    }
    pub fn today() -> Date {
        let s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Date::from_number((s as i64 + local_offset()) / 86_400)
    }
    /// 0 is Monday.
    pub fn weekday(self) -> usize {
        (self.number() + 3).rem_euclid(7) as usize
    }
    pub fn add_months(self, n: i32) -> Date {
        let t = self.y * 12 + self.m as i32 - 1 + n;
        Date::new(t.div_euclid(12), t.rem_euclid(12) as u32 + 1, self.d)
    }
    /// Move by years and months first, then by days, staying in the supported range.
    pub fn shift(self, y: i32, m: i32, d: i64) -> Date {
        let lo = Date::new(MIN_YEAR, 1, 1).number();
        let hi = Date::new(MAX_YEAR, 12, 31).number();
        Date::from_number((self.add_months(y * 12 + m).number() + d).clamp(lo, hi))
    }
    pub fn long(self) -> String {
        self.write("#long")
    }
    /// Without the day of the week.
    pub fn short(self) -> String {
        self.write("#short")
    }
    fn write(self, pattern: &'static str) -> String {
        let m = month(MONTHS[self.m as usize - 1], true);
        let (d, y) = (self.d.to_string(), self.y.to_string());
        tf(pattern, &[("w", t(DAYS[self.weekday()])), ("d", &d), ("m", m), ("y", &y)])
    }
}

/// Years, months, weeks and days between two dates, in either order.
pub fn difference(a: Date, b: Date) -> [i64; 4] {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let mut months = (b.y - a.y) * 12 + b.m as i32 - a.m as i32;
    if a.add_months(months) > b {
        months -= 1;
    }
    let days = b.number() - a.add_months(months).number();
    [months as i64 / 12, months as i64 % 12, days / 7, days % 7]
}

pub fn difference_text(a: Date, b: Date) -> String {
    let units = ["#year", "#month", "#week", "#day"];
    let parts: Vec<String> =
        difference(a, b).iter().zip(units).filter(|(n, _)| **n > 0).map(|(n, u)| count(u, *n)).collect();
    if parts.is_empty() {
        t("Same dates").into()
    } else {
        parts.join(t("#list"))
    }
}

/// Seconds to add to UTC for local time.
#[cfg(windows)]
fn local_offset() -> i64 {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime([u16; 8]);
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(t: *mut SystemTime);
        fn GetSystemTime(t: *mut SystemTime);
    }
    let seconds = |t: &SystemTime| {
        let [y, m, _, d, h, min, ..] = t.0;
        let day = Date { y: y as i32, m: m as u32, d: d as u32 }.number();
        day * 86_400 + h as i64 * 3600 + min as i64 * 60
    };
    let (mut l, mut u) = (SystemTime::default(), SystemTime::default());
    // SAFETY: both calls only fill in the 16-byte structure they are given.
    unsafe {
        GetSystemTime(&mut u);
        GetLocalTime(&mut l);
    }
    seconds(&l) - seconds(&u)
}

#[cfg(not(windows))]
fn local_offset() -> i64 {
    0
}
