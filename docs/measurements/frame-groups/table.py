#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Makes the table in README.md from the result lines: `table.py results.txt`."""

import collections
import re
import statistics
import sys


def main() -> None:
    runs = collections.defaultdict(list)
    with open(sys.argv[1]) as file:
        for line in file:
            match = re.match(r"(\S+) (before|after) \d+ RESULT (.*)", line)
            if match:
                values = dict(pair.split("=") for pair in match[3].split())
                runs[match[1], match[2]].append(values)

    print("| Page | Frames | New groups | Processor time, ms | Change | Time of a picture, ms | Change |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    for page in dict.fromkeys(page for page, _ in runs):
        before, after = runs[page, "before"], runs[page, "after"]
        row = [page]
        for key in ("frames", "groups"):
            found = sorted({int(run[key]) for run in after})
            row.append(" or ".join(map(str, found)))
        for key in ("cpu_ms", "median_ms"):
            old = statistics.median(float(run[key]) for run in before)
            new = statistics.median(float(run[key]) for run in after)
            row.append("%.1f → %.1f" % (old, new))
            row.append("%+.0f %%" % ((new / old - 1) * 100))
        print("| %s |" % " | ".join(row))


main()
