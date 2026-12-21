#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue #496: every figure of the lazy-parsing section, from the committed table.

Usage: lazy_figures.py RESULTS_DIR

Reads `RESULTS_DIR/lazy-scripts.tsv` (written by `lazy_collect.py`) and prints the section's tables as
Markdown. It needs nothing else.

Definitions:

- A script is *comparable* if it ran to its end (`ok`) on all three configurations of the plain run
  and under the probe. Only comparable scripts are added up, as in `figures.py`.
- *Plain* times are those of `preck-js-measure` (one run per configuration); *probe* times are those of
  `lazy-probe` (Boa, the same scripts, with the hooks that time each function body). The probe's
  clock calls make it a little slower; `k`, the ratio of the two sums, scales the probe's saved
  milliseconds to the plain run's scale.
- A function is *maximal uncalled* if it was compiled, no frame of it was ever pushed by the end of
  the process (the files, then the `after` step), and the function around it was called or it is
  at the top level of the file. A lazy parser skips exactly these bodies; the ones nested in them go
  with them.
- Saved time of a scenario, per script (milliseconds of the probe):
    compile only        compile of the maximal uncalled functions (the tree is kept, the bytecode is made
                        on the first call)
    lazy, free pre-parse   + parse of those bodies + the share of scope analysis and of the optimiser that
                        their size is in the script (bytes of the bodies over bytes of the file)
    lazy, lexer only    the same, less the time to tokenise those bodies (measured: the least that
                        a pre-parser does)
    lazy, half a parse  the same as "free pre-parse", less half of the parse time of those bodies (an
                        assumption, not a measurement)
    lazy, cautious      the pessimistic end: compile of those functions, plus half of the parse time of
                        those bodies (a pre-parse that costs half a parse), and nothing for scope
                        analysis or the optimiser (a pre-parser still has to find the free variables of
                        a skipped body), less the tokens of the called bodies, which are read twice
                        (once by the pre-parse, once by the full parse): the time to tokenise every file
                        less the time to tokenise the uncalled bodies
"""

import csv
import statistics
import sys

BUCKETS = [(0, 1_000), (1_000, 10_000), (10_000, 100_000), (100_000, 1_000_000), (1_000_000, 1 << 40)]
LIGHT, MODERATE = 250, 1000


def read(path: str) -> list[dict]:
    with open(path, newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def num(row: dict, key: str) -> float:
    return float(row[key]) if row[key] != "" else 0.0


def quantile(values: list[float], q: float) -> float:
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(q * len(ordered)))]


def fmt(value: float) -> str:
    return f"{value:,.0f}" if abs(value) >= 100 else f"{value:,.1f}"


def pct(part: float, whole: float) -> str:
    return f"{100 * part / whole:.1f}%" if whole else "-"


def table(header: list[str], rows: list[list[str]]) -> None:
    print("| " + " | ".join(header) + " |")
    print("| " + " | ".join("---" if i == 0 else "---:" for i in range(len(header))) + " |")
    for row in rows:
        print("| " + " | ".join(row) + " |")
    print()


def comparable(row: dict) -> bool:
    return (
        row["boa_outcome"] == row["sm_jit_outcome"] == row["sm_nojit_outcome"] == row["probe_outcome"] == "ok"
        and row["fn_count"] != ""
    )


def scenarios(row: dict) -> dict[str, float]:
    """Saved milliseconds (probe scale) of each scenario for one script."""
    src = num(row, "src_utf16")
    share = num(row, "fn_bytes_uncalled") / src if src else 0.0
    other = share * (num(row, "probe_scope_ms") + num(row, "probe_optimize_ms"))
    parse = num(row, "parse_uncalled_ms")
    compile_ = num(row, "compile_uncalled_ms")
    lex = num(row, "lex_uncalled_ms")
    free = compile_ + parse + other
    # A function that is called was pre-parsed first and parsed again when it ran: its tokens are read twice.
    twice = max(0.0, num(row, "lex_all_ms") - lex)
    return {
        "compile only": compile_,
        "lazy, free pre-parse": free,
        "lazy, lexer only": free - lex,
        "lazy, half a parse": free - 0.5 * parse,
        "lazy, cautious": compile_ + 0.5 * parse - twice,
    }


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    rows = read(f"{sys.argv[1]}/lazy-scripts.tsv")
    ok = [r for r in rows if comparable(r)]
    for r in ok:
        r["_bytes"] = int(r["bytes"]) if r["kind"] != "after" else 0

    boa = sum(num(r, "boa_ms") for r in ok)
    nojit = sum(num(r, "sm_nojit_ms") for r in ok)
    jit = sum(num(r, "sm_jit_ms") for r in ok)
    boa_parse = sum(num(r, "boa_parse_ms") for r in ok)
    probe = sum(num(r, "probe_ms") for r in ok)
    k = boa / probe
    print(
        f"Scripts and steps in the table: {len(rows):,}; comparable (ok on all three and under the probe): {len(ok):,}.\n"
    )

    print("### The plain run, and the probe's overhead\n")
    table(
        ["", "Sum over the comparable scripts (ms)"],
        [
            ["Boa, plain run", fmt(boa)],
            ["SpiderMonkey, no JIT", fmt(nojit)],
            ["SpiderMonkey, JIT", fmt(jit)],
            ["Boa / no JIT, Boa / JIT", f"{boa / nojit:.1f}, {boa / jit:.1f}"],
            ["Boa's parse in the plain run (the report's 45%)", f"{fmt(boa_parse)} ({pct(boa_parse, boa)})"],
            ["Boa under the probe", f"{fmt(probe)} (k = {k:.3f} of the plain run's scale)"],
        ],
    )

    print("### Where Boa's time goes (probe)\n")
    scope = sum(num(r, "probe_scope_ms") for r in ok)
    optimize = sum(num(r, "probe_optimize_ms") for r in ok)
    parse_all = sum(num(r, "probe_parse_ms") for r in ok)
    compile_all = sum(num(r, "probe_compile_ms") for r in ok)
    run_all = sum(num(r, "probe_run_ms") for r in ok)
    table(
        ["Phase", "Milliseconds", "Share of Boa's time"],
        [
            [
                "Parse proper (lexer and parser)",
                fmt(parse_all - scope - optimize),
                pct(parse_all - scope - optimize, probe),
            ],
            ["Scope analysis", fmt(scope), pct(scope, probe)],
            ["Optimiser (constant folding and the like)", fmt(optimize), pct(optimize, probe)],
            ["= `Script::parse`, what the plain run calls parse", fmt(parse_all), pct(parse_all, probe)],
            ["Compile to bytecode (every function body, at once)", fmt(compile_all), pct(compile_all, probe)],
            ["Run (and the promise jobs)", fmt(run_all), pct(run_all, probe)],
            [
                "Not in a phase (between the clocks)",
                fmt(probe - parse_all - compile_all - run_all),
                pct(probe - parse_all - compile_all - run_all, probe),
            ],
        ],
    )

    print("### The functions\n")
    fn_count = sum(int(r["fn_count"]) for r in ok)
    fn_called = sum(int(r["fn_called"]) for r in ok)
    fn_max = sum(int(r["fn_maximal_uncalled"]) for r in ok)
    src = sum(num(r, "src_utf16") for r in ok)
    unc = sum(num(r, "fn_bytes_uncalled") for r in ok)
    outer = sum(num(r, "fn_bytes_outer") for r in ok)
    table(
        ["", "Count"],
        [
            ["Functions compiled (all comparable scripts)", f"{fn_count:,}"],
            ["of them called at least once", f"{fn_called:,} ({pct(fn_called, fn_count)})"],
            ["never called", f"{fn_count - fn_called:,} ({pct(fn_count - fn_called, fn_count)})"],
            ["maximal uncalled (a lazy parser skips these bodies)", f"{fn_max:,}"],
            ["Source of the scripts (UTF-16 code units)", f"{src:,.0f}"],
            ["in function bodies at the top of a file", f"{outer:,.0f} ({pct(outer, src)})"],
            ["in maximal uncalled bodies", f"{unc:,.0f} ({pct(unc, src)})"],
        ],
    )

    print("### What lazy parsing could save (probe, milliseconds)\n")
    parse_unc = sum(num(r, "parse_uncalled_ms") for r in ok)
    parse_bodies = sum(num(r, "parse_bodies_ms") for r in ok)
    compile_unc = sum(num(r, "compile_uncalled_ms") for r in ok)
    lex_unc = sum(num(r, "lex_uncalled_ms") for r in ok)
    lex_all = sum(num(r, "lex_all_ms") for r in ok)
    lex_failed = sum(int(r["lex_failed"]) for r in ok)
    pure_parse = parse_all - scope - optimize
    table(
        ["", "Milliseconds", "Share"],
        [
            [
                "Parse of all function bodies at the top of a file (inclusive of nested)",
                fmt(parse_bodies),
                f"{pct(parse_bodies, pure_parse)} of parse proper",
            ],
            [
                "Parse of the maximal uncalled bodies",
                fmt(parse_unc),
                f"{pct(parse_unc, pure_parse)} of parse proper, {pct(parse_unc, probe)} of Boa",
            ],
            [
                "Compile of the maximal uncalled functions",
                fmt(compile_unc),
                f"{pct(compile_unc, compile_all)} of compile, {pct(compile_unc, probe)} of Boa",
            ],
            [
                "Tokenising those bodies only (the least a pre-parser does)",
                fmt(lex_unc),
                f"{pct(lex_unc, parse_unc)} of their parse; {lex_failed:,} bodies that the tokeniser stopped on",
            ],
            ["Tokenising every file only", fmt(lex_all), f"{pct(lex_all, pure_parse)} of parse proper"],
        ],
    )

    totals = {name: 0.0 for name in scenarios(ok[0])}
    for r in ok:
        for name, value in scenarios(r).items():
            totals[name] += value
    gap = boa - nojit
    rows_out = []
    for name, saved in totals.items():
        scaled = saved * k
        after = boa - scaled
        rows_out.append(
            [
                name,
                fmt(saved),
                pct(saved, probe),
                fmt(after),
                f"{after / nojit:.1f}",
                f"{after / jit:.1f}",
                pct(scaled, gap),
            ]
        )
    table(
        [
            "Scenario",
            "Saved (probe ms)",
            "Share of Boa's time",
            "Boa afterwards (plain-scale ms)",
            "Boa / no JIT",
            "Boa / JIT",
            "Share of the gap to no JIT",
        ],
        rows_out,
    )

    print("### By size of the script\n")
    out_rows = []
    for low, high in BUCKETS:
        group = [r for r in ok if low <= r["_bytes"] < high and r["kind"] != "after"]
        if not group:
            continue
        g_probe = sum(num(r, "probe_ms") for r in group)
        g_boa = sum(num(r, "boa_ms") for r in group)
        g_nojit = sum(num(r, "sm_nojit_ms") for r in group)
        g_src = sum(num(r, "src_utf16") for r in group)
        g_unc = sum(num(r, "fn_bytes_uncalled") for r in group)
        g_fn = sum(int(r["fn_count"]) for r in group)
        g_called = sum(int(r["fn_called"]) for r in group)
        g_lazy = sum(scenarios(r)["lazy, lexer only"] for r in group)
        g_compile = sum(scenarios(r)["compile only"] for r in group)
        out_rows.append(
            [
                f"{low:,} to {high:,}" if high < 1 << 40 else f"{low:,} and over",
                f"{len(group):,}",
                fmt(g_boa),
                f"{g_boa / g_nojit:.1f}" if g_nojit else "-",
                pct(g_called, g_fn),
                pct(g_unc, g_src),
                pct(g_compile, g_probe),
                pct(g_lazy, g_probe),
            ]
        )
    table(
        [
            "Script size (bytes)",
            "Scripts",
            "Boa (ms)",
            "Boa / no JIT",
            "Functions called",
            "Source in maximal uncalled bodies",
            "Saved: compile only",
            "Saved: lazy, lexer only",
        ],
        out_rows,
    )

    print("### Per site\n")
    per_site: dict[str, dict[str, float]] = {}
    for r in ok:
        entry = per_site.setdefault(
            r["position"], {"boa": 0.0, "nojit": 0.0, "jit": 0.0, "lazy": 0.0, "compile": 0.0, "cautious": 0.0}
        )
        entry["cautious"] += scenarios(r)["lazy, cautious"] * k
        entry["boa"] += num(r, "boa_ms")
        entry["nojit"] += num(r, "sm_nojit_ms")
        entry["jit"] += num(r, "sm_jit_ms")
        entry["lazy"] += scenarios(r)["lazy, lexer only"] * k
        entry["compile"] += scenarios(r)["compile only"] * k
    sites = {p: e for p, e in per_site.items() if e["nojit"] > 0.5}
    before = [e["boa"] / e["nojit"] for e in sites.values()]
    after_lazy = [(e["boa"] - e["lazy"]) / e["nojit"] for e in sites.values()]
    after_compile = [(e["boa"] - e["compile"]) / e["nojit"] for e in sites.values()]
    after_cautious = [(e["boa"] - e["cautious"]) / e["nojit"] for e in sites.values()]
    table(
        ["Boa / SpiderMonkey no JIT, per site", "10th percentile", "Median", "90th percentile"],
        [
            ["Now", *(f"{quantile(before, q):.1f}" for q in (0.1, 0.5, 0.9))],
            ["Lazy compile only", *(f"{quantile(after_compile, q):.1f}" for q in (0.1, 0.5, 0.9))],
            ["Lazy parse, cautious", *(f"{quantile(after_cautious, q):.1f}" for q in (0.1, 0.5, 0.9))],
            ["Lazy parse, lexer only as the pre-parse", *(f"{quantile(after_lazy, q):.1f}" for q in (0.1, 0.5, 0.9))],
        ],
    )

    def classes(key: str) -> list[int]:
        counts = [0, 0, 0]
        for e in per_site.values():
            ms = e["boa"] - (e[key] if key else 0.0)
            counts[0 if ms <= LIGHT else (1 if ms <= MODERATE else 2)] += 1
        return counts

    table(
        ["Class of the site's time on Boa", "Light (up to 250 ms)", "Moderate (250 ms to 1 s)", "Heavy (over 1 s)"],
        [
            ["Now", *map(str, classes(""))],
            ["Lazy compile only", *map(str, classes("compile"))],
            ["Lazy parse, cautious", *map(str, classes("cautious"))],
            ["Lazy parse, lexer only as the pre-parse", *map(str, classes("lazy"))],
        ],
    )
    top = sorted(per_site.items(), key=lambda kv: -kv[1]["boa"])[:10]
    top_boa = sum(e["boa"] for _, e in top)
    print(
        f"The ten sites with most Boa time are {pct(top_boa, boa)} of all of it; lazy parsing (lexer only) takes "
        f"{pct(sum(e['lazy'] for _, e in top), top_boa)} off their time.\n"
    )
    spread = [num(r, "parse_uncalled_ms") / num(r, "probe_parse_ms") for r in ok if num(r, "probe_parse_ms") > 5]
    if spread:
        print(
            f"Per script of over 5 ms of parse: the parse of uncalled bodies is {statistics.median(spread) * 100:.0f}% of the script's "
            f"`Script::parse` at the median ({len(spread):,} scripts).\n"
        )


if __name__ == "__main__":
    main()
