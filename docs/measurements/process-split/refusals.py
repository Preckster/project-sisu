#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Looks whether the broker refuses honest pages something, with the split (issue #942, Linux and Windows).

Usage: refusals.py OUT_DIR ROUNDS POSITION...

First two pages of this script, in one process and with the split. In both a frame at about:blank changes
its history entry; in `opened` the page above has written the frame with document.open() before, which gives
the frame the address of that page (HTML standard, document open steps, 12), and in `fragment` it has not.
Then ROUNDS visits to each target site at POSITION, with the split. Every refusal is written down with the
name of its message, and each host as a number, or as `site` if it belongs to the visited site.
"""

import json
import re
import sys
import time
from pathlib import Path

import measure  # type: ignore[import-not-found]

SCRIPTS = {
    "opened": (
        "const inner = frame.contentDocument; inner.open();"
        'inner.write(\'<p>written<script>history.replaceState(1, "", location.href);'
        "parent.done(location.href, history.state);<\\/script>'); inner.close();"
    ),
    "fragment": (
        "const inner = frame.contentWindow; inner.history.replaceState(1, '', '#part');"
        "done(inner.location.href, inner.history.state);"
    ),
}


class HistoryPages(measure.Pages):
    def page(self, query: dict[str, str]) -> str:
        return (
            "<!doctype html><meta charset=utf-8><title>history</title><iframe id=frame></iframe><script>"
            "function done(address, state) { document.title = JSON.stringify([address, state]); }"
            "addEventListener('load', () => { const frame = document.getElementById('frame');"
            f"{SCRIPTS[query['case']]} fetch('/shown?id={query['id']}'); }});</script>"
        )


def refusals(browser: measure.Browser, site: str = "") -> list[str]:
    hosts: dict[str, str] = {}

    def name(match: re.Match) -> str:
        host = match.group(2)
        if site and (host == site or host.endswith("." + site)):
            return f"{match.group(1)}<site>"
        return match.group(1) + hosts.setdefault(host, f"<host {len(hosts) + 1}>")

    found = []
    text = Path(browser.profile, "log.txt").read_text(encoding="utf-8", errors="replace")
    for line in text.splitlines():
        if "preck-broker:" in line and "refused" in line:
            line = line[line.index("preck-broker:") :]
            # An address keeps its scheme, its host as a number, and nothing behind that; then the sites
            # that the process holds, which are bare names in quotation marks.
            line = re.sub(r"\b([a-z][a-z0-9+.-]*://)([^\s/:?#\"',)\]]+)[^\s\"',)\]]*", name, line)
            line = re.sub(r"(\")([\w-]+(?:\.[\w-]+)+)(?=\")", name, line)
            line = re.sub(r"\b(data|javascript):[^\s]+", r"\1:...", line)
            found.append(line[:400])
    return found


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    out, rounds = Path(sys.argv[1]), int(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    sites = measure.target_sites()
    pages = HistoryPages(1)
    failures = 0
    with open(out / "refusals.jsonl", "w", encoding="utf-8") as results:

        def add(**line: object) -> None:
            print(json.dumps(line), flush=True)
            results.write(json.dumps(line) + "\n")
            results.flush()

        for case in SCRIPTS:
            for mode in ("one", "split"):
                browser = measure.Browser(mode)
                try:
                    browser.connect()
                    name = measure.fresh("r")
                    browser.go(pages.address(1, name, case=case))
                    pages.wait(name)
                    time.sleep(1)
                    title = browser.script("return document.title;")
                    add(case=case, mode=mode, page=title, refused=refusals(browser, "127.0.0.1"))
                except Exception as error:  # noqa: BLE001 - written down, and the next one goes on
                    failures += 1
                    add(case=case, mode=mode, failed=f"{type(error).__name__}: {error}"[:200])
                finally:
                    browser.stop()
        for number in range(rounds):
            for position in map(int, sys.argv[3:]):
                browser = measure.Browser("split")
                site = sites[position].removeprefix("https://").rstrip("/")
                line: dict = {"site": position, "visit": number}
                try:
                    browser.connect()
                    try:
                        browser.go(sites[position])
                    except (OSError, RuntimeError) as error:
                        line["load"] = str(error)[:80]
                    time.sleep(10)
                    line["refused"] = refusals(browser, site)
                except Exception as error:  # noqa: BLE001 - written down, and the next visit goes on
                    line["failed"] = f"{type(error).__name__}: {error}"[:200]
                finally:
                    browser.stop()
                add(**line)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
