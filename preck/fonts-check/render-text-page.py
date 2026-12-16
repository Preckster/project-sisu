#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Renders preck/fonts-check/pages/text.html (or, with --page bitmaps, pages/bitmaps.html, the page of
glyphs that are bitmaps) to a PNG with preck-headless, for the before and after comparison of
docs/design/fonts-skrifa.md.

    preck/fonts-check/render-text-page.py [--page text|bitmaps] OUTPUT.png

Run it from any directory, on a checkout where these have been built:

    ./mach build && ./mach build -p preck-headless

It starts two things on the loopback address and stops both when it ends: a small web server for
the checkout (a page opened from file: cannot load web fonts in Servo), and the engine, through
`preck-headless webdriver`. The window size is fixed, so that two renderings of the same build are
the same file, byte for byte.

The page sets its title when its web fonts have loaded, to say whether they did. The script waits
for that, and takes the screenshot only then. If the fonts did not all load, the screenshot is in
the fonts of the machine and cannot be compared with another, so the script says so and exits
with 1 (it still writes the screenshot, for looking at). Exit code 2: could not run.
"""

import base64
import functools
import http.server
import json
import pathlib
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from typing import Any

# The page and the title that says its fonts loaded as expected. Of the three web fonts of the bitmaps page
# only the `sbix` one loads: the browser's web font reader does not accept the two `CBDT` fonts (no cause
# was looked for). The glyphs of the colour emoji then come from the emoji font that the system has, which is
# a `CBDT` font too, so the page still draws both kinds of bitmap. If the other two ever load, this title
# changes and the script says so, which is the moment to change it here.
PAGES = {
    "text": ("preck/fonts-check/pages/text.html", "all 4 font families loaded"),
    "bitmaps": (
        "preck/fonts-check/pages/bitmaps.html",
        "1 of 3 font families loaded (not loaded: Check CBDT, Check Emoji)",
    ),
}
WINDOW_SIZE = "800x640"
START_TIMEOUT = 60
CHECK_TIMEOUT = 30


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format: str, *args: Any) -> None:
        pass


def free_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return int(probe.getsockname()[1])


class WebDriver:
    def __init__(self, port: int) -> None:
        self.base = f"http://127.0.0.1:{port}"

    def call(self, method: str, path: str, body: Any = None) -> Any:
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(
            self.base + path,
            data=data,
            method=method,
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.load(response).get("value")


def main() -> int:
    arguments = sys.argv[1:]
    page_name = "text"
    if len(arguments) == 3 and arguments[0] == "--page" and arguments[1] in PAGES:
        page_name = arguments[1]
        arguments = arguments[2:]
    if len(arguments) != 1:
        print(f"usage: {sys.argv[0]} [--page text|bitmaps] OUTPUT.png", file=sys.stderr)
        return 2
    page, fonts_loaded = PAGES[page_name]
    output = pathlib.Path(arguments[0]).resolve()
    root = pathlib.Path(__file__).resolve().parents[2]
    headless = root / "target" / "debug" / "preck-headless"
    if not headless.exists():
        print(f"{headless} does not exist; build it first (see the top of this file)", file=sys.stderr)
        return 2

    web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(root)))
    threading.Thread(target=web.serve_forever, daemon=True).start()

    port = free_port()
    engine = subprocess.Popen(
        [str(headless), "webdriver", "--port", str(port), "--window-size", WINDOW_SIZE],
        cwd=root,
        stdout=subprocess.DEVNULL,
    )
    driver = WebDriver(port)
    session = None
    try:
        deadline = time.monotonic() + START_TIMEOUT
        while True:
            try:
                driver.call("GET", "/status")
                break
            except (urllib.error.URLError, ConnectionError, OSError):
                if engine.poll() is not None or time.monotonic() > deadline:
                    print("the engine did not start", file=sys.stderr)
                    return 2
                time.sleep(0.2)

        session = driver.call("POST", "/session", {"capabilities": {"alwaysMatch": {}}})["sessionId"]
        driver.call("POST", f"/session/{session}/timeouts", {"pageLoad": 60000})
        url = f"http://127.0.0.1:{web.server_address[1]}/{page}"
        driver.call("POST", f"/session/{session}/url", {"url": url})

        # The title says "checked" only after the page has seen its fonts load or fail.
        title = ""
        deadline = time.monotonic() + CHECK_TIMEOUT
        while time.monotonic() < deadline:
            title = driver.call("GET", f"/session/{session}/title")
            if "fonts not checked" not in title:
                break
            time.sleep(0.2)

        png = base64.b64decode(driver.call("GET", f"/session/{session}/screenshot"))
        output.write_bytes(png)
        print(f"url:        {url}")
        print(f"title:      {title}")
        print(f"screenshot: {output} ({len(png)} bytes)")
        if fonts_loaded not in title:
            print(
                f"{sys.argv[0]}: the web fonts of the page did not all load (see the title "
                "above); the screenshot is not the one the plan compares",
                file=sys.stderr,
            )
            return 1
        return 0
    except (urllib.error.URLError, OSError, KeyError) as error:
        print(f"{sys.argv[0]}: {error}", file=sys.stderr)
        return 2
    finally:
        if session is not None:
            for method, path in (
                ("DELETE", f"/session/{session}"),
                ("DELETE", f"/session/{session}/servo/shutdown"),
            ):
                try:
                    driver.call(method, path)
                except (urllib.error.URLError, OSError):
                    pass
        try:
            engine.wait(timeout=10)
        except subprocess.TimeoutExpired:
            engine.kill()
            engine.wait()
        web.shutdown()


if __name__ == "__main__":
    sys.exit(main())
