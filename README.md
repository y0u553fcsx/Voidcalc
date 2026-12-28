<div align="center">

<img src="docs/icon.png" width="112" alt="voidcalc logo">

# voidcalc

**A modern calculator that goes from simple sums to everything an fx-991ES does.**

Made by [@y0u553fcsx](https://github.com/y0u553fcsx)

[![Release](https://img.shields.io/github/v/release/y0u553fcsx/Voidcalc?label=release&color=1f5eff)](https://github.com/y0u553fcsx/Voidcalc/releases/latest)
[![CI](https://github.com/y0u553fcsx/Voidcalc/actions/workflows/ci.yml/badge.svg)](https://github.com/y0u553fcsx/Voidcalc/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-1f5eff)](LICENSE)

[**Download**](https://github.com/y0u553fcsx/Voidcalc/releases/latest) ·
[Installation](#installation) ·
[Features](#features) ·
[Themes and languages](#themes-and-languages) ·
[Shortcuts](#keyboard-shortcuts) ·
[Building](#building-from-source)

<img src="docs/screenshots/standard.png" width="250" alt="The simple calculator">
<img src="docs/screenshots/scientific.png" width="250" alt="The scientific calculator showing an exact result">
<img src="docs/screenshots/menu.png" width="250" alt="The menu with all calculators and converters">

</div>

## Overview

voidcalc is a simple calculator like the one in Windows and a scientific one with the keys of an fx-991ES PLUS, each where you know it from the real thing. Start with the simple calculator and switch to scientific with one click; the calculation carries over. Expressions appear the way you write them on paper, and scientific results stay exact: `1÷√2` gives `√2/2`, not `0.7071`.

It is written in Rust and small: the installer is under 3 MB and needs no administrator rights, and there is a portable version too. It belongs with [Voidframe](https://github.com/y0u553fcsx/Voidframe) and [Voidreel](https://github.com/y0u553fcsx/Voidreel) and shares their look, themes and settings.

## At a glance

| | |
| --- | --- |
| **Calculators** | Standard, scientific, graphing, programmer, dates, equations, matrices, statistics and more |
| **Converters** | 14, including currency |
| **Themes** | 47, each light and dark |
| **Languages** | English, العربية, 中文, Español, Français, Deutsch, Português, Русский, 日本語, Türkçe |
| **Size** | 2.6 MB installer, 1.3 MB portable |
| **Accounts, ads, tracking** | None |

## Installation

Download one of these from the [latest release](https://github.com/y0u553fcsx/Voidcalc/releases/latest):

| File | Use it to |
| --- | --- |
| `voidcalc-<version>-setup.exe` | Install for your user account, with a Start menu entry and, if you want it, a desktop shortcut. No administrator rights needed. |
| `voidcalc-<version>-portable.zip` | Run voidcalc without installing: unzip and open `voidcalc.exe`. |

<div align="center">
<img src="docs/screenshots/setup.png" width="560" alt="The voidcalc installer">
</div>

voidcalc needs 64-bit Windows 10 or 11 and no other software. To uninstall it, use **Settings › Apps** in Windows.

> [!NOTE]
> The files are not code-signed, so Windows SmartScreen may show a warning the first time. Choose **More info › Run anyway** to continue. You can check a download against `SHA256SUMS.txt` in the release with `Get-FileHash <file>`.

### Updates

voidcalc looks for a new version once a day and shows a dot on the menu when there is one. **Update now** in **Settings › About** downloads its installer from GitHub, checks it against the published SHA-256, installs it and opens voidcalc again. Your settings stay as they are. The portable version opens the download page instead.

## Features

| Calculator | What it does |
| --- | --- |
| Standard | Everyday arithmetic, percentages, roots |
| Scientific | The fx-991ES PLUS keypad with SHIFT and ALPHA: exact fractions and roots, trigonometry, logarithms, integrals, derivatives, sums, equation solver, 40 constants, 40 conversions |
| Graphing | Up to three functions; drag to move, scroll to zoom |
| Programmer | Hex, decimal, octal and binary at once, bit logic and shifts (32-bit) |
| Date calculation | Time between two dates, or add and subtract |
| Complex numbers | `a+bi` and `r∠θ`, argument, conjugate |
| Equations | 2 or 3 linear equations, quadratics, cubics |
| Matrices, vectors | Up to 3×3: determinant, inverse, transpose, dot and cross product |
| Statistics | One variable, seven regressions, normal distribution |
| Function table | Values of f(x) over a range |

- **MODE** and the menus over the digits (MATRIX, VECTOR, STAT, CMPLX, BASE) lead to the other calculators, and **SETUP** to the angle unit and number format.
- **Converters** for currency, volume, length, weight, temperature, energy, area, speed, time, power, data, pressure, angle and fuel use.
- **History and memory**, beside the keys when the window is wide.
- **Updates** that install with one click.
- **Settings** for theme, language, angle unit, number format, decimal mark, entry style and keeping the window on top.

<div align="center">
<img src="docs/screenshots/graphing.png" width="250" alt="Graphing three functions">
<img src="docs/screenshots/programmer.png" width="250" alt="The programmer calculator">
<img src="docs/screenshots/length.png" width="250" alt="The length converter">
<br><br>
<img src="docs/screenshots/wide.png" width="620" alt="A wide window with history beside the keys">
</div>

## Themes and languages

Press <kbd>Ctrl</kbd>+<kbd>,</kbd> to open the settings. Pick one of 47 themes, follow Windows or stay light or dark, and choose an accent color if you want something other than the theme's own. The interface comes in ten languages and starts in the one Windows uses; Arabic is laid out from right to left.

<div align="center">
<img src="docs/screenshots/settings.png" width="620" alt="The settings with languages, color scheme and themes">
<br><br>
<img src="docs/screenshots/light.png" width="250" alt="The scientific calculator in light mode">
</div>

## Privacy

voidcalc has no account, ads or tracking. It goes online for two things only: asking GitHub for the newest version once a day, which you can switch off in Settings › About, or downloading it when you choose to update, and downloading exchange rates when you open the currency converter. Settings, history and memory stay on your PC in `%APPDATA%\voidcalc`.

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
| <kbd>Ctrl</kbd>+<kbd>,</kbd> / <kbd>T</kbd> | Settings, always on top |
| Programmer: <kbd>&</kbd> <kbd>\|</kbd> <kbd>^</kbd> <kbd>~</kbd> <kbd><</kbd> <kbd>></kbd> <kbd>%</kbd>, <kbd>F5</kbd>–<kbd>F8</kbd> | And, or, xor, not, shifts, mod; hex, decimal, octal, binary |

## Building from source

With [Rust](https://rustup.rs) installed:

```
cargo build --release
```

The program is `target/release/voidcalc.exe`. `python -P tools/release.py` builds the installer, the portable version and their checksums into `dist`. `cargo test` runs the test suite, and `cargo run --release --example render` regenerates the icon and screenshots. The code also builds on Linux; releases are for Windows.

## Acknowledgements

- The themes come from [OpenCode](https://github.com/anomalyco/opencode) ([MIT](assets/OpenCode-LICENSE.txt)).
- The embedded typefaces are [Inter](https://github.com/rsms/inter) ([OFL](assets/Inter-OFL.txt)) and [Noto Sans](https://github.com/notofonts) Arabic, SC and JP ([OFL](assets/Noto-OFL.txt)), reduced to the characters voidcalc uses.
- The installer uses `rune-update` from [Rune](https://github.com/anomalyco/rune) ([MIT](assets/Rune-LICENSE.txt)).
- Exchange rates: [Rates By Exchange Rate API](https://www.exchangerate-api.com).

## License

[MIT](LICENSE)

voidcalc is an independent project. It is not affiliated with or endorsed by Casio or Microsoft; their products are named only to describe what it resembles.
