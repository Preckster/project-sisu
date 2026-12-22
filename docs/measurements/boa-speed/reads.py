#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""How much of a page's start-up comes before it reads something that can change (issue #561, invention A).

Usage: reads.py OUT_DIR SITES_CSV [--sites 001,002] [--jobs N]

A picture of the memory after start-up could only be used again up to the first read of something that is
different on the next visit. This runs the scripts of the heavy sites (`frozen.tsv`) once on Boa with
`reads.js`, which counts such reads, and prints for each kind of read how much of the processor time of the
counted steps comes

- before the first script that makes such a read (what a picture of the beginning would save), and
- in scripts that make none (what a picture for each script would save, if the scripts were independent).

Environment: PJM_BOA names the build of `preck-js-measure`.
"""

import concurrent.futures
import os
import sys
import tempfile

import bench

KINDS = ["time", "random", "stored", "window"]
SETS = {
    "time": ["time"],
    "random": ["random"],
    "stored by the site": ["stored"],
    "size of the window": ["window"],
    "time or random": ["time", "random"],
    "any of them": KINDS,
}


def measure(
    out: str, position: str, site: str, steps: dict[str, dict[str, str]], mark: str
) -> list[tuple[float, set[str]]] | None:
    """Per script in order: processor time and the reads it made; None if the site did not finish."""
    arguments = bench.short_arguments(steps) + bench.site_arguments(out, position, site)
    after = arguments.index("--after")
    files = arguments[after + 2 :]
    with_marks = [argument for file in files for argument in (file, mark)]
    reads_js = os.path.join(bench.HERE, "reads.js")
    done = bench.execute("boa", [*arguments[:after], "--prelude", reads_js, "--after", "__marks()", *with_marks])
    marks = [[int(n) for n in line.split()] for line in done.printed if line.count(" ") == 3]
    if done.status != "ok" or len(marks) != len(files):
        print(f"reads.py: {position}: {done.status}, {len(marks)} marks of {len(files)}", file=sys.stderr)
        return None
    rows, before = [], [0] * len(KINDS)
    for file, now in zip(files, marks):
        name = os.path.basename(file)
        cpu = done.steps[name].cpu_ms if steps[name]["counted"] == "1" else 0.0
        rows.append((cpu, {kind for kind, a, b in zip(KINDS, before, now) if b > a}))
        before = now
    return rows


def main() -> None:
    args = sys.argv[1:]
    only = [position for position in bench.option(args, "--sites", "").split(",") if position]
    jobs = int(bench.option(args, "--jobs", "4"))
    out, sites_csv = args
    sites = bench.read_sites(sites_csv)
    frozen = bench.read_frozen(out, only)
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        mark = os.path.join(folder, "mark.js")
        with open(mark, "w", encoding="utf-8") as handle:
            handle.write("__mark();\n")
        futures = [pool.submit(measure, out, p, sites[p], steps, mark) for p, steps in sorted(frozen.items())]
        results = [rows for future in futures if (rows := future.result())]
    total = sum(cpu for rows in results for cpu, _ in rows)
    print(f"{len(results)} sites, {total:,.0f} ms of processor time in the counted scripts\n")
    print(
        "| What is read | Time before the first such script | Time in scripts without such a read | Sites without one |"
    )
    print("| --- | ---: | ---: | ---: |")
    for title, kinds in SETS.items():
        first = without = clean = 0
        for rows in results:
            hit = [bool(made.intersection(kinds)) for _, made in rows]
            until = hit.index(True) if True in hit else len(rows)
            first += sum(cpu for cpu, _ in rows[:until])
            without += sum(cpu for (cpu, _), h in zip(rows, hit) if not h)
            clean += until == len(rows)
        print(f"| {title} | {100 * first / total:.1f}% | {100 * without / total:.1f}% | {clean} |")


if __name__ == "__main__":
    main()
