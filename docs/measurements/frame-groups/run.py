#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Runs the two probe programs in turns on each page and writes one line for each run."""

import os
import re
import subprocess
import sys

OUT = os.environ["OUT"]
PAGES = os.path.join(OUT, "pages")
os.makedirs(PAGES, exist_ok=True)

BLEND = "<div style='width:60px;height:40px;background:rgb(100,200,200);mix-blend-mode:multiply'></div>"
PLAIN = "<div style='width:60px;height:40px;background:rgb(100,200,200)'></div>"
MOVING = "<style>@keyframes m{to{margin-left:40px}}div{animation:m 1s linear infinite alternate}</style>"


def grid(inner: str) -> str:
    """A page with 100 frames, all of them in the window, and room to scroll."""
    frame = (
        "<iframe style='width:124px;height:40px;border:0;margin:0 0 0 2px;float:left' "
        "srcdoc=\"<!DOCTYPE html><body style='margin:0'>%s\"></iframe>"
    ) % inner.replace('"', "&quot;")
    return (
        "<!DOCTYPE html><body style='margin:0;background:rgb(200,200,0)'>"
        "<div style='width:1260px;overflow:hidden'>%s</div><div style='height:3000px'></div>" % (frame * 100)
    )


def text(extra: str) -> str:
    """A long page without frames."""
    lines = "".join(
        "<p>Line %d of a long page, with words enough to fill much of its width.</p>" % n for n in range(200)
    )
    return "<!DOCTYPE html><body>" + extra + lines


MADE = {
    "100-frames-plain": grid(PLAIN),
    "100-frames-blend": grid(BLEND),
    "100-frames-plain-moving": grid(MOVING.replace("'", "&#39;") + PLAIN),
    "100-frames-blend-moving": grid(MOVING.replace("'", "&#39;") + BLEND),
    "no-frames-blend": text(BLEND),
}


def run(variant: str, name: str, url: str, picture: bool) -> str:
    env = dict(os.environ, PROBE_URL=url)
    if picture:
        env["PROBE_PICTURE"] = os.path.join(OUT, "%s-%s.png" % (name, variant))
    try:
        done = subprocess.run(
            [os.path.join(OUT, "probe-" + variant), "probe", "--exact", "--nocapture"],
            env=env,
            capture_output=True,
            text=True,
            timeout=240,
            errors="replace",
        )
    except subprocess.TimeoutExpired:
        return "TIMEOUT"
    result = re.search(r"RESULT .*", done.stdout)
    groups = set(re.findall(r"NEWGROUP (PipelineId\([^)]*\))", done.stderr))
    if not result:
        return "FAILED exit=%d %s" % (done.returncode, done.stderr.strip()[-200:].replace("\n", " "))
    return "%s groups=%d" % (result.group(0), len(groups))


def main() -> None:
    rounds = int(sys.argv[1])
    pages = []
    for name, page in MADE.items():
        path = os.path.join(PAGES, name + ".html")
        with open(path, "w") as file:
            file.write(page)
        pages.append((name, "file://" + path))
    with open(sys.argv[2]) as file:
        pages += [tuple(line.split()) for line in file if line.strip() and not line.startswith("#")]
    if len(sys.argv) > 3:
        pages = [page for page in pages if page[0] in sys.argv[3].split(",")]
    # A job in several parts gives each part its share of the pages.
    pages = pages[int(os.environ.get("JOB_PART", "1")) - 1 :: int(os.environ.get("JOB_PARTS", "1"))]
    for number in range(rounds):
        for name, url in pages:
            # Who goes first changes with each round.
            for variant in ("before", "after") if number % 2 == 0 else ("after", "before"):
                print(name, variant, number, run(variant, name, url, number == 0), flush=True)


main()
