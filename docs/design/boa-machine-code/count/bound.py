#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Which instructions a compiler could take away: the groups of section 1 of the note, and the limits.

Usage: bound.py CALLGRIND_FILE... -- FILE_OF_THE_COUNTER...

The rules of the groups are `GROUPS`. A function belongs to the first group whose pattern is in its name, with its
own instructions only. Functions of the parser, the syntax tree and the compiler to bytecode belong to none.
"""

import re
import sys
from collections import defaultdict
from typing import NamedTuple

import callgrind

GROUPS = [
    ("1 the loop of the machine", r"^<boa_engine::context::Context>::run('\d+)?$"),
    ("2 handlers of opcodes", r"boa_engine::vm::opcode::"),
    (
        "3 calls and frames",
        r"function::function_call|push_frame|drop_frame|Context>::handle_return|CallFrame|function_construct"
        r"|EnvironmentStack>::push_function|recursion::guard",
    ),
    (
        "4 inline caches, keys and values",
        r"inline_cache|to_property_key|base_class|NanBoxedValue"
        r"|JsValue>::(strict_equals|to_boolean|equals|add|sub|mul|rem|as_|to_)"
        r"|drop_glue::<alloc::vec::Vec<boa_engine::value::JsValue>>",
    ),
    (
        "5 properties looked up in tables",
        r"PropertyKey|ordinary_|read_own_property|property_map|shape::|array_exotic|DescriptorKind"
        r"|validate_and_apply|internal_methods",
    ),
    ("6 environments", r"environments|_binding"),
]
NOT_RUNNING = re.compile(r"bytecompiler|boa_parser|boa_ast")
# The steps of the counter (`LIMITS` in heat.rs).
LIMITS = [0, 1, 10, 30, 100, 300, 1000, 3000, 10000, 100000]


class Measured(NamedTuple):
    total: int
    running: int
    # Parsing and compiling a function when it is first called, which happens inside the machine's loop.
    late: int
    own: dict[str, int]
    groups: list[int]
    # For each opcode, how often it ran within each step of `LIMITS`.
    ran: dict[str, list[int]]

    def opcodes(self) -> int:
        return sum(map(sum, self.ran.values()))

    def hot(self, limit: int) -> float:
        first = LIMITS.index(limit)
        return sum(sum(row[first:]) for row in self.ran.values()) / self.opcodes()


def measure(profiles: list[str], heat_files: list[str]) -> Measured:
    own: dict[str, int] = defaultdict(int)
    called: dict[str, int] = defaultdict(int)
    total = 0
    for path in profiles:
        profile = callgrind.read(path)
        total += profile.total
        for function, cost in profile.own.items():
            own[function] += cost
        for function, cost in profile.called.items():
            called[function] += cost
    ran: dict[str, list[int]] = defaultdict(lambda: [0] * len(LIMITS))
    for path in heat_files:
        with open(path) as file:
            for line in file:
                fields = line.rstrip("\n").split("\t")
                if fields[0] == "ran":
                    for step in range(len(LIMITS)):
                        ran[fields[1]][step] += int(fields[2 + step])
    groups = [0] * len(GROUPS)
    for function, cost in own.items():
        if NOT_RUNNING.search(function):
            continue
        for at, (_, pattern) in enumerate(GROUPS):
            if re.search(pattern, function):
                groups[at] += cost
                break
    late = called["boa_engine::builtins::function::finished_code"]
    running = called["<boa_engine::context::Context>::run"] - late
    return Measured(total, running, late, own, groups, ran)


def main() -> None:
    cut = sys.argv.index("--")
    m = measure(sys.argv[1:cut], sys.argv[cut + 1 :])
    opcodes = m.opcodes()

    def share(cost: int) -> float:
        return 100 * cost / m.total

    print(
        f"total {m.total / 1e6:,.0f} M; late parse and compile {share(m.late):.2f}%; running {share(m.running):.2f}% "
        f"= {m.running / 1e6:,.0f} M, {m.running / opcodes:.0f} for each of {opcodes / 1e6:,.0f} M opcodes"
    )
    for limit in (10, 100, 1000, 10000):
        print(f"over {limit}: {m.hot(limit):.3f} of the opcodes")
    so_far = 0
    for (name, _), cost in zip(GROUPS, m.groups):
        so_far += cost
        print(f"{name:34}{share(cost):6.2f}%  so far {share(so_far):6.2f}%  for each opcode {cost / opcodes:5.1f}")
    print(f"the rest of running {share(m.running - so_far):.2f}%")
    print("times fewer instructions, when hot code (share h) costs c instructions for each opcode instead")
    rows = [("1 to 2", 2), ("1 to 3", 3), ("1 to 4", 4), ("1 to 6", 6), ("all of running", None)]
    for label, upto in rows:
        part = m.running if upto is None else sum(m.groups[:upto])
        for h in (0.93, 0.82):
            limits = [f"c={c}: {m.total / (m.total - h * part + h * opcodes * c):.2f}" for c in (0, 10, 20)]
            print(f"  {label:16} h={h}: " + ", ".join(limits))
    print("the largest functions of each group:")
    left = {function: cost for function, cost in m.own.items() if not NOT_RUNNING.search(function)}
    for name, pattern in GROUPS:
        found = sorted(((cost, f) for f, cost in left.items() if re.search(pattern, f)), reverse=True)
        print(f"{name}: " + "; ".join(f"{share(cost):.2f} {function[-60:]}" for cost, function in found[:7]))
        for _, function in found:
            del left[function]


if __name__ == "__main__":
    main()
