#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Loads sites with preck-headless under each shaping back end.

Usage: run_sites.py OUT_DIR SITES_CSV FIRST LAST [--jobs N] [--modes a,b,c]

Reads the sites of `docs/measurements/compatibility-target-sites.csv` whose `position` is from
FIRST to LAST. For every site and every mode it starts a new `preck-headless
load` (so a new engine and an empty profile), with servoshell started through a
small wrapper that adds `--pref fonts_shaping_backend=<mode>` and appends what
servoshell prints on standard output to a log. `preck-headless` has no option
for preferences, hence the wrapper (named by PRECK_SERVOSHELL).

Writes, below OUT_DIR:

    wrap/<mode>.sh                    the wrappers
    shots/<position>-<mode>.png       the screenshots
    stdout/<position>-<mode>.log      servoshell's standard output
    results-<FIRST>-<LAST>.jsonl      one line per load: position, site, mode,
                                      exit code, seconds, size of the PNG,
                                      SHA-256 of the PNG, last line of the error

The page text is not kept (it goes to /dev/null). Run it from the root of a
checkout, with preck-headless in target/debug (or named by the environment
variable PRECK_HEADLESS). The servoshell is the one named
by the environment variable SERVOSHELL, or target/debug/servoshell. It has to
be built with `--features harfbuzz`. A shared build tree may be rebuilt without
the feature by another job, so keep a copy (see keep_binary.sh).
"""

import concurrent.futures
import csv
import hashlib
import json
import os
import subprocess
import sys
import time

MODES = ["harfrust", "harfbuzz", "compare"]
TIMEOUT = 60  # seconds that preck-headless waits for a page
HARD_TIMEOUT = 150  # seconds after which the whole load is killed


def make_wrappers(out: str, servoshell: str, modes: list[str]) -> None:
    os.makedirs(f"{out}/wrap", exist_ok=True)
    for mode in modes:
        # The back end is the one in the name; a repeat of a mode ("harfrust2")
        # uses the back end before the digit.
        backend = mode.rstrip("0123456789")
        path = f"{out}/wrap/{mode}.sh"
        with open(path, "w", encoding="utf-8") as wrapper:
            wrapper.write(
                "#!/bin/sh\n"
                f'exec {servoshell} --pref fonts_shaping_backend={backend} "$@" '
                '>> "$SHAPING_STDOUT" 2>/dev/null\n'
            )
        os.chmod(path, 0o755)


def load(out: str, position: str, site: str, mode: str, headless: str) -> dict:
    shot = f"{out}/shots/{position}-{mode}.png"
    log = f"{out}/stdout/{position}-{mode}.log"
    open(log, "w").close()
    env = dict(os.environ, PRECK_SERVOSHELL=f"{out}/wrap/{mode}.sh", SHAPING_STDOUT=log)
    command = [
        headless,
        "load",
        f"https://{site}/",
        "--screenshot",
        shot,
        "--text",
        "/dev/null",
        "--window-size",
        "1280x800",
        "--timeout",
        str(TIMEOUT),
    ]
    started = time.time()
    try:
        done = subprocess.run(command, env=env, capture_output=True, text=True, timeout=HARD_TIMEOUT)
        code, error = done.returncode, (done.stderr.strip().splitlines() or [""])[-1]
    except subprocess.TimeoutExpired:
        code, error = 124, "killed after the hard timeout"
    seconds = time.time() - started
    size, digest = 0, ""
    if code == 0 and os.path.exists(shot):
        with open(shot, "rb") as png:
            data = png.read()
        size, digest = len(data), hashlib.sha256(data).hexdigest()
    return {
        "position": position,
        "site": site,
        "mode": mode,
        "exit": code,
        "seconds": round(seconds, 1),
        "png_bytes": size,
        "sha256": digest,
        "error": error[:300],
    }


def main() -> None:
    args = sys.argv[1:]
    jobs, modes = 4, MODES
    for flag in ("--jobs", "--modes"):
        if flag in args:
            index = args.index(flag)
            value = args[index + 1]
            del args[index : index + 2]
            if flag == "--jobs":
                jobs = int(value)
            else:
                modes = value.split(",")
    if len(args) != 4:
        sys.exit(__doc__)
    out, sites_csv, first, last = args[0], args[1], int(args[2]), int(args[3])
    out = os.path.abspath(out)
    headless = os.path.abspath(os.environ.get("PRECK_HEADLESS", "target/debug/preck-headless"))
    servoshell = os.path.abspath(os.environ.get("SERVOSHELL", "target/debug/servoshell"))
    for sub in ("shots", "stdout"):
        os.makedirs(f"{out}/{sub}", exist_ok=True)
    make_wrappers(out, servoshell, modes)

    with open(sites_csv, newline="", encoding="utf-8") as handle:
        sites = [
            (row["position"], row["site"]) for row in csv.DictReader(handle) if first <= int(row["position"]) <= last
        ]

    def one_site(item: tuple[str, str]) -> list[dict]:
        position, site = item
        return [load(out, position.zfill(3), site, mode, headless) for mode in modes]

    started = time.time()
    with open(f"{out}/results-{first:03}-{last:03}.jsonl", "a", encoding="utf-8") as results:
        with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
            for rows in pool.map(one_site, sites):
                for row in rows:
                    results.write(json.dumps(row) + "\n")
                results.flush()
                print(
                    " ".join(f"{row['mode']}:{row['exit']}:{row['seconds']}s" for row in rows),
                    rows[0]["position"],
                    rows[0]["site"],
                    flush=True,
                )
    print(f"{len(sites)} sites, {len(modes)} modes, {jobs} jobs: {time.time() - started:.0f} s")


if __name__ == "__main__":
    main()
