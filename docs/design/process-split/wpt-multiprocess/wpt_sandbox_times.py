# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The time, the content processes and the memory of every slice of the four runs of #357.

Usage: python3 wpt_sandbox_times.py RESULTS_DIR [NAME ...] > slices-time.tsv

RESULTS_DIR has the files that `run_slice.sh` writes (`RUN-SLICE.time`, `.status`, `.processes`, `.mem`), for the runs
`nosb-1`, `sb-1`, `nosb-2` and `sb-2` (the names can be given instead; `nosb` is without `--sandbox`, `sb` with it).
One line for each slice: the seconds from the start of its `./mach test-wpt` command to its end in each run, the
most content processes at one moment in each run in several processes, and the highest memory of the build slot's
cgroup (anonymous memory, MiB) that the sampler of the runs made with a memory limit saw. A slice whose command was
killed at the limit of the build slot (status 137) has `killed` and the seconds it ran; its time is not used in the sums,
and the sums are given for the slices that finished in all four runs, and for all slices of runs 1.
"""

import os
import sys

SLICES = "s01 s02".split() + [f"d{n:02d}" for n in range(1, 18)]
RUNS = ["nosb-1", "sb-1", "nosb-2", "sb-2"]


def read(path: str) -> str | None:
    try:
        with open(path, encoding="utf-8") as handle:
            return handle.read().strip()
    except OSError:
        return None


def numbers(path: str, column: int) -> list[int]:
    text = read(path)
    if not text:
        return []
    return [int(line.split()[column]) for line in text.splitlines() if len(line.split()) > column]


def main(results: str) -> int:
    print(
        "slice\twithout --sandbox 1 (s)\twith --sandbox 1 (s)\twithout --sandbox 2 (s)\twith --sandbox 2 (s)"
        "\tmost processes without 1\tmost processes with 1\tmost processes without 2\tmost processes with 2"
        "\tpeak anonymous memory (MiB) without 2\tpeak anonymous memory (MiB) with 2"
    )
    sums = {run: 0 for run in RUNS}
    complete = 0
    sums_all = {run: 0 for run in RUNS}
    for slice_name in SLICES:
        times = []
        procs = []
        peaks = []
        ok = True
        for run in RUNS:
            base = os.path.join(results, f"{run}-{slice_name}")
            elapsed = read(base + ".time")
            status = read(base + ".status")
            seconds = int(elapsed) if elapsed else 0
            if status in ("137", "143", None):
                times.append(f"killed ({seconds})")
                ok = False
            else:
                times.append(str(seconds))
                sums_all[run] += seconds
            most = numbers(base + ".processes", 0)
            procs.append(str(max(most)) if most else "-")
            if run.endswith("-2"):
                anon = numbers(base + ".mem", 2)
                peaks.append(str(max(anon)) if anon else "-")
        if ok:
            complete += 1
            for run, value in zip(RUNS, times):
                sums[run] += int(value)
        print("\t".join([slice_name, *times, *procs, *peaks]))
    print(
        f"# sum over the {complete} slices that finished in all four runs (s): "
        + ", ".join(f"{run} {sums[run]}" for run in RUNS)
    )
    print("# sum over every slice that finished (s): " + ", ".join(f"{run} {sums_all[run]}" for run in RUNS))
    return 0


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
