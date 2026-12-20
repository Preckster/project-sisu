#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Step 2 of docs/measurements/boa-vs-spidermonkey.md: the recorded scripts, on each engine.

Usage: run_matrix.py OUT_DIR SITES_CSV FIRST LAST [--runs N] [--run-start K] [--configs a,b,c]

Reads what `record_sites.py` left in OUT_DIR/scripts/<position>/ and runs every site's classic
scripts, in document order, in one new global object per engine, with `shim.js` standing in for the
page (`preck-js-measure`, see its documentation). One process per site, configuration and run,
one process at a time: this is a timing, so nothing else of ours runs next to it.

The configurations, each a build of `preck-js-measure` and its arguments:

    boa        Boa, as the workspace pins it                   $PJM_BOA
    sm-jit     SpiderMonkey as Servo builds it, compilers on   $PJM_SPIDERMONKEY
    sm-nojit   the same with `--no-jit` (Servo's js_disable_jit) $PJM_SPIDERMONKEY

The runs go round: all sites, one configuration after the other, then the next run.

Appends to OUT_DIR/raw/matrix-<FIRST>-<LAST>.tsv, one line per file and process:

    run  config  position  file  outcome  milliseconds  parse_milliseconds  error

with the files 000.js, 001.js, ... and the steps `after` (the shim's drain of listeners and timers)
and `process` (the process itself: `killed` after the time limit, or `failed`, with seconds).
`error` stays in OUT_DIR; it is not committed (it can name things of the page).
"""

import csv
import glob
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SHIM = os.path.join(HERE, "shim.js")
PROCESS_LIMIT = 180  # seconds for one site on one engine, all its scripts
CONFIGS = {
    "boa": ("PJM_BOA", []),
    "sm-jit": ("PJM_SPIDERMONKEY", []),
    "sm-nojit": ("PJM_SPIDERMONKEY", ["--no-jit"]),
}


def known_aborted(out: str) -> dict[str, list[str]]:
    """The files that pass 1 stopped on all three configurations, by position."""
    seen: dict[tuple[str, str], set[str]] = {}
    for path in sorted(glob.glob(f"{out}/raw/matrix-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) >= 5 and fields[0] == "1" and fields[3].endswith(".js") and fields[4] == "aborted":
                    seen.setdefault((fields[2], fields[3]), set()).add(fields[1])
    result: dict[str, list[str]] = {}
    for (position, name), configs in sorted(seen.items()):
        if len(configs) == len(CONFIGS):
            result.setdefault(position, []).append(name)
    return result


def known_killed(out: str) -> set[tuple[str, str]]:
    """The sites and configurations whose process pass 1 had to kill."""
    killed = set()
    for path in sorted(glob.glob(f"{out}/raw/matrix-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) >= 5 and fields[0] == "1" and fields[3] == "process" and fields[4] == "killed":
                    killed.add((fields[2], fields[1]))
    return killed


def run_site(
    out: str,
    position: str,
    site: str,
    config: str,
    run: int,
    short: dict[str, list[str]] | None = None,
    killed: set[tuple[str, str]] | None = None,
) -> list[list[str]]:
    variable, extra = CONFIGS[config]
    binary = os.environ[variable]
    folder = f"{out}/scripts/{position}"
    prelude = f"{folder}/site.js"
    with open(prelude, "w", encoding="utf-8") as handle:
        handle.write(f"globalThis.__site = 'https://{site}/';\n")
    files = sorted(name for name in os.listdir(folder) if name.endswith(".js") and name != "site.js")
    command = [binary, *extra, "--prelude", prelude, "--prelude", SHIM, "--after", "__drain()"]
    for name in (short or {}).get(position, []):
        command += ["--short", name]
    command += [f"{folder}/{name}" for name in files]
    started = time.time()
    status, text = "ok", ""
    limit = PROCESS_LIMIT // 3 if (position, config) in (killed or set()) else PROCESS_LIMIT
    try:
        done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=limit)
        text = done.stdout
        if done.returncode != 0:
            status = "failed"
    except subprocess.TimeoutExpired as error:
        status = "killed"
        text = error.stdout.decode(errors="replace") if isinstance(error.stdout, bytes) else (error.stdout or "")
    seconds = time.time() - started
    rows = []
    for line in text.splitlines():
        fields = line.split("\t")
        if fields[0] == "RESULT" and len(fields) >= 6:
            rows.append([str(run), config, position, fields[1], fields[2], fields[3], fields[4], fields[5]])
        elif fields[0] == "ENGINE":
            rows.append([str(run), config, position, "engine", fields[1], fields[2], "-", ""])
    if status != "ok":
        rows.append([str(run), config, position, "process", status, f"{seconds:.1f}", "-", ""])
    return rows


def main() -> None:
    args = sys.argv[1:]
    runs, configs, run_start = 3, list(CONFIGS), 1
    for flag in ("--runs", "--configs", "--run-start"):
        if flag in args:
            index = args.index(flag)
            value = args[index + 1]
            del args[index : index + 2]
            if flag == "--runs":
                runs = int(value)
            elif flag == "--run-start":
                run_start = int(value)
            else:
                configs = value.split(",")
    if len(args) != 4:
        sys.exit(__doc__)
    out, sites_csv, first, last = os.path.abspath(args[0]), args[1], int(args[2]), int(args[3])
    with open(sites_csv, newline="", encoding="utf-8") as handle:
        sites = [
            (row["position"].zfill(3), row["site"])
            for row in csv.DictReader(handle)
            if first <= int(row["position"]) <= last and os.path.isdir(f"{out}/scripts/{row['position'].zfill(3)}")
        ]
    os.makedirs(f"{out}/raw", exist_ok=True)
    # A later pass stops the files that pass 1 stopped on every engine in a twentieth of the time, and the
    # processes that pass 1 had to kill after a third of it.
    # `PJM_PASS1_DIR` names the directory whose `raw/` holds pass 1 when it is not OUT_DIR (the
    # check of a newer Boa, `compare_pin.py`, runs in a directory of its own).
    pass1 = os.path.abspath(os.environ.get("PJM_PASS1_DIR", out))
    short = known_aborted(pass1) if run_start > 1 else None
    killed = known_killed(pass1) if run_start > 1 else None
    started = time.time()
    with open(f"{out}/raw/matrix-{first:03}-{last:03}.tsv", "a", encoding="utf-8") as results:
        for run in range(run_start, run_start + runs):
            for position, site in sites:
                for config in configs:
                    for row in run_site(out, position, site, config, run, short, killed):
                        results.write("\t".join(row) + "\n")
                results.flush()
            print(f"run {run} done after {time.time() - started:.0f} s", flush=True)
    print(f"{len(sites)} sites, {len(configs)} configurations, {runs} runs: {time.time() - started:.0f} s")


if __name__ == "__main__":
    main()
