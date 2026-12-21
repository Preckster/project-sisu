#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Does a newer Boa change the answer? One more pass of Boa alone, set against the three passes of the matrix.

Usage: compare_pin.py OLD_OUT NEW_OUT

OLD_OUT is the directory of the matrix (`raw/matrix-*.tsv`, three passes on three configurations).
NEW_OUT holds one more pass of `boa` alone, made with `run_matrix.py NEW_OUT ... --run-start 2
--runs 1 --configs boa` and a build of `preck-js-measure` with the newer Boa (`PJM_BOA`).

Prints, over the scripts that were `ok` on all three configurations in the matrix: what Boa took
there in the matrix (the sum of each script's median of three runs, and the sum of its second run,
the pass that the new one is set against), what the newer Boa took, and how many scripts changed
their outcome in either direction. Only sizes and times come out, so the output can be committed.
"""

import glob
import statistics
import sys
from collections import defaultdict

CONFIGS = ("boa", "sm-jit", "sm-nojit")


def read(folder: str, config: str | None = None) -> dict[tuple[str, str], list[tuple[int, str, float]]]:
    result: dict[tuple[str, str], list[tuple[int, str, float]]] = defaultdict(list)
    for path in sorted(glob.glob(f"{folder}/raw/matrix-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) < 7 or fields[3] in ("engine", "process"):
                    continue
                run, name_config, position, name, outcome, ms = fields[:6]
                if config is None or name_config == config:
                    result[(position, f"{name_config}/{name}")].append((int(run), outcome, float(ms)))
    return result


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    old, new = read(sys.argv[1]), read(sys.argv[2], "boa")
    comparable, worse, old_median, old_second, new_total = 0, 0, 0.0, 0.0, 0.0
    per_site_old: dict[str, float] = defaultdict(float)
    per_site_new: dict[str, float] = defaultdict(float)
    for (position, key), rows in sorted(new.items()):
        name = key.split("/", 1)[1]
        if len(rows) != 1:
            continue
        _, new_outcome, new_ms = rows[0]
        if not all(
            (position, f"{c}/{name}") in old
            and all(outcome == "ok" for _, outcome, _ in old[(position, f"{c}/{name}")])
            for c in CONFIGS
        ):
            continue
        boa_old = old[(position, f"boa/{name}")]
        second = [ms for run, _, ms in boa_old if run == 2]
        if not second:
            continue
        if new_outcome != "ok":
            worse += 1
            continue
        comparable += 1
        old_median += statistics.median(ms for _, _, ms in boa_old)
        old_second += second[0]
        new_total += new_ms
        per_site_old[position] += second[0]
        per_site_new[position] += new_ms
    # Scripts that were not ok on Boa in the matrix and are ok now.
    fixed = 0
    for (position, key), rows in new.items():
        name = key.split("/", 1)[1]
        boa_old = old.get((position, f"boa/{name}"))
        if boa_old and rows[0][1] == "ok" and all(outcome != "ok" for _, outcome, _ in boa_old):
            fixed += 1
    print(f"Scripts ok on all three configurations in the matrix and ok on the newer Boa: {comparable:,}")
    print(f"Scripts that were ok in the matrix and are not ok on the newer Boa: {worse:,}")
    print(f"Scripts that were not ok on Boa in the matrix and are ok on the newer Boa: {fixed:,}")
    print(f"Boa in the matrix, sum of medians of three runs: {old_median:,.0f} ms")
    print(f"Boa in the matrix, sum of the second run:        {old_second:,.0f} ms")
    print(
        f"Newer Boa, one run:                              {new_total:,.0f} ms ({new_total / old_second:.2f} times the second run)"
    )
    ratios = [per_site_new[p] / per_site_old[p] for p in per_site_old if per_site_old[p] > 5]
    if ratios:
        print(
            f"Per site (sites with more than 5 ms): median {statistics.median(ratios):.2f}, "
            f"smallest {min(ratios):.2f}, largest {max(ratios):.2f}, {len(ratios)} sites"
        )
    # Blocks of fifty positions: if one block differs from the rest, something else was running then.
    for low in (1, 51, 101, 151):
        old_block = sum(v for p, v in per_site_old.items() if low <= int(p) < low + 50)
        new_block = sum(v for p, v in per_site_new.items() if low <= int(p) < low + 50)
        if old_block:
            print(
                f"Positions {low} to {low + 49}: {new_block / old_block:.2f} times the second run ({new_block:,.0f} ms against {old_block:,.0f} ms)"
            )


if __name__ == "__main__":
    main()
