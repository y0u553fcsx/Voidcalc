<div align="center">

<img src="docs/icon.png" width="112" alt="voidcalc logo">

# voidcalc

**A modern calculator that goes from simple sums to everything an fx-991ES does.**

Made by [@y0u553fcsx](https://github.com/y0u553fcsx)

[![Release](https://img.shields.io/github/v/release/y0u553fcsx/Voidcalc?label=release&color=1f5eff)](https://github.com/y0u553fcsx/Voidcalc/releases/latest)
[![CI](https://github.com/y0u553fcsx/Voidcalc/actions/workflows/ci.yml/badge.svg)](https://github.com/y0u553fcsx/Voidcalc/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-1f5eff)](LICENSE)

[**Download**](https://github.com/y0u553fcsx/Voidcalc/releases/latest) ·
[Features](#features) ·
[Shortcuts](#keyboard-shortcuts) ·
[Building](#building-from-source)

<img src="docs/screenshots/standard.png" width="250" alt="The simple calculator">
<img src="docs/screenshots/scientific.png" width="250" alt="The scientific calculator showing an exact result">
<img src="docs/screenshots/menu.png" width="250" alt="The menu with all calculators and converters">

</div>

## Overview

voidcalc looks and works like the Windows calculator, with the functions of an fx-991ES scientific calculator inside. Start with the simple calculator and switch to scientific with one click; the calculation carries over. Expressions appear the way you write them on paper, and scientific results stay exact: `1÷√2` gives `√2/2`, not `0.7071`.

It is one executable of about 1.8 MB, written in Rust. There is nothing to install, and it uses no CPU while idle. It goes online for two things only: checking GitHub for a new version once a day, which you can switch off in Settings, and downloading exchange rates when you open the currency converter.

## Features

| Calculator | What it does |
| --- | --- |
| Standard | Everyday arithmetic, percentages, roots |
| Scientific | Exact fractions and roots, trigonometry, logarithms, integrals, derivatives, sums, equation solver, 40 constants |
| Graphing | Up to three functions; drag to move, scroll to zoom |
| Programmer | Hex, decimal, octal and binary at once, bit logic and shifts (32-bit) |
| Date calculation | Time between two dates, or add and subtract |
| Complex numbers | `a+bi` and `r∠θ`, argument, conjugate |
| Equations | 2 or 3 linear equations, quadratics, cubics |
| Matrices, vectors | Up to 3×3: determinant, inverse, transpose, dot and cross product |
| Statistics | One variable, seven regressions, normal distribution |
| Function table | Values of f(x) over a range |

- **Converters** for currency, volume, length, weight, temperature, energy, area, speed, time, power, data, pressure, angle and fuel use.
- **History and memory**, beside the keys when the window is wide.
- **Update check** that tells you when a new version is out and opens the download page.
- **Settings** for dark or light appearance, accent color, angle unit, number format, decimal mark and keeping the window on top.

<div align="center">
<img src="docs/screenshots/graphing.png" width="250" alt="Graphing three functions">
<img src="docs/screenshots/programmer.png" width="250" alt="The programmer calculator">
<img src="docs/screenshots/length.png" width="250" alt="The length converter">
<br><br>
<img src="docs/screenshots/wide.png" width="620" alt="A wide window with history beside the keys">
</div>

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| <kbd>0</kbd>–<kbd>9</kbd> <kbd>.</kbd> <kbd>+</kbd> <kbd>-</kbd> <kbd>*</kbd> <kbd>/</kbd> <kbd>(</kbd> <kbd>)</kbd> <kbd>^</kbd> <kbd>!</kbd> <kbd>%</kbd> | As printed |
| <kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>5</kbd> | Standard, Scientific, Graphing, Programmer, Date |
| <kbd>Enter</kbd> / <kbd>Shift</kbd>+<kbd>Enter</kbd> | Calculate / as a decimal |
| <kbd>Backspace</kbd>, <kbd>Delete</kbd>, <kbd>Esc</kbd> | Delete, CE, C |
| <kbd>F9</kbd> | Change sign |
| Arrow keys | Move the cursor, go through earlier calculations |
| <kbd>Tab</kbd> | Switch between exact and decimal |
| <kbd>F3</kbd> <kbd>F4</kbd> <kbd>F5</kbd> | Degrees, radians, gradians |
| <kbd>s</kbd> <kbd>c</kbd> <kbd>t</kbd> <kbd>h</kbd> | sin, cos, tan, hyperbolic |
| <kbd>l</kbd> <kbd>n</kbd> <kbd>r</kbd> <kbd>q</kbd> <kbd>f</kbd> | log, ln, root, square, fraction |
| <kbd>e</kbd> <kbd>p</kbd> <kbd>a</kbd> <kbd>i</kbd> | ×10ˣ, π, Ans, ENG (*i* with complex numbers) |
| <kbd>x</kbd> <kbd>y</kbd> <kbd>m</kbd>, <kbd>Shift</kbd>+<kbd>A</kbd>…<kbd>F</kbd> | Variables |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>V</kbd> / <kbd>H</kbd> | Copy the result, paste, show history |
| <kbd>Ctrl</kbd>+<kbd>M</kbd> <kbd>P</kbd> <kbd>Q</kbd> <kbd>R</kbd> <kbd>L</kbd> | MS, M+, M−, MR, MC |
| Programmer: <kbd>&</kbd> <kbd>\|</kbd> <kbd>^</kbd> <kbd>~</kbd> <kbd><</kbd> <kbd>></kbd> <kbd>%</kbd>, <kbd>F5</kbd>–<kbd>F8</kbd> | And, or, xor, not, shifts, mod; hex, decimal, octal, binary |

## Building from source

With [Rust](https://rustup.rs) installed:

```
cargo build --release
```

The program is `target/release/voidcalc.exe`. `cargo test` runs the test suite, and `cargo run --release --example render` regenerates the icon and screenshots. The code also builds on Linux; releases are for Windows.

## License

[MIT](LICENSE). The embedded [Inter](https://github.com/rsms/inter) typeface is under the [SIL Open Font License](assets/Inter-OFL.txt).

Exchange rates: [Rates By Exchange Rate API](https://www.exchangerate-api.com).

voidcalc is an independent project. It is not affiliated with or endorsed by Casio or Microsoft; their products are named only to describe what it resembles.
