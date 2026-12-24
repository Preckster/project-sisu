#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when GStreamer fetches something that the engine did not ask for.

Usage: python3 etc/ci/check_media_network.py [servoshell, default target/debug/servoshell]

A video element is given an HLS playlist that lists another playlist on a second server. The engine
fetches the first one, because the element asked for it. Only an HTTP client inside GStreamer would
ask for the second one. It is tried with no proxy, with the proxy of the environment and with the
browser's proxy preference. Needs a build with GStreamer and a system with its HLS plugin, without
which the check could not fail.
"""

import os
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

REQUESTS: list[tuple[str, str]] = []
DONE = threading.Event()
# Where the second playlist is, and the start of the first one's address. `main` sets both.
ELSEWHERE = 0
MEDIA = ""


def serve(name: str) -> int:
    class Handler(BaseHTTPRequestHandler):
        # The connection stays open after `CONNECT`.
        protocol_version = "HTTP/1.1"

        def do_CONNECT(self) -> None:
            # For a client that tunnels. What it sends into the tunnel is answered by this same
            # server. The browser sends its `http:` requests here as they are.
            self.send_response(200)
            self.end_headers()

        def log_message(self, format: str, *args: object) -> None:
            pass

        def do_GET(self) -> None:
            REQUESTS.append((name, self.path))
            if self.path.endswith("/page"):
                content_type, body = "text/html", page()
            elif self.path.endswith("/first.m3u8"):
                content_type = "application/vnd.apple.mpegurl"
                body = f"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=100000\nhttp://127.0.0.1:{ELSEWHERE}/second.m3u8\n"
            else:
                content_type, body = "text/plain", "x"
                if "/done" in self.path:
                    DONE.set()
            data = body.encode()
            self.send_response(200)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server.server_address[1]


def page() -> str:
    # `MEDIA` is where the first playlist is: the page's own server, or a name that only the proxy
    # can answer for.
    return f"""<!doctype html><video muted autoplay></video><script>
const video = document.querySelector('video');
const done = what => fetch('done?' + what);
video.onerror = () => done('error');
video.onplaying = () => done('playing');
setTimeout(() => done('timeout'), 20000);
video.src = '{MEDIA}first.m3u8';
</script>"""


def run(binary: str, case: str, url: str, env: dict[str, str], arguments: list[str]) -> list[str]:
    REQUESTS.clear()
    DONE.clear()
    environment = {key: value for key, value in os.environ.items() if not key.lower().endswith("_proxy")}
    environment.update(env)
    command = [binary, "--headless", "--window-size", "400x300", *arguments, url]
    with subprocess.Popen(command, env=environment) as browser:
        reported = DONE.wait(90)
        # A client that started on the second playlist gets the time to ask for it.
        threading.Event().wait(5)
        browser.kill()
    print(f"{case}: {sorted(set(REQUESTS))}")
    failures = []
    if not reported or not any(path.endswith("/first.m3u8") for _, path in REQUESTS):
        failures.append(f"{case}: the page did not try the playlist, so nothing was tested")
    for server, path in REQUESTS:
        if "second.m3u8" in path:
            failures.append(f"{case}: GStreamer asked the {server} server for {path}")
    return failures


def main() -> int:
    global ELSEWHERE, MEDIA
    binary = sys.argv[1] if len(sys.argv) > 1 else "target/debug/servoshell"
    if all(subprocess.run(["gst-inspect-1.0", "--exists", name]).returncode for name in ("hlsdemux2", "hlsdemux")):
        print("This system's GStreamer has no HLS plugin, so this check could not fail.", file=sys.stderr)
        return 1

    own = serve("page's")
    ELSEWHERE = serve("other")
    proxy = serve("proxy")
    proxy_url = f"http://127.0.0.1:{proxy}"

    MEDIA = ""
    failures = run(binary, "no proxy", f"http://127.0.0.1:{own}/page", {}, [])
    MEDIA = "http://media.invalid/"
    failures += run(binary, "proxy of the environment", "http://page.invalid/page", {"http_proxy": proxy_url}, [])
    preference = ["--pref", "network_proxy_mode=manual", "--pref", f"network_proxy_url={proxy_url}"]
    failures += run(binary, "proxy preference", "http://page.invalid/page", {}, preference)

    for failure in failures:
        print(failure, file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
