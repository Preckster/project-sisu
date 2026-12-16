# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts crashes and "Browser not responding" in repeated runs of a list of tests.

Usage: python3 wpt_window_counts.py IDS LOGDIR

IDS is the list of test ids (one per line). LOGDIR holds the cut-down logs of `run_slice.sh`,
named `win-VARIANT-MODE-N.log.xz` (VARIANT `a` or `b`, MODE `single` or `multi`, N the number of the
pass). For each of the four combinations it prints the passes that have all the tests, the test
results counted, how many were `CRASH`, how many "Browser not responding" lines the runner wrote,
the passes that had at least one, and the tests that crashed (with the passes they crashed in). It
then compares the combinations with a two-sided Fisher exact test on the number of passes with a
crash, and on the number of crashed test results.
"""

import collections
import json
import lzma
import math
import os
import re
import sys

COMBINATIONS = (("a", "single"), ("b", "single"), ("a", "multi"), ("b", "multi"))


def read_pass(path: str, ids: set[str]) -> tuple[dict[str, str], int, int, int]:
    """Returns (statuses of the test ids, \"Browser not responding\" lines for a test of the ids, the same
    for other tests of the run, CRASH results of other tests of the run).

    The runner writes the line just before the `test_end` of the test that it gives `CRASH`, so a line
    belongs to the next test that ends.
    """
    statuses = {}
    waiting = 0
    here = other = other_crashes = 0
    with lzma.open(path, "rt", encoding="utf-8", errors="replace") as log:
        for line in log:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if "Browser not responding" in line:
                waiting += 1
            if entry.get("action") == "test_end":
                test = entry.get("test")
                if test in ids:
                    statuses[test] = entry["status"]
                    here += waiting
                else:
                    other += waiting
                    other_crashes += entry["status"] == "CRASH"
                waiting = 0
    other += waiting
    return statuses, here, other, other_crashes


def fisher_two_sided(a: int, b: int, c: int, d: int) -> float:
    """Two-sided Fisher exact test on [[a, b], [c, d]]."""
    n = a + b + c + d
    row1, col1 = a + b, a + c

    def prob(x: int) -> float:
        return math.comb(col1, x) * math.comb(n - col1, row1 - x) / math.comb(n, row1)

    observed = prob(a)
    low, high = max(0, row1 - (n - col1)), min(row1, col1)
    return min(1.0, sum(prob(x) for x in range(low, high + 1) if prob(x) <= observed * (1 + 1e-9)))


def main(ids_path: str, log_dir: str) -> None:
    with open(ids_path, encoding="utf-8") as ids_file:
        ids = {line.strip() for line in ids_file if line.strip()}
    results = {}
    for variant, mode in COMBINATIONS:
        passes = {}
        for name in sorted(os.listdir(log_dir)):
            found = re.fullmatch(rf"win-{variant}-{mode}-(\d+)\.log\.xz", name)
            if found:
                passes[int(found.group(1))] = read_pass(os.path.join(log_dir, name), ids)
        results[(variant, mode)] = passes

    print(
        '| Build | Mode | Passes | Test results | CRASH | "Browser not responding" | Crashes per pass | Passes with a crash | Other non-pass results |'
    )
    print("| --- | --- | --- | --- | --- | --- | --- | --- | --- |")
    summary = {}
    for (variant, mode), passes in results.items():
        results_count = crashes = not_responding = crash_passes = 0
        other = collections.Counter()
        crashed_tests = collections.defaultdict(list)
        for number, (statuses, not_resp, _, _) in sorted(passes.items()):
            results_count += len(statuses)
            not_responding += not_resp
            here = [test for test, status in statuses.items() if status == "CRASH"]
            crashes += len(here)
            crash_passes += bool(here or not_resp)
            for test in here:
                crashed_tests[test].append(number)
            for status in statuses.values():
                if status not in ("OK", "PASS", "CRASH", "SKIP"):
                    other[status] += 1
        label = "without #107" if variant == "a" else "with #107"
        mode_label = "one process" if mode == "single" else "several processes"
        print(
            f"| {label} | {mode_label} | {len(passes)} | {results_count} | {crashes} | {not_responding} | {crashes / max(len(passes), 1):.2f} | {crash_passes} | {dict(sorted(other.items()))} |"
        )
        summary[(variant, mode)] = (len(passes), results_count, crashes, crash_passes, crashed_tests)

    print()
    for (variant, mode), (_, _, _, _, crashed_tests) in summary.items():
        for test, numbers in sorted(crashed_tests.items(), key=lambda item: -len(item[1])):
            print(f"{variant} {mode}: {test}: {len(numbers)} passes ({','.join(map(str, numbers))})")

    print()
    for first, second in (
        (("a", "single"), ("b", "single")),
        (("a", "multi"), ("b", "multi")),
        (("a", "single"), ("a", "multi")),
        (("b", "single"), ("b", "multi")),
    ):
        passes1, count1, crashes1, crash_passes1, _ = summary[first]
        passes2, count2, crashes2, crash_passes2, _ = summary[second]
        by_passes = fisher_two_sided(crash_passes1, passes1 - crash_passes1, crash_passes2, passes2 - crash_passes2)
        by_results = fisher_two_sided(crashes1, count1 - crashes1, crashes2, count2 - crashes2)
        print(
            f"{first} against {second}: passes with a crash {crash_passes1}/{passes1} against {crash_passes2}/{passes2} "
            f"(p = {by_passes:.3f}); crashed results {crashes1}/{count1} against {crashes2}/{count2} (p = {by_results:.3f})"
        )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
