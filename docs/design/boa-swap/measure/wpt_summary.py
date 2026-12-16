# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Sums up raw web platform test logs, one line per top-level test directory.

Usage: python3 wpt_summary.py [--only <ids>] [--depth <n>] <raw log> [<raw log> ...] > summary.tsv

The input is the `--log-raw` output of `./mach test-wpt`: one JSON object per
line. Several logs (one per slice of a run) are combined. If a test occurs in
more than one log, the last occurrence counts. With `--only`, tests whose id
is not in the file `<ids>` (one id per line, as wpt_list_tests.py prints them)
are left out. Naming a directory on the command line of `mach test-wpt` runs
the tests under it that `tests/wpt/include.ini` skips, and this removes them.
With `--depth <n>` (default 1) a row is the first n parts of the test's path,
so `--depth 2` gives `css/css-fonts` and not `css`.

Columns of the output, tab separated, one header line, one line per directory
(the part of the test's path after the first slash), then a line `TOTAL`:

    directory   the top-level test directory
    tests       tests that finished (a test with variants counts once per
                variant)
    passed      tests that passed completely: a reftest or crashtest that
                reports PASS, or a script test whose harness reports OK and
                whose subtests all report PASS
    subtests    subtests of script tests, counted from their results
    sub_passed  subtests that report PASS
    timeout     tests that report TIMEOUT
    crash       tests that report CRASH
    seconds     sum of the tests' own running times, in seconds (the tests
                run in parallel, so this is not elapsed time)

The elapsed time of each log (first test start to last test end) goes to
standard error, with the total.
"""

import collections
import json
import lzma
import sys

PASSING = {"PASS", "OK"}


def main(paths: list[str], only: set[str] | None, depth: int = 1) -> None:
    tests: dict[str, dict] = {}
    starts: dict[str, int] = {}
    for path in paths:
        first = last = None
        opener = lzma.open if path.endswith(".xz") else open
        with opener(path, "rt", encoding="utf-8", errors="replace") as log:
            for line in log:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                action = entry.get("action")
                test = entry.get("test")
                if action not in ("test_start", "test_status", "test_end", "test_result") or not test:
                    continue
                if only is not None and test not in only:
                    continue
                if action == "test_result":  # one test as wpt_digest.py cut it down
                    passed = entry["events_passed"]
                    failed = entry["events"] - passed
                    record = {
                        "subs": ["PASS"] * passed + ["FAIL"] * failed,
                        "status": entry["status"],
                        "ms": entry["ms"],
                    }
                    tests[test] = record
                    continue
                stamp = entry["time"]
                first = stamp if first is None else min(first, stamp)
                last = stamp if last is None else max(last, stamp)
                if action == "test_start":
                    starts[test] = stamp
                    tests[test] = {"subs": [], "status": None, "ms": 0}
                elif action == "test_status":
                    tests.setdefault(test, {"subs": [], "status": None, "ms": 0})
                    tests[test]["subs"].append(entry["status"])
                elif action == "test_end":
                    record = tests.setdefault(test, {"subs": [], "status": None, "ms": 0})
                    record["status"] = entry["status"]
                    record["ms"] = stamp - starts.get(test, stamp)
        if first is not None:
            print(f"{path}: {(last - first) / 1000:.0f} s elapsed", file=sys.stderr)

    rows: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    for test, record in tests.items():
        if record["status"] is None:
            continue  # started, never finished (the run was stopped)
        directory = "/".join(test.lstrip("/").split("?", 1)[0].split("/")[:depth])
        row = rows[directory]
        row["tests"] += 1
        row["subtests"] += len(record["subs"])
        row["sub_passed"] += sum(1 for status in record["subs"] if status == "PASS")
        if record["status"] in PASSING and all(status == "PASS" for status in record["subs"]):
            row["passed"] += 1
        row["timeout"] += record["status"] == "TIMEOUT"
        row["crash"] += record["status"] == "CRASH"
        row["seconds"] += record["ms"] / 1000

    columns = ["tests", "passed", "subtests", "sub_passed", "timeout", "crash", "seconds"]
    print("\t".join(["directory"] + columns))
    total: collections.Counter = collections.Counter()
    for directory in sorted(rows):
        total.update(rows[directory])
        print("\t".join([directory] + [str(round(rows[directory][name])) for name in columns]))
    print("\t".join(["TOTAL"] + [str(round(total[name])) for name in columns]))


if __name__ == "__main__":
    arguments = sys.argv[1:]
    only = None
    depth = 1
    while arguments[:1] in (["--only"], ["--depth"]) and len(arguments) > 2:
        if arguments[0] == "--only":
            with open(arguments[1], encoding="utf-8") as ids:
                only = {line.strip() for line in ids if line.startswith("/")}
        else:
            depth = int(arguments[1])
        arguments = arguments[2:]
    if not arguments:
        sys.exit(__doc__)
    main(arguments, only, depth)
