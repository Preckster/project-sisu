# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The work of `.github/workflows/job.yml`, a job started by hand (issue #758, docs/checks.md, "Jobs by hand").

Usage: python3 etc/ci/job_run.py plan | run | --self-test

Both commands take what they are told from environment variables only, so that no input of the workflow is
ever put into the text of a script.

`plan` reads JOB_REF, JOB_COMMIT, JOB_SCRIPT, JOB_SYSTEM, JOB_MINUTES, JOB_PARTS and GITHUB_RUN_NUMBER,
refuses what is not allowed, and writes the matrix and the limits to GITHUB_OUTPUT.

`run` runs JOB_SCRIPT of the checkout it is started in, with the time limit JOB_MINUTES. The script gets
JOB_PART (from 1), JOB_PARTS, JOB_SYSTEM and JOB_RESULTS (a folder that is kept). Its output goes to the log
of the step and to `job.log` in that folder; its exit code and a short summary go beside it and on the run's
page. The command ends with the exit code of the script, or with 124 when the time ran out.
"""

import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

SYSTEMS = {"linux": "ubuntu-24.04", "windows": "windows-2022"}
MAX_MINUTES = 300
# A matrix has at most 256 entries, and a concurrency group holds at most 100 waiting jobs.
MAX_PARTS = 100
# The jobs of all runs share this many concurrency groups, and a group runs one job at a time.
SLOTS = 10
# What the job takes besides the script (tools, system packages, cache, upload). GitHub ends a job after 360.
SETUP_MINUTES = 45
TIMED_OUT = 124
COMMIT = re.compile(r"[0-9a-f]{40}")
SCRIPT = re.compile(r"[A-Za-z0-9_][A-Za-z0-9_./-]*\.(sh|py|ps1)")
NUMBER = re.compile(r"[0-9]{1,4}")
SUMMARY_BYTES = 20000
LAST_LINES = 30


def plan(ref: str, commit: str, script: str, system: str, minutes: str, parts: str, run_number: str) -> dict[str, str]:
    """The outputs of the first job. Raises ValueError with what is wrong."""
    # A run can write the caches of its own branch, whatever its steps say: a script could take the run's
    # token. On `dev` that is the cache of the checks, so a job runs only on a branch of its own.
    if not ref.startswith("refs/heads/job/"):
        raise ValueError(f"start this workflow on a branch named job/..., not on `{ref}`")
    if not COMMIT.fullmatch(commit):
        raise ValueError("the commit must be a full SHA of 40 hexadecimal digits")
    if not SCRIPT.fullmatch(script) or ".." in script.split("/"):
        raise ValueError("the script must be a relative path in the repository that ends in .sh, .py or .ps1")
    if system not in SYSTEMS:
        raise ValueError("the system must be `linux` or `windows`")
    for what, text, highest in (("minutes", minutes, MAX_MINUTES), ("parts", parts, MAX_PARTS)):
        if not NUMBER.fullmatch(text) or not 1 <= int(text) <= highest:
            raise ValueError(f"{what} must be a whole number from 1 to {highest}")
    first = int(run_number)
    matrix = [{"part": part, "slot": (first + part) % SLOTS} for part in range(1, int(parts) + 1)]
    return {
        "matrix": json.dumps({"include": matrix}, separators=(",", ":")),
        "runner": SYSTEMS[system],
        "job_minutes": str(int(minutes) + SETUP_MINUTES),
    }


def command_for(script: str) -> list[str]:
    if script.endswith(".py"):
        return [sys.executable, script]
    if script.endswith(".ps1"):
        return ["pwsh", "-NoProfile", "-NonInteractive", "-File", script]
    if os.name == "nt":
        # A bare `bash` is the one of the Windows folder (WSL), which Windows searches first.
        return [os.path.join(os.environ["ProgramFiles"], "Git", "bin", "bash.exe"), script]
    return ["bash", script]


def end_tree(process: subprocess.Popen) -> None:
    """Ends the script and everything it started and left behind."""
    if os.name == "nt":
        if process.poll() is None:
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(process.pid)], check=False)
    else:
        end_session(process.pid)
    process.wait()


def end_session(session: int) -> None:
    """Kills every process of a session. A program may give its children process groups of their own
    (cargo-mutants does), which a signal to the script's group does not reach; they stay in its session."""
    # Again until none is found: a process may start another one while the list is read.
    for _ in range(100):
        found = False
        for name in os.listdir("/proc"):
            if not name.isdigit():
                continue
            try:
                with open(f"/proc/{name}/stat", "rb") as file:
                    # After the name in brackets: state, parent, process group, session.
                    fields = file.read().rsplit(b")", 1)[1].split()
                if fields[0] != b"Z" and int(fields[3]) == session:
                    os.kill(int(name), signal.SIGKILL)
                    found = True
            except OSError:
                pass  # It has ended, or it is another user's.
        if not found:
            return
        time.sleep(0.05)


def run_script(script: str, seconds: float, log_path: str, environment: dict[str, str], output) -> int:
    """Runs the script, copies what it writes to `log_path` and to `output`, and returns its exit code."""
    # The script writes into the file itself: a process that it leaves behind cannot hold up a pipe.
    with open(log_path, "wb") as log, open(log_path, "rb") as copy:
        process = subprocess.Popen(
            command_for(script),
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
            env=environment,
            start_new_session=os.name != "nt",
        )
        end = time.monotonic() + seconds
        timed_out = False
        while process.poll() is None:
            output.write(copy.read())
            output.flush()
            if time.monotonic() >= end:
                timed_out = True
                break
            time.sleep(0.2)
        end_tree(process)
        output.write(copy.read())
        output.flush()
    if timed_out:
        return TIMED_OUT
    # A script that a signal ended has a negative code; a shell would say 128 and the signal.
    return process.returncode if process.returncode >= 0 else 128 - process.returncode


def last_lines(path: str) -> str:
    with open(path, "rb") as file:
        file.seek(0, os.SEEK_END)
        file.seek(max(0, file.tell() - SUMMARY_BYTES))
        text = file.read().decode("utf-8", errors="replace")
    return "\n".join(text.splitlines()[-LAST_LINES:])


def summary(results: str, code: int, seconds: float, environment: dict[str, str]) -> str:
    said = "the time limit was reached" if code == TIMED_OUT else "passed" if code == 0 else "failed"
    text = (
        f"### Part {environment['JOB_PART']} of {environment['JOB_PARTS']}: exit code {code} ({said})\n\n"
        f"`{environment['JOB_SCRIPT']}` on {environment['JOB_SYSTEM']}, {seconds / 60:.1f} minutes "
        "(the script alone).\n\n"
    )
    own = os.path.join(results, "summary.md")
    if os.path.isfile(own):
        with open(own, "rb") as file:
            text += file.read(SUMMARY_BYTES).decode("utf-8", errors="replace") + "\n\n"
    log = last_lines(os.path.join(results, "job.log")).replace("````", "` ` ` `")
    return text + f"<details><summary>The end of the log</summary>\n\n````\n{log}\n````\n\n</details>\n"


def run(environment: dict[str, str], output) -> int:
    script = environment["JOB_SCRIPT"]
    results = environment["JOB_RESULTS"]
    os.makedirs(results, exist_ok=True)
    log_path = os.path.join(results, "job.log")
    started = time.monotonic()
    if os.path.isfile(script):
        code = run_script(script, int(environment["JOB_MINUTES"]) * 60, log_path, environment, output)
    else:
        code = 127
        with open(log_path, "wb") as log:
            log.write(f"The commit has no file `{script}`.\n".encode())
        print(f"error: the commit has no file `{script}`")
    seconds = time.monotonic() - started
    with open(os.path.join(results, "exit_code.txt"), "w", encoding="utf-8") as file:
        file.write(f"{code}\n")
    page = environment.get("GITHUB_STEP_SUMMARY")
    if page:
        with open(page, "a", encoding="utf-8") as file:
            file.write(summary(results, code, seconds, environment))
    print(f"\nThe script ended with exit code {code} after {seconds:.0f} s.")
    return code


def run_plan() -> int:
    names = ("JOB_REF", "JOB_COMMIT", "JOB_SCRIPT", "JOB_SYSTEM", "JOB_MINUTES", "JOB_PARTS", "GITHUB_RUN_NUMBER")
    try:
        outputs = plan(*(os.environ.get(name, "") for name in names))
    except ValueError as error:
        print(f"error: {error}")
        return 1
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
        file.write("".join(f"{key}={value}\n" for key, value in outputs.items()))
    for key, value in outputs.items():
        print(f"{key}={value}")
    return 0


def self_test() -> int:
    failures = []

    def expect(what: str, got, wanted) -> None:
        if got != wanted:
            failures.append(f"{what}: got {got!r}, wanted {wanted!r}")

    good = {
        "ref": "refs/heads/job/x",
        "commit": "a" * 40,
        "script": "etc/job/x.sh",
        "system": "linux",
        "minutes": "60",
        "parts": "12",
        "run_number": "7",
    }
    outputs = plan(**good)
    matrix = json.loads(outputs["matrix"])["include"]
    expect("parts", [entry["part"] for entry in matrix], list(range(1, 13)))
    expect("slots", [entry["slot"] for entry in matrix], [8, 9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9])
    expect("runner", outputs["runner"], "ubuntu-24.04")
    expect("minutes of the job", outputs["job_minutes"], "105")
    expect("Windows", plan(**{**good, "system": "windows"})["runner"], "windows-2022")
    longest = plan(**{**good, "minutes": "300"})["job_minutes"]
    expect("the longest job is under GitHub's limit", int(longest) < 360, True)
    bad = {
        "ref": ("refs/heads/dev", "refs/heads/main", "refs/tags/job/x", "refs/heads/jobs", ""),
        "commit": ("", "dev", "a" * 39, "a" * 41, "A" * 40),
        "script": ("", "x", "x.exe", "/x.sh", "../x.sh", "a/../x.sh", "-x.sh", "a b.sh", "x.sh;id", "x.sh\n"),
        "system": ("", "macos", "Linux"),
        "minutes": ("", "0", "301", "-1", "1.5", "1e2"),
        "parts": ("", "0", "101", "two"),
    }
    for name, values in bad.items():
        for value in values:
            try:
                plan(**{**good, name: value})
                failures.append(f"{name} {value!r} was not refused")
            except ValueError:
                pass

    with tempfile.TemporaryDirectory() as folder:
        before = os.getcwd()
        os.chdir(folder)
        try:

            def tried(name: str, text: str | None, minutes: str = "1") -> tuple[int, str, str]:
                if text is not None:
                    with open(name, "w", encoding="utf-8") as file:
                        file.write(text)
                results = os.path.join(folder, "results-" + name)
                page = os.path.join(folder, "page-" + name)
                environment = {
                    **os.environ,
                    "JOB_SCRIPT": name,
                    "JOB_RESULTS": results,
                    "JOB_MINUTES": minutes,
                    "JOB_PART": "2",
                    "JOB_PARTS": "3",
                    "JOB_SYSTEM": "linux",
                    "GITHUB_STEP_SUMMARY": page,
                }
                with open(os.path.join(folder, "output"), "wb") as output:
                    code = run(environment, output)
                with open(os.path.join(results, "job.log"), encoding="utf-8") as file:
                    log = file.read()
                with open(os.path.join(results, "exit_code.txt"), encoding="utf-8") as file:
                    expect(f"{name}, the kept exit code", file.read(), f"{code}\n")
                with open(page, encoding="utf-8") as file:
                    return code, log, file.read()

            code, log, page = tried(
                "a.py",
                "import os, sys\n"
                "print('part', os.environ['JOB_PART'], 'of', os.environ['JOB_PARTS'])\n"
                "open(os.path.join(os.environ['JOB_RESULTS'], 'summary.md'), 'w').write('3 missed')\n"
                "sys.exit(3)\n",
            )
            expect("exit code", code, 3)
            expect("log", log.strip(), "part 2 of 3")
            expect("summary", all(s in page for s in ("Part 2 of 3", "exit code 3 (failed)", "3 missed")), True)
            expect("end of the log", "part 2 of 3" in page, True)
            code, log, page = tried("b.py", "print('ok')\n")
            expect("passed", (code, "exit code 0 (passed)" in page), (0, True))
            code, log, page = tried("none.py", None)
            expect("no such script", (code, "no file" in log), (127, True))
            # A minute of 0 stands for the limit that has run out. The script starts a process of its own.
            started = time.monotonic()
            code, log, page = tried(
                "c.py",
                "import subprocess, sys, time\n"
                "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\n"
                "print(child.pid, flush=True)\n"
                "time.sleep(60)\n",
                minutes="0",
            )
            expect("time limit", (code, "time limit" in page), (TIMED_OUT, True))
            expect("ended at once", time.monotonic() - started < 30, True)
            code, log, page = tried(
                "d.py",
                "import subprocess, sys\n"
                "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\n"
                "print(child.pid)\n",
            )
            expect("a process left behind, exit code", code, 0)
            if os.name != "nt":
                time.sleep(1)
                try:
                    with open(f"/proc/{int(log)}/stat", encoding="utf-8") as file:
                        state = file.read().rsplit(")", 1)[1].split()[0]
                except FileNotFoundError:
                    state = "gone"
                expect("a process left behind is ended", state in ("gone", "Z"), True)
            if os.name != "nt":
                # The same with a process group of its own, as cargo-mutants gives its `cargo`.
                code, log, page = tried(
                    "f.py",
                    "import subprocess, sys\n"
                    "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'], process_group=0)\n"
                    "print(child.pid)\n",
                )
                time.sleep(1)
                try:
                    with open(f"/proc/{int(log)}/stat", encoding="utf-8") as file:
                        state = file.read().rsplit(")", 1)[1].split()[0]
                except FileNotFoundError:
                    state = "gone"
                expect("a process left behind in its own group is ended", state in ("gone", "Z"), True)
                code, log, page = tried("e.py", "import os, signal\nos.kill(os.getpid(), signal.SIGTERM)\n")
                expect("ended by a signal", code, 128 + signal.SIGTERM)
        finally:
            os.chdir(before)
    expect("bash", os.path.basename(command_for("x.sh")[0]).startswith("bash"), True)
    expect("PowerShell", command_for("x.ps1")[0], "pwsh")
    expect("Python", command_for("x.py")[0], sys.executable)
    expect("bash is there", shutil.which(command_for("x.sh")[0]) is not None, True)

    for failure in failures:
        print(f"self-test failed: {failure}")
    if not failures:
        print("self-test passed")
    return 1 if failures else 0


def main() -> int:
    commands = {"plan": run_plan, "run": lambda: run(dict(os.environ), sys.stdout.buffer), "--self-test": self_test}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        print(__doc__)
        return 2
    return commands[sys.argv[1]]()


if __name__ == "__main__":
    sys.exit(main())
