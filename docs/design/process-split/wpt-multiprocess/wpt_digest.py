# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Cuts the logs of one run down to one line for each test.

Usage: python3 wpt_digest.py LOG [LOG ...] > RUN.digest

The logs are the output of `slice_filter.py`, compressed or not, one for each slice of the run. The
cut-down log of the whole suite is about 20 MB compressed for one run, which is too much to keep in
the repository four times; this is about 1 MB. For every test that finished it prints one JSON line,
sorted by the test's id:

    {"action":"test_result","test":ID,"status":STATUS,"subtests":N,"passed":P,"events":E,"events_passed":Q,"ms":T}

`subtests` and `passed` count the subtests by name, as `wpt_compare.py` does; `events` and
`events_passed` count every subtest result, as `wpt_summary.py` does (a subtest that is reported
twice counts twice); `ms` is the time from the start of the test to its end. A test that is in
several logs keeps its last result, as in both of those. After the tests it prints, unchanged, every
line of the logs that reports a panic, so that `wpt_mode_diff.py` can count them. `wpt_compare.py`,
`wpt_mode_diff.py` and `wpt_summary.py` read this form as they read a log, and give the same figures.
"""

import json
import lzma
import re
import sys
from typing import TextIO

PANIC_MARKS = ("panicked at", "internal error")
# What servoshell's panic hook writes: the message, then the thread and the place (`... (thread Script#4, at
# components/script/dom/node.rs:123)`). A message that has neither of the words above is found by this alone
# (issue #456). The same expression is in `slice_filter.py` and `wpt_mode_diff.py`.
HOOK_PANIC = re.compile(r"\(thread .+, at [^\s()]+:\d+\)\s*$")


def open_log(path: str) -> TextIO:
    if path.endswith(".xz"):
        return lzma.open(path, "rt", encoding="utf-8", errors="replace")
    return open(path, encoding="utf-8", errors="replace")


def main(paths: list[str]) -> None:
    results: dict[str, dict] = {}
    panics: list[str] = []
    for path in paths:
        by_name: dict[str, dict[str, str]] = {}
        events: dict[str, list[str]] = {}
        starts: dict[str, int] = {}
        with open_log(path) as log:
            for line in log:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                action = entry.get("action")
                test = entry.get("test")
                if action in ("test_start", "test_status", "test_end") and test:
                    if action == "test_start":
                        starts[test] = entry["time"]
                        events[test] = []
                    elif action == "test_status":
                        by_name.setdefault(test, {})[entry["subtest"]] = entry["status"]
                        events.setdefault(test, []).append(entry["status"])
                    else:
                        named = list(by_name.pop(test, {}).values())
                        every = events.pop(test, [])
                        results[test] = {
                            "action": "test_result",
                            "test": test,
                            "status": entry["status"],
                            "subtests": len(named),
                            "passed": named.count("PASS"),
                            "events": len(every),
                            "events_passed": every.count("PASS"),
                            "ms": entry["time"] - starts.get(test, entry["time"]),
                        }
                elif any(mark in line for mark in PANIC_MARKS) or (
                    action == "process_output" and HOOK_PANIC.search(str(entry.get("data", "")))
                ):
                    panics.append(line.rstrip("\n"))
    for test in sorted(results):
        print(json.dumps(results[test], separators=(",", ":")))
    for line in panics:
        print(line)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
