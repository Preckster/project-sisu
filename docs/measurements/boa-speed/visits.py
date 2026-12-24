#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Whether a page's start-up takes the same path on the next visit (issue #561, "a picture with holes").

Usage: visits.py OUT_DIR SITES_CSV [--sites 001,002] [--jobs N] [--keep FILE]

`path.py` changed the clock and the random numbers. This also changes what the site stored and the size of the
window. For each heavy site (`frozen.tsv`) two visits run first, one after the other; each finds the cookies and
the local storage that the one before it left. The picture would be made on the second visit, and used on the
third, which finds what the second one left. So the second visit is run again with one thing changed at a time,
and with all that is different on the third. A script has the same path if the same instructions ran in the same
order.

**The rule for giving up, written before the first run:** kept code (step 7) saves the 44% of a later visit that is
not running. A picture is only worth its risks if it leaves at most half of what kept code leaves, so 28%. If less
than 72% of the time comes before the first script that takes another path on the next visit, the idea is dead.

What it cannot say: requests of the scripts get no answer here, so nothing is known about answers that change; and
the scripts themselves are the same files on all visits.

--keep writes a table: for each script its processor time, and 1 where its path is the same with that change.

Environment: PJM_BOA names a build of `preck-js-measure` with the branch `probe/path-hash-2` of the Boa fork.
"""

import concurrent.futures
import json
import os
import sys
import tempfile

import bench

Step = tuple[str, float, str]
EMPTY = {"local": [], "cookies": []}
# The seed of the clock and the random numbers, the visit whose storage it finds, and the size of the window.
SECOND = (2, 0, None)
CHANGES = [
    ("Nothing", SECOND),
    ("The clock and the random numbers", (3, 0, None)),
    ("What the site stored", (2, 1, None)),
    ("The size of the window", (2, 0, [1100, 700])),
    ("The next visit: clock, random numbers and storage", (3, 1, None)),
]


def visit(
    folder: str,
    name: str,
    seed: int,
    stored: dict,
    size: list[int] | None,
    out: str,
    position: str,
    site: str,
    steps: dict[str, dict[str, str]],
) -> tuple[list[Step], dict] | None:
    """Per script in order its name, processor time and path, and what the visit stored; None if it did not finish."""
    seeded = os.path.join(folder, f"{position}-{name}-seed.js")
    found = os.path.join(folder, f"{position}-{name}-found.js")
    with open(seeded, "w", encoding="utf-8") as handle:
        handle.write(f"__seed = {seed};\n")
    with open(found, "w", encoding="utf-8") as handle:
        handle.write(f"__stored = {json.dumps(stored)};\n__size = {json.dumps(size)};\n")
    arguments = bench.short_arguments(steps) + bench.site_arguments(out, position, site)
    after = arguments.index("--after")
    files = arguments[after + 2 :]
    mark = os.path.join(folder, "mark.js")
    first = ["--prelude", seeded, "--prelude", os.path.join(bench.HERE, "path.js")]
    last = ["--prelude", found, "--prelude", os.path.join(bench.HERE, "visit.js")]
    with_marks = [mark, *(argument for file in files for argument in (file, mark))]
    ending = ["--after", "__marks() + '\\n' + __state()"]
    done = bench.execute("boa", [*first, *arguments[:after], *last, *ending, *with_marks])
    marks = [line for line in done.printed if len(line.split()) == 2 and len(line.split()[0]) == 16]
    states = [line[len("STATE ") : -1] for line in done.printed if line.startswith("STATE ") and line[-1] == "|"]
    if done.status != "ok" or len(marks) != len(files) + 1 or not states:
        counts = f"{len(marks)} marks of {len(files) + 1}, {len(states)} states"
        print(f"visits.py: {position} {name}: {done.status}, {counts}", file=sys.stderr)
        return None
    names = [os.path.basename(file) for file in files]
    path = [(file, done.steps[file].cpu_ms, one) for file, one in zip(names, marks[1:])]
    try:
        return path, json.loads("".join(states))
    except json.JSONDecodeError as error:
        print(f"visits.py: {position} {name}: what it stored cannot be read: {error}", file=sys.stderr)
        return None


def all_visits(folder: str, out: str, position: str, site: str, steps: dict) -> list[list[Step]] | None:
    one = visit(folder, "one", 1, EMPTY, None, out, position, site, steps)
    two = one and visit(folder, "two", SECOND[0], one[1], None, out, position, site, steps)
    if not one or not two:
        return None
    left = [one[1], two[1]]
    runs = [two[0]]
    for number, (_, (seed, before, size)) in enumerate(CHANGES):
        run = visit(folder, f"again{number}", seed, left[before], size, out, position, site, steps)
        if run is None:
            return None
        runs.append(run[0])
    return runs


def main() -> None:
    args = sys.argv[1:]
    only = [position for position in bench.option(args, "--sites", "").split(",") if position]
    jobs = int(bench.option(args, "--jobs", "4"))
    keep = bench.option(args, "--keep", "")
    out, sites_csv = args
    sites = bench.read_sites(sites_csv)
    frozen = bench.read_frozen(out, only)
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        with open(os.path.join(folder, "mark.js"), "w", encoding="utf-8") as handle:
            handle.write("__mark();\n")
        futures = {
            position: pool.submit(all_visits, folder, out, position, sites[position], steps)
            for position, steps in sorted(frozen.items())
        }
        results = {position: runs for position, future in futures.items() if (runs := future.result())}
    if keep:
        with open(keep, "w", encoding="utf-8") as handle:
            handle.write("position\tstep\tcounted\tcpu_ms\tnothing\tclock\tstored\tsize\tnext\n")
            for position, runs in results.items():
                for index, (name, cpu, path) in enumerate(runs[0]):
                    same = "\t".join(str(int(run[index][2] == path)) for run in runs[1:])
                    counted = frozen[position][name]["counted"]
                    handle.write(f"{position}\t{name}\t{counted}\t{cpu:.3f}\t{same}\n")
    print(f"{len(results)} sites of {len(frozen)}\n")
    print("| Changed | Time in scripts with the same path | Time before the first other path | Sites with one path |")
    print("| --- | ---: | ---: | ---: |")
    lines = []
    for number, (title, _) in enumerate(CHANGES, 1):
        total = same = before = whole = 0.0
        clean = 0
        for position, runs in results.items():
            rows = [
                (cpu if frozen[position][name]["counted"] == "1" else 0.0, path == runs[number][index][2])
                for index, (name, cpu, path) in enumerate(runs[0])
            ]
            until = next((index for index, (_, equal) in enumerate(rows) if not equal), len(rows))
            own = sum(cpu for cpu, _ in rows)
            total += own
            same += sum(cpu for cpu, equal in rows if equal)
            before += sum(cpu for cpu, _ in rows[:until])
            if until == len(rows):
                whole += own
                clean += 1
            if number == len(CHANGES) and own:
                lines.append((sum(cpu for cpu, _ in rows[:until]) / own, position))
        shares = [f"{100 * part / total:.1f}%" for part in (same, before)]
        print(f"| {title} | {' | '.join(shares)} | {clean} ({100 * whole / total:.1f}% of the time) |")
    lines.sort()
    print("\nThe next visit, the share of each site before the first other path:")
    print(" ".join(f"{position}:{share:.2f}" for share, position in lines))


if __name__ == "__main__":
    main()
