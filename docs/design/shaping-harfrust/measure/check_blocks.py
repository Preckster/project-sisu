#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Checks that the glyphs where Servo's `compare` found a difference are the glyphs
where two HarfBuzz versions differ.

Usage: check_blocks.py HBTEST_OLD HBTEST_NEW BLOCKS.jsonl FONT [FONT ...]

BLOCKS.jsonl has one JSON object per line: {"text": ..., "servo": [glyph indexes
where HarfBuzz 8.4.0 inside Servo and HarfRust differed]}. (It is made from the
output of `compare` and holds page text, so it is not kept.) The page's font is
not in the output of `compare`, so each text is tried with each FONT given: a
font file, or `file@wght=700` for a variable font at one setting of an axis.
For each line this shapes the text with both `hbtest` programs (see
hbtest/build_hbtest.sh), at the font's own units, and looks for a font for which
the glyph indexes where they differ are exactly the Servo ones. Prints the number
of blocks for which there is one (and how many for each font) and the number for
which there is none, with the indexes of the first of them.
"""

import collections
import json
import os
import re
import subprocess
import sys

GLYPH = re.compile(r"(\d+)=(\d+)@(-?\d+),(-?\d+)\+(-?\d+),(-?\d+)")


def shape(program: str, font: str, text: str) -> list[tuple[int, ...]]:
    path, _, variation = font.partition("@")
    env = dict(os.environ)
    if variation:
        env["HB_VARIATIONS"] = variation
    output = subprocess.run([program, path, text], capture_output=True, text=True, check=True, env=env).stdout
    found = re.search(r"\[(.*)\]", output)
    assert found, output
    glyphs = []
    for glyph in found.group(1).split("|"):
        parsed = GLYPH.fullmatch(glyph)
        if parsed:
            glyphs.append(tuple(int(n) for n in parsed.groups()))
    return glyphs


def main() -> None:
    old, new, blocks, fonts = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
    matched: collections.Counter = collections.Counter()
    none = []
    with open(blocks, encoding="utf-8") as handle:
        for number, line in enumerate(handle):
            entry = json.loads(line)
            found = None
            for font in fonts:
                a, b = shape(old, font, entry["text"]), shape(new, font, entry["text"])
                if len(a) == len(b) and [i for i, (x, y) in enumerate(zip(a, b)) if x != y] == entry["servo"]:
                    found = font
                    break
            if found:
                matched[found.rsplit("/", 1)[-1]] += 1
            else:
                none.append((number, entry["site"], entry["servo"][:6]))
    print(f"blocks where some font gives exactly Servo's glyphs: {sum(matched.values())}, by font: {dict(matched)}")
    print(f"blocks where no font does: {len(none)}")
    for item in none[:30]:
        print("  block", item[0], item[1], "Servo compare:", item[2])


if __name__ == "__main__":
    main()
