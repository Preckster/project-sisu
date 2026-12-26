#!/usr/bin/env python3
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A job by hand for issue 1910 (Windows): 40 rounds of the test with 16 escaped windows, with no
retries, the call stack watcher of the checks and two busy loops. Part 1 counts the whole time of a
start, as before the mend; part 2 has the mend."""

import os
import subprocess
import sys

ROUNDS = 40
BUSY = 2
TEST = "test_a_window_leaves_the_sandbox_only_if_the_frame_allows_it"
FILTER = f"package(servo) & binary(=multiprocess) & test(={TEST})"
LAUNCHER = "preck/process/src/launcher.rs"
MENDED = "const LOOK_COUNTS_AT_MOST: Duration = Duration::from_secs(1);"


def main():
    out = os.path.abspath(os.environ["JOB_RESULTS"])
    stacks = os.path.join(out, "stacks")
    os.makedirs(stacks, exist_ok=True)
    mended = os.environ.get("JOB_PART", "1") == "2"
    if not mended:
        with open(LAUNCHER, encoding="utf-8", newline="") as file:
            source = file.read()
        assert source.count(MENDED) == 1
        with open(LAUNCHER, "w", encoding="utf-8", newline="") as file:
            file.write(source.replace(MENDED, MENDED.replace("from_secs(1)", "from_secs(1_000_000)")))
    os.environ["RUSTFLAGS"] = "-D warnings"  # As the checks have it, so that their build cache is hit.
    os.environ["LANG"] = "en-US"
    subprocess.run(["cmd", "/c", "mach.bat", "bootstrap-gstreamer"], check=True)

    command = ["uv", "run", "--frozen", "python", "mach", "test-unit", "--nextest-profile", "ci", "--"]
    command += ["--retries", "0", "--status-level", "pass", "--success-output", "immediate", "-E", FILTER]
    subprocess.run(command + ["--no-run"], check=True)

    watcher = subprocess.Popen(
        ["pwsh", "-NoProfile", "-File", os.path.abspath("etc/ci/hang_stacks.ps1"), "-Watch", "-Tests",
         os.path.abspath("target/debug/deps"), "-After", "12", "-Folder", stacks]
    )
    busy = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(BUSY)]
    log_path = os.path.join(out, "rounds.log")
    try:
        with open(log_path, "wb") as log:
            code = subprocess.run(
                command + ["--stress-count", str(ROUNDS)], stdout=log, stderr=subprocess.STDOUT, check=False
            ).returncode
    finally:
        for process in busy:
            process.kill()
        open(os.path.join(stacks, "stop"), "w").close()
        watcher.wait(timeout=120)

    words = ("PASS [", "FAIL [", "TIMEOUT", "Summary [", "panicked at", "No report from", "T1910")
    with open(log_path, encoding="utf-8", errors="replace") as file:
        lines = [line.rstrip() for line in file if any(word in line for word in words)]
    held = sum("T1910 a start was held" in line for line in lines)
    failed = sum("T1910 a start failed" in line for line in lines)
    missing = sum("No report from" in line for line in lines)
    text = (
        f"{'With' if mended else 'Without'} the mend: {os.cpu_count()} cores, {ROUNDS} rounds, {BUSY} busy loops, "
        f"exit code {code}; starts held {held}, starts failed {failed}, windows missing {missing}\n\n```\n"
        + "\n".join(lines)
        + "\n```\n"
    )
    with open(os.path.join(out, "summary.md"), "w", encoding="utf-8") as file:
        file.write(text)
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    print(text)
    sys.exit(code)


if __name__ == "__main__":
    main()
