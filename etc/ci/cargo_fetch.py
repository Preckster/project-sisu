# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Runs `cargo fetch --locked`, and once more if it fails (docs/checks.md, "Downloads that break off").

Usage:
    python3 etc/ci/cargo_fetch.py [arguments of cargo fetch]
    python3 etc/ci/cargo_fetch.py --self-test

`CARGO_NET_RETRY` covers what Cargo knows to be a passing fault. A git source can break off with an error that Cargo
does not try again, such as an SSL error, so the whole command runs a second time. What the first run has fetched
stays. The script ends with the exit code of the last run.
"""

import subprocess
import sys
import time

TRIES = 2
WAIT_SECONDS = 15


def fetch(command: list[str], run=subprocess.call, sleep=time.sleep, say=print) -> int:
    code = 1
    for attempt in range(1, TRIES + 1):
        code = run(command)
        if code == 0:
            return 0
        if attempt < TRIES:
            say(f"::warning::cargo fetch failed with exit code {code}. Trying again in {WAIT_SECONDS} seconds.")
            sys.stdout.flush()
            sleep(WAIT_SECONDS)
    return code


def self_test() -> list[str]:
    """Returns what `fetch` does wrong with made-up exit codes."""
    wrong = []
    for what, codes, result, runs in (
        ("a fetch that works runs once", [0, 9], 0, 1),
        ("a fetch that breaks off runs again", [101, 0], 0, 2),
        ("a fetch that fails twice fails", [101, 102, 0], 102, 2),
    ):
        left = list(codes)
        got = fetch(["cargo"], run=lambda _: left.pop(0), sleep=lambda _: None, say=lambda _: None)
        if (got, len(codes) - len(left)) != (result, runs):
            wrong.append(what)
    return wrong


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        wrong = self_test()
        for what in wrong:
            print(f"error: not so: {what}")
        return 1 if wrong else 0
    return fetch(["cargo", "fetch", "--locked", *sys.argv[1:]])


if __name__ == "__main__":
    sys.exit(main())
