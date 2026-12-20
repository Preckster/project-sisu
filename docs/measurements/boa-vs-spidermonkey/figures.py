#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Step 4 of docs/measurements/boa-vs-spidermonkey.md: every figure of the report, from the committed tables.

Usage: figures.py RESULTS_DIR [--per-site]

Reads `sites.tsv`, `scripts.tsv` and `kernels.tsv` in RESULTS_DIR (the files `collect.py` writes and
the repository keeps) and prints the report's tables as Markdown. It needs nothing else, so the
numbers in the report can be recomputed from the repository alone. With `--per-site` it prints
instead the table `per-site.tsv` (one line per site: its state, its time on each configuration).

The definitions it uses:

- The time of a script on an engine configuration is the median of its runs, in milliseconds,
  from the start of compiling it to the end of the promise jobs it left. Its spread is the
  smallest and the largest run.
- A script is *comparable* if it ran to its end (`ok`) on all three configurations. Only
  comparable scripts are added up in the ratios: a script that threw early on one engine did less
  work there, and one that was stopped did not finish.
- A site's time on a configuration is the sum over its comparable scripts, the `after` step
  included (the timers and the listeners of `load` that the shim runs once at the end).
- A *Boa gap* is a script that is `ok` on both SpiderMonkey configurations and not `ok` on Boa.
"""

import csv
import statistics
import sys

CONFIGS = ["boa", "sm_jit", "sm_nojit"]
# The size classes of a script, in bytes.
BUCKETS = [(0, 1_000), (1_000, 10_000), (10_000, 100_000), (100_000, 1_000_000), (1_000_000, 1 << 40)]
# Where a site's time on Boa is called light, moderate or heavy, in milliseconds. Judgement, not measurement.
LIGHT, MODERATE = 250, 1000


def read(path: str) -> list[dict]:
    with open(path, newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def times(row: dict, config: str) -> list[float]:
    return [float(row[f"{config}_ms{n}"]) for n in (1, 2, 3) if row[f"{config}_ms{n}"] != ""]


def median_of(row: dict, config: str) -> float:
    return statistics.median(times(row, config))


def quantile(values: list[float], q: float) -> float:
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(q * len(ordered)))]


def table(header: list[str], rows: list[list[str]]) -> None:
    print("| " + " | ".join(header) + " |")
    print("| " + " | ".join("---" if i == 0 else "---:" for i in range(len(header))) + " |")
    for row in rows:
        print("| " + " | ".join(row) + " |")
    print()


def fmt(value: float) -> str:
    return f"{value:,.0f}" if value >= 100 else f"{value:,.1f}"


def site_totals(scripts: list[dict]) -> dict[str, dict]:
    """Per position: the sum of the medians of its comparable scripts on each configuration, the
    number of those scripts and whether the site has a Boa gap."""
    timed = [r for r in scripts if r["boa_outcome"] != ""]
    per_site: dict[str, dict] = {}
    for r in timed:
        if all(r[f"{c}_outcome"] == "ok" for c in CONFIGS):
            entry = per_site.setdefault(r["position"], {c: 0.0 for c in CONFIGS} | {"n": 0})
            for c in CONFIGS:
                entry[c] += median_of(r, c)
            entry["n"] += 1
    for r in timed:
        if r["sm_jit_outcome"] == "ok" and r["sm_nojit_outcome"] == "ok" and r["boa_outcome"] != "ok":
            per_site.setdefault(r["position"], {c: 0.0 for c in CONFIGS} | {"n": 0})["gap"] = True
    return per_site


def site_class(boa_ms: float) -> str:
    return "light" if boa_ms <= LIGHT else "moderate" if boa_ms <= MODERATE else "heavy"


def boa_stopped(results: str) -> set[str]:
    """The positions where the process of Boa had to be killed after the time limit."""
    try:
        return {p["position"] for p in read(f"{results}/process-problems.tsv") if p["config"] == "boa"}
    except FileNotFoundError:
        return set()


def per_site_tsv(results: str) -> None:
    """The table `per-site.tsv`: one line per position, for the estimate of which sites an interpreter carries."""
    sites = {s["position"]: s for s in read(f"{results}/sites.tsv")}
    scripts = read(f"{results}/scripts.tsv")
    totals = site_totals(scripts)
    stopped = boa_stopped(results)
    print("position\tstate\tcomparable_scripts\tboa_ms\tsm_nojit_ms\tsm_jit_ms\tboa_gap")
    for position in sorted(sites):
        entry = totals.get(position)
        if sites[position]["loaded"] != "1":
            state = "not-loaded"
        elif position in stopped:
            state = "boa-stopped"
        elif entry is None:
            state = "no-comparable-script"
        else:
            state = site_class(entry["boa"])
        if entry is None:
            print(f"{position}\t{state}\t0\t\t\t\t")
            continue
        print(
            f"{position}\t{state}\t{entry['n']}\t{entry['boa']:.1f}\t{entry['sm_nojit']:.1f}\t"
            f"{entry['sm_jit']:.1f}\t{int(bool(entry.get('gap')))}"
        )


def main() -> None:
    args = sys.argv[1:]
    if "--per-site" in args:
        args.remove("--per-site")
        if len(args) != 1:
            sys.exit(__doc__)
        per_site_tsv(args[0])
        return
    if len(args) != 1:
        sys.exit(__doc__)
    results = args[0]
    sites = read(f"{results}/sites.tsv")
    scripts = read(f"{results}/scripts.tsv")

    loaded = [s for s in sites if s["loaded"] == "1"]
    print(f"## Recording ({len(sites)} sites)\n")
    elements = [int(s["script_elements"]) for s in loaded]
    classic = [int(s["classic_scripts"]) for s in loaded]
    size = [int(s["classic_bytes"]) for s in loaded]
    total_bytes = sum(size)
    table(
        ["", "Sites", "Total", "Median per site", "Largest"],
        [
            ["Loaded", str(len(loaded)), "", "", ""],
            ["Script elements", "", f"{sum(elements):,}", f"{statistics.median(elements):.0f}", f"{max(elements)}"],
            [
                "Classic scripts fetched",
                "",
                f"{sum(classic):,}",
                f"{statistics.median(classic):.0f}",
                f"{max(classic)}",
            ],
            ["Bytes of classic script", "", f"{total_bytes:,}", f"{statistics.median(size):,.0f}", f"{max(size):,}"],
        ],
    )
    print(
        f"Of those bytes, {sum(int(s['inline_bytes']) for s in loaded) / total_bytes:.0%} are inline, "
        f"{sum(int(s['external_bytes']) for s in loaded) / total_bytes:.0%} external and "
        f"{sum(int(s['third_party_bytes']) for s in loaded) / total_bytes:.0%} from another party than the site. "
        f"Module scripts (not run): {sum(int(s['module_scripts']) for s in loaded):,}. "
        f"External scripts that could not be fetched: {sum(int(s['fetch_failures']) for s in loaded):,}.\n"
    )

    # Outcomes.
    print("## Outcomes\n")
    timed = [r for r in scripts if r["boa_outcome"] != ""]
    counts: dict[tuple[str, str, str], int] = {}
    for r in timed:
        key = (r["boa_outcome"], r["sm_jit_outcome"], r["sm_nojit_outcome"])
        counts[key] = counts.get(key, 0) + 1
    rows = [
        [f"{k[0]} / {k[1]} / {k[2]}", f"{n:,}", f"{n / len(timed):.1%}"]
        for k, n in sorted(counts.items(), key=lambda kv: -kv[1])
    ]
    table(["Boa / SpiderMonkey JIT / SpiderMonkey no JIT", "Scripts", "Share"], rows[:12])

    comparable = [r for r in timed if all(r[f"{c}_outcome"] == "ok" for c in CONFIGS)]
    gaps = [
        r for r in timed if r["sm_jit_outcome"] == "ok" and r["sm_nojit_outcome"] == "ok" and r["boa_outcome"] != "ok"
    ]
    print(
        f"Scripts timed: {len(timed):,}. Comparable (ok on all three): {len(comparable):,}. Boa gaps: {len(gaps):,}, "
    )
    print(f"on {len({r['position'] for r in gaps})} sites.\n")

    # Time.
    print("## Time on the comparable scripts\n")
    totals = {c: sum(median_of(r, c) for r in comparable) for c in CONFIGS}
    table(
        ["Configuration", "Sum of medians (ms)", "Median script (ms)", "Slowest script (ms)"],
        [
            [
                c,
                fmt(totals[c]),
                f"{statistics.median([median_of(r, c) for r in comparable]):.2f}",
                fmt(max(median_of(r, c) for r in comparable)),
            ]
            for c in CONFIGS
        ],
    )
    print(
        f"Boa took {totals['boa'] / totals['sm_nojit']:.1f} times as long as SpiderMonkey without its compilers "
        f"and {totals['boa'] / totals['sm_jit']:.1f} times as long as with them, added over all comparable scripts.\n"
    )
    # The same sum for each run alone: the machine is shared, so runs differ.
    run_rows = []
    for n in (1, 2, 3):
        part = [r for r in comparable if all(r[f"{c}_ms{n}"] != "" for c in CONFIGS)]
        sums = {c: sum(float(r[f"{c}_ms{n}"]) for r in part) for c in CONFIGS}
        run_rows.append(
            [str(n), f"{len(part):,}"]
            + [fmt(sums[c]) for c in CONFIGS]
            + [f"{sums['boa'] / sums['sm_nojit']:.1f}", f"{sums['boa'] / sums['sm_jit']:.1f}"]
        )
    table(["Run", "Scripts", "Boa (ms)", "SM JIT (ms)", "SM no JIT (ms)", "Boa / no JIT", "Boa / JIT"], run_rows)

    # Per site.
    stopped = boa_stopped(results)
    per_site = {p: e for p, e in site_totals(scripts).items() if p not in stopped}
    ratios_nojit = [e["boa"] / e["sm_nojit"] for e in per_site.values() if e["sm_nojit"] > 0.5]
    ratios_jit = [e["boa"] / e["sm_jit"] for e in per_site.values() if e["sm_jit"] > 0.5]
    print(
        f"## Per site ({len(per_site)} sites with comparable scripts, leaving out the {len(stopped)} sites "
        f"where Boa's process had to be stopped: {', '.join(sorted(stopped))})\n"
    )
    table(
        ["Ratio of the site's time", "Smallest", "10th percentile", "Median", "90th percentile", "Largest"],
        [
            [
                "Boa / SpiderMonkey, no JIT",
                *[
                    f"{x:.1f}"
                    for x in (
                        min(ratios_nojit),
                        quantile(ratios_nojit, 0.1),
                        statistics.median(ratios_nojit),
                        quantile(ratios_nojit, 0.9),
                        max(ratios_nojit),
                    )
                ],
            ],
            [
                "Boa / SpiderMonkey, JIT",
                *[
                    f"{x:.1f}"
                    for x in (
                        min(ratios_jit),
                        quantile(ratios_jit, 0.1),
                        statistics.median(ratios_jit),
                        quantile(ratios_jit, 0.9),
                        max(ratios_jit),
                    )
                ],
            ],
        ],
    )
    boa_times = [e["boa"] for e in per_site.values()]
    table(
        ["Site's time on Boa", "Smallest", "10th percentile", "Median", "90th percentile", "Largest"],
        [
            [
                "Milliseconds",
                *[
                    fmt(x)
                    for x in (
                        min(boa_times),
                        quantile(boa_times, 0.1),
                        statistics.median(boa_times),
                        quantile(boa_times, 0.9),
                        max(boa_times),
                    )
                ],
            ]
        ],
    )
    classes = {"light": 0, "moderate": 0, "heavy": 0}
    with_gap = {"light": 0, "moderate": 0, "heavy": 0}
    for e in per_site.values():
        name = site_class(e["boa"])
        classes[name] += 1
        if e.get("gap"):
            with_gap[name] += 1
    table(
        ["Class (site's time on Boa)", "Sites", "of them with a Boa gap"],
        [
            [f"light: up to {LIGHT} ms", str(classes["light"]), str(with_gap["light"])],
            [f"moderate: {LIGHT} to {MODERATE} ms", str(classes["moderate"]), str(with_gap["moderate"])],
            [f"heavy: over {MODERATE} ms", str(classes["heavy"]), str(with_gap["heavy"])],
        ],
    )
    over_ten = sum(1 for e in per_site.values() if e["sm_nojit"] > 0.5 and e["boa"] > 10 * e["sm_nojit"])
    print(
        f"Sites where Boa took more than 10 times SpiderMonkey without compilers: {over_ten} of {len(ratios_nojit)}.\n"
    )

    # By size.
    print("## By size of the script\n")
    rows = []
    for low, high in BUCKETS:
        part = [r for r in comparable if low <= int(r["bytes"]) < high]
        if not part:
            continue
        b, n, j = (sum(median_of(r, c) for r in part) for c in ("boa", "sm_nojit", "sm_jit"))
        label = f"{low:,} to {high:,}" if high < 1 << 40 else f"{low:,} and over"
        rows.append([label, f"{len(part):,}", fmt(b), fmt(n), fmt(j), f"{b / n:.1f}", f"{b / j:.1f}"])
    table(
        ["Script size (bytes)", "Scripts", "Boa (ms)", "SM no JIT (ms)", "SM JIT (ms)", "Boa / no JIT", "Boa / JIT"],
        rows,
    )

    # Spread.
    print("## Spread between runs\n")
    rows = []
    for c in CONFIGS:
        big = [r for r in comparable if median_of(r, c) >= 5 and len(times(r, c)) >= 3]
        spreads = [(max(times(r, c)) - min(times(r, c))) / median_of(r, c) for r in big]
        if not spreads:
            continue
        rows.append(
            [
                c,
                f"{len(big):,}",
                f"{statistics.median(spreads):.1%}",
                f"{quantile(spreads, 0.9):.1%}",
                f"{max(spreads):.0%}",
            ]
        )
    table(["Configuration", "Scripts of 5 ms or more", "Median spread", "90th percentile", "Largest"], rows)

    # Boa-only parse time.
    parse = [float(r["boa_parse_ms"]) for r in comparable if r["boa_parse_ms"] != ""]
    if parse:
        print(f"Boa's parse time is {sum(parse) / totals['boa']:.0%} of its total on the comparable scripts.\n")

    # Kernels.
    try:
        kernels = read(f"{results}/kernels.tsv")
    except FileNotFoundError:
        return
    print("## The six kernels\n")
    names = []
    cells: dict[tuple[str, str], list[int]] = {}
    for k in kernels:
        if k["kernel"] not in names:
            names.append(k["kernel"])
        cells.setdefault((k["kernel"], k["config"]), []).append(int(k["ms"]))
    rows = []
    for name in names:
        row = [name]
        for c in ("boa", "sm-nojit", "sm-jit"):
            v = cells[(name, c)]
            row.append(f"{statistics.median(v):,.0f} ({min(v):,.0f} to {max(v):,.0f})")
        rows.append(row)
    table(["Kernel", "Boa", "SM no JIT", "SM JIT"], rows)
    totals_k = {c: statistics.median(cells[("total", c)]) for c in ("boa", "sm-nojit", "sm-jit")}
    print(
        f"Boa took {totals_k['boa'] / totals_k['sm-nojit']:.1f} times as long as SpiderMonkey without compilers and {totals_k['boa'] / totals_k['sm-jit']:.1f} times as long with them on the kernels (medians of the totals).\n"
    )


if __name__ == "__main__":
    main()
