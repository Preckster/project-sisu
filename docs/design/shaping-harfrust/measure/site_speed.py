#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Adds up the "Cumulative timings" of the `compare` back end, site by site.

Usage: site_speed.py [--tsv FILE] RUN_DIR...

Each RUN_DIR is the output directory of one run of `run_sites.py ... --modes compare`
(or of `run_page.sh`): it holds `stdout/*-compare.log`, the standard output of
servoshell, and perhaps `results-*.jsonl`, the exit code of every load. The
`compare` back end prints, after every text that it shapes, the time that
HarfBuzz and HarfRust have spent in all, so the largest figure in a log is the
total of that load. The figures are added over the sites of a directory, and
the ratio of the two totals (HarfRust over HarfBuzz; above 1 is slower) is
printed with the median and the quartiles of the ratios of single sites that
shaped at least 2 ms (HarfBuzz) in all.

With --tsv, the figures of every site go to FILE, one line each: directory,
log, shaping calls, HarfBuzz ms, HarfRust ms.

With --solo, the arguments are pairs of directories, BUZZ_FIRST RUST_FIRST: two
runs of the same sites or page, the first made without COMPARE_RUST_FIRST
(HarfBuzz is the shaper that goes first, so its figure is the one to read) and
the second with it (HarfRust goes first). Per pair it prints each library's
total from its own run, the shaping calls of each run, the microseconds per
call, and the ratio of the totals and of the figures per call (the two runs
load the same sites at different times, so their calls differ a little).
"""

import glob
import json
import os
import re
import statistics
import sys

LINE = re.compile(r"Cumulative timings: Buzz: ([0-9.]+)ms\. Rust: ([0-9.]+)ms")


def read_log(path: str) -> tuple[int, float, float]:
    calls, buzz, rust = 0, 0.0, 0.0
    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            found = LINE.search(line)
            if found:
                calls += 1
                buzz = max(buzz, float(found.group(1)))
                rust = max(rust, float(found.group(2)))
    return calls, buzz, rust


def loads_ok(directory: str) -> tuple[int, int]:
    """(loads that exited 0, loads) from the results files, or (0, 0) if there are none."""
    ok = total = 0
    for path in glob.glob(f"{directory}/results-*.jsonl"):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                row = json.loads(line)
                total += 1
                ok += row["exit"] == 0
    return ok, total


def totals(directory: str) -> tuple[int, int, float, float]:
    """(logs with shaping, shaping calls, HarfBuzz ms, HarfRust ms) of a directory."""
    shaped = [read_log(path) for path in sorted(glob.glob(f"{directory}/stdout/*-compare.log"))]
    shaped = [row for row in shaped if row[0] > 0]
    return len(shaped), sum(r[0] for r in shaped), sum(r[1] for r in shaped), sum(r[2] for r in shaped)


def solo_report(args: list[str]) -> None:
    if len(args) % 2:
        sys.exit("--solo needs pairs of directories: BUZZ_FIRST RUST_FIRST")
    print(
        "| pair | loads with shaping (HarfBuzz run, HarfRust run) | calls (HarfBuzz run, HarfRust run) | HarfBuzz ms | HarfRust ms | HarfRust / HarfBuzz | HarfBuzz µs per call | HarfRust µs per call | per call |"
    )
    print("| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    for index in range(0, len(args), 2):
        buzz_dir, rust_dir = args[index], args[index + 1]
        loads_b, calls_b, buzz, _ = totals(buzz_dir)
        loads_r, calls_r, _, rust = totals(rust_dir)
        per_b, per_r = buzz / calls_b * 1000, rust / calls_r * 1000
        print(
            f"| {os.path.basename(buzz_dir.rstrip('/'))} and {os.path.basename(rust_dir.rstrip('/'))} | {loads_b}, {loads_r} | "
            f"{calls_b:,}, {calls_r:,} | {buzz:,.1f} | {rust:,.1f} | {rust / buzz:.3f} | {per_b:.2f} | {per_r:.2f} | {per_r / per_b:.3f} |"
        )


def main() -> None:
    args = sys.argv[1:]
    tsv = None
    solo = "--solo" in args
    if solo:
        args.remove("--solo")
    if "--tsv" in args:
        index = args.index("--tsv")
        tsv = open(args[index + 1], "w", encoding="utf-8")
        del args[index : index + 2]
    if not args:
        sys.exit(__doc__)

    if solo:
        solo_report(args)
        return

    print(
        "| run | logs | with shaping | loads exiting 0 | shaping calls | HarfBuzz ms | HarfRust ms | HarfRust / HarfBuzz | median per site (quartiles) |"
    )
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |")
    pooled = []
    for directory in args:
        rows = []
        for path in sorted(glob.glob(f"{directory}/stdout/*-compare.log")):
            calls, buzz, rust = read_log(path)
            rows.append((os.path.basename(path), calls, buzz, rust))
            if tsv:
                tsv.write(f"{directory}\t{os.path.basename(path)}\t{calls}\t{buzz}\t{rust}\n")
        shaped = [row for row in rows if row[1] > 0]
        pooled.extend(shaped)
        calls = sum(row[1] for row in shaped)
        buzz = sum(row[2] for row in shaped)
        rust = sum(row[3] for row in shaped)
        big = sorted(row[3] / row[2] for row in shaped if row[2] >= 2)
        if len(big) >= 4:
            quartiles = statistics.quantiles(big, n=4)
            spread = f"{statistics.median(big):.2f} ({quartiles[0]:.2f} to {quartiles[2]:.2f}; {len(big)} sites)"
        else:
            spread = f"{len(big)} sites with 2 ms or more"
        ok, total = loads_ok(directory)
        print(
            f"| {os.path.basename(directory.rstrip('/'))} | {len(rows)} | {len(shaped)} | {ok} of {total} | {calls:,} | "
            f"{buzz:,.1f} | {rust:,.1f} | {rust / buzz if buzz else float('nan'):.3f} | {spread} |"
        )
    if tsv:
        tsv.close()

    # The same loads, grouped by how many texts the load shaped: a cost that each load pays once
    # (a font's first use) weighs most on the small ones.
    print()
    print(
        "| shaping calls in a load | loads | calls | HarfBuzz ms | HarfRust ms | HarfRust / HarfBuzz | HarfBuzz µs per call | HarfRust µs per call |"
    )
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for low, high in ((1, 100), (100, 500), (500, 1500), (1500, 10**9)):
        rows = [row for row in pooled if low <= row[1] < high]
        if not rows:
            continue
        calls = sum(row[1] for row in rows)
        buzz = sum(row[2] for row in rows)
        rust = sum(row[3] for row in rows)
        label = f"{low} to {high - 1}" if high < 10**9 else f"{low} or more"
        print(
            f"| {label} | {len(rows)} | {calls:,} | {buzz:,.1f} | {rust:,.1f} | {rust / buzz:.2f} | "
            f"{buzz / calls * 1000:.1f} | {rust / calls * 1000:.1f} |"
        )


if __name__ == "__main__":
    main()
