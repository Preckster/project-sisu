# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares two runs of the same web platform tests, test by test.

Usage: python3 wpt_compare.py LABEL_A LOG_A LABEL_B LOG_B

Each log is the `--log-raw` output of `./mach test-wpt`: one JSON object per line. A test passed
completely when a reference test or crash test reports PASS, or when a script test's harness
reports OK and all its subtests report PASS. The script prints the totals of each run and every
test that passed completely in one run and not in the other, with what the other run reported.

A test that fails now and then shows up here as a difference. One pair of runs cannot tell such a
test from one that the second run's mode breaks.
"""

import json
import sys

Result = tuple[str, dict[str, str]]


def load(path: str) -> dict[str, Result]:
    """Every test that finished, with its status and the statuses of its subtests."""
    statuses: dict[str, str] = {}
    subtests: dict[str, dict[str, str]] = {}
    with open(path, encoding="utf-8", errors="replace") as file:
        for line in file:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if entry.get("action") == "test_status":
                subtests.setdefault(entry["test"], {})[entry["subtest"]] = entry["status"]
            elif entry.get("action") == "test_end":
                statuses[entry["test"]] = entry["status"]
    return {test: (status, subtests.get(test, {})) for test, status in statuses.items()}


def passed(result: Result) -> bool:
    status, subtests = result
    return status in ("PASS", "OK") and all(subtest == "PASS" for subtest in subtests.values())


def describe(result: Result | None) -> str:
    if result is None:
        return "did not finish"
    status, subtests = result
    if not subtests:
        return status
    good = sum(1 for subtest in subtests.values() if subtest == "PASS")
    return f"{status}, {good} of {len(subtests)} subtests passed"


def totals(label: str, run: dict[str, Result]) -> None:
    statuses = [status for status, _ in run.values()]
    print(
        f"{label}: {len(run)} tests finished, {sum(1 for result in run.values() if passed(result))} passed "
        f"completely, {statuses.count('TIMEOUT')} timed out, {statuses.count('CRASH')} crashed; "
        f"{sum(len(subtests) for _, subtests in run.values())} subtests, "
        f"{sum(1 for _, subtests in run.values() for subtest in subtests.values() if subtest == 'PASS')} passed"
    )


def only_in(label: str, run: dict[str, Result], other_label: str, other: dict[str, Result]) -> None:
    tests = sorted(test for test, result in run.items() if passed(result) and not passed(other.get(test, ("", {}))))
    print()
    print(f"passed completely with {label} and not with {other_label}: {len(tests)}")
    for test in tests:
        print(f"  {test}  ({other_label}: {describe(other.get(test))})")


def main() -> int:
    if len(sys.argv) != 5:
        print(__doc__)
        return 2
    label_a, log_a, label_b, log_b = sys.argv[1:]
    run_a, run_b = load(log_a), load(log_b)
    totals(label_a, run_a)
    totals(label_b, run_b)
    only_in(label_a, run_a, label_b, run_b)
    only_in(label_b, run_b, label_a, run_a)
    return 0


if __name__ == "__main__":
    sys.exit(main())
