#!/usr/bin/env python3
"""Keep the Icons global in step with crates/app/ui/icons (add-skin-assets).

Every `.svg` in crates/app/ui/icons is one icon, named by its file name
(`play.svg` is `Icons.play`). Writes, from that folder:
- crates/app/ui/icons.slint: the `Icons` global, an `in property <image>`
  per icon defaulting to its file (a skin's icon replaces it from Rust);
- crates/skin/src/icons.rs: the icon names in order, for skins.

Built-in icons are one colour, drawn white: places draw them with
`colorize` set to a Theme colour, so they follow the scheme.

`--check` only reports whether the files are up to date (exit 1 if not).
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "crates/app/ui/icons"
SLINT = ROOT / "crates/app/ui/icons.slint"
RUST = ROOT / "crates/skin/src/icons.rs"


def main() -> int:
    names = sorted(p.stem for p in ICONS.glob("*.svg"))
    slint = ["// Written by scripts/skin_icons.py from crates/app/ui/icons: do not edit.",
             "// Each icon by name; a skin's icons/<name>.svg replaces one from Rust.",
             "export global Icons {"]
    slint += [f'    in property <image> {n}: @image-url("icons/{n}.svg");' for n in names]
    slint += ["}", ""]
    rust = ["// Written by scripts/skin_icons.py from crates/app/ui/icons: do not edit.", "",
            "/// Every built-in icon's name, as in `Icons` (crates/app/ui/icons.slint).",
            "pub const ICON_NAMES: &[&str] = &["]
    rust += [f'    "{n}",' for n in names]
    rust += ["];", ""]
    out = {SLINT: "\n".join(slint), RUST: "\n".join(rust)}
    stale = [p for p, t in out.items() if not p.exists() or p.read_text() != t]
    if "--check" in sys.argv:
        for p in stale:
            print(f"{p.relative_to(ROOT)} is out of date: run scripts/skin_icons.py")
        return 1 if stale else 0
    for p in stale:
        p.write_text(out[p])
        print(f"wrote {p.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
