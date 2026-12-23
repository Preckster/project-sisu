#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Where the instructions of a benchmark run went, from the files of `bench.py run --keep-profiles DIR`.

Usage: profile.py [--top N] FILE...

Adds up Callgrind's files and prints three tables: by phase (what was executed below a few functions of
Boa that do not call themselves), by kind of work (each function's own instructions, sorted into kinds
by its name) and the N functions with the most instructions of their own. The phases are for Boa only.
"""

import collections
import re
import sys

KINDS = [
    ("dropping the tree", r"drop_(in_place|glue)[:<].*boa_ast|<boa_ast.* as core::ops::drop"),
    ("dropping values and strings", r"drop_(in_place|glue)[:<].*boa_(engine|string|gc)"),
    ("allocation", r"^(_int_|__libc_)?(malloc|free|realloc|calloc|cfree)|^malloc_|^unlink_chunk|^_int_|^tcache|^sysmalloc"
     r"|^__rust_|^__rdl_|^alloc::|raw_vec|^<alloc::alloc|^_?rjem_|jemalloc"),
    ("copying and comparing memory", r"^_*(mem(cpy|move|set|cmp|chr)|bcmp)"),
    ("garbage collection", r"boa_gc::"),
    ("interning", r"boa_interner"),
    ("scope analysis", r"boa_ast::scope"),
    ("early errors: walks over the finished tree", r"boa_ast::operations"),
    ("tree, other walks", r"boa_ast"),
    # The names of the parser's functions hold `boa_parser::source` too, as the type that they read from.
    ("parser", r"boa_parser::(parser::(?!cursor::buffered_lexer)|error)"),
    ("lexer", r"boa_parser|icu_collections::codepointinvlist"),
    ("compiler to bytecode", r"boa_engine::bytecompiler|BytecodeEmitter"),
    ("strings", r"boa_string"),
    ("interpreter", r"boa_engine::vm"),
    ("objects and properties", r"boa_engine::(object|property|environments)"),
    ("built-ins and the rest of the engine", r"boa_engine|boa_"),
    ("hash tables", r"hashbrown|rustc_hash|indexmap"),
    ("C library, a function without a name", r"^0x[0-9a-f]+$"),
]  # fmt: skip
PHASES = [
    ("parse, scope analysis and optimiser", r"boa_engine::script::Script>?::parse"),
    ("- of it scope analysis", r"boa_ast::source::Script>?::analyze_scope$"),
    ("- of it optimiser", r"Context>?::optimize_statement_list"),
    ("compile to bytecode", r"boa_engine::script::Script>?::codeblock"),
    ("garbage collection (in all phases)", r"boa_gc::(\w+::)*Collector>?::(collect|run_full|manage_state)"),
]
NAME = re.compile(r"\((\d+)\)(?: (.*))?$")


def read(path: str, own: collections.Counter, below: collections.Counter) -> None:
    names: dict[str, str] = {}
    current = callee = ""
    after_calls = False

    def resolve(text: str) -> str:
        match = NAME.match(text)
        if not match:
            return text
        if match[2]:
            names[match[1]] = match[2]
        return names[match[1]]

    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            first = line[0]
            if first.isdigit() or first in "+-*":
                cost = int(line.split()[1]) if len(line.split()) > 1 else 0
                if after_calls:
                    # A function that calls itself is counted once for each outermost call only if it
                    # is not its own caller; the phases are functions that are not entered again.
                    if callee != current:
                        below[callee] += cost
                    after_calls = False
                else:
                    own[current] += cost
            elif line.startswith("fn="):
                current = resolve(line[3:].rstrip("\n"))
            elif line.startswith("cfn="):
                callee = resolve(line[4:].rstrip("\n"))
            elif line.startswith("calls="):
                after_calls = True


def main() -> None:
    args = sys.argv[1:]
    top = 40
    if "--top" in args:
        index = args.index("--top")
        top = int(args[index + 1])
        del args[index : index + 2]
    if not args:
        sys.exit(__doc__)
    own: collections.Counter = collections.Counter()
    below: collections.Counter = collections.Counter()
    for path in args:
        read(path, own, below)
    total = sum(own.values())
    print(f"{total / 1e6:,.0f} million instructions in {len(args)} files\n")
    print("| Phase | Millions | Share |\n| --- | ---: | ---: |")
    for name, pattern in PHASES:
        cost = sum(count for function, count in below.items() if re.search(pattern, re.sub(r"'\d+$", "", function)))
        print(f"| {name} | {cost / 1e6:,.0f} | {cost / total:.1%} |")
    kinds: collections.Counter = collections.Counter()
    for function, count in own.items():
        kinds[next((kind for kind, pattern in KINDS if re.search(pattern, function)), "other")] += count
    print("\n| Kind of work (a function's own instructions) | Millions | Share |\n| --- | ---: | ---: |")
    for kind, count in kinds.most_common():
        print(f"| {kind} | {count / 1e6:,.0f} | {count / total:.1%} |")
    print("\n| Function | Millions | Share |\n| --- | ---: | ---: |")
    for function, count in own.most_common(top):
        print(f"| `{function[:150]}` | {count / 1e6:,.0f} | {count / total:.1%} |")


if __name__ == "__main__":
    main()
