#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Shows what each run reported for the tests named `*.any.serviceworker.html`.

Usage: python3 sw_tests_table.py NAME=LOG... > table.txt

Each argument is a name for a run and its log (the `--log-raw` output of `./mach test-wpt`, or the short form
that `slice_filter.py` makes), compressed with xz or not. For every such test the table has one column per
run: the status of the test and, in brackets, the subtests that passed out of those reported. Tests that
never finished in a run show `-`. The last lines count the tests whose column is the same as in the first run.
"""

import json
import lzma
import sys


def read(path: str) -> dict[str, str]:
    opener = lzma.open if path.endswith(".xz") else open
    status: dict[str, str] = {}
    subtests: dict[str, tuple[int, int]] = {}
    with opener(path, "rt", encoding="utf-8", errors="replace") as handle:
        for line in handle:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            test = entry.get("test")
            if not test or not test.endswith(".any.serviceworker.html"):
                continue
            action = entry.get("action")
            if action == "test_status":
                passed, total = subtests.get(test, (0, 0))
                subtests[test] = (passed + (entry.get("status") == "PASS"), total + 1)
            elif action == "test_end":
                status[test] = entry.get("status")
    result = {}
    for test, test_status in status.items():
        passed, total = subtests.get(test, (0, 0))
        result[test] = f"{test_status} ({passed}/{total})"
    return result


def main(arguments: list[str]) -> None:
    runs = []
    for argument in arguments:
        name, _, path = argument.partition("=")
        runs.append((name, read(path)))
    tests = sorted(set().union(*(run.keys() for _, run in runs)))
    print("\t".join(["test"] + [name for name, _ in runs]))
    for test in tests:
        print("\t".join([test] + [run.get(test, "-") for _, run in runs]))
    first = runs[0][1]
    print()
    print(f"{len(tests)} tests named *.any.serviceworker.html")
    for name, run in runs[1:]:
        same = sum(1 for test in tests if run.get(test) == first.get(test))
        print(f"{name}: {same} of {len(tests)} the same as {runs[0][0]}")


main(sys.argv[1:])
