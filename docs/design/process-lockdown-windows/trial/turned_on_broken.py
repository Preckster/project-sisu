# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Broken versions of what `--sandbox` is on Windows (issue #270), each of which the probe has to fail on.

A RECORD. Nothing in the automated checks runs this. It is the script that the job `broken` of `trial/turned-on.yml`
ran on a scratch branch (docs/design/process-lockdown-windows.md, section 5.10). To run it again, see the head of that
file; it is run from the root of the checkout, on Windows.

`--sandbox` puts seven pieces on a content process (`WindowsLockdown::TURNED_ON`). The probe starts a child as
`--sandbox` does and requires of each piece an answer that only that piece gives; an answer that is not as required
is printed on a line that begins `probe-requirement|`, with the piece's name after it. Each broken version here is one
or more replacements of text in preck/process/src/windows_lockdown.rs, of three kinds:

* T: a piece's name is taken out of the list, and nothing else is changed. This is what "the piece is removed" means
  for a reader of the list. For `low` it removes nothing: it is the token that a description has when it names none,
  so the list without the name is the same lockdown, and the probe has to pass on it. What shows `low` is the kinds
  L and I.
* L: the piece stays in the list, and the code that puts it on a child is taken out. The lockdown asks Windows about
  each piece before the child runs and in the child, so here it is the lockdown that stops the start, and the probe
  sees a child that the launcher did not start.
* I: as L, and the lockdown's own question about the piece is taken out as well, so that only the probe is left to
  notice.

The probe (`cargo test -p preck-process --test windows_lockdown`) is run on each. It has to pass on the code as it is
and on the list without `low`, and to fail on every other one, and among its `probe-requirement|` lines has to be one
of the piece that was broken (for the kind L, and for a list that means nothing, the line that says that the launcher
did not start the child). If a replacement no longer matches the code exactly once, the script stops and says so: the
list has to follow the code.

The output of each run goes to a file and not to a pipe: a broken version can leave a child of the probe behind, which
would hold a pipe open after the test has ended.
"""

import pathlib
import subprocess
import sys

WL = pathlib.Path("preck/process/src/windows_lockdown.rs")
OUTPUT = pathlib.Path("target/broken-version-output.txt")
PIECES = ["low", "job", "job-ui", "policies", "system-fonts", "no-child", "strict-handles"]
# How the list stands in the code: the only line of the file that is this text.
LIST = '        "{}";'
# The line of `probe-requirement|` that says that the launcher did not start the child.
NOT_STARTED = "the transport|the launcher starts the child"


def without(*taken_out: str) -> tuple[pathlib.Path, str, str]:
    """The replacement that takes names out of the list of the pieces that are turned on."""
    left = [piece for piece in PIECES if piece not in taken_out]
    return (WL, LIST.format(",".join(PIECES)), LIST.format(",".join(left)))


# The lockdown's own questions, each taken out by a condition that is never true.
NO_QUESTION_ABOUT_THE_LEVEL = (WL, "        if level != expected {", "        if false && level != expected {")
POLICY_QUESTION = "            if self.has(policy.piece) && (entered || !on_the_child_only) {"
NO_QUESTION_ABOUT_POLICIES = (WL, POLICY_QUESTION, POLICY_QUESTION.replace("if self", "if false && self"))
JOB_QUESTION = '        if self.has(Piece::Job) {\n            // Not "is the process in a job"'
NO_QUESTION_ABOUT_THE_JOB = (WL, JOB_QUESTION, JOB_QUESTION.replace("if self.has(Piece::Job) {", "if false {"))
NO_QUESTION_ABOUT_THE_WINDOW_SYSTEM = (
    WL,
    "        if window_system && self.window_system != LIMITS_ON_THE_WINDOW_SYSTEM {",
    "        if false && window_system && self.window_system != LIMITS_ON_THE_WINDOW_SYSTEM {",
)

# The code that puts each piece on a child, taken out.
NOT_LOW = (
    WL,
    "    let token = copy_of(&own, TokenPrimary)?;\n    set_integrity_level(&token, WinLowLabelSid)?;\n",
    "    let token = copy_of(&own, TokenPrimary)?;\n",
)
NO_JOB = (
    WL,
    "        let job = if self.has(Piece::Job) {\n            Some(put_in_a_job(",
    "        let job = if false {\n            Some(put_in_a_job(",
)
NO_LIMITS_ON_THE_WINDOW_SYSTEM = (
    WL,
    "        if window_system {\n            let limits = JOBOBJECT_BASIC_UI_RESTRICTIONS {",
    "        if false {\n            let limits = JOBOBJECT_BASIC_UI_RESTRICTIONS {",
)
NO_POLICIES = (
    WL,
    "        if self.has(Piece::Policies) {\n            first |= at_creation::IMAGES_ARE_ALWAYS_MOVED |",
    "        if false {\n            first |= at_creation::IMAGES_ARE_ALWAYS_MOVED |",
)
NO_SYSTEM_FONTS = (
    WL,
    "        if self.has(Piece::SystemFonts) {\n            first |= at_creation::SYSTEM_FONTS_ONLY;",
    "        if false {\n            first |= at_creation::SYSTEM_FONTS_ONLY;",
)
NO_NO_CHILD = (
    WL,
    "            no_child_processes: self.has(Piece::NoChild),",
    "            no_child_processes: false,",
)
NO_STRICT_HANDLES = (
    WL,
    '        if self.has(Piece::StrictHandles) {\n            step(\n                "strict handle checks could not be',
    '        if false {\n            step(\n                "strict handle checks could not be',
)
THE_TEST_TOKEN_AGAIN = (
    WL,
    "        None => match WindowsLockdown::from_description(WindowsLockdown::TURNED_ON) {\n"
    "            Ok(lockdown) => Arc::new(lockdown),\n"
    "            Err(error) => Arc::new(Unusable(format!(\n"
    '                "the pieces that are turned on cannot be used: {error}"\n'
    "            ))),\n"
    "        },\n",
    "        None => Arc::new(WindowsTestToken),\n",
)

# Each broken version: its name, its replacements, and the piece of which a `probe-requirement|` line has to come
# (or the line that says that the launcher did not start the child).
BROKEN = [
    ("restored", [], None),
    (
        "T low: the name is taken out, which changes nothing: a description that names no token has this one",
        [without("low")],
        None,
    ),
    ("T job-ui: the name is taken out of the list", [without("job-ui")], "job-ui"),
    ("T policies: the name is taken out of the list", [without("policies")], "policies"),
    ("T system-fonts: the name is taken out of the list", [without("system-fonts")], "system-fonts"),
    ("T no-child: the name is taken out of the list", [without("no-child")], "no-child"),
    ("T strict-handles: the name is taken out of the list", [without("strict-handles")], "strict-handles"),
    (
        "T job: the name is taken out, and `job-ui` is left, which means nothing without it",
        [without("job")],
        NOT_STARTED,
    ),
    ("T job and job-ui: both names are taken out of the list", [without("job", "job-ui")], "job"),
    ("T the list is not used: `--sandbox` is the test token of #91 again", [THE_TEST_TOKEN_AGAIN], NOT_STARTED),
    ("L low: the token is not lowered, and the lockdown asks", [NOT_LOW], NOT_STARTED),
    ("L job: no job is made, and the lockdown asks", [NO_JOB], NOT_STARTED),
    ("L job-ui: the limits are not set, and the lockdown asks", [NO_LIMITS_ON_THE_WINDOW_SYSTEM], NOT_STARTED),
    ("L policies: the policies are not given, and the lockdown asks", [NO_POLICIES], NOT_STARTED),
    ("L system-fonts: the policy is not given, and the lockdown asks", [NO_SYSTEM_FONTS], NOT_STARTED),
    ("L no-child: the attribute is not given, and the lockdown asks", [NO_NO_CHILD], NOT_STARTED),
    ("L strict-handles: the child does not turn them on, and the lockdown asks", [NO_STRICT_HANDLES], NOT_STARTED),
    ("I low: the token is not lowered, and nobody asks", [NOT_LOW, NO_QUESTION_ABOUT_THE_LEVEL], "low"),
    ("I job: no job is made, and nobody asks", [NO_JOB, NO_QUESTION_ABOUT_THE_JOB], "job"),
    (
        "I job-ui: the limits are not set, and nobody asks",
        [NO_LIMITS_ON_THE_WINDOW_SYSTEM, NO_QUESTION_ABOUT_THE_WINDOW_SYSTEM],
        "job-ui",
    ),
    ("I policies: the policies are not given, and nobody asks", [NO_POLICIES, NO_QUESTION_ABOUT_POLICIES], "policies"),
    (
        "I system-fonts: the policy is not given, and nobody asks",
        [NO_SYSTEM_FONTS, NO_QUESTION_ABOUT_POLICIES],
        "system-fonts",
    ),
    ("I no-child: the attribute is not given, and nobody asks", [NO_NO_CHILD, NO_QUESTION_ABOUT_POLICIES], "no-child"),
    (
        "I strict-handles: the child does not turn them on, and nobody asks",
        [NO_STRICT_HANDLES, NO_QUESTION_ABOUT_POLICIES],
        "strict-handles",
    ),
]


def run_the_probe() -> tuple[str, str]:
    """Run the probe, and return how it ended and what it printed."""
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    with OUTPUT.open("w", encoding="utf-8") as output:
        process = subprocess.Popen(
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
            stdout=output,
            stderr=subprocess.STDOUT,
        )
        try:
            ended = f"exit {process.wait(timeout=1500)}"
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(process.pid)], capture_output=True, check=False)
            process.wait()
            ended = "ended by this script after 25 minutes"
    # A child of the probe that a broken version left behind.
    subprocess.run(
        ["taskkill", "/F", "/IM", "preck-process-windows-lockdown-child.exe"], capture_output=True, check=False
    )
    return ended, OUTPUT.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n")


def main() -> int:
    summary = []
    wrong = []
    for name, edits, expected in BROKEN:
        original = WL.read_bytes()
        for path, old, new in edits:
            current = path.read_text(encoding="utf-8").replace("\r\n", "\n")
            count = current.count(old)
            if count != 1:
                print(f"broken|{name}|SETUP ERROR: {count} matches of {old[:70]!r}")
                WL.write_bytes(original)
                return 2
            path.write_text(current.replace(old, new), encoding="utf-8", newline="\n")
        print(f"===== {name}", flush=True)
        ended, out = run_the_probe()
        WL.write_bytes(original)

        lines = out.splitlines()
        required = [line[line.index("probe-requirement|") :] for line in lines if "probe-requirement|" in line]
        for line in required:
            print("   ", line[:400])
        shown = [
            line
            for before, line in zip([""] + lines, lines)
            if "probe|" not in line
            and "probe-requirement|" not in line
            # A child whose Winsock does not start panics in Rust's library; that is an answer of the probe.
            and "winsock.rs" not in line
            and "winsock.rs" not in before
            and "left: 10107" not in line
            and line.strip() != "right: 0"
            and (
                "panicked at" in line
                or "assertion" in line
                or "left:" in line
                or "right:" in line
                or (line.startswith("test ") and ("FAILED" in line or " ok" in line))
                or "test result" in line
                or line.startswith("error")
            )
        ]
        for line in shown[:20]:
            print("   ", line[:400])
        # What the child that was started as `--sandbox` starts it said of the pieces.
        for line in lines:
            if "probe|launcher|--sandbox|" in line and (
                "the launcher starts the child" in line
                or "integrity level" in line
                or "limits of the innermost job" in line
                or "from outside: policy:" in line
            ):
                print("   ", line[line.index("probe|") :][:300])

        pieces = sorted({line.split("|")[1] for line in required})
        if expected is None:
            as_expected = ended == "exit 0" and not required
        elif expected == NOT_STARTED:
            as_expected = ended not in ("exit 0",) and any(NOT_STARTED in line for line in required)
        else:
            as_expected = ended not in ("exit 0",) and expected in pieces
        row = f"broken|{name}|{ended}|lines about: {', '.join(pieces) or 'nothing'}|as expected: {as_expected}"
        summary.append(row)
        if not as_expected:
            wrong.append(row)

    print()
    for row in summary:
        print(row)
    if wrong:
        print(f"NOT AS EXPECTED: {len(wrong)}")
        for row in wrong:
            print(row)
        return 1
    print("every broken version fails the probe on its own piece; the code as it is and the list without `low` pass")
    return 0


if __name__ == "__main__":
    sys.exit(main())
