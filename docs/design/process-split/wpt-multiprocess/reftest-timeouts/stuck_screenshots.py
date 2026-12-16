#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Find the screenshot requests that never finished in a raw log of `./mach test-wpt` (issue #354).

Needs a servoshell built with `screenshot-trace.patch` (it prints `SHOT ...` lines to standard error, which the runner
keeps in the raw log) and a raw log made with `--log-raw`:

    python3 stuck_screenshots.py LOG.raw

For every browser (told apart by the port of its `--webdriver` argument) it splits the `SHOT` lines into one cycle per
`request_screenshot` line. A cycle is finished when the renderer got to `maybe_take_screenshots` with the request in
the phase `WaitingOnFrame`. Every other cycle is printed with its lines, relative to the request in milliseconds, and
the test whose result was a `TIMEOUT` exactly ten seconds (the screenshot timeout of the WebDriver server) later.
"""

import collections
import json
import re
import sys

by_port = collections.defaultdict(list)
timeouts = {}
for line in open(sys.argv[1], errors="replace"):
    if '"test_end"' in line and '"status":"TIMEOUT"' in line:
        j = json.loads(line)
        timeouts[j["time"]] = j["test"]
        continue
    if "SHOT" not in line:
        continue
    try:
        j = json.loads(line)
    except ValueError:
        continue
    if j.get("action") != "process_output":
        continue
    match = re.search(r"--webdriver=(\d+)", j.get("command", ""))
    port = match.group(1) if match else "?"
    for part in j["data"].split("\n"):
        if "SHOT" in part:
            by_port[port].append((j["time"], part.strip()))

stuck = 0
for port, lines in sorted(by_port.items()):
    for i, (t, d) in enumerate(lines):
        if "request_screenshot" not in d:
            continue
        cycle = []
        for t2, d2 in lines[i + 1 :]:
            if "request_screenshot" in d2:
                break
            cycle.append((t2, d2))
        if any("maybe_take" in d2 and "WaitingOnFrame" in d2 for _, d2 in cycle):
            continue
        stuck += 1
        test = next(
            (name for end, name in timeouts.items() if abs(end - (t + 10000)) < 200),
            "(no test ended 10 s later)",
        )
        print("=" * 78)
        print(f"browser on port {port}, request at {t}; ten seconds later the test ended with TIMEOUT: {test}")
        for t2, d2 in [(t, d)] + cycle[:12]:
            print(f"  +{t2 - t:6d} ms  {d2[:200]}")
print(f"\n{stuck} screenshot requests did not finish")
