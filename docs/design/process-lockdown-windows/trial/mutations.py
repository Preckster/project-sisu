# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Broken versions of the Windows lockdown, each of which the probe has to fail on.

A RECORD. Nothing in the automated checks runs this. It is the script that `trial/mutations.yml` ran on the scratch
branch (docs/design/process-lockdown-windows.md, section 4), as it ran there but for this head and the wrapping of
its long lines. To run it again, see the head of that file; it is run from the root of the checkout, on Windows.

Each broken version is one or more replacements of text in preck/process/src/windows_lockdown.rs. The probe
(`cargo test -p preck-process --test windows_lockdown`) is run on each, and has to fail on every one but the first,
which is the code as it is. If a replacement no longer matches the code exactly once, the script stops and says so:
the list has to follow the code.

The way of doing it is the reviewer's of pull request #257, and so are M1, M3, M4 and, in its first form, M2. M2
passed the first version of the probe, because that version required of the job only that a child be "in a job",
which is true of every child of the launcher. M2b to M7 were added with the requirements that now fail on it.
"""

import pathlib
import subprocess
import sys

WL = pathlib.Path("preck/process/src/windows_lockdown.rs")

NO_JOB = (
    WL,
    "        let job = if self.has(Piece::Job) {\n            Some(put_in_a_job(",
    "        let job = if false {\n            Some(put_in_a_job(",
)
JOB_QUESTION = '        if self.has(Piece::Job) {\n            // Not "is the process in a job"'
NO_LIMITS_ON_THE_WINDOW_SYSTEM = (
    WL,
    "        if window_system {\n            let limits = JOBOBJECT_BASIC_UI_RESTRICTIONS {",
    "        if false {\n            let limits = JOBOBJECT_BASIC_UI_RESTRICTIONS {",
)

MUTANTS = [
    ("restored", []),
    (
        "M1 lockdown token made like restricted (Shape::StartsByItself)",
        [
            (
                WL,
                "Token::Lockdown => Some(restricted_token(Shape::OpensNothing)?),",
                "Token::Lockdown => Some(restricted_token(Shape::StartsByItself)?),",
            ),
        ],
    ),
    ("M2 no job of its own (put_in_a_job skipped in adopt)", [NO_JOB]),
    (
        "M2b no job of its own, and the first process does not ask about the job",
        [
            NO_JOB,
            (
                WL,
                JOB_QUESTION,
                JOB_QUESTION.replace("if self.has(Piece::Job) {", "if self.has(Piece::Job) && entered {"),
            ),
        ],
    ),
    (
        "M2c no job of its own, and neither process asks about the job",
        [
            NO_JOB,
            (WL, JOB_QUESTION, JOB_QUESTION.replace("if self.has(Piece::Job) {", "if false {")),
        ],
    ),
    (
        "M3 starting token never given up",
        [
            (
                WL,
                "        if self.token == Token::Lockdown {\n            step(\n"
                '                "the starting token could not be given up"',
                '        if false {\n            step(\n                "the starting token could not be given up"',
            ),
        ],
    ),
    (
        "M4 child does not lower itself to untrusted",
        [
            (
                WL,
                "        if self.has(Piece::Untrusted) {\n            step(\n"
                '                "the integrity level could not be lowered',
                '        if false {\n            step(\n                "the integrity level could not be lowered',
            ),
        ],
    ),
    ("M5 the job's limits on the window system are not set", [NO_LIMITS_ON_THE_WINDOW_SYSTEM]),
    (
        "M5b the limits on the window system are not set, and nothing in preck-process asks about them",
        [
            NO_LIMITS_ON_THE_WINDOW_SYSTEM,
            (
                WL,
                "        if window_system && self.window_system != LIMITS_ON_THE_WINDOW_SYSTEM {",
                "        if false && window_system && self.window_system != LIMITS_ON_THE_WINDOW_SYSTEM {",
            ),
        ],
    ),
    (
        "M6 two processes at most, and nothing in preck-process asks about the number",
        [
            (
                WL,
                "        limits.BasicLimitInformation.ActiveProcessLimit = 1;",
                "        limits.BasicLimitInformation.ActiveProcessLimit = 2;",
            ),
            (
                WL,
                "LIMITS_OF_A_CHILDS_JOB || self.processes != 1 {",
                "LIMITS_OF_A_CHILDS_JOB || self.processes != 2 {",
            ),
        ],
    ),
    (
        "M7 the child is never put in the job that was made, and neither process asks about the job",
        [
            (
                WL,
                "    let assigned = unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) };",
                "    let assigned = unsafe { i32::from(!job.as_raw_handle().is_null() && !process.is_null()) };",
            ),
            (
                WL,
                "    if !in_a_job(process, job.as_raw_handle())? {\n        return Err(io::Error::other(\n"
                '            "Windows says that the child is not in the job that it was put in",',
                "    if false {\n        return Err(io::Error::other(\n"
                '            "Windows says that the child is not in the job that it was put in",',
            ),
            (WL, JOB_QUESTION, JOB_QUESTION.replace("if self.has(Piece::Job) {", "if false {")),
        ],
    ),
]

summary = []
for name, edits in MUTANTS:
    original = WL.read_text(encoding="utf-8")
    for path, old, new in edits:
        current = path.read_text(encoding="utf-8")
        count = current.count(old)
        if count != 1:
            print(f"mutant|{name}|SETUP ERROR: {count} matches of {old[:60]!r}")
            sys.exit(2)
        path.write_text(current.replace(old, new), encoding="utf-8")
    print(f"===== {name}", flush=True)
    proc = subprocess.run(
        [
            "cargo",
            "test",
            "--locked",
            "-p",
            "preck-process",
            "--test",
            "windows_lockdown",
            "--",
            "--nocapture",
            "--test-threads=1",
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    out = proc.stdout + proc.stderr
    lines = out.splitlines()
    shown = [
        line
        for before, line in zip([""] + lines, lines)
        if not line.startswith("probe|")
        # A child whose Winsock does not start panics in Rust's library; that is an answer of the probe.
        and "winsock.rs" not in line
        and "winsock.rs" not in before
        and (
            "panicked at" in line
            or "assertion" in line
            or "left:" in line
            or "right:" in line
            or line.startswith("test ")
            and ("FAILED" in line or " ok" in line)
            or "test result" in line
            or line.startswith("error")
            or line.startswith("warning: unused")
        )
        and "left: 10107" not in line
        and "right: 0" != line.strip()
    ]
    for line in shown[:30]:
        print("   ", line[:400])
    # What the children said about the job under the two descriptions that have only the job.
    for line in out.splitlines():
        if (
            line.startswith("probe|")
            and ("|low,job|" in line or "|low,job,job-ui|" in line)
            and (
                "limits of the innermost job" in line
                or "|start|" in line
                or "|enter|" in line
                or "the launcher starts the child" in line
                or "|start a program|" in line
                or "|make a desktop|" in line
            )
        ):
            print("   ", line[:300])
    summary.append(f"mutant|{name}|exit {proc.returncode}")
    WL.write_text(original, encoding="utf-8")

print()
for line in summary:
    print(line)
wrong = [line for line in summary[1:] if line.endswith("|exit 0")]
wrong += [line for line in summary[:1] if not line.endswith("|exit 0")]
if wrong:
    print(f"NOT AS EXPECTED: {wrong}")
else:
    print("every broken version fails the probe, and the restored one passes")
sys.exit(1 if wrong else 0)
