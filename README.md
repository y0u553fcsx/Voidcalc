<div align="center">

<img src="docs/icon.png" width="112" alt="voidcalc logo">

# voidcalc

**An fx-991ES-style scientific calculator for your desktop.**

Made by [@y0u553fcsx](https://github.com/y0u553fcsx)

[![Release](https://img.shields.io/github/v/release/y0u553fcsx/Voidcalc?label=release&color=1f5eff)](https://github.com/y0u553fcsx/Voidcalc/releases/latest)
[![CI](https://github.com/y0u553fcsx/Voidcalc/actions/workflows/ci.yml/badge.svg)](https://github.com/y0u553fcsx/Voidcalc/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-1f5eff)](LICENSE)

[**Download**](https://github.com/y0u553fcsx/Voidcalc/releases/latest) ·
[Features](#features) ·
[Shortcuts](#keyboard-shortcuts) ·
[Building](#building-from-source)

<img src="docs/screenshots/history.png" width="620" alt="voidcalc with the history panel open">

</div>

## Overview

voidcalc has the convenience of the Windows calculator (a resizable window, a mode menu, history, keyboard input, copy and paste) and the keys, display and modes of an fx-991ES. Expressions appear the way you write them on paper, and results stay exact: `1÷√2` gives `√2/2`, not `0.7071`.

It is one 1.7 MB executable written in Rust. There is nothing to install, it never goes online, and it uses no CPU while idle.

## Features

- **Natural display.** Fractions, roots, powers, integrals and sums as templates, with exact fractions, surds and multiples of π. <kbd>S⇔D</kbd> switches to decimals. LineIO is available too.
- **Calculus.** Numerical integrals, derivatives and sums.
- **CALC and SOLVE.** Evaluate a formula for different values, or solve an equation for a variable.
- **Eight modes.**

| Mode | What it does |
| --- | --- |
| Calculation | General and scientific calculations |
| Complex | `a+bi` and `r∠θ`, argument, conjugate |
| Statistics | One variable, seven regressions, normal distribution |
| Base-N | Decimal, hex, binary and octal with logic operations |
| Equation | 2 or 3 linear equations, quadratics, cubics |
| Matrix | Up to 3×3: determinant, inverse, transpose |
| Table | Values of f(X) over a range |
| Vector | 2 or 3 dimensions: dot and cross product |

- **The rest of the keypad.** 40 scientific constants, 40 unit conversions, degrees-minutes-seconds, engineering notation, Pol/Rec, nPr/nCr, variables, independent memory, multi-statements, Fix/Sci/Norm.

<div align="center">
<img src="docs/screenshots/integral.png" width="250" alt="An integral">
<img src="docs/screenshots/matrix.png" width="250" alt="A matrix inverse">
<img src="docs/screenshots/table.png" width="250" alt="A function table">
</div>

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| <kbd>0</kbd>–<kbd>9</kbd> <kbd>.</kbd> <kbd>+</kbd> <kbd>-</kbd> <kbd>*</kbd> <kbd>/</kbd> <kbd>(</kbd> <kbd>)</kbd> <kbd>^</kbd> <kbd>!</kbd> <kbd>%</kbd> | As printed |
| <kbd>Enter</kbd> / <kbd>Shift</kbd>+<kbd>Enter</kbd> | Calculate / as a decimal |
| <kbd>Backspace</kbd>, <kbd>Esc</kbd> | DEL, AC |
| Arrow keys | Move the cursor, replay earlier calculations |
| <kbd>Tab</kbd> | S⇔D |
| <kbd>F1</kbd> <kbd>F2</kbd> <kbd>F3</kbd> <kbd>F4</kbd> | SHIFT, ALPHA, MODE, CALC |
| <kbd>s</kbd> <kbd>c</kbd> <kbd>t</kbd> <kbd>h</kbd> | sin, cos, tan, hyp |
| <kbd>l</kbd> <kbd>n</kbd> <kbd>r</kbd> <kbd>q</kbd> <kbd>f</kbd> | log, ln, root, square, fraction |
| <kbd>e</kbd> <kbd>p</kbd> <kbd>a</kbd> <kbd>i</kbd> | ×10ˣ, π, Ans, ENG (*i* in Complex) |
| <kbd>x</kbd> <kbd>y</kbd> <kbd>m</kbd>, <kbd>Shift</kbd>+<kbd>A</kbd>…<kbd>F</kbd> | Variables |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>V</kbd> / <kbd>H</kbd> | Copy the result, paste, show history |

## Building from source

With [Rust](https://rustup.rs) installed:

```
cargo build --release
```

The program is `target/release/voidcalc.exe`. `cargo test` runs the test suite, and `cargo run --release --example render` regenerates the icon and screenshots. The code also builds on Linux; releases are for Windows.

## License

[MIT](LICENSE). The embedded [Barlow](https://github.com/jpt/barlow) typeface is under the [SIL Open Font License](assets/Barlow-OFL.txt).

voidcalc is an independent project. It is not affiliated with or endorsed by Casio; fx-991ES is named only to describe the calculator it is modelled on.
