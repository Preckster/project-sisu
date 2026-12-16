#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The first and last column with ink on each line of preck/fonts-check/pages/text.html, in two screenshots of it,
and how much wider the second is than the first.

    line-widths.py BEFORE.png AFTER.png

The rows of the lines are those of `compare-pages.py`, whose PNG reader this loads. It is the quickest way to see
how far a change of advances moves the end of each line.
"""

import importlib.util
import os
import sys
from types import ModuleType

LINES = [
    (10, 20),
    (28, 41),
    (51, 66),
    (78, 102),
    (119, 166),
    (179, 194),
    (202, 220),
    (230, 247),
    (257, 272),
    (281, 299),
    (310, 334),
    (346, 370),
    (381, 395),
    (408, 423),
    (434, 449),
    (460, 475),
    (480, 495),
    (500, 515),
    (520, 535),
    (540, 555),
]


def load_png_reader() -> ModuleType:
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../preck/fonts-check/compare-pages.py")
    spec = importlib.util.spec_from_file_location("compare_pages", path)
    if spec is None or spec.loader is None:
        sys.exit(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def extent(image: list[bytearray], first_row: int, last_row: int) -> tuple[int, int]:
    low, high = None, None
    for y in range(first_row, last_row + 1):
        row = image[y]
        for x in range(len(row) // 3):
            if row[3 * x] < 200 or row[3 * x + 1] < 200 or row[3 * x + 2] < 200:
                low = x if low is None else min(low, x)
                high = x if high is None else max(high, x)
    return (low if low is not None else 0), (high if high is not None else 0)


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    reader = load_png_reader()
    before, after = (reader.read_png(path) for path in sys.argv[1:3])
    print("line rows     before (first-last)  after (first-last)  width change")
    for number, (first_row, last_row) in enumerate(LINES, 1):
        (a0, a1), (b0, b1) = extent(before, first_row, last_row), extent(after, first_row, last_row)
        print(
            f"{number:>4} {first_row:>3}-{last_row:<3}    {a0:>4}-{a1:<4}            {b0:>4}-{b1:<4}           {(b1 - b0) - (a1 - a0):+d}"
        )


if __name__ == "__main__":
    main()
