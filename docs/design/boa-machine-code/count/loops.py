#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The table of the hot loops: the groups and the limits for each, and for their sum.

Usage: loops.py PROFILES_DIR COUNTS_DIR

Both folders are made by `kernels_apart.py`: the first with Valgrind, the second with the counter.
"""

import sys

import bound

# What the compiled code itself costs for each opcode, about (section 4 of the note).
CODE = 10


def row(name: str, total: int, opcodes: int, groups: list[int], hot: str) -> None:
    shares = " ".join(f"{100 * cost / total:5.1f}%" for cost in groups)
    limits = " ".join(f"{total / (total - sum(groups[:upto]) + CODE * opcodes):.2f}" for upto in (3, 4, 6))
    print(f"{name:8}{total / 1e6:7,.0f} M, {opcodes / 1e6:5.1f} M opcodes; groups {shares}; without {limits}{hot}")


def main() -> None:
    profiles, counts = sys.argv[1:]
    total, opcodes, groups = 0, 0, [0] * len(bound.GROUPS)
    print("the last three: times fewer instructions without groups 1 to 3, 1 to 4 and 1 to 6")
    for name in ("fib", "sieve", "objects", "arrays", "strings", "json"):
        m = bound.measure([f"{profiles}/{name}.callgrind"], [f"{counts}/{name}.callgrind"])
        row(name, m.total, m.opcodes(), m.groups, f"; over 100: {m.hot(100):.3f}, over 10000: {m.hot(10000):.3f}")
        total += m.total
        opcodes += m.opcodes()
        groups = [a + b for a, b in zip(groups, m.groups)]
    row("all six", total, opcodes, groups, "")


if __name__ == "__main__":
    main()
