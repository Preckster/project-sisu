#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Loads pages under the `compare` back end through WebDriver and counts differences.

Usage: probe_page.py OUT_DIR PORT PAGE.html [PAGE.html ...]

For each page it starts a new engine (the servoshell in OUT_DIR/target/debug,
with `--pref fonts_shaping_backend=compare`), loads the page, waits 8 seconds
(for web fonts to arrive and the page to be laid out again), and prints the
number of "SHAPING DATA DIFFERENT" blocks and of shaping calls. The output of
the engine is kept in OUT_DIR/probe/<page>.log. (`preck-headless load` takes its
screenshot before a web font has arrived, so it does not shape with the font.)
Needs preck-headless in target/debug.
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


def run(out: str, port: int, page: str, log: str) -> None:
    wrapper = f"{out}/probe/wrapper-{port}.sh"
    with open(wrapper, "w", encoding="utf-8") as handle:
        handle.write(
            f"#!/bin/sh\nexec {out}/target/debug/servoshell --pref fonts_shaping_backend=compare "
            '"$@" >> "$SHAPING_STDOUT" 2>/dev/null\n'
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
        time.sleep(8)
        call(port, "DELETE", f"/session/{session}")
        call(port, "DELETE", f"/session/{session}/servo/shutdown")
    finally:
        time.sleep(1)
        server.terminate()
        server.wait()


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    out, port = os.path.abspath(sys.argv[1]), int(sys.argv[2])
    os.makedirs(f"{out}/probe", exist_ok=True)
    for page in sys.argv[3:]:
        page = os.path.abspath(page)
        log = f"{out}/probe/{os.path.basename(page)}.log"
        run(out, port, page, log)
        with open(log, encoding="utf-8", errors="replace") as handle:
            text = handle.read()
        print(
            f"{os.path.basename(page)}: {text.count('SHAPING DATA DIFFERENT')} differences, "
            f"{text.count('Cumulative timings')} shaping calls",
            flush=True,
        )


if __name__ == "__main__":
    main()
