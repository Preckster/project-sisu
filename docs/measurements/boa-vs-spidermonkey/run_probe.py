#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue #496: the recorded scripts on Boa with the lazy-parsing probe.

Usage: run_probe.py OUT_DIR SITES_CSV FIRST LAST

Like `run_matrix.py`, but the program is `lazy-probe` ($PJM_PROBE), a build of the tool in the Boa
fork's branch `lazy-parse-probe` (`tools/lazy-probe`; see section 13 of `../boa-vs-spidermonkey.md`, "Rerunning it"). It
runs one site's scripts in one process, in document order, with the same stand-in for the page
(`shim.js`), and prints for each file where Boa's time went (parse, scope analysis, compile, run)
and, at the end of the process, how many of the functions it compiled were never called and what
parsing and compiling their bodies cost.

Appends to OUT_DIR/raw/lazy-<FIRST>-<LAST>.tsv, one line per file and process:

    position  kind  file  fields...

with kind `STEP` (outcome, total, parse, scope, compile and run milliseconds) or `LAZY` (the fields
that `lazy-probe --fields` names), and a line `process` with `killed` or `failed` when the process
ended in neither way. The files that the matrix's pass 1 stopped on all three configurations are
stopped sooner, and a site whose Boa process the matrix had to kill gets a third of the time.
"""

import csv
import glob
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SHIM = os.path.join(HERE, "shim.js")
PROCESS_LIMIT = 180


def pass1_facts(out: str) -> tuple[dict[str, list[str]], set[str]]:
    """From the matrix's first run: files stopped on every configuration, sites whose Boa process was killed."""
    seen: dict[tuple[str, str], set[str]] = {}
    killed: set[str] = set()
    for path in sorted(glob.glob(f"{out}/raw/matrix-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) < 5 or fields[0] != "1":
                    continue
                if fields[3].endswith(".js") and fields[4] == "aborted":
                    seen.setdefault((fields[2], fields[3]), set()).add(fields[1])
                if fields[3] == "process" and fields[4] == "killed" and fields[1] == "boa":
                    killed.add(fields[2])
    short: dict[str, list[str]] = {}
    for (position, name), configs in sorted(seen.items()):
        if len(configs) == 3:
            short.setdefault(position, []).append(name)
    return short, killed


def run_site(out: str, position: str, site: str, short: dict[str, list[str]], killed: set[str]) -> list[list[str]]:
    folder = f"{out}/scripts/{position}"
    prelude = f"{folder}/site.js"
    with open(prelude, "w", encoding="utf-8") as handle:
        handle.write(f"globalThis.__site = 'https://{site}/';\n")
    files = sorted(name for name in os.listdir(folder) if name.endswith(".js") and name != "site.js")
    command = [os.environ["PJM_PROBE"], "--prelude", prelude, "--prelude", SHIM, "--after", "__drain()"]
    for name in short.get(position, []):
        command += ["--short", name]
    command += [f"{folder}/{name}" for name in files]
    limit = PROCESS_LIMIT // 3 if position in killed else PROCESS_LIMIT
    started = time.time()
    status, text = "ok", ""
    try:
        done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=limit)
        text = done.stdout
        if done.returncode != 0:
            status = "failed"
    except subprocess.TimeoutExpired as error:
        status = "killed"
        text = error.stdout.decode(errors="replace") if isinstance(error.stdout, bytes) else (error.stdout or "")
    rows = []
    for line in text.splitlines():
        fields = line.split("\t")
        if fields[0] in ("STEP", "LAZY"):
            rows.append([position, fields[0], *fields[1:]])
    if status != "ok":
        rows.append([position, "process", status, f"{time.time() - started:.1f}"])
    return rows


def main() -> None:
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    out, sites_csv, first, last = os.path.abspath(sys.argv[1]), sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    with open(sites_csv, newline="", encoding="utf-8") as handle:
        sites = [
            (row["position"].zfill(3), row["site"])
            for row in csv.DictReader(handle)
            if first <= int(row["position"]) <= last and os.path.isdir(f"{out}/scripts/{row['position'].zfill(3)}")
        ]
    short, killed = pass1_facts(out)
    os.makedirs(f"{out}/raw", exist_ok=True)
    started = time.time()
    with open(f"{out}/raw/lazy-{first:03}-{last:03}.tsv", "a", encoding="utf-8") as results:
        for position, site in sites:
            for row in run_site(out, position, site, short, killed):
                results.write("\t".join(row) + "\n")
            results.flush()
    print(f"{len(sites)} sites: {time.time() - started:.0f} s")


if __name__ == "__main__":
    main()
