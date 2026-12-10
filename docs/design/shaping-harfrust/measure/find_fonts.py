#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Lists the web fonts a page loads, through WebDriver.

Usage: find_fonts.py PORT SITE...

Starts `target/debug/preck-headless webdriver --port PORT`, loads each site in
a session of its own, waits 10 seconds, and prints the font files the page
fetched (from the resource timing entries whose name looks like a font) and the
families that `document.fonts` reports as loaded. Needs preck-headless in
target/debug; PRECK_SERVOSHELL says which servoshell it starts.
"""

import json
import subprocess
import sys
import time
import urllib.request

SCRIPT = """
const fonts = [];
document.fonts.forEach(f => fonts.push([f.family, f.weight, f.style, f.status]));
const files = performance.getEntriesByType('resource')
  .filter(e => /\\.(woff2?|ttf|otf)(\\?|$)/i.test(e.name) || e.initiatorType === 'css' && /font/i.test(e.name))
  .map(e => e.name);
return JSON.stringify({fonts: fonts, files: files});
"""


def call(port: int, method: str, path: str, body: dict | None = None) -> dict:
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}{path}",
        data=json.dumps(body).encode() if body is not None else None,
        method=method,
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=90) as response:
        return json.load(response)


def main() -> None:
    port, sites = int(sys.argv[1]), sys.argv[2:]
    server = subprocess.Popen(
        ["target/debug/preck-headless", "webdriver", "--port", str(port)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        time.sleep(5)
        for site in sites:
            session = call(port, "POST", "/session", {"capabilities": {"alwaysMatch": {}}})["value"]["sessionId"]
            try:
                call(port, "POST", f"/session/{session}/timeouts", {"pageLoad": 60000})
                call(port, "POST", f"/session/{session}/url", {"url": f"https://{site}/"})
                time.sleep(10)
                result = call(port, "POST", f"/session/{session}/execute/sync", {"script": SCRIPT, "args": []})
                print(site, result["value"], flush=True)
            except Exception as error:  # noqa: BLE001 - report and go on
                print(site, "error:", error, flush=True)
            finally:
                try:
                    call(port, "DELETE", f"/session/{session}")
                except Exception:  # noqa: BLE001
                    pass
            # one server serves one session at a time; give it a moment
            time.sleep(1)
    finally:
        try:
            call(port, "DELETE", "/session/x/servo/shutdown")
        except Exception:  # noqa: BLE001
            pass
        time.sleep(1)
        server.terminate()


if __name__ == "__main__":
    main()
