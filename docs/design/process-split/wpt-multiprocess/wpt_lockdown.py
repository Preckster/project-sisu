# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts what the Linux lockdown (`--sandbox`) refused in a run of the web platform tests, and in which tests.

Usage: python3 wpt_lockdown.py [--tsv FILE] LOG [LOG ...]

The logs are the output of `slice_filter.py`, compressed or not, one for each slice of the run. They hold the
lines that a locked-down content or worker process wrote (`preck-lockdown: content process 4242: openat("/etc/x")
was refused (EPERM)`; the other line that begins so is the note that the process is locked down), the test that
the runner started and ended, and which of the runner's threads each servoshell belongs to. A line is given to
the test that was running on that thread when the line was written, so it may belong to the test before or after
when a process is slow to write (a content process writes at once, but the runner reads its output a moment
later; the times are the runner's, so the error is a few milliseconds).

It prints the figures of the run, then every refused call (the kind and the path, with the number of the process
number left out) with how many times it was refused, in how many tests, and the first three tests. `--tsv FILE`
writes one line for each test that has a refusal (the test, the number of refusals, the refused calls, each with
its count). The refusals that no test could be given are only counted.
"""

import collections
import json
import lzma
import re
import sys
from typing import TextIO

PROCESS = re.compile(r"^preck-lockdown: (content|worker) process \d+: (.*)$")


def open_log(path: str) -> TextIO:
    if path.endswith(".xz"):
        return lzma.open(path, "rt", encoding="utf-8", errors="replace")
    return open(path, encoding="utf-8", errors="replace")


def refused(call: str) -> bool:
    return call.endswith("was refused (EPERM)")


def main(paths: list[str], tsv: str | None) -> int:
    notes: collections.Counter = collections.Counter()
    calls: collections.Counter = collections.Counter()
    tests_of: dict[str, set[str]] = collections.defaultdict(set)
    per_test: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    unattributed: collections.Counter = collections.Counter()
    other = collections.Counter()
    for path in paths:
        owner: dict[str, str] = {}
        running: dict[str, list[tuple[int, int, str]]] = collections.defaultdict(list)
        lines: list[tuple[int, str, str]] = []
        with open_log(path) as log:
            for text in log:
                try:
                    entry = json.loads(text)
                except ValueError:
                    continue
                action = entry.get("action")
                if action == "process_output":
                    if "data" not in entry:
                        owner.setdefault(entry["process"], entry["thread"])
                    else:
                        lines.append((entry["time"], entry.get("process", ""), entry["data"]))
                elif action == "test_start" and "thread" in entry:
                    running[entry["thread"]].append((entry["time"], -1, entry["test"]))
                elif action == "test_end" and "thread" in entry:
                    spans = running[entry["thread"]]
                    for index in range(len(spans) - 1, -1, -1):
                        if spans[index][2] == entry["test"] and spans[index][1] == -1:
                            spans[index] = (spans[index][0], entry["time"], entry["test"])
                            break
        for time, process, data in lines:
            match = PROCESS.match(data)
            if not match:
                other[data[:120]] += 1
                continue
            kind, call = match.groups()
            if not refused(call):
                notes[f"{kind} process: {call}"] += 1
                continue
            key = f"{kind} process: {call}"
            calls[key] += 1
            thread = owner.get(process)
            test = None
            for start, end, name in reversed(running.get(thread, [])):
                if start <= time:
                    # The line is given to the last test that began before it, if that test had not ended more
                    # than two seconds before: later than that, no test was running.
                    if end == -1 or time <= end + 2000:
                        test = name
                    break
            if test is None:
                unattributed[key] += 1
            else:
                tests_of[key].add(test)
                per_test[test][key] += 1
    print(
        f"refused calls: {sum(calls.values())}, in {len(per_test)} tests; {sum(unattributed.values())} with no test running"
    )
    for note, count in notes.most_common():
        print(f"{count:7d}  note: {note}")
    for text, count in other.most_common(5):
        print(f"{count:7d}  other preck-lockdown line: {text}")
    print()
    print("count\ttests\tcall\tfirst tests")
    for key, count in calls.most_common():
        names = sorted(tests_of[key])
        print(f"{count}\t{len(names)}\t{key}\t{' '.join(names[:3])}")
    if tsv:
        with open(tsv, "w", encoding="utf-8") as out:
            out.write("test\trefusals\tcalls\n")
            for test in sorted(per_test):
                counter = per_test[test]
                out.write(
                    f"{test}\t{sum(counter.values())}\t"
                    + "; ".join(f"{c} x {k}" for k, c in counter.most_common())
                    + "\n"
                )
    return 0


if __name__ == "__main__":
    arguments = sys.argv[1:]
    tsv_file = None
    if arguments[:1] == ["--tsv"] and len(arguments) > 2:
        tsv_file = arguments[1]
        arguments = arguments[2:]
    if not arguments:
        sys.exit(__doc__)
    sys.exit(main(arguments, tsv_file))
