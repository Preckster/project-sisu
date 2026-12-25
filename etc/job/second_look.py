# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1566: the second look at the handles, as it is and with one rule taken out at a time.

import os
import pathlib
import re
import subprocess

ROOT = pathlib.Path.cwd()
RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])
SMOKE = "preck/headless/src/smoke.rs"
LIST = "preck/process/test-support/windows_handle_list.rs"


def say(line: str) -> None:
    print(line, flush=True)
    with open(RESULTS / "summary.md", "a", encoding="utf-8") as file:
        file.write(line + "\n\n")


def run(name: str, command: list[str]) -> str:
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=ROOT)
    try:
        output, _ = process.communicate(timeout=1500)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], check=False)
        output, _ = process.communicate(timeout=60)
    (RESULTS / f"{name}.txt").write_bytes(output)
    say(f"{name}: exit code {process.returncode}")
    return output.decode("utf-8", errors="replace")


def rules(name: str) -> None:
    text = run(name, ["cargo", "test", "--locked", "-p", "preck-process", "--test", "windows_handle_rules"])
    wanted = [line for line in text.splitlines() if re.search(r"^test |test result|^error", line)]
    say("```\n" + "\n".join(wanted)[:3000] + "\n```")


def build(*extra: str) -> None:
    command = ["cmd", "/c", "mach.bat", "build", "--media-stack", "dummy", "--locked", *extra]
    if subprocess.run(command, cwd=ROOT, check=False).returncode != 0:
        raise SystemExit("the build failed")


def smoke(name: str) -> None:
    build("-p", "preck-headless")
    text = run(name, [str(ROOT / "target/debug/preck-headless.exe"), "smoke", "--sandbox"])
    lines = [line for line in text.splitlines() if "handle|" not in line]
    for number, line in enumerate(lines):
        if "written list" in line:
            say("```\n" + "\n".join(part[:300] for part in lines[number : number + 12]) + "\n```")
        if line.startswith("smoke:"):
            say(line)


def broken(name: str, file: str, changes: list[tuple[str, str]], check) -> None:
    path = ROOT / file
    before = path.read_bytes()
    try:
        text = before.decode("utf-8").replace("\r\n", "\n")
        for old, new in changes:
            if text.count(old) != 1:
                say(f"{name}: NOT APPLIED, not exactly once: {old!r}")
                return
            text = text.replace(old, new)
        path.write_text(text, encoding="utf-8", newline="\n")
        check(name)
    finally:
        path.write_bytes(before)


rules("rules-as-they-are")
broken("never-listed-again", LIST, [("Ok(vec![held, look()?])", "Ok(vec![held])")], rules)
broken(
    "first-listing-dropped",
    LIST,
    [(".flat_map(|held| not_as_listed(under, held, more))", ".flat_map(|_| Vec::<String>::new())")],
    rules,
)
broken(
    "wil-every-right",
    LIST,
    [("0x10_0001,\n    ),", "0x1f_0001,\n    ),"), ("0x10_0003,\n    ),", "0x1f_0003,\n    ),")],
    rules,
)
broken(
    "own-section-may-be-a-file",
    LIST,
    [('handle.kind == "Section" && handle.memory_only != Some(true) => {\n                "is not', 'handle.kind == "no such kind" => {\n                "is not')],
    rules,
)

build()
smoke("as-it-is")
broken(
    "no-navigation",
    SMOKE,
    [
        (
            'let first = look_at_the_handles(&run)?;\n        let url = server.url("/cross-site-frame.html");',
            'let first = look_at_the_handles(&run)?;\n        let url = server.url(&format!("/{page}.html"));',
        ),
        ('if !shown.text.contains("the frame of another site loaded") {', "if shown.text.is_empty() {"),
    ],
    smoke,
)
broken(
    "nothing-compared",
    SMOKE,
    [("between.push((other, pid, held));", "let _ = (other, held);")],
    smoke,
)
broken("compared-with-itself", SMOKE, [("held_with(pid, other, &name)?", "held_with(pid, pid, &name)?")], smoke)
