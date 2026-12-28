//! Unit and currency conversion.

use std::collections::BTreeMap;

use crate::num::{format_dec, Digits};

pub struct Unit {
    pub name: &'static str,
    /// Size in the category's base unit.
    pub size: f64,
}

pub struct Category {
    pub name: &'static str,
    pub icon: &'static str,
    pub units: &'static [Unit],
    /// Units shown first.
    pub start: (usize, usize),
}

const fn u(name: &'static str, size: f64) -> Unit {
    Unit { name, size }
}

const PI: f64 = std::f64::consts::PI;
pub const TEMPERATURE: usize = 4;

/// Category 0 is currency, whose units come from the downloaded rates.
pub const CATEGORIES: [Category; 14] = [
    Category { name: "Currency", icon: "currency", units: &[], start: (0, 0) },
    Category {
        name: "Volume",
        icon: "volume",
        start: (0, 11),
        units: &[
            u("Milliliters", 1e-3),
            u("Cubic centimeters", 1e-3),
            u("Liters", 1.0),
            u("Cubic meters", 1000.0),
            u("Teaspoons (US)", 0.00492892159375),
            u("Tablespoons (US)", 0.01478676478125),
            u("Fluid ounces (US)", 0.0295735295625),
            u("Cups (US)", 0.2365882365),
            u("Pints (US)", 0.473176473),
            u("Quarts (US)", 0.946352946),
            u("Gallons (US)", 3.785411784),
            u("Cubic inches", 0.016387064),
            u("Cubic feet", 28.316846592),
            u("Cubic yards", 764.554857984),
            u("Fluid ounces (UK)", 0.0284130625),
            u("Pints (UK)", 0.56826125),
            u("Gallons (UK)", 4.54609),
        ],
    },
    Category {
        name: "Length",
        icon: "length",
        start: (3, 6),
        units: &[
            u("Nanometers", 1e-9),
            u("Micrometers", 1e-6),
            u("Millimeters", 1e-3),
            u("Centimeters", 1e-2),
            u("Meters", 1.0),
            u("Kilometers", 1000.0),
            u("Inches", 0.0254),
            u("Feet", 0.3048),
            u("Yards", 0.9144),
            u("Miles", 1609.344),
            u("Nautical miles", 1852.0),
            u("Astronomical units", 149_597_870_700.0),
            u("Light-years", 9_460_730_472_580_800.0),
        ],
    },
    Category {
        name: "Weight and mass",
        icon: "weight",
        start: (4, 9),
        units: &[
            u("Carats", 0.0002),
            u("Milligrams", 1e-6),
            u("Centigrams", 1e-5),
            u("Grams", 1e-3),
            u("Kilograms", 1.0),
            u("Metric tonnes", 1000.0),
            u("Grains", 0.00006479891),
            u("Troy ounces", 0.0311034768),
            u("Ounces", 0.028349523125),
            u("Pounds", 0.45359237),
            u("Stone", 6.35029318),
            u("Short tons (US)", 907.18474),
            u("Long tons (UK)", 1016.0469088),
        ],
    },
    Category {
        name: "Temperature",
        icon: "temperature",
        start: (0, 1),
        units: &[u("Celsius", 1.0), u("Fahrenheit", 1.0), u("Kelvin", 1.0)],
    },
    Category {
        name: "Energy",
        icon: "energy",
        start: (0, 4),
        units: &[
            u("Joules", 1.0),
            u("Kilojoules", 1000.0),
            u("Electronvolts", 1.602176634e-19),
            u("Thermal calories", 4.184),
            u("Food calories", 4184.0),
            u("Watt-hours", 3600.0),
            u("Kilowatt-hours", 3_600_000.0),
            u("Foot-pounds", 1.3558179483314),
            u("British thermal units", 1055.05585262),
        ],
    },
    Category {
        name: "Area",
        icon: "area",
        start: (2, 7),
        units: &[
            u("Square millimeters", 1e-6),
            u("Square centimeters", 1e-4),
            u("Square meters", 1.0),
            u("Hectares", 1e4),
            u("Square kilometers", 1e6),
            u("Feddans", 4200.833333333333),
            u("Square inches", 0.00064516),
            u("Square feet", 0.09290304),
            u("Square yards", 0.83612736),
            u("Acres", 4046.8564224),
            u("Square miles", 2_589_988.110336),
        ],
    },
    Category {
        name: "Speed",
        icon: "speed",
        start: (2, 4),
        units: &[
            u("Centimeters per second", 0.01),
            u("Meters per second", 1.0),
            u("Kilometers per hour", 1.0 / 3.6),
            u("Feet per second", 0.3048),
            u("Miles per hour", 0.44704),
            u("Knots", 1852.0 / 3600.0),
            u("Mach (at 15 °C)", 340.294),
        ],
    },
    Category {
        name: "Time",
        icon: "time",
        start: (4, 3),
        units: &[
            u("Microseconds", 1e-6),
            u("Milliseconds", 1e-3),
            u("Seconds", 1.0),
            u("Minutes", 60.0),
            u("Hours", 3600.0),
            u("Days", 86_400.0),
            u("Weeks", 604_800.0),
            u("Years", 31_557_600.0),
        ],
    },
    Category {
        name: "Power",
        icon: "power",
        start: (1, 3),
        units: &[
            u("Watts", 1.0),
            u("Kilowatts", 1000.0),
            u("Megawatts", 1e6),
            u("Horsepower (US)", 745.69987158227),
            u("Horsepower (metric)", 735.49875),
            u("Foot-pounds/minute", 0.022596965805523),
            u("BTUs/minute", 17.584264210333),
        ],
    },
    Category {
        name: "Data",
        icon: "data",
        start: (5, 7),
        units: &[
            u("Bits", 0.125),
            u("Bytes", 1.0),
            u("Kilobytes", 1e3),
            u("Kibibytes", 1024.0),
            u("Megabits", 125_000.0),
            u("Megabytes", 1e6),
            u("Mebibytes", 1_048_576.0),
            u("Gigabytes", 1e9),
            u("Gibibytes", 1_073_741_824.0),
            u("Gigabits", 1.25e8),
            u("Terabytes", 1e12),
            u("Tebibytes", 1_099_511_627_776.0),
        ],
    },
    Category {
        name: "Pressure",
        icon: "pressure",
        start: (0, 1),
        units: &[
            u("Atmospheres", 101_325.0),
            u("Bars", 1e5),
            u("Pascals", 1.0),
            u("Kilopascals", 1000.0),
            u("Millimeters of mercury", 133.322387415),
            u("Pounds per square inch", 6894.757293168),
        ],
    },
    Category {
        name: "Angle",
        icon: "angle",
        start: (0, 1),
        units: &[u("Degrees", PI / 180.0), u("Radians", 1.0), u("Gradians", PI / 200.0)],
    },
    Category {
        name: "Fuel use",
        icon: "fuel",
        start: (0, 1),
        // Held as litres per 100 km; the others are reciprocal.
        units: &[u("Liters per 100 km", 0.0), u("Miles per gallon (US)", 235.214583333), u("Miles per gallon (UK)", 282.480936332), u("Kilometers per liter", 100.0)],
    },
];

pub fn convert(cat: usize, from: usize, to: usize, v: f64) -> f64 {
    if from == to {
        return v;
    }
    let units = CATEGORIES[cat].units;
    if cat == TEMPERATURE {
        let c = match from {
            1 => (v - 32.0) * 5.0 / 9.0,
            2 => v - 273.15,
            _ => v,
        };
        return match to {
            1 => c * 9.0 / 5.0 + 32.0,
            2 => c + 273.15,
            _ => c,
        };
    }
    if CATEGORIES[cat].icon == "fuel" {
        // Every unit but the first is its size divided by litres per 100 km.
        let swap = |i: usize, v: f64| match units[i].size {
            0.0 => v,
            s if v != 0.0 => s / v,
            _ => 0.0,
        };
        return swap(to, swap(from, v));
    }
    v * units[from].size / units[to].size
}

/// Exchange rates per US dollar.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Rates {
    pub date: String,
    /// When they were published, in Unix seconds.
    pub time: u64,
    pub per_usd: BTreeMap<String, f64>,
}

pub const RATES_URL: &str = "https://open.er-api.com/v6/latest/USD";

impl Rates {
    /// Read the service's reply. The few fields needed do not call for a JSON library.
    pub fn parse(json: &str) -> Option<Rates> {
        let after = |key: &str| {
            let at = json.find(&format!("\"{key}\""))? + key.len() + 2;
            Some(json[at..].trim_start().strip_prefix(':')?.trim_start())
        };
        if !after("result")?.starts_with("\"success\"") {
            return None;
        }
        let time = after("time_last_update_unix")?;
        let time: u64 = time[..time.find(|c: char| !c.is_ascii_digit())?].parse().ok()?;
        // "Mon, 28 Dec 2026 00:02:31 +0000"
        let date = after("time_last_update_utc")?.strip_prefix('"')?;
        let date = date.split(' ').skip(1).take(3).collect::<Vec<_>>().join(" ");
        let body = after("rates")?.strip_prefix('{')?;
        let mut per_usd = BTreeMap::new();
        for pair in body[..body.find('}')?].split(',') {
            let (k, v) = pair.split_once(':')?;
            let k = k.trim().trim_matches('"');
            let v: f64 = v.trim().parse().ok()?;
            if k.len() == 3 && k.bytes().all(|b| b.is_ascii_uppercase()) && v > 0.0 && v.is_finite() {
                per_usd.insert(k.to_string(), v);
            }
        }
        (per_usd.len() > 1).then_some(Rates { date, time, per_usd })
    }
    pub fn convert(&self, from: &str, to: &str, v: f64) -> Option<f64> {
        Some(v / self.per_usd.get(from)? * self.per_usd.get(to)?)
    }
    /// Currency codes, the most used first.
    pub fn codes(&self) -> Vec<String> {
        let known = NAMES.iter().map(|n| n.0).filter(|c| self.per_usd.contains_key(*c));
        let rest = self.per_usd.keys().filter(|k| NAMES.iter().all(|n| n.0 != k.as_str()));
        known.map(String::from).chain(rest.cloned()).collect()
    }
}

const NAMES: [(&str, &str); 44] = [
    ("USD", "US dollar"),
    ("EUR", "Euro"),
    ("GBP", "British pound"),
    ("EGP", "Egyptian pound"),
    ("SAR", "Saudi riyal"),
    ("AED", "UAE dirham"),
    ("KWD", "Kuwaiti dinar"),
    ("QAR", "Qatari riyal"),
    ("BHD", "Bahraini dinar"),
    ("OMR", "Omani rial"),
    ("JOD", "Jordanian dinar"),
    ("JPY", "Japanese yen"),
    ("CNY", "Chinese yuan"),
    ("CHF", "Swiss franc"),
    ("CAD", "Canadian dollar"),
    ("AUD", "Australian dollar"),
    ("NZD", "New Zealand dollar"),
    ("INR", "Indian rupee"),
    ("PKR", "Pakistani rupee"),
    ("TRY", "Turkish lira"),
    ("ILS", "Israeli shekel"),
    ("LBP", "Lebanese pound"),
    ("IQD", "Iraqi dinar"),
    ("MAD", "Moroccan dirham"),
    ("TND", "Tunisian dinar"),
    ("DZD", "Algerian dinar"),
    ("LYD", "Libyan dinar"),
    ("SDG", "Sudanese pound"),
    ("ZAR", "South African rand"),
    ("NGN", "Nigerian naira"),
    ("RUB", "Russian ruble"),
    ("UAH", "Ukrainian hryvnia"),
    ("PLN", "Polish zloty"),
    ("SEK", "Swedish krona"),
    ("NOK", "Norwegian krone"),
    ("DKK", "Danish krone"),
    ("CZK", "Czech koruna"),
    ("HUF", "Hungarian forint"),
    ("BRL", "Brazilian real"),
    ("MXN", "Mexican peso"),
    ("KRW", "South Korean won"),
    ("SGD", "Singapore dollar"),
    ("HKD", "Hong Kong dollar"),
    ("THB", "Thai baht"),
];

pub fn currency_name(code: &str) -> String {
    match NAMES.iter().find(|n| n.0 == code) {
        Some(n) => format!("{} ({code})", crate::lang::t(n.1)),
        None => code.to_string(),
    }
}

/// Text of a converted value.
pub fn show(v: f64, money: bool) -> String {
    let d = format_dec(v, Digits::Norm2);
    match d.e {
        None if money && v.abs() >= 0.01 => format!("{v:.2}"),
        Some(e) => format!("{}e{e}", d.m),
        None => d.m,
    }
}
