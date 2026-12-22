#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""How much of the recorded scripts is the same text as somewhere else (issue #561, "Inventions").

Usage: overlap.py OUT_DIR [--again OTHER_OUT_DIR] [--libraries] [--skip 066,067]

`--skip` leaves sites out. The list has twelve of Google's country domains (001, 066 to 070, 073, 074 and
112 to 115), which are one site with one set of scripts: with 11 of them left out the sharing is that of
different sites.

Reads the recording (`scripts/<position>/<NNN>.js`) and prints, for all recorded sites and for the heavy
ones of `frozen.tsv`, weighted by bytes:

- how much is byte for byte the same file on two or more sites;
- with `--again`, how much is the same file when the same site was recorded another time;
- with `--libraries`, how much is a file of a public npm package: the SHA-256 sums of the external files of 1 kB
  and over are looked up at data.jsdelivr.com (only the sums are sent). The answers are kept in
  OUT_DIR/libraries.tsv, which is not committed.

Prints counts and names of public packages only, never an address or the text of a script.
"""

import collections
import concurrent.futures
import csv
import hashlib
import json
import os
import sys
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
LOOKUP = "https://data.jsdelivr.com/v1/lookup/hash/"


def read(out: str) -> dict[str, list[tuple[str, int, str]]]:
    """position -> (sum, bytes, kind) of each script."""
    sites = {}
    for position in sorted(os.listdir(f"{out}/scripts")):
        folder = f"{out}/scripts/{position}"
        with open(f"{folder}/meta.tsv", newline="", encoding="utf-8") as handle:
            kinds = {row["index"]: row["kind"] for row in csv.DictReader(handle, delimiter="\t")}
        files = []
        for name in sorted(os.listdir(folder)):
            if name.endswith(".js") and name != "site.js":
                with open(f"{folder}/{name}", "rb") as handle:
                    data = handle.read()
                files.append((hashlib.sha256(data).hexdigest(), len(data), kinds.get(name[:3], "?")))
        sites[position] = files
    return sites


def look_up(checksum: str) -> str:
    request = urllib.request.Request(LOOKUP + checksum, headers={"User-Agent": "script-overlap-measurement"})
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            answer = json.loads(response.read())
            return f"{answer['name']}@{answer['version']}"
    except urllib.error.HTTPError as error:
        return "-" if error.code == 404 else "?"
    except Exception:  # noqa: BLE001 - no answer is not a "no"
        return "?"


def libraries(out: str, sites: dict[str, list[tuple[str, int, str]]]) -> dict[str, str]:
    path = f"{out}/libraries.tsv"
    known: dict[str, str] = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as handle:
            known = dict(line.rstrip("\n").split("\t") for line in handle)
    wanted = {sum_ for files in sites.values() for sum_, size, kind in files if kind == "external" and size >= 1000}
    missing = sorted(sum_ for sum_ in wanted if known.get(sum_, "?") == "?")
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        known.update(zip(missing, pool.map(look_up, missing)))
    with open(path, "w", encoding="utf-8") as handle:
        handle.writelines(f"{sum_}\t{name}\n" for sum_, name in sorted(known.items()))
    return known


def share(part: int, whole: int) -> str:
    return f"{part / 1e6:,.1f} MB, {part / whole:.1%}" if whole else "-"


def main() -> None:
    args = sys.argv[1:]
    want_libraries = "--libraries" in args
    args = [argument for argument in args if argument != "--libraries"]
    again = None
    skip: set[str] = set()
    if "--skip" in args:
        index = args.index("--skip")
        skip = set(args[index + 1].split(","))
        del args[index : index + 2]
    if "--again" in args:
        index = args.index("--again")
        again = read(args[index + 1])
        del args[index : index + 2]
    if len(args) != 1:
        sys.exit(__doc__)
    sites = {position: files for position, files in read(args[0]).items() if position not in skip}
    with open(f"{HERE}/frozen.tsv", newline="", encoding="utf-8") as handle:
        heavy = {row["position"] for row in csv.DictReader(handle, delimiter="\t")} - skip
    on: dict[str, set[str]] = collections.defaultdict(set)
    for position, files in sites.items():
        for checksum, _, _ in files:
            on[checksum].add(position)
    names = libraries(args[0], sites) if want_libraries else {}
    for title, chosen in (("all recorded sites", sorted(sites)), ("the heavy sites", sorted(heavy))):
        files = [file for position in chosen for file in sites[position]]
        whole = sum(size for _, size, _ in files)
        print(f"## {title}: {len(chosen)} sites, {len(files)} scripts, {whole / 1e6:,.1f} MB")
        for least in (2, 3, 5, 10):
            print(f"on {least} or more sites: {share(sum(s for c, s, _ in files if len(on[c]) >= least), whole)}")
        per_file: collections.Counter = collections.Counter()
        for checksum, size, _ in files:
            if len(on[checksum]) >= 2:
                per_file[checksum] += size
        ranked = [size for _, size in per_file.most_common()]
        for count in (10, 50, 200):
            print(f"the {count} shared files with the most bytes: {share(sum(ranked[:count]), whole)}")
        if again is not None:
            both = [position for position in chosen if position in again]
            base = sum(size for position in both for _, size, _ in sites[position])
            same = 0
            for position in both:
                then = {checksum for checksum, _, _ in again[position]}
                same += sum(size for checksum, size, _ in sites[position] if checksum in then)
            print(f"the same file when recorded again ({len(both)} sites): {share(same, base)}")
        if want_libraries:
            found = [(names.get(c, "-"), size) for c, size, _ in files if names.get(c, "-") not in ("-", "?")]
            print(f"a file of a public package: {share(sum(size for _, size in found), whole)}, {len(found)} scripts")
            unknown = sum(1 for c, _, _ in files if names.get(c) == "?")
            print(f"no answer for {unknown} scripts")
            packages: collections.Counter = collections.Counter()
            for name, size in found:
                packages[name.rsplit("@", 1)[0]] += size
            print("  " + ", ".join(f"{name} {size / 1000:,.0f} kB" for name, size in packages.most_common(15)))
        print()


if __name__ == "__main__":
    main()
