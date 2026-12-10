#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Classifies the "SHAPING DATA DIFFERENT" blocks that site_summary.py wrote.

Usage: classify_differences.py differences.txt > classes.txt

For each block it finds the glyphs where HarfBuzz ("Buzz") and HarfRust ("Rust")
differ and describes the first one by what changed (glyph id, advance, offset)
and by the character it belongs to. Then it counts the blocks by that
description, so that many blocks with one cause show as one line.
"""

import collections
import re
import sys


def parse(block: str) -> tuple[str, list[list[str]], list[list[str]]]:
    text = re.search(r"Input text:\n(.*?)\nBuzz:\n", block, flags=re.S).group(1)
    sides = []
    for name, nxt in (("Buzz", "Rust"), ("Rust", None)):
        part = block.split(f"\n{name}:\n", 1)[1]
        if nxt:
            part = part.split(f"\n{nxt}:\n", 1)[0]
        offsets = part.split("offsets:\n")[1].split("\nentries:")[0].split()
        entries = re.findall(r"cp: (\d+) ad: (-?\d+) (None|Some\(x:-?\d+, y:-?\d+\))", part)
        sides.append((offsets, entries))
    return text, sides[0], sides[1]


def main(path: str) -> None:
    with open(path, encoding="utf-8") as handle:
        content = handle.read()
    classes: collections.Counter = collections.Counter()
    examples: dict[str, str] = {}
    site = ""
    for chunk in re.split(r"(?m)^##### ", content)[1:]:
        site, _, body = chunk.partition("\n")
        text, buzz, rust = parse(body)
        (boff, bent), (roff, rent) = buzz, rust
        if boff != roff or len(bent) != len(rent):
            kind = "different number of glyphs or clusters"
        else:
            kinds = set()
            for (bg, ba, bo), (rg, ra, ro) in zip(bent, rent):
                if bg != rg:
                    kinds.add("glyph id")
                if ba != ra:
                    kinds.add("advance")
                if bo != ro:
                    kinds.add("offset")
            kind = "+".join(sorted(kinds))
        # What the first difference looks like: the Buzz and Rust advances and
        # the glyph's position in the text (first, last, middle).
        where = ""
        if boff == roff and len(bent) == len(rent):
            for index, (b, r) in enumerate(zip(bent, rent)):
                if b != r:
                    where = "first glyph" if index == 0 else "last glyph" if index == len(bent) - 1 else "inner glyph"
                    delta = int(r[1]) - int(b[1])
                    where += f", glyph {b[0]}/{r[0]}, advance {b[1]} -> {r[1]} ({delta:+d})"
                    break
        key = f"{kind}: {where}"
        classes[key] += 1
        examples.setdefault(key, f"{site}: {len(text)} characters")
    for key, count in classes.most_common():
        print(f"{count:4d}  {key}   e.g. {examples[key]}")
    print(f"{sum(classes.values())} blocks, {len(classes)} classes")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
