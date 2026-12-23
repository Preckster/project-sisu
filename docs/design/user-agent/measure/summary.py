#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Sums up the runs of curl_sites.py and run_sites.py.

Usage: summary.py OUT_DIR [--also OUT_DIR2] [--reference MODE] [--markdown] [--positions]

--reference names the mode that the others are compared with (without it, `firefox`);
its second load is the mode with a `2` behind the name.

Reads OUT_DIR/curl.jsonl and OUT_DIR/results-*.jsonl. With --also, a finding counts
only if a second, separate run shows a finding of the same kind for the same site and
mode: the curl.jsonl of OUT_DIR2 (a second run of curl_sites.py) for the curl part,
and the results-*.jsonl of OUT_DIR2 (retest.sh, which loads the sites with a
difference again) for the engine part. --positions prints the sites with an engine
difference, for retest.sh.

The reference is the mode
`firefox` (today's string); the mode `firefox2` is the same string asked a second
time, so a difference between `firefox` and `firefox2` is the page changing by itself
and is not counted against any candidate. For each other mode, per site, it finds:

  curl (what the server answers)
    status    the last status is not the reference's, and the reference's two
              loads agree with each other
    address   the address the redirects end on is not the reference's (host or
              path; the query is ignored), and the reference's two loads agree
    refusal   the body holds a phrase of "browser not supported" that the
              reference's body does not
    shrunk    the visible text is under half the reference's (and the reference's
              two loads are within 25 per cent of each other)

  engine (what the scripts do, in preck-headless)
    lost      the page loaded under the reference and did not under the mode (a
              failure that `firefox2` shows too is the machine's, and is not counted)
    gained    the page did not load under either load of the reference and did
              under the mode
    address   it ended on another host or path than the reference
    title     the title is not the reference's, and the reference's two loads agree
    shrunk    the text is under half the reference's, with the reference's two loads
              within 25 per cent of each other

Prints a table per mode and, with --markdown, the lines of the sites that differ.
"""

import collections
import glob
import json
import sys
from collections.abc import Callable
from urllib.parse import urlsplit

REFERENCE, REPEAT = "firefox", "firefox2"


def where(url: str) -> str:
    parts = urlsplit(url)
    return f"{parts.hostname}{parts.path.rstrip('/')}"


def stable(a: int, b: int, ratio: float = 0.25) -> bool:
    return abs(a - b) <= ratio * max(a, b, 1)


def read(path_glob: str) -> dict[str, dict[str, dict]]:
    rows: dict[str, dict[str, dict]] = collections.defaultdict(dict)
    for path in sorted(glob.glob(path_glob)):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                row = json.loads(line)
                rows[row["position"]][row["mode"]] = row
    return rows


def curl_findings(rows: dict[str, dict[str, dict]], modes: list[str]) -> dict[str, dict[str, list[str]]]:
    found: dict[str, dict[str, list[str]]] = collections.defaultdict(lambda: collections.defaultdict(list))
    for position, by_mode in rows.items():
        ref, again = by_mode.get(REFERENCE), by_mode.get(REPEAT)
        if not ref or not again:
            continue
        for mode in modes:
            row = by_mode.get(mode)
            if not row:
                continue
            ref_ok = ref["curl_exit"] == 0 and again["curl_exit"] == 0
            if ref_ok and row["status"] != ref["status"] and ref["status"] == again["status"]:
                found[position][mode].append(f"status {ref['status']} -> {row['status']}")
            if (
                ref_ok
                and row["curl_exit"] == 0
                and where(row["final_url"]) != where(ref["final_url"])
                and where(ref["final_url"]) == where(again["final_url"])
            ):
                found[position][mode].append(f"address {where(ref['final_url'])} -> {where(row['final_url'])}")
            new = [p for p in row["phrases"] if p not in ref["phrases"]]
            if ref_ok and new:
                found[position][mode].append("refusal: " + ", ".join(new))
            if (
                ref_ok
                and stable(ref["visible_bytes"], again["visible_bytes"])
                and ref["visible_bytes"] > 200
                and row["visible_bytes"] < ref["visible_bytes"] / 2
            ):
                found[position][mode].append(f"shrunk {ref['visible_bytes']} -> {row['visible_bytes']} bytes of text")
    return found


def engine_findings(rows: dict[str, dict[str, dict]], modes: list[str]) -> dict[str, dict[str, list[str]]]:
    found: dict[str, dict[str, list[str]]] = collections.defaultdict(lambda: collections.defaultdict(list))
    for position, by_mode in rows.items():
        ref, again = by_mode.get(REFERENCE), by_mode.get(REPEAT)
        if not ref or not again:
            continue
        for mode in modes:
            row = by_mode.get(mode)
            if not row:
                continue
            if ref["exit"] == 0 and again["exit"] == 0 and row["exit"] != 0:
                found[position][mode].append(f"lost: {row['error'][:80]}")
            if ref["exit"] != 0 and again["exit"] != 0 and row["exit"] == 0:
                found[position][mode].append(f"gained: {ref['error'][:80]}")
            if ref["exit"] == 0 and again["exit"] == 0 and row["exit"] == 0:
                if where(row["final_url"]) != where(ref["final_url"]) and where(ref["final_url"]) == where(
                    again["final_url"]
                ):
                    found[position][mode].append(f"address {where(ref['final_url'])} -> {where(row['final_url'])}")
                if row["title"] != ref["title"] and ref["title"] == again["title"]:
                    found[position][mode].append(f"title {ref['title'][:50]!r} -> {row['title'][:50]!r}")
                if (
                    stable(ref["text_bytes"], again["text_bytes"])
                    and ref["text_bytes"] > 200
                    and row["text_bytes"] < ref["text_bytes"] / 2
                ):
                    found[position][mode].append(f"shrunk {ref['text_bytes']} -> {row['text_bytes']} bytes of text")
    return found


def reproduced(found: dict, again: dict) -> dict:
    """Keeps the findings of `found` that a second, separate run (`again`) shows too.

    Two findings are the same when they are of the same kind (the first word: status,
    address, refusal or shrunk) for the same site and mode.
    """
    kept: dict[str, dict[str, list[str]]] = collections.defaultdict(lambda: collections.defaultdict(list))
    for position, by_mode in found.items():
        for mode, items in by_mode.items():
            kinds = {item.split(" ")[0] for item in again.get(position, {}).get(mode, [])}
            kept[position][mode] = [item for item in items if item.split(" ")[0] in kinds]
    return kept


def table(
    name: str,
    rows: dict[str, dict[str, dict]],
    found: dict[str, dict[str, list[str]]],
    modes: list[str],
    loaded: Callable[[dict, str], bool],
) -> list[str]:
    lines = [f"\n{name}", "| Mode | Sites compared | Sites with a difference |", "| --- | --- | --- |"]
    for mode in modes:
        compared = sum(1 for by_mode in rows.values() if loaded(by_mode, mode))
        differing = sum(1 for position in found if found[position].get(mode))
        lines.append(f"| `{mode}` | {compared} | {differing} |")
    return lines


def main() -> None:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    markdown = "--markdown" in sys.argv
    also = None
    if "--also" in sys.argv:
        also = sys.argv[sys.argv.index("--also") + 1]
        args = [a for a in args if a != also]
    if "--reference" in sys.argv:
        global REFERENCE, REPEAT
        reference = sys.argv[sys.argv.index("--reference") + 1]
        args = [a for a in args if a != reference]
        REFERENCE, REPEAT = reference, f"{reference}2"
    if len(args) != 1:
        sys.exit(__doc__)
    out = args[0]
    lines: list[str] = []
    sites: dict[str, str] = {}
    sections = []
    curl = read(f"{out}/curl.jsonl")
    if curl:
        modes = sorted({m for by_mode in curl.values() for m in by_mode} - {REFERENCE, REPEAT})
        for position, by_mode in curl.items():
            sites[position] = next(iter(by_mode.values()))["site"]

        def curl_loaded(by_mode: dict, mode: str) -> bool:
            return all(m in by_mode and by_mode[m]["curl_exit"] == 0 for m in (REFERENCE, REPEAT, mode))

        found = curl_findings(curl, modes)
        if also:
            found = reproduced(found, curl_findings(read(f"{also}/curl.jsonl"), modes))
        title = "What the servers answer (curl)" + (" - seen in both runs" if also else "")
        lines += table(title, curl, found, modes, curl_loaded)
        sections.append(("curl", found))
    engine = read(f"{out}/results-*.jsonl")
    if engine:
        modes = sorted({m for by_mode in engine.values() for m in by_mode} - {REFERENCE, REPEAT})
        for position, by_mode in engine.items():
            sites[position] = next(iter(by_mode.values()))["site"]

        def engine_loaded(by_mode: dict, mode: str) -> bool:
            return all(m in by_mode and by_mode[m]["exit"] == 0 for m in (REFERENCE, REPEAT)) and mode in by_mode

        found = engine_findings(engine, modes)
        second = read(f"{also}/results-*.jsonl") if also else {}
        if second:
            # A difference counts only if the second run of the same sites shows one too.
            found = reproduced(found, engine_findings(second, modes))
        lines += table("What the pages do (preck-headless)", engine, found, modes, engine_loaded)
        both = sum(
            1
            for by_mode in engine.values()
            if all(m in by_mode and by_mode[m]["exit"] == 0 for m in (REFERENCE, REPEAT))
        )
        lines.append(f"\nSites that loaded under both loads of the reference: {both} of {len(engine)}")
        sections.append(("engine", found))
    print("\n".join(lines))
    if markdown:
        for name, found in sections:
            print(f"\nDifferences, {name}:")
            for position in sorted(found):
                for mode, items in sorted(found[position].items()):
                    for item in items:
                        print(f"- {position} {sites[position]} `{mode}`: {item}")
    if "--positions" in sys.argv:
        # The sites with an engine difference, for run_sites.py to load again (retest.sh).
        flagged = sorted({int(p) for p, by_mode in sections[-1][1].items() if any(by_mode.values())})
        print("\nPositions:", " ".join(str(p) for p in flagged))


if __name__ == "__main__":
    main()
