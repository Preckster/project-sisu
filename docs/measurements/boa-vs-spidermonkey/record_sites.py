#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Step 1 of docs/measurements/boa-vs-spidermonkey.md: what the target sites ask of the engine.

Usage: record_sites.py OUT_DIR SITES_CSV FIRST LAST [--jobs N] [--settle SECONDS]

For every site of `docs/measurements/compatibility-target-sites.csv` whose `position` is from FIRST to LAST it
starts `preck-headless webdriver` (a new engine with an empty, throw-away profile), loads
`https://<site>/`, waits SETTLE seconds after the load event, and asks the page for its `script`
elements. Then it fetches the external scripts with a plain HTTP client: no login, no cookies, the
engine's own user agent, the page as the referrer.

Writes, below OUT_DIR, which stays on the machine that ran it and is never committed (it holds the
pages' scripts):

    scripts/<position>/<NNN>.js     the text of each classic script, in document order
    scripts/<position>/meta.tsv     one line per script element: index, kind, party, bytes, status, async, defer
    record-<FIRST>-<LAST>.jsonl     one line per site: position, site, whether the load worked,
                                    the engine's user agent, seconds, number of script elements

`collect.py` turns scripts/*/meta.tsv into the tables that are committed: sizes and counts, no
addresses and no text.

Run it from the root of a checkout, with preck-headless and servoshell built (the environment
variables PRECK_HEADLESS and SERVOSHELL name them; the defaults are target/debug/...). The
engine here is the build the team uses every day, SpiderMonkey underneath; its own speed is not
what this step measures, so a debug build will do.
"""

import concurrent.futures
import csv
import gzip
import json
import os
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import zlib
from typing import Any

LOAD_TIMEOUT = 60  # seconds the page load may take
FETCH_TIMEOUT = 20  # seconds for one external script
MAX_SCRIPT_BYTES = 8 * 1024 * 1024
JS_TYPES = {"", "text/javascript", "application/javascript", "application/x-javascript", "text/ecmascript",
            "application/ecmascript", "text/jscript", "text/livescript"}  # fmt: skip

SNAPSHOT = """
return {
  agent: navigator.userAgent,
  scripts: Array.prototype.map.call(document.scripts, function (s) {
    return { src: s.src || "", type: (s.getAttribute("type") || "").toLowerCase().trim(),
             text: s.src ? "" : (s.text || ""), async: !!s.async, defer: !!s.defer,
             nomodule: s.hasAttribute("nomodule") };
  })
};
"""


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


class Driver:
    """The few WebDriver calls this step needs, over the standard library's HTTP client."""

    def __init__(self, base: str) -> None:
        self.base = base
        self.session = ""

    def call(self, method: str, path: str, body: dict | None = None, timeout: float = 90) -> Any:
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(
            self.base + path, data=data, method=method, headers={"Content-Type": "application/json"}
        )
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return json.loads(response.read() or b"{}").get("value")

    def open(self) -> None:
        value = self.call("POST", "/session", {"capabilities": {"alwaysMatch": {}}})
        self.session = value["sessionId"]
        self.call("POST", f"/session/{self.session}/timeouts", {"pageLoad": LOAD_TIMEOUT * 1000, "script": 30000})

    def navigate(self, url: str) -> None:
        self.call("POST", f"/session/{self.session}/url", {"url": url}, timeout=LOAD_TIMEOUT + 30)

    def execute(self, script: str) -> Any:
        return self.call("POST", f"/session/{self.session}/execute/sync", {"script": script, "args": []})

    def close(self) -> None:
        try:
            self.call("DELETE", f"/session/{self.session}", timeout=15)
            self.call("DELETE", f"/session/{self.session}/servo/shutdown", timeout=15)
        except Exception:  # noqa: BLE001 - the engine may be gone already; it is killed next
            pass


def snapshot(site: str, settle: float, headless: str, servoshell: str) -> tuple[dict, float]:
    """Loads the site in a new engine and gives its script elements and the seconds the load took."""
    port = free_port()
    env = dict(os.environ, PRECK_SERVOSHELL=servoshell)
    process = subprocess.Popen(
        [headless, "webdriver", "--port", str(port), "--window-size", "1280x800"],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
    )
    try:
        deadline = time.time() + 60
        while process.stdout is not None and time.time() < deadline:
            line = process.stdout.readline()
            if "ready" in line or not line:
                break
        driver = Driver(f"http://127.0.0.1:{port}")
        driver.open()
        started = time.time()
        driver.navigate(f"https://{site}/")
        seconds = time.time() - started
        time.sleep(settle)
        value = driver.execute(SNAPSHOT)
        driver.close()
        return value, seconds
    finally:
        process.kill()
        process.wait()


def registrable(host: str) -> str:
    """The last two labels of a host name. Approximate: it does not know `co.uk`."""
    return ".".join(host.lower().rstrip(".").split(".")[-2:])


def fetch(url: str, agent: str, referer: str) -> tuple[bytes | None, str]:
    """The text of one external script, or None and the reason it could not be had."""
    request = urllib.request.Request(
        url,
        headers={"User-Agent": agent, "Referer": referer, "Accept": "*/*", "Accept-Encoding": "gzip, deflate"},
    )
    try:
        with urllib.request.urlopen(request, timeout=FETCH_TIMEOUT) as response:
            body = response.read(MAX_SCRIPT_BYTES + 1)
            encoding = response.headers.get("Content-Encoding", "")
    except urllib.error.HTTPError as error:
        return None, f"http-{error.code}"
    except Exception as error:  # noqa: BLE001 - every failure is a status in the table
        return None, "failed-" + type(error).__name__.lower()
    try:
        if encoding == "gzip":
            body = gzip.decompress(body)
        elif encoding == "deflate":
            body = zlib.decompress(body)
    except Exception:  # noqa: BLE001
        return None, "failed-decode"
    if len(body) > MAX_SCRIPT_BYTES:
        return None, "too-big"
    return body, "ok"


def record_site(out: str, position: str, site: str, settle: float, headless: str, servoshell: str) -> dict:
    row: dict = {"position": position, "site": site, "loaded": False, "scripts": 0, "seconds": 0.0, "error": ""}
    try:
        page, seconds = snapshot(site, settle, headless, servoshell)
    except Exception as error:  # noqa: BLE001 - recorded as the site's result
        row["error"] = (type(error).__name__ + ": " + str(error))[:200]
        return row
    row["loaded"], row["seconds"] = True, round(seconds, 1)
    row["agent"] = page["agent"]
    scripts = page["scripts"]
    row["scripts"] = len(scripts)
    folder = f"{out}/scripts/{position}"
    os.makedirs(folder, exist_ok=True)
    mine = registrable(site)
    referer = f"https://{site}/"
    meta = []

    def one(item: tuple[int, dict]) -> str:
        index, script = item
        kind = "external" if script["src"] else "inline"
        parts = urllib.parse.urlsplit(script["src"])
        party = "first" if kind == "inline" or registrable(parts.hostname or "") == mine else "third"
        status = "ok"
        body: bytes | None = None
        if script["type"] == "module":
            status = "module"
        elif script["type"] not in JS_TYPES:
            status = "not-javascript"
        elif script["nomodule"]:
            status = "nomodule"
        elif kind == "inline":
            body = script["text"].encode()
        elif parts.scheme not in ("http", "https"):
            status = f"not-fetched-{parts.scheme or 'none'}"
        else:
            body, status = fetch(script["src"], page["agent"], referer)
        size = 0
        if body is not None:
            size = len(body)
            with open(f"{folder}/{index:03}.js", "wb") as handle:
                handle.write(body)
        return "\t".join(
            [f"{index:03}", kind, party, str(size), status, str(int(script["async"])), str(int(script["defer"]))]
        )

    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        meta = list(pool.map(one, enumerate(scripts)))
    with open(f"{folder}/meta.tsv", "w", encoding="utf-8") as handle:
        handle.write("index\tkind\tparty\tbytes\tstatus\tasync\tdefer\n")
        handle.write("\n".join(meta) + ("\n" if meta else ""))
    return row


def main() -> None:
    args = sys.argv[1:]
    jobs, settle = 3, 3.0
    for flag in ("--jobs", "--settle"):
        if flag in args:
            index = args.index(flag)
            value = args[index + 1]
            del args[index : index + 2]
            if flag == "--jobs":
                jobs = int(value)
            else:
                settle = float(value)
    if len(args) != 4:
        sys.exit(__doc__)
    out, sites_csv, first, last = os.path.abspath(args[0]), args[1], int(args[2]), int(args[3])
    headless = os.path.abspath(os.environ.get("PRECK_HEADLESS", "target/debug/preck-headless"))
    servoshell = os.path.abspath(os.environ.get("SERVOSHELL", "target/debug/servoshell"))
    os.makedirs(out, exist_ok=True)
    with open(sites_csv, newline="", encoding="utf-8") as handle:
        sites = [
            (row["position"].zfill(3), row["site"])
            for row in csv.DictReader(handle)
            if first <= int(row["position"]) <= last
        ]
    started = time.time()
    with open(f"{out}/record-{first:03}-{last:03}.jsonl", "a", encoding="utf-8") as results:
        with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
            futures = [
                pool.submit(record_site, out, position, site, settle, headless, servoshell) for position, site in sites
            ]
            for future in futures:
                row = future.result()
                results.write(json.dumps(row) + "\n")
                results.flush()
                print(row["position"], row["site"], "loaded" if row["loaded"] else "FAILED " + row["error"],
                      row["scripts"], "scripts", flush=True)  # fmt: skip
    print(f"{len(sites)} sites, {jobs} jobs: {time.time() - started:.0f} s")


if __name__ == "__main__":
    main()
