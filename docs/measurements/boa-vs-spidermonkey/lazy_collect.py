#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue #496: from the raw files of `run_matrix.py` and `run_probe.py` to the table that is committed.

Usage: lazy_collect.py OUT_DIR RESULTS_DIR

Reads, in OUT_DIR, `record-*.jsonl`, `scripts/*/meta.tsv`, `raw/matrix-*.tsv` (the first run of the
three configurations) and `raw/lazy-*.tsv` (the probe), and writes `RESULTS_DIR/lazy-scripts.tsv`:
one line per script (and one `after` line per site), with its size, the outcome and the time of the
plain run on each configuration, and what the probe saw. No addresses and no text of any page,
only sizes, counts and times. `lazy_figures.py` reads only that table.
"""

import csv
import glob
import json
import os
import sys

CONFIGS = ["boa", "sm-jit", "sm-nojit"]
STEP = [
    "probe_outcome",
    "probe_ms",
    "probe_parse_ms",
    "probe_scope_ms",
    "probe_optimize_ms",
    "probe_compile_ms",
    "probe_run_ms",
]
LAZY = [
    "src_utf16", "fn_count", "fn_called", "fn_maximal_uncalled", "fn_bytes_outer", "fn_bytes_uncalled",
    "parse_bodies_ms", "parse_uncalled_ms", "compile_fn_ms", "compile_uncalled_ms", "lex_uncalled_ms",
    "lex_uncalled_tokens", "lex_failed", "lex_all_ms", "lex_all_tokens", "duplicates", "unmatched",
]  # fmt: skip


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

    positions = []
    for path in sorted(glob.glob(f"{out}/record-*.jsonl")):
        with open(path, encoding="utf-8") as handle:
            positions += [json.loads(line)["position"] for line in handle]

    matrix: dict[tuple[str, str, str], tuple[str, str, str]] = {}
    process: dict[tuple[str, str], str] = {}
    for path in sorted(glob.glob(f"{out}/raw/matrix-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                f = line.rstrip("\n").split("\t")
                if len(f) < 7 or f[0] != "1" or f[3] == "engine":
                    continue
                if f[3] == "process":
                    process[(f[2], f[1])] = f[4]
                else:
                    matrix[(f[2], f[3], f[1])] = (f[4], f[5], f[6])
    step: dict[tuple[str, str], list[str]] = {}
    lazy: dict[tuple[str, str], list[str]] = {}
    probe_process: dict[str, str] = {}
    for path in sorted(glob.glob(f"{out}/raw/lazy-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                f = line.rstrip("\n").split("\t")
                if f[1] == "STEP":
                    step[(f[0], f[2])] = f[3:]
                elif f[1] == "LAZY":
                    lazy[(f[0], f[2])] = f[3:]
                elif f[1] == "process":
                    probe_process[f[0]] = f[2]

    header = ["position", "script", "kind", "party", "bytes"]
    for config in CONFIGS:
        tag = config.replace("-", "_")
        header += [f"{tag}_outcome", f"{tag}_ms", f"{tag}_parse_ms"]
    header += STEP + LAZY
    rows = []
    for position in positions:
        meta = read_meta(out, position)
        names = [(entry["index"], entry) for entry in meta if entry["status"] == "ok"] + [("after", None)]
        for name, entry in names:
            file = f"{name}.js" if entry is not None else name
            row = [position, name] + (
                ["after", "-", "0"] if entry is None else [entry["kind"], entry["party"], entry["bytes"]]
            )
            for config in CONFIGS:
                row += list(matrix.get((position, file, config), ("", "", "")))
            row += step.get((position, file), [""] * len(STEP))
            row += lazy.get((position, file), [""] * len(LAZY))
            rows.append(row)
    with open(f"{results}/lazy-scripts.tsv", "w", encoding="utf-8") as handle:
        handle.write("\t".join(header) + "\n")
        for row in rows:
            handle.write("\t".join(row) + "\n")
    with open(f"{results}/lazy-process-problems.tsv", "w", encoding="utf-8") as handle:
        handle.write("position\tprogram\tproblem\n")
        for (position, config), problem in sorted(process.items()):
            handle.write(f"{position}\t{config}\t{problem}\n")
        for position, problem in sorted(probe_process.items()):
            handle.write(f"{position}\tprobe\t{problem}\n")
    print(f"{len(positions)} sites, {len(rows)} script lines")


if __name__ == "__main__":
    main()
