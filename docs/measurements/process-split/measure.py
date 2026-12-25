#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Measures servoshell in one process, in several, and in several with the lockdown (issue #942).

Usage: measure.py OUT_DIR PART... [--rounds N] [--modes one,split,lockdown] [--sites POSITION,...]

PRECK_SERVOSHELL names the program (default target/release/servoshell). The parts are:

    memory   small pages of a server of this script: 1, 5, 10 and 20 tabs, each on a site of its own;
             the same with every tab on one site; a page with frames of ten sites; one tab that goes
             through ten sites, with three limits on the pages that the history keeps alive
    tabs     1, 5, 10 and 20 tabs on target sites
    time     from the start of the program to the first page, for a new tab, and for a link to
             another site and to the same site
    input    turning the wheel and typing on three heavy sites
    sites    the target sites, or those of --sites, one visit in each mode for each round

The modes take turns inside each round, so that a slow moment of the machine meets all of them. The
server listens on 127.0.0.1 to 127.0.0.21, which are 21 sites to the browser (Linux and Windows only).

Memory. Linux: the proportional set size of every process (`Pss` in `smaps_rollup`): a page that N
processes share counts 1/N in each, so that the sum counts it once. Windows: the working set, page by
page (`QueryWorkingSet`), with 1/N for a shared page; the system counts to 7 only, so a page that N
processes share counts N/7 times when N is more than 7, and the sum is too high (`tables.py --windows`
prints a lower bound). `private` leaves shared pages out on both.

Each part writes OUT_DIR/<part>.jsonl, one line for each measurement, and nothing of a page but
numbers. Addresses in the lines that the engine prints are replaced.
"""

import csv
import ctypes
import http.client
import http.server
import importlib.util
import json
import os
import platform
import re
import shutil
import socketserver
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any
from urllib.parse import parse_qs, urlparse

WINDOWS = platform.system() == "Windows"
HERE = Path(__file__).resolve().parent
SITES_CSV = HERE.parent / "compatibility-target-sites.csv"
PROGRAM = "target/release/servoshell" + (".exe" if WINDOWS else "")
SHELL = os.path.abspath(os.environ.get("PRECK_SERVOSHELL", PROGRAM))
MODES = {"one": [], "split": ["--multiprocess"], "lockdown": ["--multiprocess", "--sandbox"]}
ELEMENT = "element-6066-11e4-a52e-4f735466cecf"

# The forty sites of docs/measurements/site-looks.md, without its four adult sites.
NOT_VISITED = {3, 4, 8, 9, 11, 19, 20, 30, 39}
VISITED = [position for position in range(1, 46) if position not in NOT_VISITED]
# Those that the part `sites` visits; --sites names others.
visited = VISITED
# Twenty that open and can be read there.
TAB_SITES = [7, 1, 5, 10, 12, 15, 16, 17, 18, 22, 23, 27, 28, 32, 33, 34, 36, 38, 41, 43]
HEAVY = {
    "7": "https://en.wikipedia.org/wiki/World_War_II",
    "17": "https://www.yahoo.co.jp/",
    "45": "https://github.com/rust-lang/rust",
}


def load_look() -> Any:
    """The scripts of docs/measurements/site-looks/look.py that find a search field and a consent button."""
    spec = importlib.util.spec_from_file_location("look", HERE.parent / "site-looks" / "look.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# ----- the server: small pages that say when they are shown -----


class Pages:
    def __init__(self, sites: int) -> None:
        self.seen: dict[str, float] = {}
        self.changed = threading.Condition()
        pages = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, format: str, *args: Any) -> None:
                pass

            def do_GET(self) -> None:
                now = time.perf_counter()
                address = urlparse(self.path)
                query = {name: values[0] for name, values in parse_qs(address.query).items()}
                body = b""
                if address.path == "/shown":
                    with pages.changed:
                        pages.seen.setdefault(query["id"], now)
                        pages.changed.notify_all()
                elif address.path == "/page":
                    body = pages.page(query).encode()
                self.send_response(200 if address.path in ("/shown", "/page") else 404)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(body)

        class Server(http.server.ThreadingHTTPServer):
            daemon_threads = True
            request_queue_size = 64

            def server_bind(self) -> None:
                # Without the question for the host's name, which can take seconds for each address on Windows.
                socketserver.TCPServer.server_bind(self)
                self.server_name, self.server_port = str(self.server_address[0]), int(self.server_address[1])

        first = Server(("127.0.0.1", 0), Handler)
        self.port = first.server_port
        servers = [first] + [Server((f"127.0.0.{n}", self.port), Handler) for n in range(2, sites + 1)]
        for server in servers:
            threading.Thread(target=server.serve_forever, daemon=True).start()

    def address(self, site: int, name: str, **query: str) -> str:
        more = "".join(f"&{key}={value}" for key, value in query.items())
        return f"http://127.0.0.{site}:{self.port}/page?id={name}{more}"

    def page(self, query: dict[str, str]) -> str:
        """A text of two hundred paragraphs, a script that holds a little data, links and frames."""
        name = query["id"]
        frames = "".join(
            f'<iframe src="{self.address(n + 2, f"{name}-f{n}")}" width="300" height="100"></iframe>'
            for n in range(int(query.get("frames", "0")))
        )
        link = f'<a id="go" href="{self.address(int(query["to"]), name + "-to")}">go</a>' if "to" in query else ""
        text = "".join(f"<p>Paragraph {n} of a page that is neither empty nor heavy.</p>" for n in range(200))
        return (
            f"<!doctype html><meta charset=utf-8><title>{name}</title>{link}{frames}{text}<script>"
            "window.data = Array.from({length: 20000}, (_, i) => ({i, text: 'item ' + i}));"
            "addEventListener('load', () => requestAnimationFrame(() => requestAnimationFrame(() =>"
            f" fetch('/shown?id={name}'))));</script>"
        )

    def wait(self, name: str, seconds: float = 60) -> float:
        """The moment at which the page called `name` had been drawn."""
        deadline = time.perf_counter() + seconds
        with self.changed:
            while name not in self.seen:
                left = deadline - time.perf_counter()
                if left <= 0:
                    raise TimeoutError(f"{name} was not shown within {seconds:.0f} s")
                self.changed.wait(left)
            return self.seen[name]


# ----- the processes and their memory -----


def linux_children(root: int) -> list[int]:
    children: dict[int, list[int]] = {}
    for name in os.listdir("/proc"):
        if name.isdigit():
            try:
                fields = Path(f"/proc/{name}/stat").read_text().rpartition(")")[2].split()
            except OSError:
                continue
            if fields[0] not in "ZX":
                children.setdefault(int(fields[1]), []).append(int(name))
    return below(root, children)


def below(root: int, children: dict[int, list[int]]) -> list[int]:
    found = [root]
    for pid in found:
        found += [child for child in children.get(pid, []) if child not in found]
    return found


def linux_memory(pid: int) -> tuple[float, float]:
    path = f"/proc/{pid}/smaps_rollup"
    try:
        text = Path(path).read_text()
    except PermissionError:
        # A process under the lockdown may be closed to its own user.
        text = subprocess.run(["sudo", "-n", "cat", path], capture_output=True, text=True, check=True).stdout
    kib = {line.split(":")[0]: int(line.split()[1]) for line in text.splitlines()[1:] if line.endswith("kB")}
    return kib["Pss"] / 1024, (kib["Private_Clean"] + kib["Private_Dirty"]) / 1024


def windows_children(root: int) -> list[int]:
    from ctypes import wintypes

    class Entry(ctypes.Structure):
        _fields_ = [
            ("size", wintypes.DWORD),
            ("usage", wintypes.DWORD),
            ("pid", wintypes.DWORD),
            ("heap", ctypes.c_size_t),
            ("module", wintypes.DWORD),
            ("threads", wintypes.DWORD),
            ("parent", wintypes.DWORD),
            ("priority", wintypes.LONG),
            ("flags", wintypes.DWORD),
            ("name", ctypes.c_char * 260),
        ]

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)  # type: ignore[attr-defined]
    kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    kernel.Process32First.argtypes = kernel.Process32Next.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    snapshot = kernel.CreateToolhelp32Snapshot(2, 0)
    entry = Entry(size=ctypes.sizeof(Entry))
    children: dict[int, list[int]] = {}
    more = kernel.Process32First(snapshot, ctypes.byref(entry))
    while more:
        # A console host is Windows' own and not a part of the browser.
        if entry.name.lower() != b"conhost.exe":
            children.setdefault(entry.parent, []).append(entry.pid)
        more = kernel.Process32Next(snapshot, ctypes.byref(entry))
    kernel.CloseHandle(snapshot)
    return below(root, children)


def windows_memory(pid: int) -> tuple[float, float]:
    from ctypes import wintypes

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)  # type: ignore[attr-defined]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.K32QueryWorkingSet.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    # PROCESS_QUERY_INFORMATION and PROCESS_VM_READ.
    handle = kernel.OpenProcess(0x410, False, pid)
    if not handle:
        raise OSError(f"OpenProcess: error {ctypes.get_last_error()}")  # type: ignore[attr-defined]
    try:
        room = 1 << 18
        for _ in range(6):
            pages = (ctypes.c_uint64 * (room + 1))()
            if kernel.K32QueryWorkingSet(handle, pages, ctypes.sizeof(pages)):
                break
            room = max(room * 2, int(pages[0]) + 4096)
        else:
            raise OSError(f"QueryWorkingSet: error {ctypes.get_last_error()}")  # type: ignore[attr-defined]
    finally:
        kernel.CloseHandle(handle)
    # Bits 5 to 7: how many processes share the page (at most 7); bit 8: it can be shared.
    counts = [0] * 16
    for index in range(1, int(pages[0]) + 1):
        counts[(pages[index] >> 5) & 15] += 1
    private = sum(counts[:8])
    shared = sum(number / max(1, sharing) for sharing, number in enumerate(counts[8:]))
    return (private + shared) / 256, private / 256


def memory(pid: int) -> dict[str, Any]:
    """The browser's memory in MiB, over all its processes."""
    parts = []
    for process in windows_children(pid) if WINDOWS else linux_children(pid):
        try:
            whole, private = windows_memory(process) if WINDOWS else linux_memory(process)
        except (OSError, KeyError, subprocess.CalledProcessError) as error:
            # A process that ended between the list and the question; one that is alive must be read.
            if process in (windows_children(pid) if WINDOWS else linux_children(pid)):
                raise RuntimeError(f"the memory of a live process cannot be read: {error}") from error
            continue
        parts.append((round(whole, 1), round(private, 1)))
    return {
        "processes": len(parts),
        "mib": round(sum(whole for whole, _ in parts), 1),
        "private_mib": round(sum(private for _, private in parts), 1),
        "first_mib": parts[0][0],
        "children_mib": sorted((whole for whole, _ in parts[1:]), reverse=True),
    }


def settled(pid: int, seconds: float = 40) -> dict[str, Any]:
    """The memory once three looks, two seconds apart, differ by less than 2 %."""
    looks = [memory(pid)]
    deadline = time.perf_counter() + seconds
    while time.perf_counter() < deadline:
        time.sleep(2)
        looks.append(memory(pid))
        last = [look["mib"] for look in looks[-3:]]
        if len(last) == 3 and max(last) - min(last) < 0.02 * max(last):
            return looks[-1]
    return dict(looks[-1], unsteady=True)


def free_mib() -> float:
    if not WINDOWS:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) / 1024
        return 0.0

    class Status(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint32), ("load", ctypes.c_uint32)] + [
            (name, ctypes.c_uint64)
            for name in ("total", "free", "file", "file_free", "virtual", "virtual_free", "more")
        ]

    status = Status(size=ctypes.sizeof(Status))
    ctypes.WinDLL("kernel32").GlobalMemoryStatusEx(ctypes.byref(status))  # type: ignore[attr-defined]
    return status.free / 1024 / 1024


# ----- the browser -----


def free_port() -> int:
    import socket

    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


class Browser:
    def __init__(self, mode: str, url: str = "about:blank", prefs: tuple[str, ...] = ()) -> None:
        self.profile = tempfile.mkdtemp(prefix="measure-")
        self.port = free_port()
        self.session = ""
        command = [SHELL, "--headless", f"--webdriver={self.port}", "--window-size", "1280x800"]
        command += ["--temporary-storage", "--config-dir", self.profile, *MODES[mode]]
        for pref in prefs:
            command += ["--pref", pref]
        self.log = open(os.path.join(self.profile, "log.txt"), "wb")
        environment = dict(os.environ, RUST_LOG="error,preck_broker=warn,preck_process=warn")
        self.started = time.perf_counter()
        self.process = subprocess.Popen(
            [*command, url],
            stdin=subprocess.DEVNULL,
            stdout=self.log,
            stderr=subprocess.STDOUT,
            env=environment,
        )

    def request(self, method: str, path: str, body: Any = None, timeout: float = 90) -> Any:
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=timeout)
        try:
            data = None if body is None else json.dumps(body)
            connection.request(method, path, body=data, headers={"Content-Type": "application/json"})
            response = connection.getresponse()
            value = json.loads(response.read().decode("utf-8")).get("value")
        finally:
            connection.close()
        if response.status != 200:
            raise RuntimeError(f"HTTP {response.status}: {value.get('error') if isinstance(value, dict) else '?'}")
        return value

    def connect(self) -> "Browser":
        deadline = time.perf_counter() + 60
        while True:
            try:
                self.request("GET", "/status", timeout=5)
                break
            except (OSError, ValueError, http.client.HTTPException):
                if self.process.poll() is not None or time.perf_counter() > deadline:
                    raise RuntimeError(f"no WebDriver server; exit code {self.process.poll()}") from None
                time.sleep(0.05)
        value = self.request("POST", "/session", {"capabilities": {"alwaysMatch": {}}})
        self.session = f"/session/{value['sessionId']}"
        self.call("POST", "/timeouts", {"pageLoad": 60000, "script": 30000})
        return self

    def call(self, method: str, path: str, body: Any = None, timeout: float = 90) -> Any:
        return self.request(method, self.session + path, body, timeout)

    def go(self, url: str) -> None:
        self.call("POST", "/url", {"url": url})

    def script(self, script: str, *args: Any) -> Any:
        return self.call("POST", "/execute/sync", {"script": script, "args": list(args)}, timeout=45)

    def new_tab(self) -> None:
        handle = self.call("POST", "/window/new", {"type": "tab"})["handle"]
        self.call("POST", "/window", {"handle": handle})

    def frame(self, element: dict | None) -> None:
        """What `find` of look.py needs."""
        self.call("POST", "/frame", {"id": element})

    def said(self) -> dict[str, Any]:
        """Panics and refusals that the engine printed, with every address taken out."""
        text = Path(self.profile, "log.txt").read_text(encoding="utf-8", errors="replace")
        kinds: dict[str, int] = {}
        for line in text.splitlines():
            if re.search(r"panicked at|refused|lockdown", line) and "JavaScript" not in line:
                line = re.sub(r"\b[a-z][a-z0-9+.-]*:[^\s\"')]+", "<address>", line, flags=re.IGNORECASE)
                line = re.sub(r"[\w-]+(\.[\w-]+)*\.[a-z]{2,}\b", "<name>", line)
                line = re.sub(r"\d+", "N", line)[:160]
                kinds[line] = kinds.get(line, 0) + 1
        return dict(sorted(kinds.items(), key=lambda item: -item[1])[:8])

    def stop(self) -> None:
        if self.session and self.process.poll() is None:
            for path in ("", "/servo/shutdown"):
                try:
                    self.call("DELETE", path, timeout=10)
                except (OSError, RuntimeError, ValueError, http.client.HTTPException):
                    pass
            try:
                self.process.wait(10)
            except subprocess.TimeoutExpired:
                pass
        # The content processes end with the first one.
        self.process.kill()
        self.process.wait()
        time.sleep(0.5)
        self.log.close()
        shutil.rmtree(self.profile, ignore_errors=True)


# ----- the parts -----


class Results:
    def __init__(self, path: Path, modes: list[str]) -> None:
        self.file = open(path, "w", encoding="utf-8")
        self.modes = modes
        self.turn = 0

    def order(self) -> list[str]:
        """The modes, beginning with another one each time."""
        self.turn += 1
        first = self.turn % len(self.modes)
        return self.modes[first:] + self.modes[:first]

    def add(self, mode: str, what: str, **values: Any) -> None:
        line = json.dumps({"mode": mode, "what": what, **values})
        print(line, flush=True)
        self.file.write(line + "\n")
        self.file.flush()

    def attempt(self, mode: str, what: str, action: Any) -> None:
        """One measurement; one that fails is written down and the next one goes on."""
        try:
            action()
        except Exception as error:  # noqa: BLE001 - the failure is the result
            self.add(mode, what, failed=f"{type(error).__name__}: {error}"[:200])


serial = 0


def fresh(prefix: str) -> str:
    global serial
    serial += 1
    return f"{prefix}{serial}"


def measure_memory(results: Results, pages: Pages, rounds: int) -> None:
    def tabs(mode: str, one_site: bool, what: str) -> None:
        browser = Browser(mode).connect()
        try:
            results.add(mode, what, tabs=0, **settled(browser.process.pid))
            for tab in range(1, 21):
                if tab > 1:
                    browser.new_tab()
                name = fresh("m")
                browser.go(pages.address(1 if one_site else tab, name))
                pages.wait(name)
                if tab in (1, 5, 10, 20):
                    results.add(mode, what, tabs=tab, **settled(browser.process.pid))
        finally:
            browser.stop()

    def frames(mode: str) -> None:
        browser = Browser(mode).connect()
        try:
            name = fresh("m")
            browser.go(pages.address(1, name, frames="10"))
            for frame in range(10):
                pages.wait(f"{name}-f{frame}")
            results.add(mode, "frames of ten sites", **settled(browser.process.pid))
        finally:
            browser.stop()

    def walk(mode: str, kept: int, blank: bool) -> None:
        # `blank`: the tab begins with about:blank, as every tab of the window does.
        what = f"walk, history keeps {kept}, begins with {'about:blank' if blank else 'the first site'}"
        name = fresh("m")
        first = pages.address(1, name)
        browser = Browser(mode, "about:blank" if blank else first, (f"session_history_max_length={kept}",))
        try:
            browser.connect()
            if blank:
                browser.go(first)
            pages.wait(name)
            results.add(mode, what, sites=1, **settled(browser.process.pid))
            for site in range(2, 11):
                name = fresh("m")
                browser.go(pages.address(site, name))
                pages.wait(name)
                if site in (2, 5, 10):
                    results.add(mode, what, sites=site, **settled(browser.process.pid))
        finally:
            browser.stop()

    for _ in range(rounds):
        for mode in results.order():
            results.attempt(mode, "tabs on sites of their own", lambda: tabs(mode, False, "tabs on sites of their own"))
        for mode in results.order():
            results.attempt(mode, "tabs on one site", lambda: tabs(mode, True, "tabs on one site"))
        for mode in results.order():
            results.attempt(mode, "frames of ten sites", lambda: frames(mode))
        for kept, blank in ((20, True), (20, False), (3, True), (0, True)):
            for mode in results.order():
                results.attempt(mode, "walk", lambda: walk(mode, kept, blank))


def target_sites() -> dict[int, str]:
    with open(SITES_CSV, newline="", encoding="utf-8") as handle:
        return {int(row["position"]): f"https://{row['site']}/" for row in csv.DictReader(handle)}


def measure_tabs(results: Results, pages: Pages, rounds: int) -> None:
    sites = target_sites()

    def tabs(mode: str) -> None:
        browser = Browser(mode).connect()
        failed = 0
        try:
            for tab, position in enumerate(TAB_SITES, 1):
                if free_mib() < 1500:
                    results.add(mode, "tabs on target sites", tabs=tab, stopped="less than 1500 MiB free")
                    return
                if tab > 1:
                    browser.new_tab()
                try:
                    browser.go(sites[position])
                except (OSError, RuntimeError):
                    failed += 1
                time.sleep(4)
                if tab in (1, 5, 10, 20):
                    time.sleep(10)
                    results.add(
                        mode, "tabs on target sites", tabs=tab, loads_failed=failed, **settled(browser.process.pid)
                    )
        finally:
            browser.stop()

    for _ in range(rounds):
        for mode in results.order():
            results.attempt(mode, "tabs on target sites", lambda: tabs(mode))


def measure_time(results: Results, pages: Pages, rounds: int) -> None:
    def start(mode: str) -> None:
        name = fresh("t")
        browser = Browser(mode, pages.address(1, name))
        try:
            shown = pages.wait(name)
            results.add(mode, "start to first page", ms=round(1000 * (shown - browser.started), 1))
        finally:
            browser.stop()

    def inside(mode: str) -> None:
        browser = Browser(mode).connect()
        try:
            name = fresh("t")
            browser.go(pages.address(1, name))
            pages.wait(name)
            time.sleep(1)
            for number in range(5):
                name = fresh("t")
                began = time.perf_counter()
                browser.new_tab()
                opened = time.perf_counter()
                browser.go(pages.address(number + 2, name))
                shown = pages.wait(name)
                results.add(
                    mode,
                    "new tab",
                    ms=round(1000 * (shown - began), 1),
                    until_tab_ms=round(1000 * (opened - began), 1),
                )
                time.sleep(0.5)
            for what, site in (("link to another site", 10), ("link to the same site", 9)):
                for _ in range(5):
                    name = fresh("t")
                    # A new tab each time, or the process of the other site is there already.
                    browser.new_tab()
                    browser.go(pages.address(9, name, to=str(site)))
                    pages.wait(name)
                    time.sleep(0.5)
                    # The page itself says when the click came, so the time of the command does not count.
                    began = time.perf_counter()
                    browser.script("setTimeout(() => document.getElementById('go').click(), 0)")
                    shown = pages.wait(name + "-to")
                    results.add(mode, what, ms=round(1000 * (shown - began), 1))
        finally:
            browser.stop()

    # The first start reads the program from the disk; it is not counted.
    for mode in results.modes:
        results.attempt(mode, "warm-up", lambda: start(mode))
    for _ in range(rounds):
        for mode in results.order():
            results.attempt(mode, "start to first page", lambda: start(mode))
        for mode in results.order():
            results.attempt(mode, "new tab and links", lambda: inside(mode))


WATCH = """
window.__frames = []; window.__inputs = [];
(function tick(now) { window.__frames.push(performance.now()); requestAnimationFrame(tick); })();
for (const kind of ['wheel', 'input'])
  addEventListener(kind, () => window.__inputs.push(performance.now()), {capture: true, passive: true});
"""


def spread(values: list[float]) -> dict[str, float]:
    ordered = sorted(values)
    return {
        "median": round(statistics.median(ordered), 1),
        "p90": round(ordered[int(0.9 * (len(ordered) - 1))], 1),
        "max": round(ordered[-1], 1),
    }


def measure_input(results: Results, pages: Pages, rounds: int) -> None:
    look = load_look()

    def act(browser: Browser, kind: str, actions: list[dict]) -> float:
        source = {"type": kind, "id": kind, "actions": actions}
        began = time.perf_counter()
        browser.call("POST", "/actions", {"actions": [source]})
        return 1000 * (time.perf_counter() - began)

    def report(browser: Browser, mode: str, what: str, site: str, took: list[float]) -> None:
        frames, inputs = browser.script("return [window.__frames.splice(0), window.__inputs.splice(0)];")
        gaps = [later - earlier for earlier, later in zip(frames, frames[1:])]
        results.add(
            mode,
            what,
            site=site,
            action_ms=spread(took),
            frame_gap_ms=spread(gaps) if gaps else None,
            frames_per_second=round(1000 * len(gaps) / (frames[-1] - frames[0]), 1) if gaps else None,
            events=len(inputs),
        )

    def use(mode: str, site: str, url: str) -> None:
        browser = Browser(mode).connect()
        try:
            browser.go(url)
            time.sleep(8)
            browser.script(WATCH)
            took = []
            for _ in range(40):
                wheel = {"type": "scroll", "x": 600, "y": 400, "deltaX": 0, "deltaY": 120, "origin": "viewport"}
                took.append(act(browser, "wheel", [dict(wheel, duration=0)]))
            report(browser, mode, "scrolling", site, took)
            browser.script("scrollTo(0, 0);")
            time.sleep(1)
            found = look.find(browser, look.SEARCH)
            if not found:
                results.add(mode, "typing", site=site, failed="no search field")
                return
            browser.script("arguments[0].focus();", found[0])
            browser.script("window.__frames.splice(0); window.__inputs.splice(0);")
            took = []
            for letter in "weather in stockholm tomorrow":
                keys = [{"type": "keyDown", "value": letter}, {"type": "keyUp", "value": letter}]
                took.append(act(browser, "key", keys))
            report(browser, mode, "typing", site, took)
        finally:
            browser.stop()

    for _ in range(rounds):
        for site, url in HEAVY.items():
            for mode in results.order():
                results.attempt(mode, "scrolling and typing", lambda: use(mode, site, url))


LOOKS = """
const all = document.querySelectorAll('*'), body = document.body;
return {
  title: document.title.length, error: document.title === 'Error loading page', ready: document.readyState,
  text: body ? body.innerText.length : 0, elements: all.length, frames: document.querySelectorAll('iframe').length,
  height: document.documentElement.scrollHeight, sheets: document.styleSheets.length,
  images: document.images.length,
  broken: [...document.images].filter(i => i.complete && !i.naturalWidth && i.currentSrc).length
};
"""


def measure_sites(results: Results, pages: Pages, rounds: int) -> None:
    sites = target_sites()

    def visit(mode: str, position: int) -> None:
        browser = Browser(mode).connect()
        values: dict[str, Any] = {}
        # A page that takes memory without end (site 45 did) is ended before it takes the machine's.
        guard = threading.Event()

        def watch() -> None:
            while not guard.wait(1):
                if free_mib() < 1500:
                    values["ended"] = "less than 1500 MiB free"
                    browser.process.kill()
                    return

        threading.Thread(target=watch, daemon=True).start()
        try:
            began = time.perf_counter()
            try:
                browser.go(sites[position])
            except (OSError, RuntimeError) as error:
                values["load"] = str(error)[:80]
            values["seconds"] = round(time.perf_counter() - began, 1)
            time.sleep(8)
            try:
                values["page"] = browser.script(LOOKS)
            except (OSError, RuntimeError) as error:
                values["page"] = f"no answer: {str(error)[:80]}"
            values["alive"] = browser.process.poll() is None
            if values["alive"]:
                values.update(memory(browser.process.pid))
                del values["children_mib"]
            values["said"] = browser.said()
        finally:
            guard.set()
            browser.stop()
        results.add(mode, "visit", site=position, **values)

    for round_ in range(rounds):
        for position in visited:
            for mode in results.order():
                results.attempt(mode, f"visit {round_ + 1} to {position}", lambda: visit(mode, position))


PARTS = {
    "memory": (measure_memory, 3),
    "tabs": (measure_tabs, 3),
    "time": (measure_time, 5),
    "input": (measure_input, 3),
    "sites": (measure_sites, 2),
}


def main() -> None:
    global visited
    args = sys.argv[1:]
    options = {"--rounds": "", "--modes": ",".join(MODES), "--sites": ""}
    for flag in options:
        if flag in args:
            index = args.index(flag)
            options[flag] = args[index + 1]
            del args[index : index + 2]
    modes = options["--modes"].split(",")
    if len(args) < 2 or not set(args[1:]) <= set(PARTS) or not set(modes) <= set(MODES):
        sys.exit(__doc__)
    if options["--sites"]:
        visited = [int(position) for position in options["--sites"].split(",")]
        if not set(visited) <= set(target_sites()):
            sys.exit(__doc__)
    out = Path(args[0])
    out.mkdir(parents=True, exist_ok=True)
    pages = Pages(21)
    for part in args[1:]:
        measure, rounds = PARTS[part]
        began = time.perf_counter()
        measure(Results(out / f"{part}.jsonl", modes), pages, int(options["--rounds"] or rounds))
        print(f"measure: {part} took {time.perf_counter() - began:.0f} s", flush=True)


if __name__ == "__main__":
    main()
