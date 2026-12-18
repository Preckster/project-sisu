# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Lists the tests that fail only with `--sandbox`, and the refused calls of the lockdown that were logged in them.

Usage: python3 wpt_sandbox_trace.py [--only IDS] [--skip IDS] [--tsv FILE] [--mark FILE] --without DIGEST[,DIGEST...] --with DIGEST[,...] --lockdown TSV[,TSV...]

`--without` and `--with` are the digests (`wpt_digest.py`) of the runs without and with `--sandbox`; `--lockdown` is the
`--tsv` file that `wpt_lockdown.py` wrote for each run with `--sandbox` (the refused calls of each test). A test **fails
only with `--sandbox`** when it passed completely (as `wpt_compare.py` defines it) in every run without `--sandbox` that has
it, and in none of the runs with `--sandbox` that have it. For each such test the output says what the runs with
`--sandbox` reported and which refused calls the lockdown logged while it ran. A test with no refused call logged is
**not traced**: the lockdown wrote nothing about it, and the cause is not known from the logs.

`--skip IDS` leaves out the tests in that file (for example the tests that have a result in all four runs, to list only the ones that
do not: a slice of run 2 was killed). `--mark FILE` names tests (one id per line, for example the tests that fail only in several processes, from #86's
`mode-diff.txt`); they are marked `[also fails in several processes without --sandbox: see #355]` in the output.
`--tsv FILE` writes one line for each test: the test, its results, the refused calls, `named` or `not traced`, and `marked` or
nothing.
"""

import importlib.util
import os
import sys

_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "probe", "wpt_compare.py")
_spec = importlib.util.spec_from_file_location("wpt_compare", _path)
assert _spec is not None and _spec.loader is not None
_compare = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_compare)


def refusals(paths: list[str]) -> dict[str, str]:
    """The refused calls of each test, from the `--tsv` files of `wpt_lockdown.py` (a test in two files has both)."""
    found: dict[str, list[str]] = {}
    for path in paths:
        with open(path, encoding="utf-8") as handle:
            next(handle, None)
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) >= 3:
                    found.setdefault(fields[0], []).append(fields[2])
    return {test: " | ".join(calls) for test, calls in found.items()}


def main(arguments: list[str]) -> int:
    only = None
    skip: set[str] = set()
    tsv = None
    without: list[str] = []
    with_: list[str] = []
    lockdown: list[str] = []
    marked: set[str] = set()
    while arguments:
        name = arguments[0]
        if (
            name not in ("--only", "--skip", "--tsv", "--mark", "--without", "--with", "--lockdown")
            or len(arguments) < 2
        ):
            print(__doc__)
            return 2
        value = arguments[1]
        arguments = arguments[2:]
        if name == "--only":
            only = _compare.read_ids(value)
        elif name == "--skip":
            skip = _compare.read_ids(value)
        elif name == "--tsv":
            tsv = value
        elif name == "--mark":
            marked = _compare.read_ids(value)
        elif name == "--without":
            without = value.split(",")
        elif name == "--with":
            with_ = value.split(",")
        else:
            lockdown = value.split(",")
    if not without or not with_:
        print(__doc__)
        return 2
    runs_without = [_compare.load(path, only) for path in without]
    runs_with = [_compare.load(path, only) for path in with_]
    refused = refusals(lockdown)
    tests = sorted(set().union(*runs_without, *runs_with))
    good = _compare.passed
    rows = []
    for test in tests:
        if test in skip:
            continue
        base = [run[test] for run in runs_without if test in run]
        sandboxed = [run[test] for run in runs_with if test in run]
        if not base or not sandboxed:
            continue
        if all(good(result) for result in base) and not any(good(result) for result in sandboxed):
            rows.append((test, base, sandboxed, refused.get(test)))
    named = [row for row in rows if row[3]]
    print(f"tests that passed completely in every run without --sandbox and in none with it: {len(rows)}")
    print(f"  with a refused call in the lockdown's log: {len(named)}; not traced: {len(rows) - len(named)}")
    for test, base, sandboxed, calls in rows:
        shown = "; ".join(_compare.describe(result) for result in sandboxed)
        tag = "  [also fails in several processes without --sandbox: see #355]" if test in marked else ""
        print(f"  {test}  (with --sandbox: {shown})  " + (f"refused: {calls}" if calls else "not traced") + tag)
    if tsv:
        with open(tsv, "w", encoding="utf-8") as handle:
            handle.write("test\twithout --sandbox\twith --sandbox\trefused calls\ttraced\tmarked\n")
            for test, base, sandboxed, calls in rows:
                handle.write(
                    "\t".join(
                        [
                            test,
                            "; ".join(_compare.describe(r) for r in base),
                            "; ".join(_compare.describe(r) for r in sandboxed),
                            calls or "",
                            "named" if calls else "not traced",
                            "marked" if test in marked else "",
                        ]
                    )
                    + "\n"
                )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
