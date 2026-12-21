# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares two runs of the web platform tests in one process with two runs in several processes.

Usage: python3 wpt_mode_diff.py [--only IDS] [--depth N] [--modes A,B] SINGLE_1 SINGLE_2 MULTI_1 MULTI_2

Each argument is the log of one run: the `--log-raw` output of `./mach test-wpt`, or the short
form that `slice_filter.py` makes, compressed or not; a run made in slices has one log per slice,
separated by commas. `--modes A,B` names the two modes in the output (default `one process,several processes`; the
sandbox comparison of #357 uses `without --sandbox,with --sandbox`, and "A" is then the baseline). `--only IDS` leaves out the tests that are not in the file (see
`wpt_compare.py`). With `--depth N` a directory is the first N parts of a test's path, as for
`wpt_summary.py` (default 1: `css`; with 2: `css/css-text`). A test "passed" as `wpt_compare.py` defines it.

It prints:

1. the totals of the four runs;
2. every top-level directory whose count of passed tests is not the same in all four runs, with
   the counts, and whether the two runs of one mode lie on one side of the two runs of the other
   (then the mode moved the count; if the ranges overlap, the difference is as large as the
   difference between two runs of one mode and says little);
3. the tests that **differ in both pairs of runs**: passed completely in both runs in one process
   and in neither run in several processes ("broken by the mode"), or the other way round
   ("passed only in several processes"), with what the other mode reported;
4. the tests that did not pass completely in either mode, with fewer subtests passed in both runs of
   one mode than in both runs of the other;
5. how many tests changed between the two runs of one mode (the noise of the run), and how many
   changed in one pair only;
6. the panics in the process output of each run, by place in the source.
"""

import collections
import importlib.util
import json
import os
import re
import sys

# The comparison of two runs is in the probe's directory; it is not a package, so it is loaded by path.
_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "probe", "wpt_compare.py")
_spec = importlib.util.spec_from_file_location("wpt_compare", _path)
assert _spec is not None and _spec.loader is not None
_compare = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_compare)
describe = _compare.describe
load = _compare.load
open_log = _compare.open_log
passed = _compare.passed
read_ids = _compare.read_ids

# A test's status, how many subtests it reported, and how many of them passed.
Result = tuple[str, int, int]

DEPTH = 1


def directory(test: str) -> str:
    """The first DEPTH parts of the test's path, as `wpt_summary.py --depth` does."""
    return "/".join(test.lstrip("/").split("?", 1)[0].split("/")[:DEPTH])


def good(run: dict[str, Result], test: str) -> bool:
    return test in run and passed(run[test])


def subtests_passed(run: dict[str, Result], test: str) -> int:
    return run[test][2] if test in run else -1


def panics(paths: str) -> collections.Counter:
    """The places in the source that the logs' panic messages name, with how often. Two forms are
    read: Rust's own (`thread 'X' panicked at path:line:column`) and Servo's panic hook
    (`message (thread X, at path:line)`, whatever the message is: before issue #456 only a line with
    "internal error" in it was looked at, and most panics were missed). The line number is left out: the runner
    cuts long output into pieces, and a piece may end inside it."""
    found: collections.Counter = collections.Counter()
    for path in paths.split(","):
        with open_log(path) as file:
            for line in file:
                if "panicked at" not in line and "internal error" not in line and "(thread " not in line:
                    continue
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                text = str(entry.get("message", "")) + str(entry.get("data", ""))
                match = re.search(r"thread '([^']*)'.* panicked at ([^\s:]+)", text)
                if not match:
                    match = re.search(r"\(thread ([^,)]*), at ([^\s:)]+)", text)
                if match:
                    thread = re.sub(r"\d+", "N", match.group(1))
                    found[f"{match.group(2)} (thread {thread})"] += 1
    return found


def main(arguments: list[str]) -> int:
    global DEPTH
    only = None
    mode_a, mode_b = "one process", "several processes"
    while arguments[:1] in (["--only"], ["--depth"], ["--modes"]) and len(arguments) > 1:
        if arguments[0] == "--only":
            only = read_ids(arguments[1])
        elif arguments[0] == "--modes":
            mode_a, mode_b = arguments[1].split(",")
        else:
            DEPTH = int(arguments[1])
        arguments = arguments[2:]
    if len(arguments) != 4:
        print(__doc__)
        return 2
    names = [f"{mode_a}, run 1", f"{mode_a}, run 2", f"{mode_b}, run 1", f"{mode_b}, run 2"]
    runs = [load(path, only) for path in arguments]
    s1, s2, m1, m2 = runs
    tests = sorted(set().union(*runs))

    print("== 1. The four runs")
    for name, run in zip(names, runs):
        statuses = [status for status, _, _ in run.values()]
        print(
            f"{name}: {len(run)} tests finished, {sum(1 for result in run.values() if passed(result))} passed "
            f"completely, {statuses.count('TIMEOUT')} timed out, {statuses.count('CRASH')} crashed; "
            f"{sum(total for _, total, _ in run.values())} subtests, {sum(ok for _, _, ok in run.values())} passed"
        )

    print()
    print("== 2. Directories whose count of passed tests is not the same in all four runs")
    counts: dict[str, list[int]] = collections.defaultdict(lambda: [0, 0, 0, 0])
    sub_counts: dict[str, list[int]] = collections.defaultdict(lambda: [0, 0, 0, 0])
    sizes: dict[str, int] = collections.Counter()
    for test in tests:
        name = directory(test)
        sizes[name] += 1
        for index, run in enumerate(runs):
            counts[name][index] += good(run, test)
            sub_counts[name][index] += run[test][2] if test in run else 0
    print(f"directory\ttests\t{mode_a} 1\t{mode_a} 2\t{mode_b} 1\t{mode_b} 2\tverdict\tsubtests passed (same order)")
    moved = same = 0
    for name in sorted(counts):
        row = counts[name]
        if len(set(row)) == 1 and len(set(sub_counts[name])) == 1:
            same += 1
            continue
        if max(row[2:]) < min(row[:2]):
            verdict = f"fewer in {mode_b}"
            moved += 1
        elif min(row[2:]) > max(row[:2]):
            verdict = f"more in {mode_b}"
            moved += 1
        else:
            verdict = "within the difference between runs" if len(set(row)) > 1 else "tests the same, subtests differ"
        print(
            f"{name}\t{sizes[name]}\t"
            + "\t".join(map(str, row))
            + f"\t{verdict}\t"
            + " ".join(map(str, sub_counts[name]))
        )
    print(f"{same} directories have the same counts in all four runs; in {moved} the mode moved the count.")

    broken = [t for t in tests if good(s1, t) and good(s2, t) and not good(m1, t) and not good(m2, t)]
    fixed = [t for t in tests if good(m1, t) and good(m2, t) and not good(s1, t) and not good(s2, t)]
    print()
    print(
        f"== 3. Tests that differ in both pairs of runs: passed in both runs {mode_a}, in neither {mode_b}: {len(broken)}"
    )
    by_directory = collections.Counter(directory(t) for t in broken)
    print("by directory: " + ", ".join(f"{name} {count}" for name, count in sorted(by_directory.items())))
    for test in broken:
        print(f"  {test}  ({mode_b}: {describe(m1.get(test))}; {describe(m2.get(test))})")
    print()
    print(f"   passed in both runs {mode_b}, in neither {mode_a}: {len(fixed)}")
    for test in fixed:
        print(f"  {test}  ({mode_a}: {describe(s1.get(test))}; {describe(s2.get(test))})")

    fewer = [
        t
        for t in tests
        if t not in broken
        and t not in fixed
        and max(subtests_passed(m1, t), subtests_passed(m2, t)) < min(subtests_passed(s1, t), subtests_passed(s2, t))
    ]
    more = [
        t
        for t in tests
        if t not in broken
        and t not in fixed
        and min(subtests_passed(m1, t), subtests_passed(m2, t)) > max(subtests_passed(s1, t), subtests_passed(s2, t))
    ]
    print()
    print(f"== 4. Tests with fewer subtests passed in both runs {mode_b} than in both runs {mode_a}: {len(fewer)}")
    for test in fewer:
        print(
            f"  {test}  ({mode_a}: {describe(s1.get(test))}; {describe(s2.get(test))}; {mode_b}: {describe(m1.get(test))}; {describe(m2.get(test))})"
        )
    print(f"   and with more subtests passed {mode_b}: {len(more)}")
    for test in more:
        print(
            f"  {test}  ({mode_a}: {describe(s1.get(test))}; {describe(s2.get(test))}; {mode_b}: {describe(m1.get(test))}; {describe(m2.get(test))})"
        )

    print()
    print("== 5. Noise: tests whose result is not the same in two runs of one mode")
    for name, a, b in ((mode_a, s1, s2), (mode_b, m1, m2)):
        unstable = [t for t in tests if good(a, t) != good(b, t)]
        print(f"{name}: {len(unstable)} tests passed completely in one run and not in the other")
    one_pair = [
        t
        for t in tests
        if t not in broken
        and t not in fixed
        and (good(s1, t) != good(m1, t) or good(s2, t) != good(m2, t))
        and (good(s1, t) == good(m1, t) or good(s2, t) == good(m2, t))
    ]
    print(f"{len(one_pair)} tests passed completely in one mode and not in the other in run 1 or in run 2, not in both")

    print()
    print("== 6. Panics in the process output, by place in the source")
    for name, path in zip(names, arguments):
        found = panics(path)
        print(f"{name}: {sum(found.values())} panics")
        for place, count in found.most_common(12):
            print(f"  {count:5d}  {place}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
