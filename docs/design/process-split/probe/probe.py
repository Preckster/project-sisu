# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Shows which processes servoshell runs, what each of them holds, and what happens when one dies.

Usage, on Linux, from the root of a checkout in which `./mach build` has run:

    python3 docs/design/process-split/probe/probe.py OUT_DIR [MODE ...]

A mode is `single` (one process), `multi` (servoshell's `--multiprocess`), `sandbox`
(`--multiprocess --sandbox`) or `force-ipc` (one process, `--force-ipc`). Without a mode, all four run.

For each mode the script starts servoshell with no window and a WebDriver server, in a throw-away
profile, loads the pages in `pages/` from a web server of its own, and after each step writes down
the processes that exist: their threads, their open files and sockets, and how the kernel confines
them. In the modes with content processes it then kills one, and in further runs kills the content
process of a page and servoshell itself, to see what stays behind. Everything is read from `/proc`,
so this is Linux only.

One file per mode is written to OUT_DIR, `linux-<mode>.txt`, and printed. The script needs only
Python's standard library. It exits with 0 when it could run; what a mode found is in its file, not
in the exit code.
"""

import base64
import hashlib
import http.client
import http.server
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter
from typing import Any, Callable

HERE = os.path.dirname(os.path.abspath(__file__))
PAGES = os.path.join(HERE, "pages")
ROOT = os.getcwd()
SERVOSHELL = os.environ.get("PRECK_SERVOSHELL", os.path.join(ROOT, "target", "debug", "servoshell"))

MODES = {
    "single": [],
    "multi": ["--multiprocess"],
    "sandbox": ["--multiprocess", "--sandbox"],
    "force-ipc": ["--force-ipc"],
}

# A preference that is off by default and that workers.html uses.
PREFS = ["--pref", "dom_serviceworker_enabled"]

PNG_SIGNATURE = bytes.fromhex("89504e470d0a1a0a")


class Log:
    """Writes to the terminal and to a file, with the paths of this machine replaced."""

    def __init__(self, path: str, replacements: list[tuple[str, str]]) -> None:
        self.file = open(path, "w", encoding="utf-8")
        self.replacements = replacements

    def __call__(self, text: str = "") -> None:
        for old, new in self.replacements:
            text = text.replace(old, new)
        # The names of temporary directories differ in every run.
        text = re.sub(r"/tmp/(\.tmp|process-split-|gaol\.)\w+", r"/tmp/\1<random>", text)
        print(text, flush=True)
        self.file.write(text + "\n")
        self.file.flush()


# ----- /proc -----


def read(path: str) -> str:
    try:
        with open(path, encoding="utf-8", errors="replace") as file:
            return file.read()
    except OSError:
        return ""


def stat_fields(pid: int) -> list[str]:
    """The fields of /proc/PID/stat after the process name, which is in brackets and may hold spaces."""
    return read(f"/proc/{pid}/stat").rpartition(")")[2].split()


def parent_of(pid: int) -> int | None:
    fields = stat_fields(pid)
    return int(fields[1]) if len(fields) > 1 else None


def state_of(pid: int) -> str | None:
    """The state letter of a process (`R`, `S`, `Z` for a zombie, ...), or None if it is gone."""
    fields = stat_fields(pid)
    return fields[0] if fields else None


def start_time_of(pid: int) -> int:
    fields = stat_fields(pid)
    return int(fields[19]) if len(fields) > 19 else 0


def alive(pid: int) -> bool:
    return state_of(pid) not in (None, "Z", "X")


def descendants(root: int) -> list[int]:
    children: dict[int, list[int]] = {}
    for name in os.listdir("/proc"):
        if name.isdigit():
            parent = parent_of(int(name))
            if parent is not None:
                children.setdefault(parent, []).append(int(name))
    found, queue = [], [root]
    while queue:
        pid = queue.pop(0)
        for child in sorted(children.get(pid, [])):
            found.append(child)
            queue.append(child)
    return found


def status_field(pid: int, name: str) -> str:
    for line in read(f"/proc/{pid}/status").splitlines():
        if line.startswith(name + ":"):
            return " ".join(line.split()[1:])
    return "?"


def namespaces(pid: int) -> dict[str, str]:
    found = {}
    for name in ("user", "pid", "net", "mnt", "ipc", "uts"):
        try:
            found[name] = os.readlink(f"/proc/{pid}/ns/{name}")
        except OSError:
            found[name] = "unreadable"
    return found


def thread_names(pid: int) -> Counter[str]:
    names: Counter[str] = Counter()
    try:
        tasks = os.listdir(f"/proc/{pid}/task")
    except OSError:
        return names
    for task in tasks:
        name = read(f"/proc/{pid}/task/{task}/comm").strip()
        # Threads of one pool differ in a number only.
        names[re.sub(r"\d+", "N", name)] += 1
    return names


def ipv4(text: str) -> str:
    """`0100007F:115C` as the kernel prints it in /proc/net/tcp, as `127.0.0.1:4444`."""
    host, _, port = text.partition(":")
    if len(host) != 8:
        return f"[ipv6]:{int(port, 16)}"
    parts = [str(int(host[index : index + 2], 16)) for index in (6, 4, 2, 0)]
    return ".".join(parts) + f":{int(port, 16)}"


def sockets_of_namespace(pid: int) -> dict[str, str]:
    """Every socket in the network namespace of `pid`, by inode number, with what it is."""
    found = {}
    tcp_states = {"01": "connected", "0A": "listening"}
    for table in ("tcp", "tcp6"):
        for line in read(f"/proc/{pid}/net/{table}").splitlines()[1:]:
            fields = line.split()
            if len(fields) > 9:
                state = tcp_states.get(fields[3], "state " + fields[3])
                found[fields[9]] = f"TCP socket, {state}, {ipv4(fields[1])} to {ipv4(fields[2])}"
    for table in ("udp", "udp6"):
        for line in read(f"/proc/{pid}/net/{table}").splitlines()[1:]:
            fields = line.split()
            if len(fields) > 9:
                found[fields[9]] = f"UDP socket, {ipv4(fields[1])}"
    unix_types = {"0001": "stream", "0002": "datagram", "0005": "seqpacket"}
    for line in read(f"/proc/{pid}/net/unix").splitlines()[1:]:
        fields = line.split()
        if len(fields) > 6:
            found[fields[6]] = f"Unix {unix_types.get(fields[4], fields[4])} socket"
    return found


def open_files(pid: int) -> tuple[Counter[str], list[str]]:
    """What the file descriptors of a process point at: counts by kind, and the files by name."""
    kinds: Counter[str] = Counter()
    files = []
    sockets = sockets_of_namespace(pid)
    try:
        descriptors = os.listdir(f"/proc/{pid}/fd")
    except OSError:
        return kinds, ["(cannot be read)"]
    for descriptor in descriptors:
        try:
            link = os.readlink(f"/proc/{pid}/fd/{descriptor}")
        except OSError:
            continue
        if link.startswith("socket:["):
            what = sockets.get(link[8:-1], "socket of a kind that could not be read")
            if what.startswith("Unix"):
                kinds[what] += 1
            else:
                files.append(what)
        elif link.startswith("/memfd:"):
            kinds["shared memory (memfd)"] += 1
        elif link.startswith("pipe:"):
            kinds["pipe"] += 1
        elif link.startswith("anon_inode:"):
            kinds[link[len("anon_inode:") :].strip("[]")] += 1
        elif link in ("/dev/null", "/dev/urandom", "/dev/random"):
            kinds[link] += 1
        else:
            files.append(link)
    return kinds, sorted(set(files))


def executable_memory(pid: int) -> str:
    """Memory that holds machine code and comes from no file: what a compiler in the process makes."""
    count, size, writable = 0, 0, 0
    for line in read(f"/proc/{pid}/maps").splitlines():
        fields = line.split()
        if len(fields) >= 5 and "x" in fields[1] and (len(fields) == 5 or fields[5].startswith("[anon")):
            start, _, end = fields[0].partition("-")
            count += 1
            size += int(end, 16) - int(start, 16)
            if "w" in fields[1]:
                writable += 1
    if count == 0:
        return "none"
    return f"{count} mappings, {size // 1024} KiB ({writable} of them writable and executable at once)"


def command_line(pid: int) -> str:
    arguments = read(f"/proc/{pid}/cmdline").split("\0")
    text = " ".join(argument for argument in arguments if argument)
    # The port and the name of the bootstrap socket differ in every run.
    text = re.sub(r"--webdriver=\d+", "--webdriver=<port>", text)
    return re.sub(r"(--content-process) \S+", r"\1 <name of the bootstrap socket>", text)


def is_content(pid: int) -> bool:
    return "--content-process" in command_line(pid)


def mib(pid: int) -> str:
    resident = status_field(pid, "VmRSS").split()
    return f"{int(resident[0]) // 1024} MiB" if resident and resident[0].isdigit() else "no memory of its own"


# ----- servoshell -----


class Shell:
    """A running servoshell, and what it has printed."""

    def __init__(self, flags: list[str], port: int) -> None:
        self.profile = tempfile.mkdtemp(prefix="process-split-")
        directories = {}
        for name in ("home", "config", "data", "cache", "state"):
            directories[name] = os.path.join(self.profile, name)
            os.makedirs(directories[name])
        environment = dict(
            os.environ,
            HOME=directories["home"],
            XDG_CONFIG_HOME=directories["config"],
            XDG_DATA_HOME=directories["data"],
            XDG_CACHE_HOME=directories["cache"],
            XDG_STATE_HOME=directories["state"],
        )
        self.command = [
            SERVOSHELL,
            "--headless",
            f"--webdriver={port}",
            "--webdriver-address",
            "127.0.0.1",
            "--window-size",
            "800x600",
            "--temporary-storage",
            "--config-dir",
            directories["config"],
            *PREFS,
            *flags,
            "about:blank",
        ]
        # A session of its own, so that everything it starts can be ended together at the end.
        self.process = subprocess.Popen(
            self.command,
            env=environment,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        self.pid = self.process.pid
        self.lines: list[str] = []
        self.shown = 0
        # What each process had as threads when it was last looked at.
        self.threads: dict[int, Counter[str]] = {}
        threading.Thread(target=self.collect, daemon=True).start()

    def collect(self) -> None:
        assert self.process.stdout is not None
        for line in self.process.stdout:
            self.lines.append(line.decode("utf-8", "replace").rstrip())

    def running(self) -> bool:
        return self.process.poll() is None

    def show_output(self, log: Log) -> None:
        """Writes down what servoshell and its content processes have printed since the last call."""
        time.sleep(0.2)
        new = self.lines[self.shown :]
        self.shown = len(self.lines)
        if new:
            log("  printed by servoshell and its content processes:")
        for line in new[:30]:
            log("    | " + line[:300])
        if len(new) > 30:
            log(f"    | ... and {len(new) - 30} more lines")

    def end(self) -> None:
        try:
            os.killpg(self.pid, signal.SIGKILL)
        except OSError:
            pass
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            pass
        shutil.rmtree(self.profile, ignore_errors=True)


def describe(shell: Shell, pid: int, role: str, log: Log, details: bool) -> None:
    threads = thread_names(pid)
    count = sum(threads.values())
    log(f"  {role} {pid}: {count} thread{'s' if count != 1 else ''}, {mib(pid)}")
    before = shell.threads.get(pid)
    shell.threads[pid] = threads
    if before is None:
        names = ", ".join(f"{name} x{count}" if count > 1 else name for name, count in sorted(threads.items()))
        log(f"    threads: {names}")
    else:
        started = sorted(name for name in threads if name not in before)
        ended = sorted(name for name in before if name not in threads)
        if started:
            log(f"    new kinds of thread: {', '.join(started)}")
        if ended:
            log(f"    kinds of thread that ended: {', '.join(ended)}")
    if not details:
        return
    log(f"    command: {command_line(pid) or '(none: the process has given up its memory)'}")
    parent = parent_of(pid)
    if parent is not None and pid != shell.pid:
        starter = "the main process" if parent == shell.pid else "a content process" if is_content(parent) else "?"
        log(f"    started by: process {parent}, {starter}")
    reference = namespaces(os.getpid())
    own = namespaces(pid)
    differing = [name for name in own if own[name] != reference[name]]
    try:
        root = os.readlink(f"/proc/{pid}/root")
    except OSError:
        root = "cannot be read"
    log(
        f"    kernel:  {status_field(pid, 'Seccomp_filters')} seccomp filter(s) "
        f"(this script has {status_field(os.getpid(), 'Seccomp_filters')}), "
        f"no_new_privs {status_field(pid, 'NoNewPrivs')}, "
        f"user ids {status_field(pid, 'Uid')}, effective capabilities {status_field(pid, 'CapEff')}"
    )
    log(
        "    namespaces: "
        + ("all the same as this script's" if not differing else "its own " + ", ".join(differing))
        + f"; root directory {root}"
    )
    kinds, files = open_files(pid)
    log("    open:    " + ", ".join(f"{count} x {kind}" for kind, count in sorted(kinds.items())))
    for name in files:
        log(f"             {name}")
    log(f"    machine code not from a file: {executable_memory(pid)}")


def snapshot(shell: Shell, title: str, log: Log, details: bool = False) -> list[int]:
    """Writes down servoshell and every process under it. Returns the pids of the content processes."""
    log()
    log(f"-- processes {title}")
    if not shell.running():
        log(f"  servoshell has ended, exit code {shell.process.returncode}")
        return []
    describe(shell, shell.pid, "main process", log, details)
    content = []
    started_by_content = []
    for pid in descendants(shell.pid):
        if not alive(pid):
            log(
                f"  process {pid}: ended and not collected by its parent (state {state_of(pid)}); "
                f"seccomp mode {status_field(pid, 'Seccomp')}, "
                f"{status_field(pid, 'Seccomp_filters')} seccomp filter(s), "
                f"no_new_privs {status_field(pid, 'NoNewPrivs')}"
            )
        elif is_content(pid):
            content.append(pid)
            describe(shell, pid, "content process", log, details)
        else:
            # A program that servoshell or a content process started. Always in full: it may be
            # gone by the next look.
            describe(shell, pid, "other process", log, pid not in shell.threads)
            parent = parent_of(pid)
            if parent is not None and parent != shell.pid:
                started_by_content.append(pid)
    log(f"  => {len(content)} content process(es)")
    log(f"  => {len(started_by_content)} program(s) started by a content process or by another child")
    return content


# ----- the web server for the pages -----


class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format: str, *args: Any) -> None:
        pass


def start_server() -> http.server.ThreadingHTTPServer:
    def handler(*args: Any) -> Handler:
        return Handler(*args, directory=PAGES)

    # 127.0.0.1 and localhost are two sites to the browser, and one server here.
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


# ----- WebDriver -----


class WebDriverError(Exception):
    pass


class WebDriver:
    def __init__(self, port: int) -> None:
        self.port = port
        self.session = ""

    def request(self, method: str, path: str, body: Any = None, timeout: float = 40) -> Any:
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=timeout)
        try:
            data = json.dumps(body) if body is not None else None
            connection.request(method, path, body=data, headers={"Content-Type": "application/json"})
            response = connection.getresponse()
            value = json.loads(response.read().decode("utf-8")).get("value")
        except TimeoutError as error:
            raise WebDriverError(f"{method} {path}: no answer within {timeout:.0f} s") from error
        except (OSError, ValueError, http.client.HTTPException) as error:
            raise WebDriverError(f"{method} {path}: {type(error).__name__}: {error}") from error
        finally:
            connection.close()
        if response.status != 200:
            raise WebDriverError(f"{method} {path}: HTTP {response.status}: {json.dumps(value)[:300]}")
        return value

    def ready(self) -> bool:
        try:
            self.request("GET", "/status", timeout=2)
            return True
        except WebDriverError:
            return False

    def new_session(self) -> None:
        value = self.request("POST", "/session", {"capabilities": {"alwaysMatch": {}}})
        self.session = value["sessionId"]
        self.command("POST", "/timeouts", {"pageLoad": 30000, "script": 15000})

    def command(self, method: str, path: str, body: Any = None, timeout: float = 40) -> Any:
        try:
            return self.request(method, f"/session/{self.session}{path}", body, timeout)
        except WebDriverError as error:
            # The session id differs in every run.
            raise WebDriverError(str(error).replace(self.session, "<id>")) from error

    def navigate(self, url: str) -> None:
        self.command("POST", "/url", {"url": url})

    def text(self) -> str:
        script = "return document.body ? document.body.innerText : '(no body)'"
        return self.command("POST", "/execute/sync", {"script": script, "args": []})

    def title(self) -> str:
        return self.command("GET", "/title")

    def wait_for_text(self, done: Callable[[str], bool], seconds: float = 20) -> str:
        """The page's text once `done` accepts it, or what it is when the time is up."""
        deadline = time.monotonic() + seconds
        while True:
            text = self.text()
            if done(text) or time.monotonic() > deadline:
                return text
            time.sleep(0.25)


def loaded(text: str) -> bool:
    return "pending" not in text


def show_page(driver: WebDriver, log: Log) -> None:
    text = driver.wait_for_text(loaded)
    log(f"  title: {driver.title()!r}")
    for line in text.splitlines():
        if line.strip():
            log(f"  text:  {line.strip()}")


def free_port() -> int:
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def start(flags: list[str], log: Log) -> tuple[Shell, WebDriver] | None:
    """Starts servoshell and waits for its WebDriver server. None if it did not come up."""
    port = free_port()
    shell = Shell(flags, port)
    log.replacements.append((shell.profile, "<profile>"))
    log("  command: " + " ".join(shell.command).replace(f"--webdriver={port}", "--webdriver=<port>"))
    driver = WebDriver(port)
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        if not shell.running():
            log(f"  servoshell ended before its WebDriver server was ready, exit code {shell.process.returncode}")
            break
        if driver.ready():
            return shell, driver
        time.sleep(0.1)
    else:
        log("  servoshell's WebDriver server did not come up within 60 s")
    shell.show_output(log)
    shell.end()
    return None


def step(log: Log, shell: Shell, title: str, action: Callable[[], None]) -> bool:
    """Runs one step. A step that fails is written down, and the next one still runs."""
    log()
    log(f"== {title}")
    try:
        action()
        return True
    except WebDriverError as error:
        log(f"  FAILED: {error}")
        return False
    finally:
        shell.show_output(log)


# ----- the runs of one mode -----


def tour(flags: list[str], log: Log, out_dir: str, mode: str, site: str, other_site: str) -> None:
    """The first run: pages, frames, tabs, workers, graphics, then a clean shutdown."""
    log()
    log("== Start")
    started = start(flags, log)
    if started is None:
        return
    shell, driver = started
    try:
        snapshot(shell, "after start, with about:blank open", log)

        def one_page() -> None:
            driver.new_session()
            driver.navigate(f"{site}/index.html")
            show_page(driver, log)
            png = base64.b64decode(driver.command("GET", "/screenshot"))
            with open(os.path.join(out_dir, f"linux-{mode}.png"), "wb") as file:
                file.write(png)
            log(
                f"  screenshot: {len(png)} bytes, {'a PNG' if png.startswith(PNG_SIGNATURE) else 'NOT a PNG'}, "
                f"SHA-256 {hashlib.sha256(png).hexdigest()}"
            )

        if not step(log, shell, "1. Load one page (script, fetch, storage)", one_page):
            snapshot(shell, "after the failure", log, details=True)
            return
        snapshot(shell, "with one page open", log, details=True)

        def frames() -> None:
            driver.navigate(f"{site}/frames.html")
            show_page(driver, log)

        step(log, shell, "2. A page with a frame from its own site and a frame from another site", frames)
        snapshot(shell, "with the page and its two frames open", log)

        def second_tab() -> None:
            first = driver.command("GET", "/window")
            handle = driver.command("POST", "/window/new", {"type": "tab"})["handle"]
            driver.command("POST", "/window", {"handle": handle})
            driver.navigate(f"{site}/index.html")
            show_page(driver, log)
            snapshot(shell, "with a second tab open on the first tab's site", log)
            driver.navigate(f"{other_site}/index.html")
            show_page(driver, log)
            snapshot(shell, "after the second tab went to another site", log)
            driver.command("DELETE", "/window")
            driver.command("POST", "/window", {"handle": first})
            time.sleep(1)
            snapshot(shell, "after the second tab was closed", log)

        step(log, shell, "3. A second tab", second_tab)

        def workers() -> None:
            driver.navigate(f"{site}/workers.html")
            show_page(driver, log)

        step(log, shell, "4. Workers: dedicated, shared, service", workers)
        snapshot(shell, "with the workers page open", log)

        def graphics() -> None:
            driver.navigate(f"{site}/graphics.html")
            show_page(driver, log)

        step(log, shell, "5. Canvas and WebGL", graphics)
        snapshot(shell, "with the graphics page open", log)

        def kill_shared_worker() -> None:
            driver.navigate(f"{site}/workers.html")
            show_page(driver, log)
            hosts = [pid for pid in descendants(shell.pid) if "SharedWorkerMan" in thread_names(pid)]
            if not hosts:
                log("  the shared worker has no process of its own in this mode; nothing is killed")
                return
            os.kill(hosts[0], signal.SIGKILL)
            log(f"  killed process {hosts[0]}, which ran the shared worker, with SIGKILL")
            time.sleep(2)
            log(f"  servoshell is {'still running' if shell.running() else 'gone'}")
            snapshot(shell, "after the kill", log)
            driver.navigate(f"{site}/workers.html")
            log("  loaded the workers page again:")
            show_page(driver, log)

        step(log, shell, "6. Kill the process of the shared worker", kill_shared_worker)

        def shutdown() -> None:
            known = [shell.pid, *descendants(shell.pid)]
            started_at = time.monotonic()
            driver.command("DELETE", "")
            driver.command("DELETE", "/servo/shutdown")
            try:
                shell.process.wait(timeout=20)
                seconds = time.monotonic() - started_at
                log(f"  servoshell ended {seconds:.1f} s after the request, exit code {shell.process.returncode}")
            except subprocess.TimeoutExpired:
                log("  servoshell was still running 20 s after the request")
            time.sleep(1)
            left = [pid for pid in known if alive(pid)]
            log(f"  processes left 1 s later: {left if left else 'none'}")

        step(log, shell, "7. Shut down through WebDriver", shutdown)
    finally:
        shell.end()


def kill_page_process(flags: list[str], log: Log, site: str) -> None:
    """A second run: what the browser does when the content process of the page it shows dies."""
    log()
    log("== 8. Kill the content process of the page (a new servoshell)")
    started = start(flags, log)
    if started is None:
        return
    shell, driver = started
    try:
        driver.new_session()
        driver.navigate(f"{site}/index.html")
        show_page(driver, log)
        content = snapshot(shell, "before the kill", log)
        if not content:
            log("  no content process to kill")
            return
        # The page's process is the one that started last: the first one holds about:blank.
        victim = max(content, key=start_time_of)
        os.kill(victim, signal.SIGKILL)
        log(f"  killed content process {victim} with SIGKILL")
        time.sleep(2)
        log(f"  servoshell is {'still running' if shell.running() else 'gone'}")
        questions: list[tuple[str, Callable[[], Any]]] = [
            ("title of the tab", driver.title),
            ("text of the tab", driver.text),
            ("screenshot of the tab", lambda: f"{len(driver.command('GET', '/screenshot', timeout=20))} characters"),
        ]
        for what, question in questions:
            try:
                log(f"  {what} after the kill: {question()!r}")
            except WebDriverError as error:
                log(f"  {what} after the kill: FAILED: {error}")
        snapshot(shell, "after the kill", log)
        shell.show_output(log)
        try:
            driver.navigate(f"{site}/index.html")
            log("  navigated the same tab to the page again:")
            show_page(driver, log)
        except WebDriverError as error:
            log(f"  navigating the same tab to the page again FAILED: {error}")
        snapshot(shell, "after navigating again", log)
        shell.show_output(log)
    except WebDriverError as error:
        log(f"  FAILED: {error}")
        shell.show_output(log)
    finally:
        shell.end()


def kill_main_process(flags: list[str], log: Log, site: str) -> None:
    """A third run: what stays behind when servoshell itself is killed."""
    log()
    log("== 9. Kill servoshell itself (a new servoshell)")
    started = start(flags, log)
    if started is None:
        return
    shell, driver = started
    content: list[int] = []
    try:
        driver.new_session()
        driver.navigate(f"{site}/index.html")
        driver.wait_for_text(loaded)
        content = [pid for pid in descendants(shell.pid) if is_content(pid)]
        log(f"  content processes before the kill: {content}")
        os.kill(shell.pid, signal.SIGKILL)
        shell.process.wait()
        log(f"  killed servoshell ({shell.pid}) with SIGKILL")
        waited = 0
        for seconds in (1, 5, 15):
            time.sleep(seconds - waited)
            waited = seconds
            left = [pid for pid in content if alive(pid)]
            log(f"  content processes still running after {seconds} s: {left if left else 'none'}")
            if not left:
                break
        for pid in content:
            if alive(pid):
                log(f"    {pid}: parent is now {parent_of(pid)}, state {state_of(pid)}, {mib(pid)}")
    except WebDriverError as error:
        log(f"  FAILED: {error}")
    finally:
        for pid in content:
            try:
                os.kill(pid, signal.SIGKILL)
            except OSError:
                pass
        shell.end()


def direct(flags: list[str], log: Log, out_dir: str, mode: str, site: str) -> None:
    """servoshell without WebDriver: load a page, write a picture, exit."""
    log()
    log("== 10. servoshell --exit --output, without WebDriver (a new servoshell)")
    profile = tempfile.mkdtemp(prefix="process-split-")
    picture = os.path.join(out_dir, f"linux-{mode}-direct.png")
    if os.path.exists(picture):
        os.remove(picture)
    command = [
        SERVOSHELL,
        "--headless",
        "--window-size",
        "800x600",
        "--temporary-storage",
        "--config-dir",
        profile,
        *flags,
        "--exit",
        "--output",
        picture,
        f"{site}/index.html",
    ]
    log(f"  command: {' '.join(command)}")
    started_at = time.monotonic()
    process = subprocess.Popen(
        command,
        env=dict(os.environ, HOME=profile, XDG_CONFIG_HOME=profile, XDG_CACHE_HOME=profile),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    try:
        output, _ = process.communicate(timeout=60)
        log(f"  exit code {process.returncode} after {time.monotonic() - started_at:.1f} s")
    except subprocess.TimeoutExpired:
        log("  still running after 60 s; killed. The processes at that moment:")
        for pid in [process.pid, *descendants(process.pid)]:
            log(
                f"    {pid}: state {state_of(pid)}, seccomp mode {status_field(pid, 'Seccomp')}, "
                f"command: {command_line(pid) or '(none)'}"
            )
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except OSError:
            pass
        output, _ = process.communicate()
    for line in output.decode("utf-8", "replace").splitlines()[-20:]:
        log("    | " + line[:300])
    if os.path.exists(picture):
        with open(picture, "rb") as file:
            data = file.read()
        log(f"  picture: {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    else:
        log("  picture: not written")
    shutil.rmtree(profile, ignore_errors=True)


def run_mode(mode: str, out_dir: str, site: str, other_site: str) -> None:
    flags = MODES[mode]
    # Panic messages name files under the home directory of whoever built servoshell.
    places = [(ROOT, "<checkout>"), (out_dir, "<out>"), (os.path.expanduser("~"), "<home>")]
    log = Log(os.path.join(out_dir, f"linux-{mode}.txt"), places)
    log(f"mode {mode}: servoshell {' '.join(flags) if flags else '(no flag: one process)'}")
    tour(flags, log, out_dir, mode, site, other_site)
    if "--multiprocess" in flags:
        kill_page_process(flags, log, site)
        kill_main_process(flags, log, site)
    direct(flags, log, out_dir, mode, site)


def main() -> int:
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        print(__doc__)
        return 2
    if not sys.platform.startswith("linux"):
        print("probe.py reads /proc and runs on Linux only")
        return 2
    if not os.path.isfile(SERVOSHELL):
        print(f"no servoshell at {SERVOSHELL}: run ./mach build first, from the root of the checkout")
        return 2
    out_dir = os.path.abspath(sys.argv[1])
    modes = sys.argv[2:] or list(MODES)
    unknown = [mode for mode in modes if mode not in MODES]
    if unknown:
        print(f"unknown mode {unknown[0]!r}; the modes are {', '.join(MODES)}")
        return 2
    os.makedirs(out_dir, exist_ok=True)
    server = start_server()
    port = server.server_address[1]
    for mode in modes:
        run_mode(mode, out_dir, f"http://127.0.0.1:{port}", f"http://localhost:{port}")
        print()
    server.shutdown()
    return 0


if __name__ == "__main__":
    sys.exit(main())
