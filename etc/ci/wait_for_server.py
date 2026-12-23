#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Waits until a server that a check has just started serves a page (issue #833).

Usage: python3 etc/ci/wait_for_server.py URL [--seconds N]
       python3 etc/ci/wait_for_server.py --self-test

Asks for URL again and again until the answer has status 200, for at most N seconds (30), and ends with status 1
and the last error if it never does. No proxy of the environment is used.

`--self-test` waits for a server that starts late, and for none, and fails unless the first is waited for and the
second ends with the error.
"""

import argparse
import http.client
import http.server
import socket
import sys
import threading
import time
import urllib.request

# The longest one request may take, and the pause between two requests.
REQUEST_SECONDS = 5.0
PAUSE_SECONDS = 0.2


def wait_for_server(url: str, seconds: float) -> str | None:
    """Returns None once URL answers with status 200, or what was last wrong after `seconds`."""
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    end = time.monotonic() + seconds
    while True:
        try:
            timeout = max(0.1, min(REQUEST_SECONDS, end - time.monotonic()))
            with opener.open(url, timeout=timeout) as answer:
                if answer.status == 200:
                    return None
                wrong = f"status {answer.status}"
        except (OSError, http.client.HTTPException) as error:
            wrong = str(error)
        if time.monotonic() >= end:
            return wrong
        time.sleep(PAUSE_SECONDS)


def main(url: str, seconds: float) -> int:
    started = time.monotonic()
    wrong = wait_for_server(url, seconds)
    if wrong is not None:
        print(f"wait_for_server.py: {url} did not answer within {seconds:g} s: {wrong}", file=sys.stderr)
        return 1
    print(f"wait_for_server.py: {url} answers after {time.monotonic() - started:.1f} s")
    return 0


class QuietHandler(http.server.BaseHTTPRequestHandler):
    def do_GET(self) -> None:
        self.send_response(200 if self.path == "/page" else 404)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, format: str, *args: object) -> None:
        pass


def self_test() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    url = f"http://127.0.0.1:{port}/page"
    failures = []

    if main(url, 1) != 1:
        failures.append("with no server the wait did not fail")

    servers = []

    def serve_late() -> None:
        time.sleep(2)
        server = http.server.ThreadingHTTPServer(("127.0.0.1", port), QuietHandler)
        servers.append(server)
        server.serve_forever()

    thread = threading.Thread(target=serve_late, daemon=True)
    thread.start()
    if main(url, 20) != 0:
        failures.append("a server that starts late was not waited for")
    elif main(f"http://127.0.0.1:{port}/no-such-page", 1) != 1:
        failures.append("a page that the server does not have counted as an answer")
    for server in servers:
        server.shutdown()
        server.server_close()

    for failure in failures:
        print(f"wait_for_server.py --self-test: {failure}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("url", nargs="?")
    parser.add_argument("--seconds", type=float, default=30)
    parser.add_argument("--self-test", action="store_true")
    options = parser.parse_args()
    if options.self_test:
        sys.exit(self_test())
    if options.url is None:
        parser.error("a URL is needed")
    sys.exit(main(options.url, options.seconds))
