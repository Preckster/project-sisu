#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Whether a page's start-up takes the same path at another time (issue #561, "a picture with holes").

Usage: path.py OUT_DIR SITES_CSV [--sites 001,002] [--jobs N]

A picture of the memory after start-up can only have its times and random numbers filled in again if they
do not decide what the scripts do. This runs the scripts of the heavy sites (`frozen.tsv`) three times on
Boa with `path.js`: twice with one clock and one row of random numbers, which must give the same path and
shows whether the method works, and once with others. A script has the same path if the same instructions
ran in the same order. What a script does to the stand-in page counts as well, because that is a script.

It prints the share of the processor time of the counted scripts that is

- in scripts with the same path,
- before the first script with another path, and
- in sites where every script has the same path.

Environment: PJM_BOA names a build of `preck-js-measure` with the branch `probe/path-hash` of the Boa fork.
"""

import concurrent.futures
import os
import sys
import tempfile

import bench


def paths(
    folder: str, seed: int, out: str, position: str, site: str, steps: dict[str, dict[str, str]]
) -> list[tuple[str, float, str]] | None:
    """Per script in order: its name, its processor time and its path; None if the site did not finish."""
    arguments = bench.short_arguments(steps) + bench.site_arguments(out, position, site)
    after = arguments.index("--after")
    files = arguments[after + 2 :]
    mark = os.path.join(folder, "mark.js")
    first = ["--prelude", os.path.join(folder, f"seed{seed}.js"), "--prelude", os.path.join(bench.HERE, "path.js")]
    # The mark before the first script leaves out what ran before it: the seed and the stand-in page.
    with_marks = [mark, *(argument for file in files for argument in (file, mark))]
    done = bench.execute("boa", [*first, *arguments[:after], "--after", "__marks()", *with_marks])
    marks = [line for line in done.printed if len(line.split()) == 2 and len(line.split()[0]) == 16]
    if done.status != "ok" or len(marks) != len(files) + 1:
        print(f"path.py: {position}: {done.status}, {len(marks)} marks of {len(files) + 1}", file=sys.stderr)
        return None
    names = [os.path.basename(file) for file in files]
    return [(name, done.steps[name].cpu_ms, path) for name, path in zip(names, marks[1:])]


def main() -> None:
    args = sys.argv[1:]
    only = [position for position in bench.option(args, "--sites", "").split(",") if position]
    jobs = int(bench.option(args, "--jobs", "4"))
    out, sites_csv = args
    sites = bench.read_sites(sites_csv)
    frozen = bench.read_frozen(out, only)
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        for name, text in (("mark", "__mark();\n"), ("seed1", "__seed = 1;\n"), ("seed2", "__seed = 2;\n")):
            with open(os.path.join(folder, f"{name}.js"), "w", encoding="utf-8") as handle:
                handle.write(text)
        futures = {
            position: [pool.submit(paths, folder, seed, out, position, sites[position], steps) for seed in (1, 1, 2)]
            for position, steps in sorted(frozen.items())
        }
        results = {position: [future.result() for future in runs] for position, runs in futures.items()}
    results = {position: runs for position, runs in results.items() if all(runs)}
    print(f"{len(results)} sites\n")
    print("| Compared | Time in scripts with the same path | Time before the first other path | Sites with one path |")
    print("| --- | ---: | ---: | ---: |")
    for title, other in (("The same clock and random numbers twice", 1), ("Another clock and other random numbers", 2)):
        total = same = before = whole = 0.0
        clean = 0
        for position, runs in results.items():
            rows = [
                (cpu if frozen[position][name]["counted"] == "1" else 0.0, path == runs[other][index][2])
                for index, (name, cpu, path) in enumerate(runs[0])
            ]
            until = next((index for index, (_, equal) in enumerate(rows) if not equal), len(rows))
            total += sum(cpu for cpu, _ in rows)
            same += sum(cpu for cpu, equal in rows if equal)
            before += sum(cpu for cpu, _ in rows[:until])
            if until == len(rows):
                whole += sum(cpu for cpu, _ in rows)
                clean += 1
        shares = [f"{100 * part / total:.1f}%" for part in (same, before)]
        print(f"| {title} | {' | '.join(shares)} | {clean} ({100 * whole / total:.1f}% of the time) |")


if __name__ == "__main__":
    main()
