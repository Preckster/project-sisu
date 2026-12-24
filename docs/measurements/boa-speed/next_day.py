#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""How much of a start-up comes before the first script whose text changed within a day (issue #561).

Usage: next_day.py [visits.tsv]

A picture of the memory after start-up can only be used up to the first script that is another one on the next visit.
The two frozen lists have the SHA-256 sums of the scripts of two recordings, about a day apart. `visits.tsv` is what
`visits.py --keep` wrote; from it comes the processor time of each script of the second recording.

The rule, written before the first run, is that of `visits.py`: less than 72% of the time is too little.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def sums(name: str) -> dict[str, list[tuple[str, str]]]:
    """For each site the scripts in order: the name of the step and the sum of the text."""
    found: dict[str, list[tuple[str, str]]] = {}
    with open(os.path.join(HERE, name), encoding="utf-8") as handle:
        next(handle)
        for line in handle:
            position, step, _, digest = line.split("\t")[:4]
            found.setdefault(position, []).append((step, digest))
    return found


def main() -> None:
    before, after = sums("frozen-20261222.tsv"), sums("frozen.tsv")
    visits: dict[str, dict[str, float]] = {}
    with open(sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "visits.tsv"), encoding="utf-8") as handle:
        next(handle)
        for line in handle:
            position, step, counted, cpu_ms = line.split("\t")[:4]
            visits.setdefault(position, {})[step] = float(cpu_ms) if counted == "1" else 0.0
    total = same_place = known = anywhere = 0.0
    both = whole = 0
    shares = []
    for position, cpu in sorted(visits.items()):
        if position not in before:
            continue
        both += 1
        old = [digest for _, digest in before[position]]
        new = [(cpu.get(step, 0.0), digest) for step, digest in after[position]]
        own = sum(time for time, _ in new)
        first = next((at for at, (_, one) in enumerate(new) if at >= len(old) or old[at] != one), len(new))
        gone = next((at for at, (_, one) in enumerate(new) if one not in old), len(new))
        total += own
        same_place += sum(time for time, _ in new[:first])
        known += sum(time for time, _ in new[:gone])
        anywhere += sum(time for time, digest in new if digest in old)
        whole += gone == len(new)
        shares.append((sum(time for time, _ in new[:gone]) / own if own else 0.0, position))
    print(f"{both} sites that are in both lists, {whole} without a new script")
    print(f"before the first script that is not the same at the same place: {100 * same_place / total:.1f}% of time")
    print(f"before the first script that the site did not have the day before: {100 * known / total:.1f}%")
    print(f"in scripts that the site had the day before, anywhere: {100 * anywhere / total:.1f}%")
    print(" ".join(f"{position}:{share:.2f}" for share, position in sorted(shares)))


if __name__ == "__main__":
    main()
