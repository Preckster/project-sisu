#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Runs the six kernels of docs/design/boa-swap/probe/bench/kernels.js on each configuration.

Usage: run_kernels.py OUT_DIR [--runs N]

The same file the baseline of issue #37 used, but in the release build of `preck-js-measure` on
every configuration (`$PJM_BOA`, `$PJM_SPIDERMONKEY`, and the latter with `--no-jit`) so that the
kernels and the sites are measured by one program. One process per run, the configurations in
turn. Appends to OUT_DIR/raw/kernels.tsv: config, run, kernel, milliseconds, checksum.
"""

import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
KERNELS = os.path.join(HERE, "../../design/boa-swap/probe/bench/kernels.js")
PRINT = os.path.join(HERE, "print.js")
CONFIGS = [("boa", "PJM_BOA", []), ("sm-jit", "PJM_SPIDERMONKEY", []), ("sm-nojit", "PJM_SPIDERMONKEY", ["--no-jit"])]
LINE = re.compile(r"^BENCH (.+?) (\d+) ms(?: checksum (.*))?$")


def main() -> None:
    args = sys.argv[1:]
    runs = 5
    if "--runs" in args:
        index = args.index("--runs")
        runs = int(args[index + 1])
        del args[index : index + 2]
    if len(args) != 1:
        sys.exit(__doc__)
    out = os.path.abspath(args[0])
    os.makedirs(f"{out}/raw", exist_ok=True)
    with open(f"{out}/raw/kernels.tsv", "a", encoding="utf-8") as results:
        for run in range(1, runs + 1):
            for config, variable, extra in CONFIGS:
                command = [os.environ[variable], *extra, "--prelude", PRINT, "--after", "__flush()", KERNELS]
                done = subprocess.run(command, capture_output=True, text=True, timeout=600, check=True)
                for line in done.stdout.splitlines():
                    if line.startswith("PRINT\t"):
                        match = LINE.match(line.split("\t", 1)[1])
                        if match:
                            results.write(f"{config}\t{run}\t{match[1]}\t{match[2]}\t{match[3] or ''}\n")
                results.flush()
                print(config, run, flush=True)


if __name__ == "__main__":
    main()
