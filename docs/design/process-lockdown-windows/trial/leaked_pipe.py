# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""One more broken version for issue #944 (docs/design/process-lockdown-windows.md, section 5.13).

A RECORD. Nothing in the automated checks runs this. It was run as a job by hand (docs/checks.md, "Jobs by hand"),
on Windows Server 2022: the tests of preck-process as they are, which have to pass, and then with a content process
that inherits the write end of one more pipe, which the test of the list of handles has to fail on. The output of
the tests goes through pipes, as in the checks: with the output in a file, a child holds that file.
"""

import os
import pathlib
import subprocess

ROOT = pathlib.Path.cwd()
RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])
LOCKDOWN = ROOT / "preck/process/src/windows_lockdown.rs"

ONE_MORE_PIPE = [
    (
        "        let creation = Creation {\n",
        "        let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());\n"
        "        let attributes = windows_sys::Win32::Security::SECURITY_ATTRIBUTES {\n"
        "            nLength: 24,\n"
        "            lpSecurityDescriptor: ptr::null_mut(),\n"
        "            bInheritHandle: 1,\n"
        "        };\n"
        "        // SAFETY: a broken version for a test: a pipe whose write end is inherited.\n"
        "        #[allow(unsafe_code)]\n"
        "        let ok = unsafe {\n"
        "            windows_sys::Win32::System::Pipes::CreatePipe(&mut read, &mut write, &attributes, 0)\n"
        "        };\n"
        "        assert!(ok != 0);\n"
        "        let mut all_handles = inherited.handles().to_vec();\n"
        "        all_handles.push(write);\n"
        "        let creation = Creation {\n",
    ),
    ("            inherit: inherited.handles(),\n", "            inherit: &all_handles,\n"),
]


def say(line: str) -> None:
    print(line, flush=True)
    with open(RESULTS / "summary.md", "a", encoding="utf-8") as file:
        file.write(line + "\n\n")


def test(name: str) -> None:
    command = ["cargo", "test", "--locked", "-p", "preck-process", "--no-fail-fast", "--", "--nocapture"]
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=ROOT)
    try:
        output, errors = process.communicate(timeout=2400)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], check=False)
        output, errors = process.communicate(timeout=60)
    text = output.decode("utf-8", "replace") + "\n--- standard error\n" + errors.decode("utf-8", "replace")
    (RESULTS / f"{name}.txt").write_text(text, encoding="utf-8")
    say(f"{name}: exit code {process.returncode}")
    lines = text.splitlines()
    for number, line in enumerate(lines):
        if line == "failures:" or "files that cannot be named" in line:
            say("```\n" + "\n".join(part[:300] for part in lines[number : number + 12]) + "\n```")


test("as-it-is")
before = LOCKDOWN.read_bytes()
try:
    text = before.decode("utf-8").replace("\r\n", "\n")
    for old, new in ONE_MORE_PIPE:
        if text.count(old) != 1:
            raise SystemExit(f"not exactly once: {old!r}")
        text = text.replace(old, new)
    LOCKDOWN.write_text(text, encoding="utf-8", newline="\n")
    test("one-more-pipe")
finally:
    LOCKDOWN.write_bytes(before)
