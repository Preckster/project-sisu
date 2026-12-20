#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Step 3 of docs/measurements/boa-vs-spidermonkey.md: from the raw files to the tables that are committed.

Usage: collect.py OUT_DIR RESULTS_DIR

Reads, in OUT_DIR, what the other steps left (`record-*.jsonl`, `scripts/*/meta.tsv`,
`raw/matrix-*.tsv`, `raw/kernels.tsv`), and writes into RESULTS_DIR:

    sites.tsv     one line per site: whether the load worked, how many script elements the page
                  had, how many bytes of classic script, split into inline, external and third
                  party, and how many module scripts; no addresses, no text
    scripts.tsv   one line per script element (and one `after` line per site for the timers and
                  listeners the shim runs at the end): its place in the page, size and kind, and
                  for each engine configuration the outcome and the milliseconds of each run
    kernels.tsv   the six kernels, one line per configuration, kernel and run

`figures.py` reads only these three files, so anyone can recompute the figures of the report
without the sites. Nothing in them comes from the pages but the sizes and the counts.
"""

import csv
import glob
import json
import os
import statistics
import sys

CONFIGS = ["boa", "sm-jit", "sm-nojit"]


def read_meta(out: str, position: str) -> list[dict]:
    path = f"{out}/scripts/{position}/meta.tsv"
    if not os.path.exists(path):
        return []
    with open(path, newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    out, results = os.path.abspath(sys.argv[1]), sys.argv[2]
    os.makedirs(results, exist_ok=True)

    records = {}
    for path in sorted(glob.glob(f"{out}/record-*.jsonl")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                row = json.loads(line)
                records[row["position"]] = row

    # raw[(position, file, config)] = list of (run, outcome, ms, parse_ms)
    raw: dict[tuple[str, str, str], list[tuple[int, str, str, str]]] = {}
    process_problems: dict[tuple[str, str], list[str]] = {}
    for path in sorted(glob.glob(f"{out}/raw/matrix-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) < 7:
                    continue
                run, config, position, name, outcome, ms, parse = fields[:7]
                if name == "engine":
                    continue
                if name == "process":
                    process_problems.setdefault((position, config), []).append(f"{outcome}")
                    continue
                raw.setdefault((position, name, config), []).append((int(run), outcome, ms, parse))

    sites_out = []
    scripts_out = []
    for position in sorted(records):
        record = records[position]
        meta = read_meta(out, position)
        by_kind = {"inline": 0, "external": 0, "third": 0}
        total = modules = 0
        for entry in meta:
            size = int(entry["bytes"])
            if entry["status"] == "ok":
                total += size
                by_kind[entry["kind"]] += size
                if entry["party"] == "third":
                    by_kind["third"] += size
            elif entry["status"] == "module":
                modules += 1
        sites_out.append(
            [
                position,
                record["site"],
                int(record["loaded"]),
                record["scripts"],
                sum(1 for entry in meta if entry["status"] == "ok"),
                total,
                by_kind["inline"],
                by_kind["external"],
                by_kind["third"],
                modules,
                sum(1 for entry in meta if entry["status"] not in ("ok", "module", "not-javascript", "nomodule")),
            ]
        )
        names = [(entry["index"], entry) for entry in meta if entry["status"] == "ok"] + [("after", None)]
        for name, entry in names:
            row = [position, name]
            if entry is None:
                row += ["after", "-", 0]
            else:
                row += [entry["kind"], entry["party"], entry["bytes"]]
            for config in CONFIGS:
                key = (position, f"{name}.js" if entry is not None else name, config)
                runs = sorted(raw.get(key, []))
                outcomes = {outcome for _, outcome, _, _ in runs}
                outcome = "" if not outcomes else (outcomes.pop() if len(outcomes) == 1 else "unstable")
                times = [ms for _, _, ms, _ in runs]
                times += [""] * (3 - len(times))
                parses = [float(p) for _, _, _, p in runs if p not in ("-", "")]
                parse = f"{statistics.median(parses):.3f}" if parses else ""
                row += [outcome, *times[:3], parse]
            scripts_out.append(row)

    with open(f"{results}/sites.tsv", "w", encoding="utf-8") as handle:
        handle.write(
            "position\tsite\tloaded\tscript_elements\tclassic_scripts\tclassic_bytes\tinline_bytes\t"
            "external_bytes\tthird_party_bytes\tmodule_scripts\tfetch_failures\n"
        )
        for row in sites_out:
            handle.write("\t".join(str(field) for field in row) + "\n")
    with open(f"{results}/scripts.tsv", "w", encoding="utf-8") as handle:
        header = ["position", "script", "kind", "party", "bytes"]
        for config in CONFIGS:
            tag = config.replace("-", "_")
            header += [f"{tag}_outcome", f"{tag}_ms1", f"{tag}_ms2", f"{tag}_ms3", f"{tag}_parse_ms"]
        handle.write("\t".join(header) + "\n")
        for row in scripts_out:
            handle.write("\t".join(str(field) for field in row) + "\n")
    with open(f"{results}/process-problems.tsv", "w", encoding="utf-8") as handle:
        handle.write("position\tconfig\tproblems\n")
        for (position, config), problems in sorted(process_problems.items()):
            handle.write(f"{position}\t{config}\t{','.join(problems)}\n")
    kernels = f"{out}/raw/kernels.tsv"
    if os.path.exists(kernels):
        with open(kernels, encoding="utf-8") as source, open(f"{results}/kernels.tsv", "w", encoding="utf-8") as target:
            target.write("config\trun\tkernel\tms\tchecksum\n")
            target.write(source.read())
    print(f"{len(sites_out)} sites, {len(scripts_out)} script lines")


if __name__ == "__main__":
    main()
