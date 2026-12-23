#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Loads sites with preck-headless under each candidate user agent.

Usage: run_sites.py OUT_DIR SITES_CSV FIRST LAST [--jobs N] [--modes a,b,c]

It is run_sites.py of the shaping comparison (issue #67,
`docs/design/shaping-harfrust/measure/`) with the one thing that varies changed:
the user agent, not the shaping back end. Reads the sites of
`docs/measurements/compatibility-target-sites.csv` whose `position` is from FIRST to LAST. For every
site and every mode it starts a new `preck-headless load` (so a new engine and an
empty profile), with servoshell started through a small wrapper that adds
`--user-agent <the mode's string>`.

The modes are in CANDIDATES below; a mode that ends in a digit ("firefox2") is a
repeat of the mode before the digit, which shows how much a page changes by itself
between two loads.

Writes, below OUT_DIR:

    wrap/<mode>.sh                    the wrappers
    shots/<position>-<mode>.png       the screenshots
    text/<position>-<mode>.txt        the visible text of the page
    results-<FIRST>-<LAST>.jsonl      one line per load: position, site, mode,
                                      exit code, seconds, the address and title the
                                      page ended on, size and SHA-256 of the
                                      screenshot and of the text, last line of error

Run it from the root of a checkout, with preck-headless in target/debug (or named by
the environment variable PRECK_HEADLESS). The servoshell is the one named by the
environment variable SERVOSHELL, or target/debug/servoshell. The text and the
screenshots are for the person who reads the differences and are not committed.
"""

import concurrent.futures
import csv
import hashlib
import json
import os
import subprocess
import sys
import time

VERSION = os.environ.get("UA_VERSION", "0.9.0")  # the engine's version, workspace.package.version
PRODUCT = os.environ.get("UA_PRODUCT", "UnnamedBrowser")  # the placeholder of docs/design/user-agent.md
SYSTEM = os.environ.get("UA_SYSTEM", "X11; Linux x86_64")

# The candidates of docs/design/user-agent.md, section 2.
CANDIDATES = {
    # Today's string.
    "firefox": f"Mozilla/5.0 ({SYSTEM}; rv:153.0) Servo/{VERSION} Firefox/153.0",
    # Today's string with the product's name added, and the claim of Firefox kept for the sites that sniff for it.
    "compat": f"Mozilla/5.0 ({SYSTEM}; rv:153.0) Servo/{VERSION} {PRODUCT}/{VERSION} Firefox/153.0",
    # "compat" with the token "Gecko/20100101" (issue #658), the string shipped since then.
    "compatgecko": f"Mozilla/5.0 ({SYSTEM}; rv:153.0) Gecko/20100101 Servo/{VERSION} {PRODUCT}/{VERSION} Firefox/153.0",
    # Honest names, and the two tokens that engines that are not Gecko keep for the sake of old scripts.
    "gecko": f"Mozilla/5.0 ({SYSTEM}; rv:153.0) Gecko/20100101 Servo/{VERSION} {PRODUCT}/{VERSION}",
    # Honest names, and the "Mozilla/5.0 (system)" start that every browser sends.
    "mozilla": f"Mozilla/5.0 ({SYSTEM}) Servo/{VERSION} {PRODUCT}/{VERSION}",
    # Honest names and nothing else.
    "bare": f"{PRODUCT}/{VERSION} Servo/{VERSION}",
}
MODES = list(CANDIDATES)
TIMEOUT = 60  # seconds that preck-headless waits for a page
HARD_TIMEOUT = 150  # seconds after which the whole load is killed


def user_agent(mode: str) -> str:
    return CANDIDATES[mode.rstrip("0123456789")]


def make_wrappers(out: str, servoshell: str, modes: list[str]) -> None:
    os.makedirs(f"{out}/wrap", exist_ok=True)
    for mode in modes:
        path = f"{out}/wrap/{mode}.sh"
        with open(path, "w", encoding="utf-8") as wrapper:
            wrapper.write(f"#!/bin/sh\nexec {servoshell} --user-agent '{user_agent(mode)}' \"$@\" 2>/dev/null\n")
        os.chmod(path, 0o755)


def sha(path: str) -> tuple[int, str]:
    if not os.path.exists(path):
        return 0, ""
    with open(path, "rb") as handle:
        data = handle.read()
    return len(data), hashlib.sha256(data).hexdigest()


def load(out: str, position: str, site: str, mode: str, headless: str) -> dict:
    shot = f"{out}/shots/{position}-{mode}.png"
    text = f"{out}/text/{position}-{mode}.txt"
    for path in (shot, text):
        if os.path.exists(path):
            os.remove(path)
    env = dict(os.environ, PRECK_SERVOSHELL=f"{out}/wrap/{mode}.sh")
    command = [
        headless,
        "load",
        f"https://{site}/",
        "--screenshot",
        shot,
        "--text",
        text,
        "--window-size",
        "1280x800",
        "--timeout",
        str(TIMEOUT),
    ]
    started = time.time()
    try:
        done = subprocess.run(command, env=env, capture_output=True, text=True, timeout=HARD_TIMEOUT)
        code, stderr = done.returncode, done.stderr
    except subprocess.TimeoutExpired:
        code, stderr = 124, "killed after the hard timeout"
    seconds = time.time() - started
    final_url, title = "", ""
    for line in stderr.splitlines():
        if line.startswith("url:"):
            final_url = line[4:].strip()
        elif line.startswith("title:"):
            title = line[6:].strip()
    png_bytes, png_sha = sha(shot) if code == 0 else (0, "")
    text_bytes, text_sha = sha(text) if code == 0 else (0, "")
    return {
        "position": position,
        "site": site,
        "mode": mode,
        "exit": code,
        "seconds": round(seconds, 1),
        "final_url": final_url,
        "title": title[:200],
        "png_bytes": png_bytes,
        "png_sha256": png_sha,
        "text_bytes": text_bytes,
        "text_sha256": text_sha,
        "error": ((stderr.strip().splitlines() or [""])[-1] if code != 0 else "")[:300],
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
    for sub in ("shots", "text"):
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
