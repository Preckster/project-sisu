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
characters. `wpt_summary.py`,
`wpt_compare.py` and `wpt_mode_diff.py` read the result as they read the raw log, and give the
same figures.
"""

import json
import sys

KEEP = ("action", "time", "test", "subtest", "status", "expected")
PANIC_MARKS = ("panicked at", "internal error", "Browser not responding")


def main(path: str) -> None:
    with open(path, encoding="utf-8", errors="replace") as log:
        for line in log:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if entry.get("action") in ("test_start", "test_status", "test_end"):
                short = {name: entry[name] for name in KEEP if name in entry}
                if entry.get("status") not in (None, "PASS", "OK") and entry.get("message"):
                    short["message"] = entry["message"][:300]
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
