#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""The memory of the engine on Windows with pages of text (issue #1082).

    python memory.py --servoshell target\\debug\\servoshell.exe --out DIR --label NAME

Each case starts servoshell anew (one process, headless), opens the page in 1 or 10 tabs over
WebDriver, waits, and reads the process's counters. Each case is run three times; the middle
value of each counter is kept. Writes DIR/NAME.json and one screenshot for each page.
"""

import argparse
import base64
import ctypes
import json
import os
import socket
import statistics
import subprocess
import tempfile
import time
import urllib.request
from ctypes import wintypes
from typing import Any

LATIN = """<p>The quick brown fox jumps over the lazy dog. 0123456789</p>
<p><b>Bold</b>, <i>italic</i>, <b><i>both</i></b>.</p>
<p style="font-family: serif">A paragraph in a serif font. <b>Bold.</b></p>
<p style="font-family: monospace">let monospace = "code";</p>"""

CJK = """<p lang="zh-CN">简体中文：天地玄黄，宇宙洪荒。日月盈昃，辰宿列张。<b>粗体</b></p>
<p lang="zh-TW">繁體中文：寒來暑往，秋收冬藏。閏餘成歲，律呂調陽。<b>粗體</b></p>
<p lang="ja">日本語：いろはにほへと ちりぬるを カタカナ 漢字。<b>太字</b></p>
<p lang="ko">한국어: 다람쥐 헌 쳇바퀴에 타고파. <b>굵게</b></p>"""

EMOJI = "<p>😀 😂 🥰 👍 🎉 🌍 🚀 🐘 🍕 ⚽ 🎸 📚 ❤️ 👨‍👩‍👧 🇸🇪</p>"

PAGES = {
    "latin": LATIN,
    "cjk": LATIN + CJK,
    "emoji": LATIN + EMOJI,
    "mixed": LATIN + CJK + EMOJI,
}


class Counters(ctypes.Structure):
    """PROCESS_MEMORY_COUNTERS_EX."""

    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
        (name, ctypes.c_size_t)
        for name in (
            "PeakWorkingSetSize",
            "WorkingSetSize",
            "QuotaPeakPagedPoolUsage",
            "QuotaPagedPoolUsage",
            "QuotaPeakNonPagedPoolUsage",
            "QuotaNonPagedPoolUsage",
            "PagefileUsage",
            "PeakPagefileUsage",
            "PrivateUsage",
        )
    ]


def memory(process: subprocess.Popen) -> dict[str, float]:
    """The counters of a `subprocess.Popen` process, in MB."""
    counters = Counters()
    counters.cb = ctypes.sizeof(counters)
    get = ctypes.windll.psapi.GetProcessMemoryInfo
    get.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
    if not get(int(process._handle), ctypes.byref(counters), counters.cb):
        raise ctypes.WinError()
    query = f"(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter 'IDProcess={process.pid}').WorkingSetPrivate"
    private_set = subprocess.check_output(["powershell", "-NoProfile", "-Command", query])
    return {
        "private_bytes": counters.PrivateUsage / 2**20,
        "working_set": counters.WorkingSetSize / 2**20,
        "private_working_set": int(private_set) / 2**20,
    }


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def call(port: int, method: str, path: str, body: dict | None = None) -> Any:
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}{path}",
        data=None if body is None else json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
        method=method,
    )
    with urllib.request.urlopen(request, timeout=180) as response:
        return json.load(response)["value"]


def run(servoshell: str, url: str, tabs: int, work: str, screenshot: str | None = None) -> dict[str, float]:
    port = free_port()
    config = tempfile.mkdtemp(dir=work)
    log = open(os.path.join(config, "log.txt"), "w")
    process = subprocess.Popen(
        [servoshell, "--headless", f"--webdriver={port}", "--window-size", "1024x740"]
        + ["--config-dir", config, "--temporary-storage", "about:blank"],
        stdout=log,
        stderr=log,
    )
    try:
        for _ in range(600):
            try:
                call(port, "GET", "/status")
                break
            except OSError:
                time.sleep(0.2)
        session = "/session/" + call(port, "POST", "/session", {"capabilities": {}})["sessionId"]
        for tab in range(tabs):
            if tab:
                handle = call(port, "POST", session + "/window/new", {"type": "tab"})["handle"]
                call(port, "POST", session + "/window", {"handle": handle})
            call(port, "POST", session + "/url", {"url": url})
            # A tab that has drawn a picture has made its fonts.
            picture = call(port, "GET", session + "/screenshot")
        handles = call(port, "GET", session + "/window/handles")
        assert len(handles) == tabs, f"{len(handles)} tabs, not {tabs}"
        time.sleep(10)
        counted = memory(process)
        if screenshot:
            with open(screenshot, "wb") as out:
                out.write(base64.b64decode(picture))
        return counted
    finally:
        process.kill()
        process.wait()
        log.close()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--servoshell", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--label", required=True)
    args = parser.parse_args()
    os.makedirs(args.out, exist_ok=True)
    work = tempfile.mkdtemp()

    results = {}
    for name, body in PAGES.items():
        path = os.path.join(work, name + ".html")
        with open(path, "w", encoding="utf-8") as page:
            page.write(f'<!DOCTYPE html><meta charset="utf-8"><title>{name}</title>{body}')
        url = "file:///" + path.replace("\\", "/")
        for tabs in (1, 10):
            shot = os.path.join(args.out, f"{args.label}-{name}.png") if tabs == 1 else None
            runs = [run(args.servoshell, url, tabs, work, shot) for _ in range(3)]
            case = f"{name}, {tabs} tab" + ("s" if tabs > 1 else "")
            results[case] = {key: round(statistics.median(r[key] for r in runs), 1) for key in runs[0]}
            results[case]["private_bytes_runs"] = [round(r["private_bytes"], 1) for r in runs]
            print(args.label, case, results[case], flush=True)

    with open(os.path.join(args.out, args.label + ".json"), "w") as out:
        json.dump(results, out, indent=2)


if __name__ == "__main__":
    main()
