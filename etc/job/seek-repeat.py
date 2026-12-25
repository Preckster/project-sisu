#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Repeat the smoke test's seek of a video of another site under load until it fails (issue #1432)."""

import http.server
import json
import os
import shutil
import signal
import subprocess
import tempfile
import threading
import time
import urllib.parse

RESULTS = os.environ.get("JOB_RESULTS", "seek-results")
WORKERS = int(os.environ.get("SEEK_WORKERS", "6"))
ROUNDS = int(os.environ.get("SEEK_ROUNDS", "600"))
SECONDS = int(os.environ.get("SEEK_SECONDS", "2400"))
FAILURES = 4

with open("preck/headless/tests/broker/cross-site-video.html") as file:
    PAGE = file.read()
with open("tests/wpt/tests/media/white.webm", "rb") as file:
    VIDEO = file.read()

PAGE = PAGE.replace('location.search === "?kept"', 'location.search.indexOf("kept") >= 0')
PAGE = PAGE.replace('(kept ? "kept.webm" : "clip.webm")', '(kept ? "kept.webm" : "clip.webm") + location.search')
PAGE += """<script>
var started = Date.now();
var reporter = setInterval(function () {
  var text = document.getElementById("state").textContent;
  if (text.indexOf("waiting") !== 0 || Date.now() - started > 25000) {
    clearInterval(reporter);
    fetch("/report" + location.search + "&text=" + encodeURIComponent(text));
  }
}, 200);
</script>
"""

LOCK = threading.Lock()
HITS = {}
REPORTS = {}


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *arguments):
        pass

    def answer(self, status, headers, body):
        self.send_response(status)
        for name, value in headers:
            self.send_header(name, value)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        parts = urllib.parse.urlsplit(self.path)
        query = urllib.parse.parse_qs(parts.query, keep_blank_values=True)
        run = query.get("run", [""])[0]
        asked = self.headers.get("Range")
        with LOCK:
            HITS.setdefault(run, []).append(f"{time.time():.3f} {parts.path} Range={asked}")
        if parts.path == "/report":
            with LOCK:
                REPORTS[run] = query["text"][0]
            return self.answer(204, [], b"")
        if parts.path == "/cross-site-video.html":
            return self.answer(200, [("Content-Type", "text/html"), ("Cache-Control", "no-store")], PAGE.encode())
        if parts.path in ("/cross-site/clip.webm", "/cross-site/kept.webm"):
            caching = "no-store" if "clip" in parts.path else "max-age=3600"
            headers = [("Content-Type", "video/webm"), ("Cache-Control", caching)]
            start = None
            if asked and asked.startswith("bytes=") and asked.endswith("-"):
                start = int(asked[6:-1])
            if start is not None and start < len(VIDEO):
                headers.append(("Content-Range", f"bytes {start}-{len(VIDEO) - 1}/{len(VIDEO)}"))
                return self.answer(206, headers, VIDEO[start:])
            return self.answer(200, headers, VIDEO)
        return self.answer(404, [], b"")


def one_run(program, port, run, kept):
    directory = tempfile.mkdtemp(prefix="seek-")
    log_path = os.path.join(directory, "log.txt")
    url = f"http://127.0.0.1:{port}/cross-site-video.html?run={run}" + ("&kept" if kept else "")
    environment = dict(
        os.environ,
        HOME=directory,
        XDG_CACHE_HOME=os.path.join(directory, "cache"),
        GST_REGISTRY=os.path.join(tempfile.gettempdir(), "seek-gst-registry.bin"),
        GST_DEBUG_NO_COLOR="1",
        GST_DEBUG="2,gst-play:6,matroskademux:6,appsrc:5,servosrc:7,basesrc:5,GST_STATES:4",
        RUST_LOG="error,script::dom::html::embedded_content::htmlmediaelement=debug,servo_media_gstreamer=debug",
    )
    command = [program, "--headless", "--multiprocess", "--temporary-storage", "--config-dir", directory]
    command += ["--window-size", "800x600", url]
    with open(log_path, "wb") as log:
        process = subprocess.Popen(command, env=environment, stdout=log, stderr=log, start_new_session=True)
        end = time.time() + 60
        while time.time() < end and run not in REPORTS and process.poll() is None:
            time.sleep(0.1)
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
    text = REPORTS.get(run, f"no report (exit {process.returncode})")
    return text, log_path, directory


def main():
    if os.environ.get("JOB_PART") == "2":
        # The mutant: without the mend, the page's new check has to fail.
        path = "components/media/backends/gstreamer/player.rs"
        with open(path) as file:
            source = file.read()
        assert "if metadata.duration.is_none() {" in source
        with open(path, "w") as file:
            file.write(source.replace("if metadata.duration.is_none() {", "if false {"))
    subprocess.run(["./mach", "build", "--locked"], check=True)
    program = os.path.abspath(os.path.join(os.environ.get("CARGO_TARGET_DIR", "target"), "debug", "servoshell"))
    os.makedirs(RESULTS, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    port = server.server_address[1]
    started = time.time()
    counts = {"rounds": 0, "failed": 0}
    failures = []

    def worker(number):
        index = 0
        while time.time() - started < SECONDS:
            with LOCK:
                if counts["rounds"] >= ROUNDS or counts["failed"] >= FAILURES:
                    return
                counts["rounds"] += 1
            index += 1
            run = f"w{number}-{index}"
            kept = (number + index) % 2 == 0
            text, log_path, directory = one_run(program, port, run, kept)
            if "video: played on after the seek" not in text:
                with LOCK:
                    counts["failed"] += 1
                    failure = {"run": run, "kept": kept, "text": text, "hits": HITS.get(run, [])}
                    failures.append(failure)
                    print("FAILURE", json.dumps(failure), flush=True)
                subprocess.run(f"gzip -c '{log_path}' > '{RESULTS}/{run}.log.gz'", shell=True, check=False)
            elif index == 1 and number < 2:
                # A run that passed, to compare a failing one with.
                subprocess.run(f"gzip -c '{log_path}' > '{RESULTS}/passed-{run}.log.gz'", shell=True, check=False)
            shutil.rmtree(directory, ignore_errors=True)

    threads = [threading.Thread(target=worker, args=(number,)) for number in range(WORKERS)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()

    with open(os.path.join(RESULTS, "summary.md"), "w") as file:
        file.write(f"{counts['rounds']} rounds, {counts['failed']} failures, {time.time() - started:.0f} s\n\n")
        for failure in failures:
            file.write(f"- {json.dumps(failure)}\n")
    print(f"{counts['rounds']} rounds, {counts['failed']} failures")


if __name__ == "__main__":
    main()
