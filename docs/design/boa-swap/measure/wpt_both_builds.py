# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compare the subtests of one run on SpiderMonkey and one on Boa, by name (milestone 5's check, issue #637).

    python3 wpt_both_builds.py --sm LOG [LOG ...] --boa LOG [LOG ...]

The logs are those of `./mach test-wpt --log-raw`, plain or gzipped; several logs of one build are the parts of one
run. Worker variants are counted apart (milestone 5, D8). Prints, for each of the four directories, the subtests
that pass on SpiderMonkey's build and how many of them pass on Boa's, and then every test that crashes on Boa.
"""

import argparse
import gzip
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), *[os.pardir] * 4)
sys.path.insert(0, os.path.join(ROOT, "etc", "ci"))

from boa_wpt import read_log  # noqa: E402

DIRECTORIES = ("console", "dom", "html/dom", "html/webappapis/timers")
WORKER = re.compile(r"\.(shared|service)?worker(-module)?\.html($|\?)")


def read_logs(paths: list[str]) -> dict:
    results = {}
    for path in paths:
        with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8") as log:
            part = read_log(log)
        twice = results.keys() & part.keys()
        if twice:
            sys.exit(f"{path}: {len(twice)} tests are in an earlier log too, the first: {min(twice)}")
        results.update(part)
    return results


def directory(test: str) -> str:
    return next(d for d in DIRECTORIES if test.startswith(f"/{d}/"))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sm", nargs="+", required=True)
    parser.add_argument("--boa", nargs="+", required=True)
    args = parser.parse_args()
    sm, boa = read_logs(args.sm), read_logs(args.boa)
    if sm.keys() != boa.keys():
        sys.exit(f"the two builds did not run the same tests: {len(sm.keys() ^ boa.keys())} differ")

    # {(is a worker variant, directory): [tests, passed on SpiderMonkey, of those on Boa]}
    table = {(worker, d): [0, 0, 0] for worker in (False, True) for d in DIRECTORIES}
    for test, (_, subtests) in sm.items():
        row = table[bool(WORKER.search(test)), directory(test)]
        passed = [name for name, status in subtests.items() if status == "PASS"]
        row[0] += 1
        row[1] += len(passed)
        row[2] += sum(boa[test][1].get(name) == "PASS" for name in passed)

    for worker, title in ((False, "Without worker variants"), (True, "Worker variants")):
        print(f"\n{title}\n| Directory | Tests | Passed on SpiderMonkey | Of those on Boa | Share |")
        print("| --- | ---: | ---: | ---: | ---: |")
        for d in DIRECTORIES:
            tests, on_sm, on_boa = table[worker, d]
            share = f"{100 * on_boa / on_sm:.2f} %" if on_sm else "none to pass"
            print(f"| `{d}/` | {tests:,} | {on_sm:,} | {on_boa:,} | {share} |")

    crashes = sorted(test for test, (status, _) in boa.items() if status == "CRASH")
    print(f"\nCRASH on Boa: {len(crashes)}, of which on SpiderMonkey too: {sum(sm[t][0] == 'CRASH' for t in crashes)}")
    for test in crashes:
        print(f"{'both' if sm[test][0] == 'CRASH' else 'boa '} {test}")
    print(f"CRASH on SpiderMonkey only: {sum(s == 'CRASH' and boa[t][0] != 'CRASH' for t, (s, _) in sm.items())}")


if __name__ == "__main__":
    main()
