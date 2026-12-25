#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A page is not told which palette the browser's window is drawn in (issue #550).

The built window is started once for each palette, light and dark, chosen as Settings keeps it
(`settings.json` of the profile), on a page from a server on the loopback address. The page sends
back what a page can learn about colours. The answers must all be the same. So that the run is
known to have changed the window, the picture of each must hold the colour of its own palette's
tab band.

Run it from the root of the checkout, in a display:

    xvfb-run -a python3 etc/ci/check_pages_not_told_palette.py target/debug/preck-shell
"""

import http.server
import json
import pathlib
import struct
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
import zlib

PALETTES = ["fjord", "birch", "aurora", "kaamos"]
LAYOUT_SECONDS = 3

PAGE = b"""<!doctype html><meta charset="utf-8"><title>probe</title><div id="d">x</div>
<script src="/laid-out.js"></script>
<script>
const told = {};
for (const query of ["(prefers-color-scheme: dark)", "(prefers-color-scheme: light)",
    "(prefers-contrast: more)", "(prefers-contrast: less)", "(prefers-contrast: custom)",
    "(forced-colors: active)", "(inverted-colors: inverted)",
    "(prefers-reduced-transparency: reduce)", "(color-gamut: p3)"])
  told[query] = matchMedia(query).matches;
const d = document.getElementById("d");
for (const name of ["Canvas", "CanvasText", "ButtonFace", "ButtonText", "Field", "FieldText",
    "Highlight", "HighlightText", "AccentColor", "AccentColorText", "LinkText", "VisitedText",
    "GrayText", "Mark", "MarkText", "ButtonBorder", "SelectedItem"]) {
  d.style.color = "";
  d.style.color = name;
  told[name] = getComputedStyle(d).color;
}
told.window = [innerWidth, innerHeight, outerWidth, outerHeight, screen.colorDepth];
const send = new XMLHttpRequest();
send.open("POST", "/told", false);
send.send(JSON.stringify(told));
</script>
"""


class Server(http.server.BaseHTTPRequestHandler):
    told: list[dict] = []

    def do_GET(self) -> None:
        kind, body = "text/html", PAGE
        if self.path == "/laid-out.js":
            # The page asks only once the window has been laid out (issue #1310): a theme that
            # changed the size of the page would not show in an answer given before that. The
            # parser waits for this script, and the window is laid out meanwhile.
            time.sleep(LAYOUT_SECONDS)
            kind, body = "text/javascript", b""
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self) -> None:
        body = self.rfile.read(int(self.headers["Content-Length"]))
        Server.told.append(json.loads(body))
        self.send_response(204)
        self.end_headers()

    def log_message(self, format: str, *args: object) -> None:
        pass


def colours_of(path: pathlib.Path) -> set[tuple[int, ...]]:
    """The colours of an 8-bit PNG that is not interlaced, as red, green and blue."""
    data = path.read_bytes()
    at, compressed = 8, b""
    width = height = step = 0
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at : at + 8])
        body = data[at + 8 : at + 8 + length]
        at += 12 + length
        if kind == b"IHDR":
            width, height, depth, form, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert depth == 8 and form in (2, 6) and interlace == 0, "a PNG of another form"
            step = 3 if form == 2 else 4
        elif kind == b"IDAT":
            compressed += body
    raw = zlib.decompress(compressed)
    size = width * step
    above = bytearray(size)
    found = set()
    for row in range(height):
        start = row * (size + 1)
        kind, line = raw[start], bytearray(raw[start + 1 : start + 1 + size])
        for i in range(size):
            left = line[i - step] if i >= step else 0
            up = above[i]
            corner = above[i - step] if i >= step else 0
            if kind == 1:
                line[i] = (line[i] + left) & 255
            elif kind == 2:
                line[i] = (line[i] + up) & 255
            elif kind == 3:
                line[i] = (line[i] + (left + up) // 2) & 255
            elif kind == 4:
                guess = left + up - corner
                near = min((left, up, corner), key=lambda value: abs(guess - value))
                line[i] = (line[i] + near) & 255
        above = line
        found.update(tuple(line[i : i + 3]) for i in range(0, size, step))
    return found


def main() -> int:
    program = pathlib.Path(sys.argv[1]).resolve()
    with open("preck/shell/palette.toml", "rb") as file:
        palettes = tomllib.load(file)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{server.server_address[1]}/"
    answers = {}
    with tempfile.TemporaryDirectory() as folder:
        for palette in PALETTES:
            for theme in ["light", "dark"]:
                run = f"{palette}, {theme}"
                print(run, flush=True)
                profile = pathlib.Path(folder) / f"{palette}-{theme}"
                profile.mkdir()
                values = {"appearance.palette": palette, "appearance.theme": theme}
                settings = {"form": 1, "mode": "user-friendly", "values": values}
                (profile / "settings.json").write_text(json.dumps(settings))
                picture = profile / "window.png"
                before = len(Server.told)
                subprocess.run(
                    [program, "--profile", profile, address, "--screenshot", picture],
                    check=True,
                    timeout=200,
                )
                if len(Server.told) == before:
                    print(f"{run}: the page sent nothing")
                    return 1
                answers[run] = Server.told[-1]
                variant = "dark" if palette == "kaamos" else theme
                band = palettes[f"{palette}-{variant}"]["raised"]
                wanted = tuple(bytes.fromhex(band[1:]))
                if wanted not in colours_of(picture):
                    print(f"{run}: the window was not drawn in this palette (no {band})")
                    return 1
    server.shutdown()
    first_run, first = next(iter(answers.items()))
    for run, told in answers.items():
        if told != first:
            differs = {
                name: (first.get(name), told.get(name)) for name in first | told if first.get(name) != told.get(name)
            }
            print(f"a page can tell {run} from {first_run}: {differs}")
            return 1
    print(f"A page was told the same in all {len(answers)} windows.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
