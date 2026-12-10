#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares two runs of the Web Platform Tests, test by test.

Usage: wpt_diff.py --a NAME LOG [LOG ...] --b NAME LOG [LOG ...] > differences.tsv

Each side is the `--log-raw` logs of one back end (several logs, one per
slice, are combined; the last result of a test wins). Prints one line for each
test whose outcome differs, or that has a subtest whose outcome differs:

    test    subtest ("" for the test itself)    status in a    status in b

and, on standard error, the totals: tests in both runs, tests that pass
completely in each, tests only in one, tests that differ, and the two
directions of difference (passes in a only; passes in b only).

A test "passes completely" as in boa-swap/measure/wpt_summary.py: the harness
status is PASS or OK and every subtest is PASS.
"""

import json
import sys


def read(paths: list[str]) -> dict[str, dict]:
    tests: dict[str, dict] = {}
    for path in paths:
        with open(path, encoding="utf-8", errors="replace") as log:
            for line in log:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                action, test = entry.get("action"), entry.get("test")
                if action not in ("test_start", "test_status", "test_end") or not test:
                    continue
                if action == "test_start":
                    tests[test] = {"subs": {}, "status": None}
                elif action == "test_status":
                    record = tests.setdefault(test, {"subs": {}, "status": None})
                    record["subs"][entry["subtest"]] = entry["status"]
                else:
                    record = tests.setdefault(test, {"subs": {}, "status": None})
                    record["status"] = entry["status"]
    return {name: record for name, record in tests.items() if record["status"] is not None}


def passes(record: dict) -> bool:
    return record["status"] in ("PASS", "OK") and all(s == "PASS" for s in record["subs"].values())


def main() -> None:
    args = sys.argv[1:]
    sides: dict[str, list[str]] = {}
    names: list[str] = []
    for index, arg in enumerate(args):
        if arg in ("--a", "--b"):
            names.append(args[index + 1])
            sides[args[index + 1]] = []
        elif index > 0 and args[index - 1] not in ("--a", "--b"):
            sides[names[-1]].append(arg)
    if len(names) != 2:
        sys.exit(__doc__)
    a_name, b_name = names
    a, b = read(sides[a_name]), read(sides[b_name])
    both = sorted(set(a) & set(b))
    print(f"test\tsubtest\t{a_name}\t{b_name}")
    differing = a_only = b_only = 0
    for test in both:
        ra, rb = a[test], b[test]
        rows = []
        if ra["status"] != rb["status"]:
            rows.append((test, "", ra["status"], rb["status"]))
        for sub in sorted(set(ra["subs"]) | set(rb["subs"])):
            sa, sb = ra["subs"].get(sub, "(absent)"), rb["subs"].get(sub, "(absent)")
            if sa != sb:
                rows.append((test, sub, sa, sb))
        if rows:
            differing += 1
            a_only += passes(ra) and not passes(rb)
            b_only += passes(rb) and not passes(ra)
            for row in rows:
                print("\t".join(row))
    print(
        f"tests in both: {len(both)}; pass completely: {a_name} {sum(passes(a[t]) for t in both)}, "
        f"{b_name} {sum(passes(b[t]) for t in both)}; only in {a_name}: {len(set(a) - set(b))}, "
        f"only in {b_name}: {len(set(b) - set(a))}; tests that differ: {differing} "
        f"(pass completely only in {a_name}: {a_only}, only in {b_name}: {b_only})",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()
