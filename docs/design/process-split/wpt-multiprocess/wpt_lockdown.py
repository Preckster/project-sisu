# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts what the Linux lockdown (`--sandbox`) refused in a run of the web platform tests, and in which tests.

Usage: python3 wpt_lockdown.py [--tsv FILE] [--dying FILE] LOG [LOG ...]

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

`--dying FILE` writes, for each test that ended `CRASH`, `TIMEOUT`, `ERROR` or `INTERNAL-ERROR`, what its servoshell
(with its content processes) wrote: the lines that `slice_filter.py` kept for the test, and with them, in the order
of their times, the panics and the lockdown's lines of the same servoshell from the end of the test before it to
five seconds after this one's end. Each line has the milliseconds since the test began in front (negative before it).
A log made before issue #456 has no such lines, and then the file has only the panics and the lockdown's lines.
"""

import collections
import json
import lzma
import re
import sys
from typing import TextIO

PROCESS = re.compile(r"^(?:\[(?:content|worker) \d+\] )?preck-lockdown: (content|worker) process \d+: (.*)$")
# As in `slice_filter.py`.
DID_NOT_END_WELL = ("CRASH", "TIMEOUT", "ERROR", "INTERNAL-ERROR")
AFTERWARDS = 5000


def open_log(path: str) -> TextIO:
    if path.endswith(".xz"):
        return lzma.open(path, "rt", encoding="utf-8", errors="replace")
    return open(path, encoding="utf-8", errors="replace")


def refused(call: str) -> bool:
    return call.endswith("was refused (EPERM)")


# The end of a test: its start, its end, the test, its status, the servoshell that ran it.
End = tuple[int, int, str, str, str]
# A line of a servoshell: its time, the test it is kept for (or None), the text, and for a cut the lines left out.
Line = tuple[int, str | None, str, int]


def write_dying(out: TextIO, ends: list[End], output: dict[str, list[Line]]) -> None:
    """What the servoshell of each test that did not end well wrote, from the end of the test before it on that
    servoshell to AFTERWARDS after its own end."""
    last_end: dict[str, int] = {}
    for start, end, test, status, process in sorted(ends, key=lambda item: item[1]):
        since = last_end.get(process, 0)
        last_end[process] = end
        if status not in DID_NOT_END_WELL:
            continue
        lines = [
            line for line in output.get(process, []) if since < line[0] <= end + AFTERWARDS and line[1] in (None, test)
        ]
        lines.sort(key=lambda line: line[0])
        written = sum(1 for line in lines if not line[3])
        left_out = sum(line[3] for line in lines)
        out.write(f"== {test}: {status} after {end - start} ms (servoshell {process}); {written} lines")
        out.write(f", {left_out} more left out\n" if left_out else "\n")
        for time, _, text, cut in lines:
            out.write(f"    ... {cut} lines left out ...\n" if cut else f"    {time - start:+7d} ms  {text}\n")


def main(paths: list[str], tsv: str | None, dying: str | None = None) -> int:
    notes: collections.Counter = collections.Counter()
    calls: collections.Counter = collections.Counter()
    tests_of: dict[str, set[str]] = collections.defaultdict(set)
    per_test: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    unattributed: collections.Counter = collections.Counter()
    other = collections.Counter()
    dying_out = open(dying, "w", encoding="utf-8") if dying else None
    for path in paths:
        owner: dict[str, str] = {}
        running: dict[str, list[tuple[int, int, str]]] = collections.defaultdict(list)
        lines: list[tuple[int, str, str]] = []
        # For `--dying`: every test's end, and every line of each servoshell (time, test or None, text, lines cut).
        ends: list[End] = []
        output: dict[str, list[Line]] = collections.defaultdict(list)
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
                        continue
                    process = str(entry.get("process", ""))
                    output[process].append((entry["time"], entry.get("test"), entry["data"], 0))
                    # The other lines are kept for a panic or for a test that did not end well.
                    if "preck-lockdown:" in entry["data"]:
                        lines.append((entry["time"], process, entry["data"]))
                elif action == "process_output_cut":
                    process = str(entry.get("process", ""))
                    output[process].append((entry["time"], entry.get("test"), "", entry.get("lines", 0)))
                elif action == "test_start" and "thread" in entry:
                    running[entry["thread"]].append((entry["time"], -1, entry["test"]))
                elif action == "test_end" and "thread" in entry:
                    spans = running[entry["thread"]]
                    for index in range(len(spans) - 1, -1, -1):
                        if spans[index][2] == entry["test"] and spans[index][1] == -1:
                            spans[index] = (spans[index][0], entry["time"], entry["test"])
                            if "process" in entry:
                                end = (spans[index][0], entry["time"], entry["test"], entry["status"])
                                ends.append(end + (entry["process"],))
                            break
        if dying_out:
            write_dying(dying_out, ends, output)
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
    if dying_out:
        dying_out.close()
    return 0


if __name__ == "__main__":
    arguments = sys.argv[1:]
    files: dict[str, str] = {}
    while arguments[:1] in (["--tsv"], ["--dying"]) and len(arguments) > 2:
        files[arguments[0]] = arguments[1]
        arguments = arguments[2:]
    if not arguments or arguments[0].startswith("--"):
        sys.exit(__doc__)
    sys.exit(main(arguments, files.get("--tsv"), files.get("--dying")))
