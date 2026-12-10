#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Sums up the runs of run_sites.py.

Usage: site_summary.py OUT_DIR > sites.tsv

Reads OUT_DIR/results-*.jsonl and OUT_DIR/stdout/*-compare.log. Prints one line
per site:

    position  site  loaded  same_png_hb  same_png_again  differences  last_timing

    loaded          how many of the four loads (harfrust, harfbuzz, compare,
                    harfrust2) gave a screenshot
    same_png_hb     "yes" when the screenshots under harfrust and harfbuzz are
                    byte for byte the same
    same_png_again  the same for harfrust and harfrust2: the run-to-run noise
                    of the page itself
    differences     the number of "SHAPING DATA DIFFERENT" blocks in the
                    compare run's output
    last_timing     the last "Cumulative timings" line of the compare run

and the text of every difference block, with its site, to OUT_DIR/differences.txt.
The text of the page that is printed in a block is kept there, so the file is
for the person who explains the differences and is not committed.
"""

import collections
import glob
import json
import os
import re
import sys


def main(out: str) -> None:
    rows: dict[str, dict[str, dict]] = collections.defaultdict(dict)
    sites: dict[str, str] = {}
    for path in sorted(glob.glob(f"{out}/results-*.jsonl")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                row = json.loads(line)
                rows[row["position"]][row["mode"]] = row
                sites[row["position"]] = row["site"]

    blocks_out = open(f"{out}/differences.txt", "w", encoding="utf-8")
    print("position\tsite\tloaded\tsame_png_hb\tsame_png_again\tdifferences\tlast_timing")
    for position in sorted(rows):
        modes = rows[position]
        loaded = sum(1 for row in modes.values() if row["exit"] == 0 and row["sha256"])

        def same(a: str, b: str) -> str:
            if a in modes and b in modes and modes[a]["sha256"] and modes[b]["sha256"]:
                return "yes" if modes[a]["sha256"] == modes[b]["sha256"] else "no"
            return "n/a"

        text = ""
        path = f"{out}/stdout/{position}-compare.log"
        if os.path.exists(path):
            with open(path, encoding="utf-8", errors="replace") as log:
                text = log.read()
        blocks = re.findall(r"SHAPING DATA DIFFERENT:\n.*?\n=+\n", text, flags=re.S)
        timings = re.findall(r"Cumulative timings: .*", text)
        for block in blocks:
            blocks_out.write(f"##### {position} {sites[position]}\n{block}\n")
        print(
            "\t".join(
                [
                    position,
                    sites[position],
                    f"{loaded}/{len(modes)}",
                    same("harfrust", "harfbuzz"),
                    same("harfrust", "harfrust2"),
                    str(len(blocks)),
                    timings[-1] if timings else "",
                ]
            )
        )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
