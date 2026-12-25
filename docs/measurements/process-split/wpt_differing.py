# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The tests that did not end the same in every one of several runs, one id for each line.

Usage: python3 wpt_differing.py DIGEST DIGEST [DIGEST ...] > differing.txt

A digest is what docs/design/process-split/wpt-multiprocess/wpt_digest.py prints. Two results are the same
when the status and the number of subtests and of passed subtests are. A test that one of the runs has no
result for differs too. On standard error: the number of tests, and of those that differ.
"""

import json
import sys


def results(path: str) -> dict[str, tuple[str, int, int]]:
    found = {}
    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if line.startswith('{"action":"test_result"'):
                entry = json.loads(line)
                found[entry["test"]] = (entry["status"], entry["subtests"], entry["passed"])
    return found


def main(paths: list[str]) -> None:
    runs = [results(path) for path in paths]
    if not all(runs):
        sys.exit("wpt_differing: a run without a single result")
    tests = sorted(set().union(*runs))
    differing = [test for test in tests if len({run.get(test) for run in runs}) > 1]
    for test in differing:
        print(test)
    print(f"{len(tests)} tests, {len(differing)} differ", file=sys.stderr)


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    main(sys.argv[1:])
