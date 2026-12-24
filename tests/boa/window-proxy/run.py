# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Loads the pages of this folder from two origins in a servoshell of the Boa build (issues #625 and #626).

    python3 tests/boa/window-proxy/run.py target/debug/servoshell

Fails unless every line that the pages log with "W625" says PASS, there are as many as below, and the last is DONE.
Ends as soon as DONE is logged.
"""

import functools
import http.server
import subprocess
import sys
import threading
from pathlib import Path

PASSES = 79
TIMEOUT = 240


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format: str, *args: object) -> None:
        pass


def serve() -> str:
    """Serves this folder on a free port of 127.0.0.1 until the program ends, and gives its address."""
    handler = functools.partial(Quiet, directory=str(Path(__file__).parent))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_port}/"


def main() -> int:
    address = f"{serve()}index.html?{serve()}"
    program = subprocess.Popen(
        [sys.argv[1], "--headless", address], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
    )
    timer = threading.Timer(TIMEOUT, program.kill)
    timer.start()
    log = []
    done = False
    for line in program.stdout:
        log.append(line)
        if "W625" in line:
            print(line, end="")
        if "W625 DONE" in line:
            done = True
            break
    timer.cancel()
    program.kill()
    program.wait()

    lines = [line for line in log if "W625" in line]
    passes = sum("W625 PASS" in line for line in lines)
    failed = any("W625 FAIL" in line or "panicked" in line for line in log)
    if done and not failed and passes == PASSES:
        return 0
    # A panic's message is above a backtrace that is longer than the end of the log that is printed.
    panic = next((at for at, line in enumerate(log) if "panicked" in line or "ERROR" in line), None)
    if panic is not None:
        print("".join(log[panic : panic + 5]))
    print("".join(log[-60:]))
    print(f"window-proxy: done={done} failed={failed} passes={passes}, expected {PASSES}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
