//! Scientific constants (CODATA 2018) and metric conversions.

use crate::num::{Num, Rat, Res};

/// Display symbol, name and value of constants 01 to 40.
pub const CONSTANTS: [(&str, &str, &str); 40] = [
    ("m_{p}", "proton mass", "1.67262192369e-27"),
    ("m_{n}", "neutron mass", "1.67492749804e-27"),
    ("m_{e}", "electron mass", "9.1093837015e-31"),
    ("m_{μ}", "muon mass", "1.883531627e-28"),
    ("a_{0}", "Bohr radius", "5.29177210903e-11"),
    ("h", "Planck constant", "6.62607015e-34"),
    ("μ_{N}", "nuclear magneton", "5.0507837461e-27"),
    ("μ_{B}", "Bohr magneton", "9.2740100783e-24"),
    ("ħ", "reduced Planck constant", "1.054571817e-34"),
    ("α", "fine-structure constant", "7.2973525693e-3"),
    ("r_{e}", "classical electron radius", "2.8179403262e-15"),
    ("λ_{c}", "Compton wavelength", "2.42631023867e-12"),
    ("γ_{p}", "proton gyromagnetic ratio", "2.6752218744e8"),
    ("λ_{cp}", "proton Compton wavelength", "1.32140985539e-15"),
    ("λ_{cn}", "neutron Compton wavelength", "1.31959090581e-15"),
    ("R_{∞}", "Rydberg constant", "10973731.568160"),
    ("u", "atomic mass unit", "1.66053906660e-27"),
    ("μ_{p}", "proton magnetic moment", "1.41060679736e-26"),
    ("μ_{e}", "electron magnetic moment", "-9.2847647043e-24"),
    ("μ_{n}", "neutron magnetic moment", "-9.6623651e-27"),
    ("μ_{μ}", "muon magnetic moment", "-4.49044830e-26"),
    ("F", "Faraday constant", "96485.33212"),
    ("e", "elementary charge", "1.602176634e-19"),
    ("N_{A}", "Avogadro constant", "6.02214076e23"),
    ("k", "Boltzmann constant", "1.380649e-23"),
    ("V_{m}", "molar volume of ideal gas", "0.02241396954"),
    ("R", "molar gas constant", "8.314462618"),
    ("C_{0}", "speed of light in vacuum", "299792458"),
    ("C_{1}", "first radiation constant", "3.741771852e-16"),
    ("C_{2}", "second radiation constant", "1.438776877e-2"),
    ("σ", "Stefan-Boltzmann constant", "5.670374419e-8"),
    ("ε_{0}", "electric constant", "8.8541878128e-12"),
    ("μ_{0}", "magnetic constant", "1.25663706212e-6"),
    ("φ_{0}", "magnetic flux quantum", "2.067833848e-15"),
    ("g", "standard gravity", "9.80665"),
    ("G_{0}", "conductance quantum", "7.748091729e-5"),
    ("Z_{0}", "impedance of vacuum", "376.730313668"),
    ("t", "Celsius temperature", "273.15"),
    ("G", "gravitational constant", "6.67430e-11"),
    ("atm", "standard atmosphere", "101325"),
];

/// From, to and factor for the odd-numbered conversions; the even one is the inverse.
/// Temperature (37/38) is handled separately.
pub const CONVERSIONS: [(&str, &str, &str); 20] = [
    ("in", "cm", "2.54"),
    ("ft", "m", "0.3048"),
    ("yd", "m", "0.9144"),
    ("mile", "km", "1.609344"),
    ("n mile", "m", "1852"),
    ("acre", "m^{2}", "4046.856"),
    ("gal(US)", "L", "3.785412"),
    ("gal(UK)", "L", "4.54609"),
    ("pc", "km", "30856780000000"),
    ("km/h", "m/s", "5/18"),
    ("oz", "g", "28.34952"),
    ("lb", "kg", "0.45359237"),
    ("atm", "Pa", "101325"),
    ("mmHg", "Pa", "133.3224"),
    ("hp", "kW", "0.7457"),
    ("kgf/cm^{2}", "Pa", "98066.5"),
    ("kgf·m", "J", "9.80665"),
    ("lbf/in^{2}", "kPa", "6.894757"),
    ("°F", "°C", "5/9"),
    ("J", "cal", "0.2388459"),
];

pub fn constant(code: u8) -> Num {
    let s = CONSTANTS[code as usize - 1].2;
    match s.split_once('e') {
        // Tiny values cannot be held as exact fractions; decimals are fine here.
        Some(_) => Num::f(s.parse().unwrap()),
        None => Num::rat(Rat::from_dec(s, 0).unwrap()),
    }
}

pub fn conversion_label(code: u8) -> String {
    let (a, b, _) = CONVERSIONS[(code as usize - 1) / 2];
    if code % 2 == 1 {
        format!("{a}▶{b}")
    } else {
        format!("{b}▶{a}")
    }
}

pub fn convert(code: u8, v: &Num) -> Res<Num> {
    let f = CONVERSIONS[(code as usize - 1) / 2].2;
    let f = match f.split_once('/') {
        Some((a, b)) => Rat::new(a.parse().unwrap(), b.parse().unwrap()).unwrap(),
        None => Rat::from_dec(f, 0).unwrap(),
    };
    let (f, off) = (Num::rat(f), Num::int(32));
    match code {
        37 => v.sub(&off)?.mul(&f),
        38 => v.div(&f)?.add(&off),
        c if c % 2 == 1 => v.mul(&f),
        _ => v.div(&f),
    }
}
