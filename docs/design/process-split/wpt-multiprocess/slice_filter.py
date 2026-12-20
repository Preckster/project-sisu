# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Cuts a raw web platform test log down to what the comparison needs.

Usage: python3 slice_filter.py RAW_LOG > SHORT_LOG

The raw log of one slice of the whole suite is hundreds of megabytes, most of it the subtests of
`encoding`. This keeps, as the same JSON lines:

- `test_start`, `test_status` and `test_end` with the fields `action`, `time`, `test`, `subtest`, `status` and
  `expected`, plus the `message` of a test that did not pass (cut to 300 characters). `test_start` and `test_end`
  keep their `thread`, and `test_end` gets a `process`: the number of the servoshell that ran the test (the
  runner's `extra.browser_pid`).
- Every other line that reports a panic or a lost browser, cut to 600 characters: it has "panicked at" (Rust's own
  message) or "internal error" in it, or it is a line of servoshell's panic hook, which is what a servoshell
  writes at a panic and has neither of those words unless the message has them (`called `Option::unwrap()` on a
  `None` value (thread Script#4, at components/script/dom/node.rs:123)`: the message, then the thread and the
  place in brackets at the end of the line), or it has "Browser not responding" in it (the runner writes that just
  before the `CRASH` of the test it was running), or it is a `crash` action.
- A line of the process output that has `preck-lockdown:` in it (the Linux lockdown of `--sandbox`: a refused
  call, or the note that a content process is locked down), with its `time`, `thread`, `process` (the number of
  the servoshell that wrote it) and `data` (cut to 400 characters).
- The runner's thread that first writes a line of a servoshell, once, as
  `{"action":"process_output","thread":...,"process":...}` with no `data`: with the `thread` of `test_start` and
  `test_end` it says which test was running on a servoshell when it wrote a line.
- **The output of the servoshell of a test that ended `CRASH`, `TIMEOUT`, `ERROR` or `INTERNAL-ERROR`** (issue
  #456): every line that the servoshell, its content processes among it, wrote since the test before it on the
  same servoshell ended, and what it still writes in the five seconds after (a process that is dying goes on
  writing after the runner has given up on it). Each is a `process_output` line with `time`, `process`, `data` (cut
  to 600 characters) and `test`, the test it is kept for. At most the first 400 and the last 100 lines of a test
  are kept; a `process_output_cut` line between them says how many were left out. The lines above (a panic, the
  lockdown) are not written a second time: read with them, in the order of `time`, they are the whole output.
  `wpt_lockdown.py --dying` prints it test by test.

`wpt_summary.py`, `wpt_compare.py` and `wpt_mode_diff.py` read the result as they read the raw log, and give the
same figures.
"""

import collections
import json
import re
import sys
from typing import TextIO

KEEP = ("action", "time", "test", "subtest", "status", "expected")
PANIC_MARKS = ("panicked at", "internal error", "Browser not responding")
# What servoshell's panic hook writes (`ports/servoshell/panic_hook.rs`): the message, then the thread and the
# place. The same expression is in `wpt_digest.py` and `wpt_mode_diff.py`.
HOOK_PANIC = re.compile(r"\(thread .+, at [^\s()]+:\d+\)\s*$")
# A line of the Linux lockdown (`--sandbox`): a refused call, or the note that a content process is locked down.
LOCKDOWN_MARK = "preck-lockdown:"
# A test that ended so has the output of its servoshell kept.
DID_NOT_END_WELL = ("CRASH", "TIMEOUT", "ERROR", "INTERNAL-ERROR")
# How many lines of a servoshell are kept for such a test: the first and the last.
FIRST_LINES = 400
LAST_LINES = 100
# How long after the test's end the lines of its servoshell are still kept, in milliseconds.
AFTERWARDS = 5000


class Output:
    """The lines that a servoshell has written since its last test ended and that are not kept for another
    reason: the first FIRST_LINES and the last LAST_LINES, as (time, text)."""

    def __init__(self) -> None:
        self.first: list[tuple[int, str]] = []
        self.last: collections.deque[tuple[int, str]] = collections.deque(maxlen=LAST_LINES)
        self.count = 0

    def add(self, time: int, text: str) -> None:
        self.count += 1
        if len(self.first) < FIRST_LINES:
            self.first.append((time, text))
        else:
            self.last.append((time, text))


def write(entry: dict, out: TextIO) -> None:
    out.write(json.dumps(entry, separators=(",", ":")) + "\n")


def kept(time: int, process: str, test: str, text: str) -> dict:
    """A line of a servoshell that is kept for `test`, which did not end well."""
    return {"action": "process_output", "time": time, "process": process, "test": test, "data": text}


def filter_log(log: TextIO, out: TextIO) -> None:
    owners: set[str] = set()
    # What each servoshell has written since its last test ended.
    written: dict[str, Output] = {}
    # The servoshell that last ran a test on each of the runner's threads: when another takes its place, it is gone.
    servoshell_of: dict[str, str] = {}
    # The servoshells of a test that did not end well: the test, and the time until which their lines are kept.
    dying: dict[str, tuple[str, int, int]] = {}
    for line in log:
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        action = entry.get("action")
        if action == "process_output" and entry.get("process") and entry.get("thread") != "ProcessReader":
            # The runner's own thread (`TestRunnerManager-N`) writes the first lines of a servoshell, and it is also
            # the thread that runs the tests on it: this line says which thread a servoshell (`process`) belongs to.
            if entry["process"] not in owners:
                owners.add(entry["process"])
                owner = {name: entry[name] for name in ("action", "time", "thread", "process")}
                write(owner, out)
        if action in ("test_start", "test_status", "test_end"):
            short = {name: entry[name] for name in KEEP if name in entry}
            if action != "test_status" and "thread" in entry:
                short["thread"] = entry["thread"]
            if entry.get("status") not in (None, "PASS", "OK") and entry.get("message"):
                short["message"] = entry["message"][:300]
            process = None
            if action == "test_end":
                number = (entry.get("extra") or {}).get("browser_pid")
                if number is not None:
                    process = str(number)
                    short["process"] = process
            write(short, out)
            if process is None:
                continue
            thread = entry.get("thread", "")
            before = servoshell_of.get(thread)
            if before is not None and before != process:
                written.pop(before, None)
            servoshell_of[thread] = process
            output = written.pop(process, None)
            if entry.get("status") not in DID_NOT_END_WELL:
                continue
            if output is not None:
                for time, text in output.first:
                    write(kept(time, process, entry["test"], text), out)
                left_out = output.count - len(output.first) - len(output.last)
                if left_out > 0:
                    cut = {"action": "process_output_cut", "time": entry["time"], "process": process}
                    write(cut | {"test": entry["test"], "lines": left_out}, out)
                for time, text in output.last:
                    write(kept(time, process, entry["test"], text), out)
            dying[process] = (entry["test"], entry["time"] + AFTERWARDS, FIRST_LINES)
        elif action == "process_output" and "data" in entry:
            process = str(entry.get("process", ""))
            data = str(entry["data"]).rstrip("\n")
            if LOCKDOWN_MARK in data:
                short = {name: entry[name] for name in ("action", "time", "thread", "process") if name in entry}
                short["data"] = data[:400]
                write(short, out)
            elif any(mark in data for mark in PANIC_MARKS) or HOOK_PANIC.search(data):
                short = {name: entry[name] for name in ("action", "time", "process") if name in entry}
                short["data"] = data[:600]
                write(short, out)
            elif process in dying and entry["time"] <= dying[process][1] and dying[process][2] > 0:
                test, until, room = dying[process]
                dying[process] = (test, until, room - 1)
                write(kept(entry["time"], process, test, data[:600]), out)
            else:
                dying.pop(process, None)
                written.setdefault(process, Output()).add(entry["time"], data[:600])
        elif action == "crash" or any(mark in line for mark in PANIC_MARKS):
            short = {name: entry[name] for name in ("action", "time", "test", "level") if name in entry}
            for name in ("message", "data"):
                if name in entry:
                    short[name] = str(entry[name])[:600]
            write(short, out)


def main(path: str) -> None:
    with open(path, encoding="utf-8", errors="replace") as log:
        filter_log(log, sys.stdout)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
