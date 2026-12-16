#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Shapes Cyrillic text in a variable web font under the `compare` back end.

Usage: probe_variable.py OUT_DIR FONT LABEL PORT

FONT is the address of a variable font that a site serves (a file next to the
page did not load in the engine; the font is not kept in the repository). For font weights 400 and 700, with the
variations of the font on (Servo's default) and off (`--pref
layout_css_font_variations_enabled=false`), it loads a small page through
WebDriver, waits for the font to load and the page to be laid out again, and
counts the "SHAPING DATA DIFFERENT" blocks and the shaping calls that the
engine printed. (`preck-headless load` takes its screenshot before a web font
has arrived, so it does not shape with the font.) Needs the servoshell in
OUT_DIR/target/debug and preck-headless in target/debug.
"""

import json
import os
import subprocess
import sys
import time
import urllib.request


def call(port: int, method: str, path: str, body: dict | None = None) -> dict:
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}{path}",
        data=json.dumps(body).encode() if body is not None else None,
        method=method,
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=90) as response:
        return json.load(response)


def run(out: str, port: int, page: str, log: str, extra_pref: str) -> None:
    wrapper = f"{out}/probe/wrapper-{port}.sh"
    with open(wrapper, "w", encoding="utf-8") as handle:
        handle.write(
            f"#!/bin/sh\nexec {out}/target/debug/servoshell --pref fonts_shaping_backend=compare "
            f'{extra_pref} "$@" >> "$SHAPING_STDOUT" 2>/dev/null\n'
        )
    os.chmod(wrapper, 0o755)
    open(log, "w").close()
    env = dict(os.environ, PRECK_SERVOSHELL=wrapper, SHAPING_STDOUT=log)
    server = subprocess.Popen(
        ["target/debug/preck-headless", "webdriver", "--port", str(port)],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        time.sleep(5)
        session = call(port, "POST", "/session", {"capabilities": {"alwaysMatch": {}}})["value"]["sessionId"]
        call(port, "POST", f"/session/{session}/url", {"url": f"file://{page}"})
        time.sleep(6)
        call(port, "DELETE", f"/session/{session}")
        call(port, "DELETE", f"/session/{session}/servo/shutdown")
    finally:
        time.sleep(1)
        server.terminate()
        server.wait()


def main() -> None:
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    out, font, label, port = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
    out = os.path.abspath(out)
    for weight in (400, 700):
        page = f"{out}/probe/{label}-{weight}.html"
        with open(page, "w", encoding="utf-8") as handle:
            handle.write(
                "<!doctype html><meta charset=utf-8>\n"
                f"<style>@font-face{{font-family:T;src:url({font});font-weight:100 900}}</style>\n"
                f'<body style="font:{weight} 16px/1.4 T">\n'
                "<p>Добавить в корзину и с о в корзину\n<p>Add to basket and so on, AV To\n"
            )
        for mode, pref in (
            ("variations on", ""),
            ("variations off", "--pref layout_css_font_variations_enabled=false"),
        ):
            log = f"{out}/probe/{label}-{weight}-{mode.replace(' ', '-')}.log"
            run(out, port, page, log, pref)
            with open(log, encoding="utf-8", errors="replace") as handle:
                text = handle.read()
            print(
                f"{label} weight {weight}, {mode}: {text.count('SHAPING DATA DIFFERENT')} differences, "
                f"{text.count('Cumulative timings')} shaping calls",
                flush=True,
            )


if __name__ == "__main__":
    main()
