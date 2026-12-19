# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Cuts a raw web platform test log down to what the comparison needs.

Usage: python3 slice_filter.py RAW_LOG > SHORT_LOG

The raw log of one slice of the whole suite is hundreds of megabytes, most of it the subtests of
`encoding`. This keeps, as the same JSON lines, `test_start`, `test_status` and `test_end` with
the fields `action`, `time`, `test`, `subtest`, `status` and `expected`, plus the `message` of a
test that did not pass (cut to 300 characters), and every other line that reports a panic (it has
"panicked at" or "internal error" in it), a lost browser ("Browser not responding", which the
runner writes just before the `CRASH` of the test it was running) or a `crash` action, cut to 600
characters. A line of the process output that has `preck-lockdown:` in it (the Linux lockdown of `--sandbox`: a
refused call, or the note that a content process is locked down) is kept with its `time`, `thread`, `process` (the
number of the servoshell that wrote it) and `data` (cut to 400 characters). The runner's thread that first writes a line of a
servoshell is kept once, as `{"action":"process_output","thread":...,"process":...}` with no `data`, and `test_start` and
`test_end` keep their `thread`: together they say which test was running on a servoshell when it wrote a line.
`wpt_summary.py`,
`wpt_compare.py` and `wpt_mode_diff.py` read the result as they read the raw log, and give the
same figures.
"""

import json
import sys

KEEP = ("action", "time", "test", "subtest", "status", "expected")
PANIC_MARKS = ("panicked at", "internal error", "Browser not responding")
# A line of the Linux lockdown (`--sandbox`): a refused call, or the note that a content process is locked down.
LOCKDOWN_MARK = "preck-lockdown:"


def main(path: str) -> None:
    owners: set[str] = set()
    with open(path, encoding="utf-8", errors="replace") as log:
        for line in log:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if (
                entry.get("action") == "process_output"
                and entry.get("process")
                and entry.get("thread") != "ProcessReader"
            ):
                # The runner's own thread (`TestRunnerManager-N`) writes the first lines of a servoshell, and it is also
                # the thread that runs the tests on it: this line says which thread a servoshell (`process`) belongs to.
                if entry["process"] not in owners:
                    owners.add(entry["process"])
                    owner = {name: entry[name] for name in ("action", "time", "thread", "process")}
                    print(json.dumps(owner, separators=(",", ":")))
            if entry.get("action") in ("test_start", "test_status", "test_end"):
                short = {name: entry[name] for name in KEEP if name in entry}
                if entry["action"] != "test_status" and "thread" in entry:
                    short["thread"] = entry["thread"]
                if entry.get("status") not in (None, "PASS", "OK") and entry.get("message"):
                    short["message"] = entry["message"][:300]
                print(json.dumps(short, separators=(",", ":")))
            elif LOCKDOWN_MARK in line and entry.get("action") == "process_output":
                short = {name: entry[name] for name in ("action", "time", "thread", "process") if name in entry}
                short["data"] = str(entry.get("data", "")).rstrip("\n")[:400]
                print(json.dumps(short, separators=(",", ":")))
            elif entry.get("action") == "crash" or any(mark in line for mark in PANIC_MARKS):
                short = {name: entry[name] for name in ("action", "time", "test", "level") if name in entry}
                for name in ("message", "data"):
                    if name in entry:
                        short[name] = str(entry[name])[:600]
                print(json.dumps(short, separators=(",", ":")))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
