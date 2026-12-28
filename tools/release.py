"""Builds voidcalc's release files into dist/<version>/.

    python -P tools/release.py            # builds the release exe first
    python -P tools/release.py --no-build # packages target/release/voidcalc.exe as it is

Makes:
  dist/<version>/voidcalc-<version>-setup.exe        the installer (voidcalc.exe plus a short footer)
  dist/<version>/voidcalc-<version>-portable.zip     voidcalc.exe with its licenses, to run without installing
  dist/<version>/SHA256SUMS.txt                      checksums for both

The setup file is the app itself: run with the footer, voidcalc opens its setup window
(src/install.rs, src/setup.rs).
"""

import hashlib
import os
import re
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAGIC = b"VOIDCALC--SETUP1"
LICENSES = ("LICENSE", "assets/Inter-OFL.txt", "assets/Noto-OFL.txt", "assets/OpenCode-LICENSE.txt", "assets/Rune-LICENSE.txt")


def version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'^version\s*=\s*"([^"]+)"', text, re.M).group(1)


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def build() -> None:
    """Builds the release exe."""
    home = Path.home()
    cargo = Path(os.environ.get("CARGO_HOME", home / ".cargo"))
    flags = [
        # No Visual C++ runtime to install first.
        "-Ctarget-feature=+crt-static",
        # Source paths in panic messages without this computer's folders. The last match wins.
        f"--remap-path-prefix={home}=~",
        f"--remap-path-prefix={cargo}=cargo",
        f"--remap-path-prefix={ROOT}=voidcalc",
    ]
    env = os.environ | {"CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)}
    subprocess.run(
        ["cargo", "build", "--release", "--locked"], cwd=ROOT, env=env, check=True
    )


def check(exe: bytes) -> None:
    """Stops a release that names this computer's user folder or needs a runtime installed."""
    home = str(Path.home())
    for text in (home, home.replace("\\", "/"), "VCRUNTIME140"):
        if text.encode() in exe or text.encode("utf-16-le") in exe:
            sys.exit(f"voidcalc.exe contains {text!r}")


def main() -> None:
    if "--no-build" not in sys.argv:
        build()
    exe = ROOT / "target" / "release" / "voidcalc.exe"
    app = exe.read_bytes()
    check(app)
    v = version()
    dist = ROOT / "dist" / v
    dist.mkdir(parents=True, exist_ok=True)

    setup = dist / f"voidcalc-{v}-setup.exe"
    setup.write_bytes(app + MAGIC + struct.pack("<Q", len(app)))

    portable = dist / f"voidcalc-{v}-portable.zip"
    with zipfile.ZipFile(portable, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.write(exe, "voidcalc.exe")
        for name in LICENSES:
            z.write(ROOT / name, Path(name).name)

    sums = dist / "SHA256SUMS.txt"
    sums.write_text(
        "".join(f"{sha256(p)}  {p.name}\n" for p in (setup, portable)), encoding="utf-8", newline="\n"
    )
    for p in (setup, portable, sums):
        print(f"{p.relative_to(ROOT)}  {p.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
