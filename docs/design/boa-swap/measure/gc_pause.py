# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Measures the pause of one collection in servoshell, with a tree of 100,000 and of 1,000,000 nodes made by script.

Usage, from anywhere:

    python3 gc_pause.py [--runs 5] LABEL=SERVOSHELL[,OPTION...] ...

for example, for a Boa build and a SpiderMonkey build with and without its compilers:

    python3 gc_pause.py boa=boa/servoshell sm=sm/servoshell sm-nojit=sm/servoshell,--pref,js_disable_jit=true

The page is probe/bench/gc-pause.html, and gc-pause.js beside it says what it does. Each run is a process of its
own, and the builds take turns. The raw lines go to standard error, the table to standard output: the median over
the runs, and in brackets the least and the greatest run. The pause of a run is the median of its five collections.
It exits with 1 if a run fails, ends early or prints no line for one of the sizes.
"""

import argparse
import pathlib
import re
import statistics
import subprocess
import sys
import tempfile

PAGE = pathlib.Path(__file__).resolve().parent.parent / "probe" / "bench" / "gc-pause.html"
SIZES = (0, 100_000, 1_000_000)
LINE = re.compile(r"GCPAUSE (\d+) build (\d+) longest ([\d.]+) pauses ([\d.,]+) freed ([\d.]+)")
COLUMNS = ("one collection that frees nothing", "the collection that frees the tree", "making the tree", "longest stop")


def run(program: str, options: list[str], limit: int) -> dict[int, tuple[float, ...]]:
    with tempfile.TemporaryDirectory() as folder:
        command = [program, "--headless", "--exit", "--pref", "dom_testutils_enabled=true", *options]
        command += ["--output", f"{folder}/page.png", PAGE.as_uri()]
        done = subprocess.run(command, capture_output=True, text=True, timeout=limit, check=False)
    found = {}
    for size, build, longest, pauses, freed in LINE.findall(done.stdout):
        pause = statistics.median(float(value) for value in pauses.split(","))
        found[int(size)] = (pause, float(freed), float(build), float(longest))
        print(f"  {size} build {build} longest {longest} pauses {pauses} freed {freed}", file=sys.stderr)
    if done.returncode != 0 or tuple(found) != SIZES:
        print(done.stdout[-3000:], done.stderr[-3000:], sep="\n", file=sys.stderr)
        sys.exit(f"{program}: status {done.returncode}, lines for {list(found)} and not for {list(SIZES)}")
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--timeout", type=int, default=300, help="seconds for one run")
    parser.add_argument("builds", nargs="+", metavar="LABEL=SERVOSHELL[,OPTION...]")
    arguments = parser.parse_args()
    builds = [build.partition("=")[::2] for build in arguments.builds]
    results: dict[str, list[dict[int, tuple[float, ...]]]] = {label: [] for label, _ in builds}
    for number in range(1, arguments.runs + 1):
        for label, command in builds:
            print(f"{label}, run {number}", file=sys.stderr)
            program, *options = command.split(",")
            results[label].append(run(program, options, arguments.timeout))

    print("| Nodes | Build | " + " | ".join(f"{column}, ms" for column in COLUMNS) + " |")
    print("| ---: | --- |" + " ---: |" * len(COLUMNS))
    for size in SIZES:
        for label, runs in results.items():
            cells = []
            for column in range(len(COLUMNS)):
                values = [found[size][column] for found in runs]
                cells.append(f"{statistics.median(values):,.1f} [{min(values):,.1f} to {max(values):,.1f}]")
            print(f"| {size:,} | {label} | " + " | ".join(cells) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main())
