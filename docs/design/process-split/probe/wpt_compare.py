# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares two runs of the same web platform tests, test by test.

Usage: python3 wpt_compare.py [--only IDS] LABEL_A LOG_A LABEL_B LOG_B

Each log is the `--log-raw` output of `./mach test-wpt`: one JSON object per line. A run made in
slices has one log per slice: give them as one argument, separated by commas (the last result for a
test wins). A log whose name ends in `.xz` is read compressed. A test passed completely when a
reference test or crash test reports PASS, or when a script test's harness reports OK and all its
subtests report PASS. The script prints the totals of each run and every test that passed
completely in one run and not in the other, with what the other run reported.

With `--only IDS` (a file with one test id per line, as `wpt_list_tests.py` prints them), tests that
are not in the file are left out. Naming a directory on the command line of `mach test-wpt` runs
the tests under it that `tests/wpt/include.ini` skips, and this removes them, as it does for
`wpt_summary.py`.

A test that fails now and then shows up here as a difference. One pair of runs cannot tell such a
test from one that the second run's mode breaks.
"""

import json
import lzma
import sys
from typing import IO

# A test's status, how many subtests it reported, and how many of them passed.
Result = tuple[str, int, int]


def open_log(path: str) -> IO[str]:
    if path.endswith(".xz"):
        return lzma.open(path, "rt", encoding="utf-8", errors="replace")
    return open(path, encoding="utf-8", errors="replace")


def load(paths: str, only: set[str] | None = None) -> dict[str, Result]:
    """Every test that finished, with its status and how many subtests it reported and passed.
    `paths` is a list of logs separated by commas; a test that is in several keeps its last result."""
    results: dict[str, Result] = {}
    for path in paths.split(","):
        subtests: dict[str, dict[str, str]] = {}
        with open_log(path) as file:
            for line in file:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                action = entry.get("action")
                test = entry.get("test")
                if not test or (only is not None and test not in only):
                    continue
                if action == "test_status":
                    subtests.setdefault(test, {})[entry["subtest"]] = entry["status"]
                elif action == "test_result":  # the digest of wpt_digest.py
                    results[test] = (entry["status"], entry["subtests"], entry["passed"])
                elif action == "test_end":
                    statuses = list(subtests.pop(test, {}).values())
                    results[test] = (entry["status"], len(statuses), statuses.count("PASS"))
    return results


def passed(result: Result) -> bool:
    status, total, good = result
    return status in ("PASS", "OK") and good == total


def describe(result: Result | None) -> str:
    if result is None:
        return "did not finish"
    status, total, good = result
    if not total:
        return status
    return f"{status}, {good} of {total} subtests passed"


def totals(label: str, run: dict[str, Result]) -> None:
    statuses = [status for status, _, _ in run.values()]
    print(
        f"{label}: {len(run)} tests finished, {sum(1 for result in run.values() if passed(result))} passed "
        f"completely, {statuses.count('TIMEOUT')} timed out, {statuses.count('CRASH')} crashed; "
        f"{sum(total for _, total, _ in run.values())} subtests, "
        f"{sum(good for _, _, good in run.values())} passed"
    )


def only_in(label: str, run: dict[str, Result], other_label: str, other: dict[str, Result]) -> None:
    tests = sorted(test for test, result in run.items() if passed(result) and not passed(other.get(test, ("", 0, 1))))
    print()
    print(f"passed completely with {label} and not with {other_label}: {len(tests)}")
    for test in tests:
        print(f"  {test}  ({other_label}: {describe(other.get(test))})")


def read_ids(path: str) -> set[str]:
    with open(path, encoding="utf-8") as ids:
        return {line.strip() for line in ids if line.startswith("/")}


def main() -> int:
    arguments = sys.argv[1:]
    only = None
    if arguments[:1] == ["--only"] and len(arguments) > 1:
        only = read_ids(arguments[1])
        arguments = arguments[2:]
    if len(arguments) != 4:
        print(__doc__)
        return 2
    label_a, log_a, label_b, log_b = arguments
    run_a, run_b = load(log_a, only), load(log_b, only)
    totals(label_a, run_a)
    totals(label_b, run_b)
    only_in(label_a, run_a, label_b, run_b)
    only_in(label_b, run_b, label_a, run_a)
    return 0


if __name__ == "__main__":
    sys.exit(main())
