#!/usr/bin/env python3
"""Keep the Theme colour tokens in step: crates/skin/tokens.toml is the list.

Writes, from it:
- each token's line in crates/app/ui/theme.slint, an `in property` whose
  default is its Dark value with the accent at lilac (what the tablet app and
  the live preview show; the app sets every token from Rust at start);
- crates/skin/src/apply.rs: the token names in order and the macro that sets
  them on a Theme global;
- website/schema/skin/1/skin.json and scheme.json: JSON Schemas for a skin's
  manifest and scheme files (CC0), for editors that check TOML against one;
- website/docs/src/content/docs/dev/skin-tokens.md: the token reference.

`--check` only reports whether the files are up to date (exit 1 if not).
"""
import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOKENS = ROOT / "crates/skin/tokens.toml"
THEME = ROOT / "crates/app/ui/theme.slint"
APPLY = ROOT / "crates/skin/src/apply.rs"
STYLE = ROOT / "crates/skin/style.toml"
BASE_RS = ROOT / "crates/skin/src/base.rs"
SCHEMA = ROOT / "website/schema/skin/1"
REFERENCE = ROOT / "website/docs/src/content/docs/dev/skin-tokens.md"
SITE = "https://opendj.app"
VALUE = r"^(#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?|[a-z0-9-]+|tint\\(#[0-9a-fA-F]{6}\\)|alpha\([a-z0-9-]+, ?[0-9.]+\)|mix\([a-z0-9-]+, ?[a-z0-9-]+, ?[0-9.]+\))$"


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


def bases():
    """The base colours, `(name, token)`, from base.rs's BASES."""
    text = BASE_RS.read_text()
    block = text[text.index("pub const BASES"):]
    block = block[:block.index("];")]
    return re.findall(r'\("([a-z0-9-]+)", "([a-z0-9-]+)"\)', block)


def schemas(table, style, base_list):
    common = {"$schema": "https://json-schema.org/draft/2020-12/schema"}
    manifest = {
        **common,
        "$id": f"{SITE}/schema/skin/1/skin.json",
        "title": "openDJ skin manifest (skin.toml), skin API 1",
        "description": f"A skin's skin.toml. Guide: {SITE}/docs/guide/skins/. Licence: CC0-1.0.",
        "type": "object",
        "required": ["id", "name", "license", "skin_api", "schemes"],
        "properties": {
            "id": {"type": "string", "pattern": "^[a-z0-9][a-z0-9._-]*$",
                   "description": "Stays the same across versions: reverse domain or author.name, lower case."},
            "name": {"type": "string", "minLength": 1},
            "version": {"type": "string", "description": "The skin's own version, like 1.2.0."},
            "author": {"type": "string"},
            "description": {"type": "string"},
            "license": {"type": "string", "minLength": 1, "description": "An SPDX licence id, like CC0-1.0 or CC-BY-4.0."},
            "skin_api": {"type": "integer", "minimum": 1, "maximum": 1},
            "app": {"enum": ["opendj", "studio"], "default": "opendj"},
            "base": {"enum": ["dark", "light"], "default": "dark"},
            "schemes": {"type": "array", "minItems": 1, "items": {"type": "string"},
                        "description": "Scheme files inside the skin, first is the default."},
            "previews": {"type": "array", "items": {"type": "string"},
                         "description": "Pictures inside the skin, each under 2 MB."},
            "options": {"type": "object"},
        },
        "additionalProperties": False,
    }
    color = {"type": "string", "pattern": "^#[0-9a-fA-F]{6}$"}
    value = {"type": "string", "pattern": VALUE}
    scheme = {
        **common,
        "$id": f"{SITE}/schema/skin/1/scheme.json",
        "title": "openDJ skin scheme, skin API 1",
        "description": f"One colour scheme of a skin. Token reference: {SITE}/docs/dev/skin-tokens/. Licence: CC0-1.0.",
        "type": "object",
        "required": ["name"],
        "properties": {
            "name": {"type": "string", "minLength": 1},
            "description": {"type": "string"},
            "base": {"enum": ["dark", "light"], "description": "Defaults to the skin's base."},
            "base-colors": {
                "type": "object",
                "description": "About 17 colours the rest of the look follows.",
                "properties": {b: {**color, "description": f"Sets {t} and every colour near it."}
                               for b, t in base_list},
                "additionalProperties": False,
            },
            "colors": {
                "type": "object",
                "description": "Any token by name: #rrggbb(aa), another token, alpha(token, f), mix(a, b, f) or tint(#rrggbb).",
                "properties": {n: value for n in table},
                "additionalProperties": False,
            },
            "style": {
                "type": "object",
                "properties": {n: {"type": "number", "default": v} for n, v in style.items()},
                "additionalProperties": False,
            },
        },
        "additionalProperties": False,
    }
    dump = lambda o: json.dumps(o, indent=2) + "\n"
    return {SCHEMA / "skin.json": dump(manifest), SCHEMA / "scheme.json": dump(scheme)}


def reference(table, defaults, light, style, base_list):
    base_of = {t: b for b, t in base_list}
    out = ["---", "title: Skin tokens", "---", "",
           "<!-- Written by scripts/skin_tokens.py from crates/skin/tokens.toml: do not edit. -->", "",
           "Every colour a skin can set, by the name a scheme uses in `[colors]`,",
           "with its built-in Dark and Light value. A value is a colour",
           "(`#rrggbb` or `#rrggbbaa`), another token's name, `alpha(token, f)`,",
           "`mix(a, b, f)` or `tint(#rrggbb)` (a lilac shade moved onto the accent,",
           "as the built-in look writes its accent shades). Tokens marked with a base colour are set by that entry in",
           "`[base-colors]`; most others follow the base colour nearest to them.",
           "Names stay the same within a skin API version.", "",
           "This page and the JSON Schemas for",
           f"[skin.toml]({SITE}/schema/skin/1/skin.json) and",
           f"[scheme files]({SITE}/schema/skin/1/scheme.json) are CC0. An editor",
           "that checks TOML against a schema (Taplo, Even Better TOML) reads a first",
           f"line like `#:schema {SITE}/schema/skin/1/scheme.json`.", "",
           "## Style values", "", "| Name | Built-in |", "| --- | --- |"]
    out += [f"| `{n}` | {v} |" for n, v in style.items()]
    out += ["", "## Colours", "", "| Token | Base colour | Dark | Light |", "| --- | --- | --- | --- |"]
    oneoff = []
    for n, t in table.items():
        if re.fullmatch(r"f-[0-9a-f]+", n):
            oneoff.append(n)
            continue
        b = f"`{base_of[n]}`" if n in base_of else ""
        out.append(f"| `{n}` | {b} | `{t['dark']}` | `{t['light']}` |")
    out += ["", "## One-off colours", "",
            "Single colours used in one or two places, named by their built-in Dark",
            "value. They follow the nearest base colour like the others.", "",
            "| Token | Dark | Light |", "| --- | --- | --- |"]
    out += [f"| `{n}` | `{table[n]['dark']}` | `{table[n]['light']}` |" for n in oneoff]
    return "\n".join(out) + "\n"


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

    style = tomllib.loads(STYLE.read_text())
    base_list = bases()
    outputs = {THEME: new_theme, APPLY: new_apply,
               REFERENCE: reference(table, defaults, None, style, base_list)}
    outputs.update(schemas(table, style, base_list))
    stale = [p for p, t in outputs.items() if not p.exists() or p.read_text() != t]
    if check:
        if stale:
            sys.exit("skin files out of date (" + ", ".join(str(p.relative_to(ROOT)) for p in stale)
                     + "): run scripts/skin_tokens.py")
        return
    for p in stale:
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(outputs[p])


if __name__ == "__main__":
    main()
