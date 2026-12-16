#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts for docs/design/user-agent.md: loads, failures and times per mode of the first run.

Usage, from this directory: python3 measure/counts.py
"""

import collections
import json
import statistics

rows = [json.loads(line) for line in open("results/first/results-all.jsonl", encoding="utf-8")]
by_mode = collections.defaultdict(list)
for row in rows:
    by_mode[row["mode"]].append(row)
for mode, items in by_mode.items():
    failed = [r for r in items if r["exit"] != 0]
    kinds = collections.Counter(
        "timeout screenshot" if "screenshot" in r["error"] else "timeout load" if "timeout" in r["error"] else "other"
        for r in failed
    )
    print(
        mode,
        len(items),
        "loads,",
        len(failed),
        "failed",
        dict(kinds),
        "median s",
        statistics.median(r["seconds"] for r in items),
    )
ok = {r["position"] for r in rows if r["mode"] == "firefox" and r["exit"] == 0} & {
    r["position"] for r in rows if r["mode"] == "firefox2" and r["exit"] == 0
}
print("loaded under both reference loads:", len(ok))
print("not loaded under both:", sorted({r["site"] for r in rows if r["position"] not in ok}))
curl = [json.loads(line) for line in open("results/first/curl.jsonl", encoding="utf-8")]
bad = sorted({r["site"] for r in curl if r["mode"] == "firefox" and r["curl_exit"] != 0})
print("curl failed for the reference:", bad)
