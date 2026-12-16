#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts the tests of two runs by directory.

Usage: wpt_by_directory.py --a NAME LOG [LOG ...] --b NAME LOG [LOG ...]

Prints one line for each of css/css-counter-styles, css/css-fonts,
css/css-text (without css/css-text/shaping), css/css-text/shaping and
css/css-writing-modes, and a total: the tests that finished, how many pass
completely in each run (as wpt_diff.py counts), and how many differ.
"""

import sys

from wpt_diff import passes, read

DIRECTORIES = [
    "/css/css-text/shaping/",
    "/css/css-text/",
    "/css/css-fonts/",
    "/css/css-writing-modes/",
    "/css/css-counter-styles/",
]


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
    a, b = read(sides[names[0]]), read(sides[names[1]])
    common = sorted(set(a) & set(b))
    print(f"directory\ttests\tpass_{names[0]}\tpass_{names[1]}\tdiffer")
    total = [0, 0, 0, 0]
    for directory in DIRECTORIES:
        # css-text/shaping is its own line; css-text leaves it out.
        selected = [
            t
            for t in common
            if t.startswith(directory)
            and not (directory == "/css/css-text/" and t.startswith("/css/css-text/shaping/"))
        ]
        counts = [
            len(selected),
            sum(passes(a[t]) for t in selected),
            sum(passes(b[t]) for t in selected),
            sum(1 for t in selected if a[t]["status"] != b[t]["status"] or a[t]["subs"] != b[t]["subs"]),
        ]
        total = [x + y for x, y in zip(total, counts)]
        print(f"{directory.strip('/')}\t" + "\t".join(map(str, counts)))
    print("total\t" + "\t".join(map(str, total)))


if __name__ == "__main__":
    main()
