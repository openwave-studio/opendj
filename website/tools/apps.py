#!/usr/bin/env python3
"""Writes the open-source apps directory (website/apps/apps.json) into
apps/index.html as cards, between <!-- apps:begin --> and <!-- apps:end -->.

    python3 tools/apps.py           # update website/apps/index.html
    python3 tools/apps.py dist      # update the built page in dist/
"""
import html
import json
import pathlib
import re
import sys

SITE = pathlib.Path(__file__).resolve().parent.parent


def card(app, cats):
    e = html.escape
    return (
        f'      <a class="box app-card" href="{e(app["url"])}" data-cat="{e(app["category"])}">'
        f'<span class="top"><h3>{e(app["name"])}</h3><span class="cat">{e(cats[app["category"]])}</span></span>'
        f'<p>{e(app["summary"])}</p>'
        f'<span class="foot">{e(app["licence"])} · {e(app["platforms"])}</span></a>'
    )


def main(argv):
    root = SITE / argv[0] if argv else SITE
    data = json.loads((SITE / "apps/apps.json").read_text())
    cats = data["categories"]
    apps = sorted(data["apps"], key=lambda a: (list(cats).index(a["category"]), a["name"].lower()))
    cards = "\n".join(card(a, cats) for a in apps)
    page = root / "apps/index.html"
    text = page.read_text()
    new = re.sub(r"<!-- apps:begin -->.*?<!-- apps:end -->",
                 lambda _: f"<!-- apps:begin -->\n{cards}\n<!-- apps:end -->", text, flags=re.S)
    new = re.sub(r'(<p class="app-count"[^>]*>)\d+ apps', rf"\g<1>{len(apps)} apps", new)
    page.write_text(new)


if __name__ == "__main__":
    main(sys.argv[1:])
