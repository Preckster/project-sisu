# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compare the subtests of one run on SpiderMonkey and one on Boa, by name (milestone 5's check, issue #637).

    python3 wpt_both_builds.py --sm LOG [LOG ...] --boa LOG [LOG ...]
        [--directory DIR ...] [--causes N] [--least PERCENT]
    python3 wpt_both_builds.py --self-test

The logs are those of `./mach test-wpt --log-raw`, plain or gzipped; several logs of one build are the parts of one
run. Worker variants are counted apart (milestone 5, D8). Prints, for each directory, the subtests that pass on
SpiderMonkey's build and how many of them pass on Boa's, and then every test that crashes on Boa.

Without `--directory` the directories are the four of milestone 5. A test counts for the first directory that holds
it; one that is in none is counted as "(other)".
`--causes N` also lists the N commonest reasons why Boa's build fails what SpiderMonkey's passes: the message of the
subtest, or that of the test if the subtest was not reported, with names, numbers and addresses taken out.
`--least PERCENT` ends with 1 if a directory without worker variants is below that share, or if only Boa crashes.
"""

import argparse
import collections
import gzip
import json
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), *[os.pardir] * 4)
sys.path.insert(0, os.path.join(ROOT, "etc", "ci"))

from boa_wpt import read_log  # noqa: E402

DIRECTORIES = ("console", "dom", "html/dom", "html/webappapis/timers")
OTHER = "(other)"
WORKER = re.compile(r"\.(shared|service)?worker(-module)?\.html($|\?)")


def open_log(path: str):
    return (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8")


def read_logs(paths: list[str]) -> dict:
    results = {}
    for path in paths:
        with open_log(path) as log:
            part = read_log(log)
        twice = results.keys() & part.keys()
        if twice:
            sys.exit(f"{path}: {len(twice)} tests are in an earlier log too, the first: {min(twice)}")
        results.update(part)
    return results


def read_messages(lines) -> dict:
    """{(test, subtest or None): the message of what did not pass}, of a raw log."""
    messages = {}
    for line in lines:
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if entry.get("action") in ("test_status", "test_end") and entry.get("message"):
            messages[entry["test"], entry.get("subtest")] = entry["message"]
    return messages


def cause(status: str, message: str | None) -> str:
    """A message without what differs from test to test, so that equal causes are counted together."""
    if not message or not message.strip():
        return f"{status}, no message"
    text = message.strip().splitlines()[0]
    text = re.sub(r"\"[^\"]*\"|'[^']*'", "'…'", text)
    text = re.sub(r"https?://\S+", "URL", text)
    text = re.sub(r"\d+", "N", text)
    return f"{status}: {text[:160]}"


def directory(test: str, directories) -> str:
    return next((d for d in directories if test.startswith(f"/{d}/")), OTHER)


def count(sm: dict, boa: dict, directories) -> dict:
    """{(is a worker variant, directory): [tests, passed on SpiderMonkey, of those on Boa]}."""
    table = {(worker, d): [0, 0, 0] for worker in (False, True) for d in (*directories, OTHER)}
    for test, (_, subtests) in sm.items():
        row = table[bool(WORKER.search(test)), directory(test, directories)]
        passed = [name for name, status in subtests.items() if status == "PASS"]
        row[0] += 1
        row[1] += len(passed)
        row[2] += sum(boa[test][1].get(name) == "PASS" for name in passed)
    return table


def count_causes(sm: dict, boa: dict, messages: dict) -> dict:
    """{cause: [subtests, {tests}]} of what passes on SpiderMonkey's build only."""
    causes = collections.defaultdict(lambda: [0, set()])
    for test, (_, subtests) in sm.items():
        status, on_boa = boa[test]
        for name, result in subtests.items():
            if result != "PASS" or on_boa.get(name) == "PASS":
                continue
            if name in on_boa:
                why = cause(on_boa[name], messages.get((test, name)))
            else:
                why = "not reported, the test ends with " + cause(status, messages.get((test, None)))
            causes[why][0] += 1
            causes[why][1].add(test)
    return causes


def only_on_boa(sm: dict, boa: dict) -> list[str]:
    return sorted(test for test, (status, _) in boa.items() if status == "CRASH" and sm[test][0] != "CRASH")


def below(table: dict, least: float) -> list[str]:
    return [d for (worker, d), (_, on_sm, on_boa) in table.items() if not worker and 100 * on_boa < least * on_sm]


def self_test() -> None:
    log = [
        {"action": "test_status", "test": "/a/x.html", "subtest": "s", "status": "FAIL", "message": "no 'foo' at 12"},
        {"action": "test_end", "test": "/a/y.html", "status": "ERROR", "message": "gone\nat line 3"},
    ]
    messages = read_messages([json.dumps(entry) for entry in log] + ["{ cut"])
    sm = {
        "/a/x.html": ("OK", {"s": "PASS", "t": "PASS", "u": "FAIL"}),
        "/a/y.html": ("OK", {"s": "PASS"}),
        "/a/z.any.worker.html": ("OK", {"s": "PASS"}),
        "/b/c/v.html": ("OK", {"s": "PASS"}),
        "/b/w.html": ("CRASH", {}),
    }
    boa = {
        "/a/x.html": ("OK", {"s": "FAIL", "t": "PASS", "u": "PASS"}),
        "/a/y.html": ("ERROR", {}),
        "/a/z.any.worker.html": ("CRASH", {}),
        "/b/c/v.html": ("OK", {"s": "PASS"}),
        "/b/w.html": ("CRASH", {}),
    }
    table = count(sm, boa, ("a", "b/c"))
    assert table[False, "a"] == [2, 3, 1], table
    assert table[True, "a"] == [1, 1, 0], table
    assert table[False, "b/c"] == [1, 1, 1], table
    assert table[False, OTHER] == [1, 0, 0], table
    assert below(table, 90) == ["a"], below(table, 90)
    assert only_on_boa(sm, boa) == ["/a/z.any.worker.html"]
    causes = count_causes(sm, boa, messages)
    assert causes["FAIL: no '…' at N"] == [1, {"/a/x.html"}], causes
    assert causes["not reported, the test ends with ERROR: gone"] == [1, {"/a/y.html"}], causes
    assert causes["not reported, the test ends with CRASH, no message"][0] == 1, causes
    print("self-test passed")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sm", nargs="+")
    parser.add_argument("--boa", nargs="+")
    parser.add_argument("--directory", nargs="+", default=DIRECTORIES)
    parser.add_argument("--causes", type=int, default=0)
    parser.add_argument("--least", type=float)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not args.sm or not args.boa:
        parser.error("--sm and --boa are needed")
    directories = [d.strip("/") for d in args.directory]
    sm, boa = read_logs(args.sm), read_logs(args.boa)
    if sm.keys() != boa.keys():
        sys.exit(f"the two builds did not run the same tests: {len(sm.keys() ^ boa.keys())} differ")

    table = count(sm, boa, directories)
    for worker, title in ((False, "Without worker variants"), (True, "Worker variants")):
        print(f"\n{title}\n| Directory | Tests | Passed on SpiderMonkey | Of those on Boa | Share |")
        print("| --- | ---: | ---: | ---: | ---: |")
        for d in (*directories, OTHER):
            tests, on_sm, on_boa = table[worker, d]
            if d == OTHER and not tests:
                continue
            share = f"{100 * on_boa / on_sm:.2f} %" if on_sm else "none to pass"
            print(f"| `{d}/` | {tests:,} | {on_sm:,} | {on_boa:,} | {share} |")

    if args.causes:
        messages = {}
        for path in args.boa:
            with open_log(path) as log:
                messages.update(read_messages(log))
        causes = sorted(count_causes(sm, boa, messages).items(), key=lambda item: -item[1][0])
        print("\nPassed on SpiderMonkey only, by what Boa's build says")
        print("| Subtests | Tests | What |\n| ---: | ---: | --- |")
        for why, (subtests, tests) in causes[: args.causes]:
            print(f"| {subtests:,} | {len(tests):,} | {why.replace('|', chr(92) + '|')} |")
        rest = causes[args.causes :]
        if rest:
            print(f"| {sum(c[0] for _, c in rest):,} | | {len(rest)} more |")

    crashes = sorted(test for test, (status, _) in boa.items() if status == "CRASH")
    print(f"\nCRASH on Boa: {len(crashes)}, of which on SpiderMonkey too: {sum(sm[t][0] == 'CRASH' for t in crashes)}")
    for test in crashes:
        print(f"{'both' if sm[test][0] == 'CRASH' else 'boa '} {test}")
    print(f"CRASH on SpiderMonkey only: {sum(s == 'CRASH' and boa[t][0] != 'CRASH' for t, (s, _) in sm.items())}")

    if args.least is not None:
        short = below(table, args.least)
        for d in short:
            print(f"below {args.least:g} %: {d}")
        return 1 if short or only_on_boa(sm, boa) else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
