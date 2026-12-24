#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Visits one target site again and again, in the three modes in turn (issue #942, Linux only).

Usage: hang.py OUT_DIR POSITION ROUNDS

In the first measurements site 22 did not finish loading in two of two visits with the lockdown on
Linux, and on Windows in some visits of every mode, one process included. This counts how often that
happens, and for the first three hangs of each mode it writes down what every thread of every process
is doing (`gdb`, through `sudo`), and what the engine printed, with the addresses taken out.
"""

import json
import re
import subprocess
import sys
import time
from pathlib import Path

import measure  # type: ignore[import-not-found]

LOAD_MS = 30000


def stacks(browser: measure.Browser, path: Path) -> None:
    with open(path, "w", encoding="utf-8") as out:
        for pid in measure.linux_children(browser.process.pid):
            out.write(f"\n===== process {pid}, {'the first' if pid == browser.process.pid else 'content'}\n")
            out.flush()
            command = ["sudo", "-n", "timeout", "60", "gdb", "-p", str(pid), "-batch", "-nx"]
            command += ["-ex", "set print frame-arguments none", "-ex", "thread apply all bt 30"]
            subprocess.run(command, stdout=out, stderr=subprocess.DEVNULL, check=False)


def printed(browser: measure.Browser) -> str:
    text = Path(browser.profile, "log.txt").read_text(encoding="utf-8", errors="replace")
    text = re.sub(r"\b(https?|wss?|blob|data|file):[^\s\"')]+", "<address>", text)
    return re.sub(r"\b[\w-]+(\.[\w-]+)*\.(com|net|org|io|tv|co|ai|dev|eu|uk|de)\b", "<name>", text)


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    out, position, rounds = Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
    url = measure.target_sites()[position]
    hangs = {"one": 0}
    visits = {"one": 0}
    with open(out / "hang.jsonl", "w", encoding="utf-8") as results:
        for number in range(rounds):
            for mode in hangs:
                line: dict = {"mode": mode, "visit": number}
                browser = measure.Browser(mode)
                try:
                    browser.connect()
                    browser.call("POST", "/timeouts", {"pageLoad": LOAD_MS, "script": 10000})
                    began = time.perf_counter()
                    try:
                        browser.go(url)
                    except (OSError, RuntimeError) as error:
                        line["load"] = str(error)[:80]
                    line["seconds"] = round(time.perf_counter() - began, 1)
                    # The first measurement asked the page something 8 seconds later; that failed too.
                    time.sleep(8 if "load" not in line else 0)
                    try:
                        line["elements"] = browser.script("return document.querySelectorAll('*').length;")
                    except (OSError, RuntimeError) as error:
                        line["script"] = str(error)[:80]
                    line["processes"] = len(measure.linux_children(browser.process.pid))
                    visits[mode] += 1
                    asked = re.findall(r"probe1268 (\d+) ([\d.]+)", printed(browser))
                    line["asked"] = asked[-1] if asked else None
                    if "load" in line or "script" in line:
                        hangs[mode] += 1
                        if hangs[mode] <= 3:
                            stacks(browser, out / f"{mode}-{number}-stacks.txt")
                            (out / f"{mode}-{number}-log.txt").write_text(printed(browser), encoding="utf-8")
                except Exception as error:  # noqa: BLE001 - written down, and the next visit goes on
                    line["failed"] = f"{type(error).__name__}: {error}"[:200]
                finally:
                    browser.stop()
                print(json.dumps(line), flush=True)
                results.write(json.dumps(line) + "\n")
                results.flush()
    for mode, number in hangs.items():
        print(f"hang: {mode}: {number} of {visits[mode]} visits hung", flush=True)


if __name__ == "__main__":
    main()
