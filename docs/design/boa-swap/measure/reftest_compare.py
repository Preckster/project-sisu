# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares two raw logs of `./mach test-wpt` over the same list of reference tests.

Usage: python3 reftest_compare.py <ids> <spidermonkey raw log> <boa raw log> [--out <differences.tsv>]

`<ids>` is the list of test ids that was run (`--include-file`; lines that start with `#` are comments).
The two logs are the `--log-raw` output of the SpiderMonkey run and of the Boa run. A test that has no
`test_end` in a log is `MISSING` there. If a test has more than one `test_end` (a retry), the last counts.

What is counted, in this order:

- the tests in the list, and how many each log has an end for;
- the tests with the same status in both logs (the share that issue 16's check asks for), and of those
  how many are the same *picture* as well: a reference test's `FAIL` message holds the hashes of the test's
  and of the reference's screenshots, and two builds that draw the same page give the same hashes;
- the statuses of each log, and the table of status pairs for the tests whose status differs.

With `--out`, one line per test whose status differs is written, tab separated: id, status in the
SpiderMonkey run, status in the Boa run, the message of the SpiderMonkey run, the message of the Boa run.
"""

import collections
import json
import sys


def read_ids(path: str) -> list[str]:
    with open(path, encoding="utf-8") as file:
        return [line.strip() for line in file if line.strip() and not line.startswith("#")]


def read_log(path: str, wanted: set[str]) -> dict[str, tuple[str, str]]:
    results: dict[str, tuple[str, str]] = {}
    with open(path, encoding="utf-8", errors="replace") as log:
        for line in log:
            if '"test_end"' not in line:
                continue
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            test = entry.get("test")
            if entry.get("action") == "test_end" and test in wanted:
                results[test] = (entry.get("status", "?"), entry.get("message") or "")
    return results


def main(argv: list[str]) -> int:
    out = None
    if "--out" in argv:
        at = argv.index("--out")
        out = argv[at + 1]
        del argv[at : at + 2]
    ids_path, sm_path, boa_path = argv
    ids = read_ids(ids_path)
    wanted = set(ids)
    sm = read_log(sm_path, wanted)
    boa = read_log(boa_path, wanted)

    same = same_picture = 0
    differ: list[tuple[str, str, str, str, str]] = []
    pairs: collections.Counter[tuple[str, str]] = collections.Counter()
    sm_status: collections.Counter[str] = collections.Counter()
    boa_status: collections.Counter[str] = collections.Counter()
    for test in ids:
        a = sm.get(test, ("MISSING", ""))
        b = boa.get(test, ("MISSING", ""))
        sm_status[a[0]] += 1
        boa_status[b[0]] += 1
        if a[0] == b[0] and a[0] != "MISSING":
            same += 1
            if a[1] == b[1]:
                same_picture += 1
        else:
            differ.append((test, a[0], b[0], a[1], b[1]))
            pairs[(a[0], b[0])] += 1

    total = len(ids)
    print(f"tests in the list: {total}")
    ended_sm = total - sm_status["MISSING"]
    ended_boa = total - boa_status["MISSING"]
    print(f"ended in the SpiderMonkey log: {ended_sm}; in the Boa log: {ended_boa}")
    print("SpiderMonkey:", ", ".join(f"{k} {v}" for k, v in sorted(sm_status.items())))
    print("Boa:         ", ", ".join(f"{k} {v}" for k, v in sorted(boa_status.items())))
    print(f"same status in both: {same} of {total} ({100 * same / total:.2f} %)")
    print(f"  of those, the same message too (for FAIL: the same screenshot hashes): {same_picture}")
    print(f"different status: {len(differ)}")
    for (a, b), count in sorted(pairs.items(), key=lambda item: -item[1]):
        print(f"  SpiderMonkey {a} / Boa {b}: {count}")
    if out:
        with open(out, "w", encoding="utf-8") as file:
            for test, a, b, ma, mb in differ:
                file.write("\t".join([test, a, b, ma.replace("\n", " | "), mb.replace("\n", " | ")]) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
