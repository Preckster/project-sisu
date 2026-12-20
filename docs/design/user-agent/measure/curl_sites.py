#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""What the servers of the target sites answer to each candidate user agent.

Usage: curl_sites.py OUT_DIR SITES_CSV [--jobs N] [--modes a,b,c]

For each site of `docs/measurements/compatibility-target-sites.csv` and each mode (the candidates of
`run_sites.py`, in the same file) it asks for `https://SITE/` with `curl`, following
redirects, with that user agent and nothing else changed, and writes one line to
`OUT_DIR/curl.jsonl`: the status of the last answer, the address it ended on, the
number of redirects, the size of the body, the SHA-256 of the body, the number of
bytes of visible text left after tags are removed, and the phrases of a "your
browser is not supported" page that the body contains.

This is the part of what a site does that does not depend on running its scripts: a
refusal (403, 429, 400), a redirect to another page, and a page that says the browser
is too old. The scripts' own decisions are seen by `run_sites.py`, which runs them.
"""

import concurrent.futures
import csv
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from run_sites import MODES, user_agent  # noqa: E402

# Phrases that a page uses to say it will not serve this browser (lower case).
REFUSALS = [
    "unsupported browser",
    "browser is not supported",
    "browser isn't supported",
    "browser is no longer supported",
    "update your browser",
    "upgrade your browser",
    "outdated browser",
    "your browser is out of date",
    "use a supported browser",
    "switch to a supported browser",
    "this browser is not supported",
    "enable javascript",
    "access denied",
    "request blocked",
    "are you a robot",
    "verify you are human",
    "unusual traffic",
]


def fetch(site: str, mode: str) -> dict:
    with tempfile.TemporaryDirectory() as tmp:
        body_path = f"{tmp}/body"
        command = [
            "curl",
            "--silent",
            "--show-error",
            "--location",
            "--max-redirs",
            "8",
            "--max-time",
            "40",
            "--compressed",
            "--user-agent",
            user_agent(mode),
            "--output",
            body_path,
            "--write-out",
            "%{http_code} %{num_redirects} %{url_effective}",
            f"https://{site}/",
        ]
        done = subprocess.run(command, capture_output=True, text=True)
        status, redirects, final = "000", 0, ""
        parts = done.stdout.strip().split(" ", 2)
        if len(parts) == 3:
            status, redirects, final = parts[0], int(parts[1]), parts[2]
        data = open(body_path, "rb").read() if os.path.exists(body_path) else b""
    text = data.decode("utf-8", "replace")
    visible = re.sub(r"<(script|style)\b.*?</\1>", " ", text, flags=re.S | re.I)
    visible = re.sub(r"<[^>]+>", " ", visible)
    visible = re.sub(r"\s+", " ", visible).strip()
    lowered = visible.lower()
    return {
        "site": site,
        "mode": mode,
        "curl_exit": done.returncode,
        "status": status,
        "redirects": redirects,
        "final_url": final,
        "body_bytes": len(data),
        "body_sha256": hashlib.sha256(data).hexdigest() if data else "",
        "visible_bytes": len(visible.encode()),
        "phrases": [phrase for phrase in REFUSALS if phrase in lowered],
        "error": done.stderr.strip()[:200],
    }


def main() -> None:
    args = sys.argv[1:]
    jobs, modes = 8, MODES
    for flag in ("--jobs", "--modes"):
        if flag in args:
            index = args.index(flag)
            value = args[index + 1]
            del args[index : index + 2]
            if flag == "--jobs":
                jobs = int(value)
            else:
                modes = value.split(",")
    if len(args) != 2:
        sys.exit(__doc__)
    out, sites_csv = args
    os.makedirs(out, exist_ok=True)
    with open(sites_csv, newline="", encoding="utf-8") as handle:
        sites = [(row["position"], row["site"]) for row in csv.DictReader(handle)]
    work = [(position, site, mode) for position, site in sites for mode in modes]

    def one(item: tuple[str, str, str]) -> dict:
        position, site, mode = item
        row = fetch(site, mode)
        row["position"] = position.zfill(3)
        return row

    with open(f"{out}/curl.jsonl", "a", encoding="utf-8") as results:
        with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
            for row in pool.map(one, work):
                results.write(json.dumps(row) + "\n")
                results.flush()


if __name__ == "__main__":
    main()
