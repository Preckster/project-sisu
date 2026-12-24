#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Adds up the files of the counter (`heat.rs`): how much ran in code that was over each limit.

Usage: heat_sum.py FILE...
"""

import sys
from collections import defaultdict

LIMITS = [0, 1, 10, 30, 100, 300, 1000, 3000, 10000, 100000]
ran: dict[str, list[int]] = defaultdict(lambda: [0] * len(LIMITS))
crossed: dict[int, list[int]] = defaultdict(lambda: [0] * 3)
sites: list[tuple[str, list[int]]] = []
for path in sys.argv[1:]:
    site = [0] * len(LIMITS)
    with open(path) as file:
        for line in file:
            fields = line.rstrip("\n").split("\t")
            if fields[0] == "crossed":
                for i in range(3):
                    crossed[int(fields[1])][i] += int(fields[2 + i])
            elif fields[0] == "ran":
                for i in range(len(LIMITS)):
                    ran[fields[1]][i] += int(fields[2 + i])
                    site[i] += int(fields[2 + i])
    sites.append((path.split("/")[-1], site))
total = sum(map(sum, ran.values()))
print(f"opcodes {total:,}")
for i, limit in enumerate(LIMITS):
    hot = sum(sum(row[i:]) for row in ran.values())
    shares = sorted(sum(row[i:]) / max(1, sum(row)) for _, row in sites)
    blocks, size, opcodes = crossed[limit]
    print(
        f"over {limit:>6}: {100 * hot / total:5.1f}% of the opcodes, middle site {100 * shares[len(shares) // 2]:5.1f}%; "
        f"blocks {blocks:>7,}, bytes {size:>11,}, opcodes in them {opcodes:>10,}"
    )
print("opcode: how often, share of all, share of it over 100, 1000 and 10000")
for name, row in sorted(ran.items(), key=lambda item: -sum(item[1]))[:60]:
    n = sum(row)
    parts = " ".join(f"{100 * sum(row[LIMITS.index(limit) :]) / n:5.1f}" for limit in (100, 1000, 10000))
    print(f"{n:>13,} {100 * n / total:5.2f}% {parts} {name}")
