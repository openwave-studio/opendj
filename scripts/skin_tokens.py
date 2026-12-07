#!/usr/bin/env python3
"""Keep the Theme colour tokens in step: crates/skin/tokens.toml is the list.

Writes, from it:
- each token's line in crates/app/ui/theme.slint, an `in property` whose
  default is its Dark value with the accent at lilac (what the tablet app and
  the live preview show; the app sets every token from Rust at start);
- crates/skin/src/apply.rs: the token names in order and the macro that sets
  them on a Theme global.

`--check` only reports whether the files are up to date (exit 1 if not).
"""
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOKENS = ROOT / "crates/skin/tokens.toml"
THEME = ROOT / "crates/app/ui/theme.slint"
APPLY = ROOT / "crates/skin/src/apply.rs"


def rgba(h):
    h = h.lstrip("#")
    v = [int(h[i:i + 2], 16) / 255 for i in range(0, len(h), 2)]
    return v + [1.0] if len(v) == 3 else v


def mix(a, b, f):
    # Slint's Color::mix (Sass's mix): f of a, 1 - f of b, weighted by alpha.
    f = min(max(f, 0.0), 1.0)
    w = 2 * f - 1
    d = a[3] - b[3]
    cw = w if w * d == -1 else (w + d) / (1 + w * d)
    t = (cw + 1) / 2
    lerp = lambda x, y, g: min(max(x * g + y * (1 - g), 0.0), 1.0)
    return [lerp(a[i], b[i], t) for i in range(3)] + [lerp(a[3], b[3], f)]


def hexs(c):
    v = [round(x * 255) for x in c]
    s = "#" + "".join(f"{x:02x}" for x in v[:3])
    return s if v[3] == 255 else s + f"{v[3]:02x}"


def dark_defaults(table):
    memo = {"accent": rgba("#b69cff")}

    def ev(e):
        e = e.strip()
        if e.startswith("#"):
            return rgba(e)
        m = re.fullmatch(r"tint\((#[0-9a-f]+)\)", e)
        if m:
            return rgba(m[1])  # identity with the accent at lilac
        m = re.fullmatch(r"alpha\(([a-z0-9-]+), ([0-9.]+)\)", e)
        if m:
            c = get(m[1])
            return c[:3] + [float(m[2])]
        m = re.fullmatch(r"mix\(([a-z0-9-]+), ([a-z0-9-]+), ([0-9.]+)\)", e)
        if m:
            return mix(get(m[1]), get(m[2]), float(m[3]))
        return get(e)

    def get(n):
        if n not in memo:
            memo[n] = ev(table[n]["dark"])
        return memo[n]

    return {n: hexs(get(n)) for n in table}


def main():
    check = "--check" in sys.argv
    table = tomllib.loads(TOKENS.read_text())
    defaults = dark_defaults(table)

    theme = THEME.read_text()
    pat = re.compile(r"^(\s*)in property <color> ([a-z0-9-]+): [^;]*;$", re.M)
    seen = set()

    def line(m):
        seen.add(m[2])
        if m[2] not in defaults:
            return m[0]
        return f"{m[1]}in property <color> {m[2]}: {defaults[m[2]]};"

    new_theme = pat.sub(line, theme)
    missing = [n for n in table if n not in seen]
    if missing:
        sys.exit(f"theme.slint has no `in property <color>` for: {', '.join(missing)}")

    names = list(table)
    rs = ["// Written by scripts/skin_tokens.py from tokens.toml: do not edit.", "",
          "/// Every Theme colour token, in the order `apply_theme!` sets them.",
          f"pub const NAMES: [&str; {len(names)}] = ["]
    rs += [f'    "{n}",' for n in names]
    rs += ["];", "",
           "/// Sets every token on a Slint `Theme` global from colours in `NAMES` order.",
           "#[macro_export]", "macro_rules! apply_theme {", "    ($theme:expr, $colors:expr) => {{",
           "        let t = &$theme;", "        let c = &$colors;"]
    rs += [f"        t.set_{n.replace('-', '_')}(c[{i}]);" for i, n in enumerate(names)]
    rs += ["    }};", "}", ""]
    new_apply = "\n".join(rs)

    stale = new_theme != theme or not APPLY.exists() or APPLY.read_text() != new_apply
    if check:
        if stale:
            sys.exit("theme tokens out of date: run scripts/skin_tokens.py")
        return
    THEME.write_text(new_theme)
    APPLY.write_text(new_apply)


if __name__ == "__main__":
    main()
