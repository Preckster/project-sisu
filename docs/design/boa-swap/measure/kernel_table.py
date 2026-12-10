# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Turns the output of run_kernels.sh into a table of medians.

Usage: cat kernels-*.txt | python3 kernel_table.py

Input lines look like `nojit 2 BENCH fib(27) 54 ms checksum 196418`. The
table has one row per kernel and one column per label, in order of first
appearance, with the median of the runs in milliseconds, then the smallest
and the largest run. The checksums of every run must agree across labels;
if they do not, the script says so and exits with 1.
"""

import collections
import re
import statistics
import sys

LINE = re.compile(r"^(\S+) (\d+) BENCH (.+) (\d+) ms checksum (\S+)$")
TOTAL = re.compile(r"^(\S+) (\d+) BENCH total (\d+) ms$")


def main() -> int:
    times: dict[str, dict[str, list[int]]] = collections.defaultdict(lambda: collections.defaultdict(list))
    sums: dict[str, set[str]] = collections.defaultdict(set)
    labels: list[str] = []
    kernels: list[str] = []
    for line in sys.stdin:
        line = line.strip()
        found = LINE.match(line)
        if found:
            label, _, kernel, ms, checksum = found.groups()
            sums[kernel].add(checksum)
        else:
            found = TOTAL.match(line)
            if not found:
                continue
            label, _, ms = found.groups()
            kernel = "total"
        if label not in labels:
            labels.append(label)
        if kernel not in kernels:
            kernels.append(kernel)
        times[kernel][label].append(int(ms))

    print("| Kernel | " + " | ".join(labels) + " |")
    print("| --- |" + " --- |" * len(labels))
    for kernel in kernels:
        cells = []
        for label in labels:
            runs = times[kernel][label]
            if not runs:
                cells.append("-")
                continue
            cells.append(f"{round(statistics.median(runs)):,} ({min(runs):,} to {max(runs):,}; {len(runs)} runs)")
        print(f"| {kernel} | " + " | ".join(cells) + " |")
    bad = {kernel: values for kernel, values in sums.items() if len(values) > 1}
    for kernel, values in bad.items():
        print(f"CHECKSUMS DISAGREE for {kernel}: {sorted(values)}", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
