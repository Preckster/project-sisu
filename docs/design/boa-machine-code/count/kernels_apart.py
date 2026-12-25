#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Runs each hot loop of `docs/design/boa-swap/probe/bench/kernels.js` in a process of its own under Callgrind.

Usage: kernels_apart.py PRECK_JS_MEASURE OUT_DIR   (from the top of the repository)

VALGRIND names the program (default `valgrind`). With `in_place_of_valgrind.sh` and a build that has the counter,
the `.callgrind` files hold the counter's table instead.
"""

import os
import re
import subprocess
import sys

program, out = sys.argv[1:]
os.makedirs(out, exist_ok=True)
with open("docs/design/boa-swap/probe/bench/kernels.js") as file:
    text = file.read()
names = re.findall(r'^    \["(\w+)[^\n]*\n', text, re.M)
jobs = []
for name in names:
    # The list of loops, with this one only.
    lines = [line for line in text.split("\n") if not re.match(r'    \["', line) or line.startswith(f'    ["{name}(')]
    path = f"{out}/{name}.js"
    with open(path, "w") as script:
        script.write("\n".join(lines))
    command = [
        os.environ.get("VALGRIND", "valgrind"),
        "--tool=callgrind",
        "--toggle-collect=*counted_step*",
        f"--callgrind-out-file={out}/{name}.callgrind",
        program,
        *("--loop-limit", "1000000000"),
        *("--count", f"{name}.js"),
        *("--prelude", "docs/measurements/boa-vs-spidermonkey/print.js"),
        *("--after", "__flush()"),
        path,
    ]
    with open(f"{out}/{name}.txt", "w") as log:
        jobs.append(subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT))
codes = [job.wait() for job in jobs]
print(dict(zip(names, codes)))
sys.exit(any(codes))
