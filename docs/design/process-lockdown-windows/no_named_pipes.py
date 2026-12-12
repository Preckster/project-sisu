# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The tables of section 5.12 of docs/design/process-lockdown-windows.md (issue #272), made from the log of its run.

To check, with nothing but this checkout and Python:

    python3 docs/design/process-lockdown-windows/no_named_pipes.py

It reads the three results files that are kept in `results/` (`no-named-pipes-probe.txt`, `no-named-pipes-broken.txt`
and `no-named-pipes-engine.txt`), compares with them what the prose of section 5.12 relies on (the function
`problems_with` below), makes the five tables of the section from them, and says whether the tables in the document
are those. It exits with 1, saying what differs, if anything does.

To make the results files and the tables from the log of a run of `trial/no-named-pipes.yml`:

    gh run view RUN --repo Preckster/project-sisu --log > run.log
    python3 docs/design/process-lockdown-windows/no_named_pipes.py --log run.log --run RUN --commit COMMIT

If something that the prose relies on is not what the log says, it prints the difference and writes nothing.
Otherwise it writes the results files, and puts the tables into the document, each between its two marks
(`<!-- no_named_pipes.py: NAME -->` and `<!-- no_named_pipes.py: end -->`). No cell of those tables is typed by hand.

`tables.py`, `turned_on.py` and `first_channel.py`, beside this file, do the same for the tables of sections 5.1 to
5.7, of 5.10 and of 5.11.
"""

import argparse
import difflib
import pathlib
import re
import statistics
import sys

HERE = pathlib.Path(__file__).resolve().parent
DOCUMENT = HERE.parent / "process-lockdown-windows.md"
RESULTS = HERE / "results"
REPOSITORY = "https://github.com/Preckster/project-sisu"
PROBE, BROKEN, ENGINE = "no-named-pipes-probe.txt", "no-named-pipes-broken.txt", "no-named-pipes-engine.txt"

# The steps of the job `probe` of `trial/no-named-pipes.yml` whose lines are the probe's, by a part of their names.
STEPS = {"administrator": "The probe (cargo", "other user": "no administrator"}
WHO = {"administrator": "the runner's administrator", "other user": "a user who is no administrator"}

WITHOUT_THE_TOKEN = "lockdown, step 2 without the starting token"
FIRST_SHAPE = "lockdown,untrusted,job,job-ui,policies,no-child,strict-handles"
SECOND_SHAPE = "lockdown,untrusted,job,job-ui,policies,no-new-code,no-win32k,system-fonts,no-child,strict-handles"
AS_SANDBOX = "--sandbox"
# The children of the first table, in its order, and how the table names each.
COLUMNS = {
    "low": "`low`",
    "low,untrusted": "`low,untrusted`",
    "restricted": "`restricted`",
    "restricted,untrusted": "`restricted,untrusted`",
    "lockdown": "`lockdown`",
    "lockdown,untrusted": "`lockdown,untrusted`",
    "appcontainer,profile": "`appcontainer,profile`",
    "lpac,profile": "`lpac,profile`",
    FIRST_SHAPE: "the first shape",
    SECOND_SHAPE: "the second shape",
    AS_SANDBOX: "`--sandbox`",
}
# Under these a child that is started alone can make a channel itself: the token lets it open a pipe by its name.
THE_NAME_IS_ALLOWED = ("low", AS_SANDBOX)

STARTS = "the launcher starts the child"
AT_STEP_TWO = "the start: channels that the child had made when step 2 was done"
BY_NAME = "make a channel as ipc-channel does (a pipe with a name, then open it)"
A_PIPE = "make a pipe with a name"
ASKED = "make a channel (the first process is asked for it)"
FROM_THE_CHILD = "handles from the child to the first process"
HEARS = "the child hears on a channel that it made"
MADE_ITSELF = "channels that the child made itself, each a pipe with a name, in all"
ASKED_FOR = "channels that the child asked the first process for, in all"
# What is kept of a child that the launcher started, in the order of the table, with what the test requires and
# the prose relies on; and what is kept of the same child started alone.
OF_THE_LAUNCHERS: list[tuple[str, str | None]] = [
    (STARTS, "yes"),
    (AT_STEP_TWO, "made itself: 0, asked the first process for: 0"),
    (A_PIPE, None),
    (ASKED, "works"),
    (FROM_THE_CHILD, "ok"),
    (HEARS, "ok"),
    (MADE_ITSELF, "0"),
    (ASKED_FOR, "3"),
]
ALONE = [BY_NAME]
NO_CHANNEL = "refused (error 0x80070005)"

TIME_OF_A_CHILD = "a channel that the child asks the first process for, in microseconds (the mean of 100)"
TIME_HERE = "a channel that the first process makes itself, in microseconds (the mean of 100)"

# What the engine was run under, in the order of its table.
TURNED_ON = "(the pieces that are turned on)"
# The sets of pieces of the engine's run that hold the token of the design.
UNDER_THE_TOKEN = (
    "lockdown",
    "lockdown,untrusted",
    "lockdown,untrusted,job,job-ui,policies,no-child,strict-handles",
    "lockdown,untrusted,job,job-ui,policies,system-fonts,no-child,strict-handles",
)
# The lines of the smoke test that are kept.
SMOKE_LINES = r"\|(smoke: |FAIL |ok  |\s+(could not|expected |run \d|pieces: |integrity levels: |policies that are on))"
# How the log of a page with text under `lockdown` begins: the library of Windows for text was not loaded.
NO_DWRITE = "assertion failed: !dwrite_dll.is_null() (thread Script#1, at "
# What the smoke test says of a page that was not loaded in time.
LATE = "Load timed out"
# The line of item 11 of the work list.
THE_LINE = "got notification for a receiver it doesn't know about"
# What section 5.12 says of single broken versions: a part of the version's name, how many lines of the probe there
# are under it (where the prose says how many), and what a line of them says.
SAID_OF_BROKEN_VERSIONS: list[tuple[str, int | None, list[str]]] = [
    (
        "a child makes its channels itself",
        None,
        [
            'launcher, under `low`, the answer is Some("2") and not "0"',
            'launcher, under `--sandbox`, the answer is Some("2") and not "0"',
            '(the first process is asked for it)|launcher, under `lockdown`, the answer is Some("refused (error 0x80070005)")',
        ],
    ),
    (
        "a child makes the channel for the data of a large message itself",
        None,
        [
            'launcher, under `low`, the answer is Some("1") and not "0"',
            'launcher, under `--sandbox`, the answer is Some("1") and not "0"',
            'handles from the child to the first process|launcher, under `lockdown`, the answer is None and not "ok"',
            'in all|launcher, under `lockdown`, the answer is None and not "0"',
        ],
    ),
    (
        "the child makes one channel more in step 2",
        2,
        [
            'under `restricted` the answer is Some("made itself: 0, asked the first process for: 1")',
            'under `lockdown, step 2 without the starting token` the answer is Some("made itself: 0, asked the first process for: 1")',
        ],
    ),
    (
        "the child makes the channel of step 2 itself",
        2,
        [
            'under `restricted` the answer is Some("made itself: 0, asked the first process for: 1")',
            'under `lockdown, step 2 without the starting token` the answer is Some("made itself: 0, asked the first process for: 1")',
        ],
    ),
    ("does step 2 with the starting token still on its thread", 1, ["the thread's own token when step 2 was done"]),
]
# The three counts of an empty page.
EMPTY_PAGES = ("an empty page, option: sandbox", "an empty page, option: none", "an empty page, under lockdown")

Row = tuple[str, str, str, str, str]


def step_lines(log: str, part_of_job: str, part_of_step: str) -> list[str]:
    """The lines of the steps whose job and name hold the two parts, from a log as `gh run view --log` prints it: the
    job, the step and the line, with tabs between them, and the line begins with the time."""
    lines = []
    for line in log.splitlines():
        parts = line.split("\t", 2)
        if len(parts) < 3 or part_of_job not in parts[0] or part_of_step not in parts[1]:
            continue
        text = parts[2].lstrip("\ufeff")
        if len(text) >= 28 and text[4] == "-" and text[10] == "T" and text[13] == ":":
            text = text.split(" ", 1)[1] if " " in text else ""
        # PowerShell colours some of its own lines.
        lines.append(re.sub(r"\x1b\[[0-9;]*m", "", text))
    return lines


def plain(answer: str) -> str:
    """An answer without what differs from run to run."""
    answer = re.sub(r"process \d+", "process N", answer)
    answer = re.sub(r"\.tmp\w+", ".tmpX", answer)
    answer = re.sub(r"C:\\Users\\[^\\]+\\", r"C:\\Users\\U\\", answer)
    return answer.strip()


def probe_rows(log: str) -> tuple[list[Row], list[str]]:
    """The answers that are kept of the children of the first table and of the child that did step 2 without the
    starting token, what a channel cost each child, for both users, and every line about a requirement that was
    not met."""
    rows: list[Row] = []
    unmet = []
    kept_of_the_launchers = [name for name, _ in OF_THE_LAUNCHERS]
    for who, part in STEPS.items():
        for text in step_lines(log, "probe", part):
            at = text.find("probe-requirement|")
            if at >= 0:
                unmet.append(f"{who}: {text[at:]}")
                continue
            for kind in ("probe|", "probe-time|"):
                at = text.find(kind)
                if at >= 0:
                    break
            else:
                continue
            parts = text[at:].split("|", 4)
            if len(parts) != 5:
                continue
            how, description, name = parts[1], parts[2], parts[3]
            if kind == "probe-time|":
                rows.append((who, "time", description, name, parts[4].strip()))
            elif description in COLUMNS or description == WITHOUT_THE_TOKEN:
                if (how == "launcher" and name in kept_of_the_launchers) or (how == "alone" and name in ALONE):
                    rows.append((who, how, description, name, plain(parts[4])))
    return rows, unmet


def answers_of(rows: list[Row]) -> dict[tuple[str, str, str, str], str]:
    return {(who, how, description, name): answer for who, how, description, name, answer in rows}


# ---------------------------------------------------------------------------------------------- the results files


def probe_file(rows: list[Row], run: str, commit: str) -> str:
    counts = {who: sum(1 for row in rows if row[0] == who) for who in STEPS}
    head = [
        "The probe of the Windows lockdown: the channels of a child that the launcher starts (issue #272).",
        f'Run {REPOSITORY}/actions/runs/{run}, job "The probe, as two users", commit {commit}.',
        f"Answers kept: {counts['administrator']} as {WHO['administrator']}, {counts['other user']} as"
        f" {WHO['other user']}.",
        "",
        "One answer to a line: who ran the probe | how the child was started | the pieces | what was asked or tried |",
        "the answer. Of each child of the first table of section 5.12, and of the child under lockdown that did step",
        "2 of the start without the starting token: what the table shows of the child that the launcher started, and",
        "whether the same child, started alone, could make a channel by itself. Where the second field is `time`, the",
        "answer is what a channel cost, in microseconds; it differs from run to run. The log of the run has every",
        "answer of every description.",
        "",
    ]
    return "\n".join(head + ["|".join(row) for row in rows]) + "\n"


def rows_of_probe_file(text: str) -> list[Row]:
    rows = []
    for line in text.splitlines():
        parts = line.split("|", 4)
        if len(parts) == 5 and parts[0] in STEPS:
            rows.append((parts[0], parts[1], parts[2], parts[3], parts[4]))
    return rows


def broken_file(log: str, run: str, commit: str) -> str:
    """The lines of the jobs `fork` and `broken`: for each broken version, what the tests said, and the rows of the
    two summaries."""
    kept = ["== the fork's tests, as they are and broken"]
    for line in step_lines(log, "The fork's tests", "The fork's tests"):
        if (
            line.startswith(("===== ", "fork|", "the fork's tests pass", "NOT AS EXPECTED"))
            or re.match(r"    test \S+ \.\.\. \w+$", line.rstrip())
            or line.startswith("    test result")
            or ("microseconds" in line and line.startswith("    test "))
            or ("after the kill" in line and line.startswith("    test "))
        ):
            kept.append(plain(line.rstrip()))
    kept += ["", "== tests of preck/process on broken versions of the fork and of preck/process"]
    for line in step_lines(log, "Broken versions", "The broken versions"):
        if line.startswith(
            ("===== ", "    probe-requirement|", "    test result", "broken|", "the tests pass", "NOT AS EXPECTED")
        ) or re.match(r"    thread '\S+' \(\d+\) panicked at ", line):
            kept.append(re.sub(r"' \(\d+\) panicked", "' (N) panicked", plain(line.rstrip())))
    head = [
        "Broken versions of the channels of a child on Windows (issue #272), as the runner's administrator.",
        f'Run {REPOSITORY}/actions/runs/{run}, jobs "The fork\'s tests, as they are and broken" and "Broken versions',
        f'of the channels of a child", commit {commit}. The script is trial/no_named_pipes_broken.py.',
        "",
        "First the tests of our fork of ipc-channel at the pinned commit: as they are, the tests of the topic",
        "`child-channel` alone with what two of them print, and those tests on each broken version of the topic, with",
        "how each ended, and a row for each version at the end. Then tests of preck/process on the code as it is and",
        "on each broken version, of the fork or of preck/process: the probe's lines about what was not as required,",
        "or the place at which a test gave up, and a row for each version at the end.",
        "",
    ]
    return "\n".join(head + kept) + "\n"


def engine_file(log: str, run: str, commit: str) -> str:
    """The lines of the two jobs `engine`: how each run of servoshell ended, what the smoke test said, what the step
    kept of servoshell's log, and the count."""
    kept = ["== as it is"]
    for line in step_lines(log, "(as it is)", "The engine under"):
        line = line.rstrip()
        if line.startswith("engine|"):
            kept.append(line)
        elif line.startswith("engine-smoke|") and re.search(SMOKE_LINES, line):
            kept.append(re.sub(r"/session/[0-9a-f-]+/", "/session/S/", plain(line)))
        elif line.startswith("engine-log|") and not re.search(r"\|\s*\d+: <unknown>$", line):
            kept.append(plain(line)[:400])
    kept += ["", "== counting"]
    for line in step_lines(log, "(counting)", "The channels that each"):
        line = line.rstrip()
        if line.startswith(("engine|", "engine-count|", "engine-count-summary|")):
            kept.append(re.sub(r"first process \d+, child \d+\.", "first process N, child N.", line))
        elif line.startswith("engine-smoke|") and re.search(r"\|(smoke: |FAIL )", line):
            kept.append(plain(line))
    head = [
        "servoshell with the channels of issue #272, as the runner's administrator.",
        f'Run {REPOSITORY}/actions/runs/{run}, jobs "The engine (as it is)" and "The engine (counting)", commit',
        f"{commit}. The second is a build in which the first process notes each request of a child for a channel",
        "(trial/channel_count.py); it differs from the commit in that and in nothing else.",
        "",
        "As it is: for each set of pieces, `servoshell --headless --multiprocess --sandbox --exit about:blank`, with",
        "the pieces named in PRECK_WINDOWS_LOCKDOWN (not set for the first), and how each run ended; where every run",
        "ended with 0, what `preck-headless smoke --sandbox` said; and, under the pieces that are turned on and under",
        "`lockdown`, the same with a page with text from a file in place of the empty page. Of servoshell's log the",
        "step kept the first 5 lines of a run of an empty page that ended with 0, the first 120 of one that did not,",
        "and the first 60 of a run of a page with text, before which it says how many lines the log had. The lines",
        "of a stack that hold no name (`N: <unknown>`) are left out here. Counting: for each content process, the",
        "requests that it had made when it last asked for a channel, and what they come to; the last two are under",
        "the token `lockdown`. Numbers of processes are replaced by N, and those of sessions by S.",
        "",
    ]
    return "\n".join(head + kept) + "\n"


# ------------------------------------------------------------------------------------------------------ the prose


def times(rows: list[Row], who: str) -> tuple[list[int], int | None]:
    """What a channel cost each child that the launcher started, and what one cost the first process itself."""
    of_children = [int(row[4]) for row in rows if row[:2] == (who, "time") and row[3] == TIME_OF_A_CHILD and row[2]]
    here = [int(row[4]) for row in rows if row[:2] == (who, "time") and row[3] == TIME_HERE]
    return of_children, (here[0] if here else None)


def engine_rows(engine: str) -> dict[tuple[str, str], str]:
    """What the job `as it is` says of each set of pieces: how the runs of an empty page and of a page with text
    ended, and how the smoke test ended."""
    said = {}
    for line in engine.split("== counting")[0].splitlines():
        parts = line.split("|")
        if len(parts) == 4 and parts[0] == "engine":
            said[(parts[1], parts[2].split(",")[0])] = parts[3]
    return said


def smoke_said(engine: str) -> dict[str, str]:
    """What the smoke test of the job `as it is` came to under each set of pieces."""
    said = {}
    for line in engine.split("== counting")[0].splitlines():
        parts = line.split("|", 2)
        if parts[0] == "engine-smoke" and len(parts) == 3 and parts[2].startswith("smoke: "):
            said[parts[1]] = parts[2].removeprefix("smoke: ")
    return said


def log_lines(engine: str, what: str) -> dict[str, list[str]]:
    """The lines that the step kept of servoshell's log, for each run of `what` (pieces, then the run)."""
    lines: dict[str, list[str]] = {}
    for line in engine.split("== counting")[0].splitlines():
        parts = line.split("|", 3)
        if parts[0] == "engine-log" and len(parts) == 4 and parts[1] == what:
            lines.setdefault(parts[2], []).append(parts[3])
    return lines


def codes_of(said: str) -> list[str]:
    return said.removeprefix("exit codes: ").split(" ") if said.startswith("exit codes: ") else []


def count_rows(engine: str) -> list[tuple[str, dict[str, str]]]:
    """The summaries of the count: what was run, and the numbers."""
    rows = []
    for line in engine.splitlines():
        parts = line.split("|")
        if parts[0] != "engine-count-summary" or len(parts) not in (3, 5):
            continue
        numbers = {"content processes": parts[2].removeprefix("content processes: ")}
        if len(parts) == 5:
            numbers.update(re.findall(r"(least|median|most|together): ([\d.]+)", parts[4]))
            numbers["first processes"] = parts[3].removeprefix("first processes: ")
        rows.append((parts[1], numbers))
    return rows


def problems_with(rows: list[Row], unmet: list[str], broken: str, engine: str) -> list[str]:
    """What the prose of section 5.12 relies on and the results do not say."""
    problems = [f"a requirement of the probe was not met: {line}" for line in unmet]
    answers = answers_of(rows)
    for who in STEPS:

        def require(how: str, description: str, name: str, required: str, who: str = who) -> None:
            said = answers.get((who, how, description, name))
            if said != required:
                problems.append(f"{who}: {how}: {description}: {name}: {said!r}, not {required!r}")

        for description in list(COLUMNS) + [WITHOUT_THE_TOKEN]:
            # A child that the launcher started has its channels under every token, and made none itself.
            for name, required in OF_THE_LAUNCHERS:
                if required is not None:
                    require("launcher", description, name, required)
            # The same child, started alone, is refused a channel under every token but the plainest.
            if description != WITHOUT_THE_TOKEN:
                allowed = description in THE_NAME_IS_ALLOWED
                require("alone", description, BY_NAME, "works" if allowed else NO_CHANNEL)
        # Under the token of the design a pipe with a name is refused, to the child that has its channels.
        for description in ("lockdown", "lockdown,untrusted", FIRST_SHAPE, SECOND_SHAPE):
            require("launcher", description, A_PIPE, "refused (error 5)")
        of_children, here = times(rows, who)
        if len(of_children) < 20 or here is None:
            problems.append(f"{who}: what a channel cost was said by {len(of_children)} children")
    # The two users gave the same answers; what a channel cost is not an answer.
    for (who, how, description, name), answer in answers.items():
        if who == "administrator" and how != "time" and answers.get(("other user", how, description, name)) != answer:
            other = answers.get(("other user", how, description, name))
            problems.append(f"the two users differ: {how}: {description}: {name}: {answer!r} and {other!r}")

    for kind, least, length in (("fork", 6, 5), ("broken", 10, 6)):
        versions = [line.split("|") for line in broken.splitlines() if line.startswith(f"{kind}|")]
        if len(versions) < least:
            problems.append(f"there are {len(versions)} rows of `{kind}`")
        for row in versions:
            if len(row) != length or row[-1] != "as expected: True":
                problems.append(f"a broken version was not as expected: {'|'.join(row)}")
        if versions and versions[0][1] not in ("as it is", "restored"):
            problems.append(f"the first row of `{kind}` is not the code as it is")

    # What the prose says of single broken versions: the lines of the probe under each.
    lines_under: dict[str, list[str]] = {}
    version = ""
    for line in broken.splitlines():
        if line.startswith("===== "):
            version = line.removeprefix("===== ")
        elif line.startswith("probe-requirement|"):
            lines_under.setdefault(version, []).append(line.strip())
    for part_of_version, count, texts in SAID_OF_BROKEN_VERSIONS:
        found = [lines for version, lines in lines_under.items() if part_of_version in version]
        if len(found) != 1 or (count is not None and len(found[0]) != count):
            problems.append(f"the probe's lines under the broken version {part_of_version!r}: {found}"[:300])
            continue
        for text in texts:
            if not any(text in line for line in found[0]):
                problems.append(f"under the broken version {part_of_version!r} no line says: {text}")

    # As the other user one child fewer says what a channel cost: the one under `low,no-win32k`.
    timed = {
        who: [row[2] for row in rows if row[:2] == (who, "time") and row[3] == TIME_OF_A_CHILD and row[2]]
        for who in STEPS
    }
    missing = list(timed["administrator"])
    for description in timed["other user"]:
        if description in missing:
            missing.remove(description)
    if missing != ["low,no-win32k"]:
        problems.append(f"the children that said what a channel cost as the administrator only: {missing}")
    # What a channel costs: more for a child than for the first process, and under a millisecond for every child.
    dearest = 0
    for who in STEPS:
        of_children, here = times(rows, who)
        if of_children and here is not None:
            dearest = max(dearest, *of_children)
            if min(of_children) <= here or max(of_children) >= 1000:
                problems.append(f"{who}: a channel cost a child {min(of_children)} to {max(of_children)}, and {here}")

    # The engine.
    said = engine_rows(engine)
    smoke = smoke_said(engine)

    def all_ended_with(pieces: str, what: str, code: str) -> None:
        codes = codes_of(said.get((pieces, what), ""))
        if not codes or set(codes) != {code}:
            problems.append(f"the engine under {pieces}: {what}: {said.get((pieces, what))!r}, not all {code}")

    # Under the pieces that are turned on, and under two tokens that are not the design's, everything passes.
    for pieces in (TURNED_ON, "low,untrusted", "restricted"):
        all_ended_with(pieces, "an empty page", "0")
        if said.get((pieces, "the smoke test")) != "exit code 0" or not smoke.get(pieces, "").endswith(" 0 failed"):
            problems.append(f"the engine under {pieces}: the smoke test: {smoke.get(pieces)!r}")
    all_ended_with(TURNED_ON, "a page with text", "0")
    # Under the token of the design an empty page opens, and no check of the smoke test passes.
    for pieces in UNDER_THE_TOKEN:
        all_ended_with(pieces, "an empty page", "0")
        if not smoke.get(pieces, "").startswith("0 passed, "):
            problems.append(f"the engine under {pieces}: the smoke test: {smoke.get(pieces)!r}")
    # A page with text under `lockdown`: exit code 1, and the log begins with the library that was not loaded.
    all_ended_with("lockdown", "a page with text", "1")
    logs = log_lines(engine, "lockdown, a page with text")
    for run, lines in logs.items():
        if len(lines) < 2 or not lines[0].startswith("lines in the log: ") or not lines[1].startswith(NO_DWRITE):
            problems.append(f"a page with text under lockdown, {run}: the log begins {lines[:2]!r}")
    if len(logs) != 3 or {lines[0] for lines in logs.values()} != {"lines in the log: 168"}:
        problems.append(f"a page with text under lockdown: the logs are {[lines[:1] for lines in logs.values()]}")
    # The same page under the pieces that are turned on left nothing in the log.
    logs = log_lines(engine, f"{TURNED_ON}, a page with text")
    if len(logs) != 3 or {tuple(lines) for lines in logs.values()} != {("lines in the log: 0",)}:
        problems.append(f"a page with text under the pieces that are turned on: the logs are {logs}")
    # Under the token every check of the smoke test says that the page was not loaded in time.
    for pieces in UNDER_THE_TOKEN:
        late = sum(1 for line in engine.splitlines() if line.startswith(f"engine-smoke|{pieces}|") and LATE in line)
        if late != 9:
            problems.append(f"the smoke test under {pieces}: {late} lines say {LATE!r}")
    # The line about a receiver came with the token of the design and without it.
    with_the_line = {
        pieces: sum(1 for lines in log_lines(engine, pieces).values() if any(THE_LINE in line for line in lines))
        for pieces in (TURNED_ON, *UNDER_THE_TOKEN)
    }
    if not with_the_line[TURNED_ON] or not any(with_the_line[pieces] for pieces in UNDER_THE_TOKEN):
        problems.append(f"the line about a receiver came: {with_the_line}")

    # The count: an empty page is the same number of channels with --sandbox, without it and under `lockdown`; the
    # smoke test has content processes with and without --sandbox; a page with text under `lockdown` asked for some.
    counted = dict(count_rows(engine))
    empty = [counted.get(name, {}) for name in EMPTY_PAGES]
    numbers = {(row.get("least"), row.get("most")) for row in empty}
    if len(numbers) != 1 or None in next(iter(numbers)) or len({*next(iter(numbers))}) != 1:
        problems.append(f"the count of an empty page differs: {empty}")
    for name in ("the smoke test, option: sandbox", "the smoke test, option: none", "a page with text, under lockdown"):
        if int(counted.get(name, {}).get("content processes", "0")) < 1 or "least" not in counted.get(name, {}):
            problems.append(f"the count has no content process of: {name}")
    text = counted.get("a page with text, under lockdown", {})
    if not int(text.get("most", "0")) < int(empty[0].get("least", "0")):
        problems.append(f"a page with text under lockdown asked for {text}, an empty page for {empty[0]}")
    # The most channels of one content process, at the most that a channel cost a child of the probe: under a
    # hundredth of a second.
    most = max((int(row.get("most", "0")) for row in counted.values()), default=0)
    if not 0 < most * dearest < 10_000:
        problems.append(f"{most} channels at {dearest} microseconds are not under a hundredth of a second")
    return problems


# ----------------------------------------------------------------------------------------------------- the tables


def cell(answer: str | None) -> str:
    if answer is None:
        return "not reached"
    answer = {"works": "yes", "made itself: 0, asked the first process for: 0": "none"}.get(answer, answer)
    refused = re.fullmatch(r"refused \(error (\w+)\)", answer)
    if refused:
        return f"no ({refused.group(1)})"
    return answer.replace("|", "\\|")


def table_of_channels(rows: list[Row]) -> list[str]:
    answers = answers_of(rows)
    out = [
        "| What the child tried, or says | " + " | ".join(COLUMNS.values()) + " |",
        "| --- |" + " --- |" * len(COLUMNS),
    ]
    for how, names in (("alone", ALONE), ("launcher", [name for name, _ in OF_THE_LAUNCHERS])):
        for name in names:
            cells = [cell(answers.get(("administrator", how, description, name))) for description in COLUMNS]
            where = "started alone" if how == "alone" else "started by the launcher"
            out.append(f"| {where}: {name} | " + " | ".join(cells) + " |")
    return out


def table_of_cost(rows: list[Row]) -> list[str]:
    out = [
        "| Who ran the probe | A channel that the first process makes itself | A channel that a child asks the first"
        " process for: the least, the median and the most of the children |",
        "| --- | --- | --- |",
    ]
    for who in STEPS:
        of_children, here = times(rows, who)
        out.append(
            f"| {WHO[who]} | {here} microseconds | {min(of_children)}, {statistics.median(of_children):g} and"
            f" {max(of_children)} microseconds, of {len(of_children)} children |"
        )
    return out


def table_of_count(engine: str) -> list[str]:
    out = [
        "| What was run | Content processes | Channels that one asked for: the least, the median, the most"
        " | Together |",
        "| --- | --- | --- | --- |",
    ]
    names = {
        "an empty page, option: sandbox": "an empty page, three times, with `--sandbox`",
        "an empty page, option: none": "an empty page, three times, without it",
        "the smoke test, option: sandbox": "`preck-headless smoke --sandbox`",
        "the smoke test, option: none": "`preck-headless smoke`",
        "an empty page, under lockdown": "an empty page, three times, with `--sandbox` under the token `lockdown`",
        "a page with text, under lockdown": "a page with text, three times, with `--sandbox` under the token `lockdown`",
    }
    for name, numbers in count_rows(engine):
        out.append(
            f"| {names[name]} | {numbers['content processes']} | {numbers.get('least', '')},"
            f" {numbers.get('median', '')}, {numbers.get('most', '')} | {numbers.get('together', '')} |"
        )
    return out


def ended(said: str | None) -> str:
    """How the runs of a page ended, in words."""
    codes = codes_of(said or "")
    if not codes:
        return "not run"
    return ", ".join(f"exit code {code}, {codes.count(code)} times of {len(codes)}" for code in sorted(set(codes)))


def table_of_engine(engine: str) -> list[str]:
    said = engine_rows(engine)
    smoke = smoke_said(engine)
    out = [
        "| The pieces | An empty page | Of those runs, with the line about a receiver | The smoke test"
        " | A page with text |",
        "| --- | --- | --- | --- | --- |",
    ]
    for pieces in dict.fromkeys(pieces for pieces, _ in said):
        with_the_line = sum(
            1 for lines in log_lines(engine, pieces).values() if any(THE_LINE in line for line in lines)
        )
        name = "the pieces that are turned on (the variable not set)" if pieces == TURNED_ON else f"`{pieces}`"
        out.append(
            f"| {name} | {ended(said.get((pieces, 'an empty page')))} | {with_the_line}"
            f" | {smoke.get(pieces, 'not run')} | {ended(said.get((pieces, 'a page with text')))} |"
        )
    return out


def table_of_broken(broken: str) -> list[str]:
    out = ["| Broken version | The tests that were run | How they ended | What failed |", "| --- | --- | --- | --- |"]
    for line in broken.splitlines():
        parts = line.split("|")
        if parts[0] == "fork" and len(parts) == 5:
            name, target, ended, what = f"the fork: {parts[1]}", "the fork's tests of the topic", parts[2], parts[3]
            if parts[1] == "as it is":
                target = "the fork's tests, all of them"
        elif parts[0] == "broken" and len(parts) == 6:
            name, ended, what = parts[1], parts[3], parts[4]
            target = {
                "windows_lockdown": "the probe",
                "windows_token": "the tests of the test token",
                "the unit tests": "the unit tests of `preck/process`",
            }.get(parts[2], parts[2])
            if name == "restored":
                name = "`preck/process` and the fork, as they are"
        else:
            continue
        ended = {"exit 0": "passed", "exit 101": "failed"}.get(ended, ended)
        if what.startswith("passed: ") or what in ("failed: nothing", "lines about: nothing"):
            what = "nothing"
        elif what.startswith("failed: "):
            what = ", ".join(f"`{test}`" for test in what.removeprefix("failed: ").split(", "))
        elif what.startswith("lines about: "):
            what = f"the probe, with lines about: {what.removeprefix('lines about: ')}"
        out.append(f"| {name} | {target} | {ended} | {what} |")
    return out


def with_tables(document: str, tables: dict[str, list[str]]) -> str:
    for name, lines in tables.items():
        start, end = f"<!-- no_named_pipes.py: {name} -->", "<!-- no_named_pipes.py: end -->"
        if document.count(start) != 1:
            raise ValueError(f"the document has the mark of the table {name!r} {document.count(start)} times")
        head, rest = document.split(start, 1)
        _, tail = rest.split(end, 1)
        document = head + start + "\n" + "\n".join(lines) + "\n" + end + tail
    return document


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--log", help="the log of a run of trial/no-named-pipes.yml")
    parser.add_argument("--run", help="the number of that run")
    parser.add_argument("--commit", help="the commit that it ran on")
    arguments = parser.parse_args()
    if arguments.log and not (arguments.run and arguments.commit):
        parser.error("a log needs --run and --commit")

    def read(name: str) -> str:
        path = RESULTS / name
        return path.read_text(encoding="utf-8") if path.exists() else ""

    texts = {name: read(name) for name in (PROBE, BROKEN, ENGINE)}
    unmet: list[str] = []
    if arguments.log:
        log = pathlib.Path(arguments.log).read_text(encoding="utf-8", errors="replace")
        rows, unmet = probe_rows(log)
        texts[PROBE] = probe_file(rows, arguments.run, arguments.commit)
        if rows_of_probe_file(texts[PROBE]) != rows:
            print("the results file of the probe does not read back to what the log held")
            return 1
        texts[BROKEN] = broken_file(log, arguments.run, arguments.commit)
        texts[ENGINE] = engine_file(log, arguments.run, arguments.commit)

    rows = rows_of_probe_file(texts[PROBE])
    problems = problems_with(rows, unmet, texts[BROKEN], texts[ENGINE])
    if problems:
        print(f"{len(problems)} things that section 5.12 relies on are not what the results say; nothing was written:")
        for problem in problems:
            print("  ", problem)
        return 1

    tables = {
        "channels": table_of_channels(rows),
        "cost": table_of_cost(rows),
        "count": table_of_count(texts[ENGINE]),
        "engine": table_of_engine(texts[ENGINE]),
        "broken": table_of_broken(texts[BROKEN]),
    }
    document = DOCUMENT.read_text(encoding="utf-8")
    made = with_tables(document, tables)
    if arguments.log:
        for name in (PROBE, BROKEN, ENGINE):
            (RESULTS / name).write_text(texts[name], encoding="utf-8")
        DOCUMENT.write_text(made, encoding="utf-8")
        print("wrote the results and the tables of section 5.12")
        return 0
    if made != document:
        print("the tables of section 5.12 are not the ones that the results give:")
        diff = difflib.unified_diff(document.splitlines(), made.splitlines(), "the document", "from the results", n=0)
        for line in list(diff)[:60]:
            print("  ", line)
        return 1
    print(f"section 5.12: {len(rows)} answers of the probe, and the five tables are the ones that the results give")
    return 0


if __name__ == "__main__":
    sys.exit(main())
