#!/usr/bin/env python3
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A job by hand for issue 1494 (Windows): the whole multiprocess test program again and again with
every core kept busy beside it. Each part does 25 rounds, so 4 parts give 100 runs of each test.
Part 1 then takes the first page's limit away (every first wait gets 0), to see that the tests use it."""

import collections
import os
import re
import subprocess
import sys

ROUNDS = 25
FILTER = "package(servo) & binary(=multiprocess)"
SOURCE = "components/servo/tests/multiprocess.rs"


def clean(line):
    return re.sub(r"\x1b\[[0-9;]*m", "", line).strip()


def summarise(log_path):
    counts = collections.defaultdict(collections.Counter)
    other = []
    with open(log_path, encoding="utf-8", errors="replace") as file:
        for line in map(clean, file):
            match = re.match(r"(PASS|FAIL|TIMEOUT|LEAK|SIGSEGV|ABORT)\b.*\) (servo::\S+ \S+)$", line)
            if match:
                counts[match.group(2)][match.group(1)] += 1
            if match and match.group(1) != "PASS" or "panicked at" in line or "stress run" in line:
                other.append(line)
    return [f"- {test}: {dict(results)}" for test, results in sorted(counts.items())] + [""] + other[:300]


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    out = os.environ["JOB_RESULTS"]
    os.makedirs(out, exist_ok=True)
    os.environ["RUSTFLAGS"] = "-D warnings"  # As the checks have it, so that their build cache is hit.
    os.environ["LANG"] = "en-US"
    subprocess.run(["cmd", "/c", "mach.bat", "bootstrap-gstreamer"], check=True)

    command = ["uv", "run", "--frozen", "python", "mach", "test-unit", "--nextest-profile", "ci", "--"]
    command += ["--retries", "0", "--status-level", "pass", "-E", FILTER]
    # Build first, so that the load is only beside the runs.
    subprocess.run(command + ["--no-run"], check=True)

    def run(name, extra):
        log_path = os.path.join(out, name)
        with open(log_path, "wb") as log:
            code = subprocess.run(command + extra, stdout=log, stderr=subprocess.STDOUT, check=False).returncode
        return code, summarise(log_path)

    cores = os.cpu_count()
    load = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(cores)]
    try:
        code, lines = run("rounds.log", ["--stress-count", str(ROUNDS)])
    finally:
        for process in load:
            process.kill()
    lines = [f"exit code: {code}; {cores} cores, {cores} busy loops beside the tests", ""] + lines

    if os.environ["JOB_PART"] == "1":
        with open(SOURCE, encoding="utf-8") as file:
            source = file.read()
        limit = "FIRST_PAGE_LIMIT.max(later)"
        assert source.count(limit) == 1
        with open(SOURCE, "w", encoding="utf-8", newline="") as file:
            file.write(source.replace(limit, "Duration::ZERO"))
        mutant_code, mutant = run("mutant.log", ["--no-fail-fast"])
        lines += ["", f"## The first page's limit set to 0: exit code {mutant_code}", ""] + mutant

    text = "\n".join(lines) + "\n"
    with open(os.path.join(out, "summary.md"), "w", encoding="utf-8") as file:
        file.write(text)
    print(text)
    sys.exit(code)


if __name__ == "__main__":
    main()
