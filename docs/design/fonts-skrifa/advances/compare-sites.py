#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Loads sites with two builds of servoshell, and says how much each site's screenshot differs.

    compare-sites.py load  OUT SITES_CSV POSITIONS LABEL=SERVOSHELL [LABEL=SERVOSHELL ...] [--jobs N]
    compare-sites.py diff  OUT LABEL_A LABEL_B [LABEL_A LABEL_B ...]

`load` takes the sites of `docs/measurements/compatibility-target-sites.csv` whose `position` is in POSITIONS (a comma
separated list, or `FIRST-LAST/STEP`), and for each site loads it once with every build, one after the
other (so that the builds see the page at nearly the same moment), with `preck-headless load` and a
window of 1280x800. It writes `OUT/shots/<position>-<label>.png` and a line for each load to
`OUT/results.jsonl`. Name a label twice (say `before` and `before2`) to load a build twice: the
difference between the two loads is the noise of the page itself (a clock, an advertisement, a
carousel), which is what the difference between two builds has to be compared with.

`diff` compares the screenshots of the pairs of labels, site by site, and prints for each the number of
pixels that differ and the bounding box of the differences, then the median, mean and number of sites
whose screenshots are the same. Run it from the root of a checkout, where `preck-headless` has been built
(or name it by PRECK_HEADLESS). The comparison of two PNG files is that of
`docs/design/shaping-harfrust/measure/png_diff.py`, which this script loads.
"""

import concurrent.futures
import csv
import hashlib
import importlib.util
import json
import os
import statistics
import subprocess
import sys
import time
from types import ModuleType

TIMEOUT = 60  # seconds that preck-headless waits for a page
HARD_TIMEOUT = 150  # seconds after which the whole load is killed
WINDOW = "1280x800"


def positions(spec: str) -> list[int]:
    if "/" in spec:
        span, step = spec.split("/")
        first, last = (int(n) for n in span.split("-"))
        return list(range(first, last + 1, int(step)))
    return [int(n) for n in spec.split(",")]


def load(out: str, position: str, site: str, label: str, servoshell: str, headless: str) -> dict:
    shot = f"{out}/shots/{position}-{label}.png"
    env = dict(os.environ, PRECK_SERVOSHELL=servoshell)
    command = [
        headless,
        "load",
        f"https://{site}/",
        "--screenshot",
        shot,
        "--text",
        "/dev/null",
        "--window-size",
        WINDOW,
        "--timeout",
        str(TIMEOUT),
    ]
    started = time.time()
    try:
        done = subprocess.run(command, env=env, capture_output=True, text=True, timeout=HARD_TIMEOUT)
        code, error = done.returncode, (done.stderr.strip().splitlines() or [""])[-1]
    except subprocess.TimeoutExpired:
        code, error = 124, "killed after the hard timeout"
    digest = ""
    if code == 0 and os.path.exists(shot):
        with open(shot, "rb") as png:
            digest = hashlib.sha256(png.read()).hexdigest()
    return {
        "position": position,
        "site": site,
        "label": label,
        "exit": code,
        "seconds": round(time.time() - started, 1),
        "sha256": digest,
        "error": error[:200],
    }


def do_load(args: list[str]) -> None:
    jobs = 4
    if "--jobs" in args:
        index = args.index("--jobs")
        jobs = int(args[index + 1])
        del args[index : index + 2]
    out, sites_csv, spec, *builds = args
    out = os.path.abspath(out)
    headless = os.path.abspath(os.environ.get("PRECK_HEADLESS", "target/debug/preck-headless"))
    os.makedirs(f"{out}/shots", exist_ok=True)
    wanted = set(positions(spec))
    with open(sites_csv, newline="", encoding="utf-8") as handle:
        sites = [
            (row["position"].zfill(3), row["site"]) for row in csv.DictReader(handle) if int(row["position"]) in wanted
        ]
    pairs = [(label, os.path.abspath(path)) for label, path in (build.split("=", 1) for build in builds)]

    def one_site(item: tuple[str, str]) -> list[dict]:
        position, site = item
        return [load(out, position, site, label, path, headless) for label, path in pairs]

    with open(f"{out}/results.jsonl", "a", encoding="utf-8") as results:
        with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
            for rows in pool.map(one_site, sites):
                for row in rows:
                    results.write(json.dumps(row) + "\n")
                results.flush()
                print(
                    " ".join(f"{row['label']}:{row['exit']}:{row['seconds']}s" for row in rows),
                    rows[0]["position"],
                    rows[0]["site"],
                    flush=True,
                )


def png_diff_module() -> ModuleType:
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../shaping-harfrust/measure/png_diff.py")
    spec = importlib.util.spec_from_file_location("png_diff", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def differing(png_diff: ModuleType, a: str, b: str) -> tuple[int, int, str]:
    """The number of pixels that differ between two screenshots, their number, and the box."""
    wa, ha, ca, rows_a = png_diff.read_png(a)
    wb, hb, cb, rows_b = png_diff.read_png(b)
    if (wa, ha, ca) != (wb, hb, cb):
        return -1, wa * ha, f"sizes {wa}x{ha} and {wb}x{hb}"
    count, x0, y0, x1, y1 = 0, wa, ha, -1, -1
    for y in range(ha):
        if rows_a[y] == rows_b[y]:
            continue
        for x in range(wa):
            if rows_a[y][x * ca : (x + 1) * ca] != rows_b[y][x * ca : (x + 1) * ca]:
                count += 1
                x0, x1, y0, y1 = min(x0, x), max(x1, x), min(y0, y), max(y1, y)
    return count, wa * ha, f"{x0},{y0}-{x1},{y1}" if count else "-"


def do_diff(args: list[str]) -> None:
    out, *labels = args
    pairs = list(zip(labels[0::2], labels[1::2]))
    png_diff = png_diff_module()
    done = {}
    with open(f"{out}/results.jsonl", encoding="utf-8") as results:
        for line in results:
            row = json.loads(line)
            done[(row["position"], row["label"])] = row
    positions_seen = sorted({position for position, _ in done})
    totals = {pair: [] for pair in pairs}
    for position in positions_seen:
        site = next(row["site"] for (p, _), row in done.items() if p == position)
        cells = []
        for a, b in pairs:
            ra, rb = done.get((position, a)), done.get((position, b))
            if not ra or not rb or ra["exit"] or rb["exit"]:
                cells.append(f"{a}/{b}: not loaded")
                continue
            count, total, box = differing(
                png_diff, f"{out}/shots/{position}-{a}.png", f"{out}/shots/{position}-{b}.png"
            )
            if count >= 0:
                totals[(a, b)].append(count / total * 100)
            cells.append(f"{a}/{b}: {count} ({count / total * 100:.2f}%) {box}")
        print(f"{position} {site:<28} " + " | ".join(cells))
    print()
    for (a, b), values in totals.items():
        if not values:
            continue
        same = sum(1 for value in values if value == 0)
        print(
            f"{a} with {b}: {len(values)} sites, {same} the same; share of pixels that differ: "
            f"median {statistics.median(values):.2f}%, mean {statistics.mean(values):.2f}%, largest {max(values):.2f}%"
        )


def main() -> None:
    if len(sys.argv) < 3 or sys.argv[1] not in ("load", "diff"):
        sys.exit(__doc__)
    (do_load if sys.argv[1] == "load" else do_diff)(sys.argv[2:])


if __name__ == "__main__":
    main()
