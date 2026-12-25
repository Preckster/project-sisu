#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Turns the results of measure.py into tables (issue #942).

Usage: tables.py [--windows] DIR...

Every DIR is the output of one job; several parts of one job are given together. Each figure is the
median over the rounds, with the smallest and the largest in brackets and the number of measurements
behind it. `x` and `+` compare with one process. What failed comes first, because a table without its
failures misleads.

With more than seven processes the memory sums of Windows are too high, because the system counts at most
seven sharers of a page. `--windows` adds tables of the lower bound; the truth lies between the two.
"""

import json
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

MODES = ("one", "split", "lockdown")
Row = dict[str, Any]


def read(directories: list[str], part: str) -> list[Row]:
    rows = []
    for directory in directories:
        path = Path(directory, f"{part}.jsonl")
        if path.exists():
            found = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]
            rows += without_warm_up(found) if part == "time" else found
    return rows


def without_warm_up(rows: list[Row]) -> list[Row]:
    """measure.py writes the first start of each mode, which reads the program from the disk, like the
    others. It is left out here, unless it failed: then its line says `warm-up` and stays."""
    left = {row["mode"] for row in rows} - {row["mode"] for row in rows if row["what"] == "warm-up"}
    kept = []
    for row in rows:
        if row["what"] == "start to first page" and row["mode"] in left:
            left.remove(row["mode"])
        else:
            kept.append(row)
    return kept


def figure(values: list[float]) -> str:
    if not values:
        return "-"
    return f"{statistics.median(values):.0f} ({min(values):.0f}-{max(values):.0f}; {len(values)})"


def compared(values: dict[str, list[float]], mode: str, times: bool) -> str:
    if not values.get("one") or not values.get(mode):
        return "-"
    base, other = statistics.median(values["one"]), statistics.median(values[mode])
    if times:
        return f"x {other / base:.2f}" if base else "-"
    return f"{other - base:+.0f}"


def table(title: str, groups: dict[str, dict[str, list[float]]], times: bool) -> None:
    if not groups:
        return
    print(f"\n### {title}\n")
    print("| | one process | split | | split with lockdown | |")
    print("|---|---|---|---|---|---|")
    for name, values in groups.items():
        cells = [figure(values.get("one", []))]
        for mode in MODES[1:]:
            cells += [figure(values.get(mode, [])), compared(values, mode, times)]
        print(f"| {name} | " + " | ".join(cells) + " |")


def grouped(rows: list[Row], name: Any, value: Any) -> dict[str, dict[str, list[float]]]:
    groups: dict[str, dict[str, list[float]]] = defaultdict(lambda: defaultdict(list))
    for row in rows:
        found = None if "failed" in row or "stopped" in row else value(row)
        if found is not None:
            groups[name(row)][row["mode"]].append(found)
    return groups


def lower_bound(row: Row) -> float:
    """The memory if every shared page were shared by all processes: Windows then counted it N/7 times."""
    shared = row["mib"] - row["private_mib"]
    return row["private_mib"] + shared * min(1, 7 / row["processes"])


def count(row: Row) -> str:
    for key in ("tabs", "sites"):
        if key in row:
            return f"{row['what']}: {row[key]}"
    return row["what"]


def failures(part: str, rows: list[Row]) -> None:
    kinds = Counter(
        (row["mode"], row["what"], row.get("failed") or row.get("stopped"))
        for row in rows
        if "failed" in row or "stopped" in row
    )
    for (mode, what, why), number in kinds.most_common():
        print(f"- {part}, {mode}, {what}: {why} ({number})")
    unsteady = Counter(row["mode"] for row in rows if row.get("unsteady"))
    for mode, number in unsteady.items():
        print(f"- {part}, {mode}: the memory had not settled in {number} measurements")


def well(row: Row) -> bool:
    page = row.get("page")
    return bool(row.get("alive")) and isinstance(page, dict) and not page["error"] and "load" not in row


def sites(rows: list[Row]) -> None:
    visits: dict[int, dict[str, list[Row]]] = defaultdict(lambda: defaultdict(list))
    for row in rows:
        if "failed" not in row:
            visits[row["site"]][row["mode"]].append(row)
    if not visits:
        return
    print("\n### Target sites: visits that opened, and those that differ\n")
    for mode in MODES:
        every = [row for modes in visits.values() for row in modes.get(mode, [])]
        print(f"- {mode}: {sum(map(well, every))} of {len(every)} opened")
    for site, modes in sorted(visits.items()):
        opened = {mode: [well(row) for row in modes.get(mode, [])] for mode in MODES}
        texts = {
            mode: [row["page"]["text"] for row in modes.get(mode, []) if isinstance(row.get("page"), dict)]
            for mode in MODES
        }
        # First all visits with each other: a page that is short in every mode alike differs from no mode.
        letters = [number for numbers in texts.values() for number in numbers]
        if letters and max(letters) > 2 * min(letters):
            listed = ", ".join(f"{mode} {numbers}" for mode, numbers in texts.items() if numbers)
            print(f"- site {site}, the visits with each other: letters of text {listed}")
        for mode in MODES[1:]:
            reasons = []
            if sum(opened[mode]) != sum(opened["one"]):
                reasons.append(f"opened {sum(opened[mode])} times, in one process {sum(opened['one'])}")
            if texts["one"] and texts[mode]:
                # A page changes between visits, so only what lies outside all visits in one process by half.
                if min(texts[mode]) < 0.5 * min(texts["one"]) or max(texts[mode]) > 2 * max(texts["one"]):
                    reasons.append(f"letters of text {texts[mode]}, in one process {texts['one']}")
            if reasons:
                print(f"- site {site}, {mode}: " + "; ".join(reasons))
    said: Counter[tuple[str, str]] = Counter()
    for row in rows:
        for line, number in row.get("said", {}).items():
            said[row["mode"], line] += number
    print("\nWhat the engine printed (panics and refusals), the commonest first:\n")
    for (mode, line), number in said.most_common(20):
        print(f"- {mode}, {number}: `{line}`")


def main() -> None:
    windows = "--windows" in sys.argv[1:]
    directories = [argument for argument in sys.argv[1:] if argument != "--windows"]
    if not directories or not all(Path(directory).is_dir() for directory in directories):
        sys.exit(__doc__)
    parts = {part: read(directories, part) for part in ("memory", "tabs", "time", "input", "sites")}
    print("### What failed\n")
    for part, rows in parts.items():
        if rows:
            failures(part, rows)
        else:
            print(f"- {part}: no results at all")
    for part in ("memory", "tabs"):
        table(f"Memory in MiB ({part})", grouped(parts[part], count, lambda row: row["mib"]), True)
        if windows:
            table(f"Memory in MiB, lower bound ({part})", grouped(parts[part], count, lower_bound), True)
        table(f"Processes ({part})", grouped(parts[part], count, lambda row: row["processes"]), False)
    table("Time in ms", grouped(parts["time"], lambda row: row["what"], lambda row: row["ms"]), False)
    for key, title in (("action_ms", "one action"), ("frame_gap_ms", "the gap between two frames")):
        for of in ("median", "p90"):
            groups = grouped(
                parts["input"],
                lambda row: f"{row['what']}, site {row['site']}",
                lambda row: row[key][of] if row.get(key) else None,
            )
            table(f"Input: ms for {title}, {of}", groups, False)
    visits = grouped(parts["sites"], lambda row: f"site {row['site']}", lambda row: row.get("mib"))
    table("Memory in MiB (target sites)", visits, True)
    if windows:
        bounds = grouped(
            parts["sites"],
            lambda row: f"site {row['site']}",
            lambda row: lower_bound(row) if row.get("mib") else None,
        )
        table("Memory in MiB, lower bound (target sites)", bounds, True)
    sites(parts["sites"])


if __name__ == "__main__":
    main()
