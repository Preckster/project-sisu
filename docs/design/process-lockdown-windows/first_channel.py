# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The tables of section 5.11 of docs/design/process-lockdown-windows.md (issue #271), made from the log of its run.

To check, with nothing but this checkout and Python:

    python3 docs/design/process-lockdown-windows/first_channel.py

It reads the two results files that are kept in `results/` (`first-channel-probe.txt` and `first-channel-broken.txt`),
compares with them what the prose of section 5.11 relies on (the function `problems_with` below), makes the three
tables of the section from them, and says whether the tables in the document are those. It exits with 1, saying what
differs, if anything does.

To make the results files and the tables from the log of a run of `trial/first-channel.yml`:

    gh run view RUN --repo Preckster/project-sisu --log > run.log
    python3 docs/design/process-lockdown-windows/first_channel.py --log run.log --run RUN --commit COMMIT

If something that the prose relies on is not what the log says, it prints the difference and writes nothing.
Otherwise it writes the results files, and puts the tables into the document, each between its two marks
(`<!-- first_channel.py: NAME -->` and `<!-- first_channel.py: end -->`). No cell of those tables is typed by hand.

`tables.py` and `turned_on.py`, beside this file, do the same for the tables of sections 5.1 to 5.7 and of 5.10.
"""

import argparse
import difflib
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
DOCUMENT = HERE.parent / "process-lockdown-windows.md"
RESULTS = HERE / "results"
REPOSITORY = "https://github.com/Preckster/project-sisu"
PROBE, BROKEN = "first-channel-probe.txt", "first-channel-broken.txt"

# The steps of the job `probe` of `trial/first-channel.yml` whose lines are the probe's, by a part of their names.
STEPS = {"administrator": "The probe (cargo", "other user": "no administrator"}
WHO = {"administrator": "the runner's administrator", "other user": "a user who is no administrator"}

WITHOUT_THE_TOKEN = "lockdown, step 2 without the starting token"
# The tokens under which a child is started by the launcher, in the order of the first table; and the two that do
# not start at all, for the reason of section 5.5: an AppContainer without a registered profile.
TOKENS = [
    "low",
    "low,untrusted",
    "restricted",
    "restricted,untrusted",
    "lockdown",
    "lockdown,untrusted",
    "appcontainer,profile",
    "lpac,profile",
]
NO_PROFILE = ["appcontainer", "lpac"]

STARTS = "the launcher starts the child"
A_CHANNEL = "make a channel as ipc-channel does (a pipe with a name, then open it)"
TO_THE_CHILD = "handles from the first process to the child"
FROM_THE_CHILD = "handles from the child to the first process"
HEARS = "the child hears on a channel that it made"
# The rows of the first table, and what is kept of every child but the two whose every answer is kept.
TRANSPORT = [STARTS, A_CHANNEL, TO_THE_CHILD, FROM_THE_CHILD, HEARS]
# Every answer is kept of the child under `restricted`, which the launcher did not start before, and of the child
# that did step 2 without the starting token.
KEPT_WHOLE = ("restricted", WITHOUT_THE_TOKEN)

NO_CHANNEL = "refused (error 0x80070005)"
CANNOT_MAKE_THEM = "none: the child could not make them"

# What the child that did step 2 without the starting token says, in the order of the second table, with the answer
# that the test requires (`not_as_required_of_the_start` in preck/process/tests/windows_lockdown.rs) and the prose
# relies on.
AT_STEP_TWO: list[tuple[str, str]] = [
    ("the start: the thread's own token when the program began", "has one"),
    ("the start: the starting token is taken off before step 2", "works"),
    ("the start: the thread's own token when step 2 was done", "none (error 1008)"),
    ("the start: the starting token is put back before `enter`", "works"),
    (STARTS, "yes"),
    ("from outside: restricted token", "yes"),
    ("about: token", "cannot be read (error 5)"),
    (A_CHANNEL, NO_CHANNEL),
    (TO_THE_CHILD, "ok"),
]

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
    """The answers that are kept of the children that the launcher started, for both users, and every line about a
    requirement that was not met."""
    rows: list[Row] = []
    unmet = []
    for who, part in STEPS.items():
        for text in step_lines(log, "probe", part):
            at = text.find("probe-requirement|")
            if at >= 0:
                unmet.append(f"{who}: {text[at:]}")
                continue
            at = text.find("probe|launcher|")
            if at < 0:
                continue
            parts = text[at:].split("|", 4)
            if len(parts) != 5:
                continue
            description, name = parts[2], parts[3]
            if description in KEPT_WHOLE or (description in TOKENS + NO_PROFILE and name in TRANSPORT):
                rows.append((who, parts[1], description, name, plain(parts[4])))
    return rows, unmet


def answers_of(rows: list[Row]) -> dict[tuple[str, str, str], str]:
    return {(who, description, name): answer for who, _, description, name, answer in rows}


# ---------------------------------------------------------------------------------------------- the results files


def probe_file(rows: list[Row], run: str, commit: str) -> str:
    counts = {who: sum(1 for row in rows if row[0] == who) for who in STEPS}
    head = [
        "The probe of the Windows lockdown: the start of a child that the launcher starts (issue #271).",
        f'Run {REPOSITORY}/actions/runs/{run}, job "The probe, as two users", commit {commit}.',
        f"Answers kept: {counts['administrator']} as {WHO['administrator']}, {counts['other user']} as"
        f" {WHO['other user']}.",
        "",
        "One answer to a line: who ran the probe | how the child was started | the pieces | what was asked or tried |",
        "the answer. Only children that the launcher started are kept here. Of each token, what the first table of",
        "section 5.11 shows; of the child under restricted, and of the child under lockdown that did step 2 of the",
        "start without the starting token, every answer. The log of the run has those of every description. Numbers",
        "of processes, names of temporary files and the user's folder are replaced by N, X and U.",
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
        ):
            kept.append(plain(line.rstrip()))
    kept += ["", "== the probe on broken versions of the start"]
    for line in step_lines(log, "Broken versions", "The broken versions"):
        if line.startswith(
            (
                "===== ",
                "    probe-requirement|",
                "    probe|launcher|",
                "    test result",
                "broken|",
                "the probe passes",
            )
        ) or line.startswith("NOT AS EXPECTED"):
            kept.append(plain(line.rstrip()))
    head = [
        "Broken versions of the start of a child on Windows (issue #271), as the runner's administrator.",
        f'Run {REPOSITORY}/actions/runs/{run}, jobs "The fork\'s tests, as they are and broken" and "Broken versions',
        f'of the start", commit {commit}. The script is trial/first_channel_broken.py.',
        "",
        "First the tests of our fork of ipc-channel at the pinned commit: as they are, and on each broken version of",
        "the topic `receiver-handle`, with the tests of the topic and how each ended, and a row for each version at",
        "the end. Then the probe on each broken version of preck/process: its lines about what was not as required,",
        "what the two children of issue #271 said of the start, and a row for each version at the end.",
        "",
    ]
    return "\n".join(head + kept) + "\n"


# ------------------------------------------------------------------------------------------------------ the prose


def problems_with(rows: list[Row], unmet: list[str], broken: str) -> list[str]:
    """What the prose of section 5.11 relies on and the results do not say."""
    problems = [f"a requirement of the probe was not met: {line}" for line in unmet]
    answers = answers_of(rows)
    for who in STEPS:

        def said(description: str, name: str, who: str = who) -> str | None:
            return answers.get((who, description, name))

        def require(description: str, name: str, required: str | None, who: str = who) -> None:
            if said(description, name) != required:
                problems.append(f"{who}: {description}: {name}: {said(description, name)!r}, not {required!r}")

        # The launcher starts a child under every token, and handles reach it from the first process.
        for token in TOKENS + [WITHOUT_THE_TOKEN]:
            require(token, STARTS, "yes")
            require(token, TO_THE_CHILD, "ok")
            # Only the plainest token lets a child make a channel.
            can = token == "low"
            require(token, A_CHANNEL, "works" if can else NO_CHANNEL)
            require(token, FROM_THE_CHILD, "ok" if can else CANNOT_MAKE_THEM)
            require(token, HEARS, "ok" if can else None)
        # An AppContainer without a profile is not started at all (section 5.5); that is not about the start.
        for token in NO_PROFILE:
            if "the process could not be made" not in (said(token, STARTS) or ""):
                problems.append(f"{who}: {token}: {STARTS}: {said(token, STARTS)!r}")
        for name, required in AT_STEP_TWO:
            require(WITHOUT_THE_TOKEN, name, required)
        require("restricted", "from outside: restricted token", "yes")
    # The two users gave the same answers, but for the level of the first process, which is not among these.
    for (who, description, name), answer in answers.items():
        if who == "administrator" and answers.get(("other user", description, name)) != answer:
            other = answers.get(("other user", description, name))
            problems.append(f"the two users differ: {description}: {name}: {answer!r} and {other!r}")

    for kind in ("fork", "broken"):
        versions = [line.split("|") for line in broken.splitlines() if line.startswith(f"{kind}|")]
        if len(versions) < 3:
            problems.append(f"there are {len(versions)} rows of `{kind}`")
        for row in versions:
            if len(row) != 5 or row[4] != "as expected: True":
                problems.append(f"a broken version was not as expected: {'|'.join(row)}")
        if versions and versions[0][1] not in ("as it is", "restored"):
            problems.append(f"the first row of `{kind}` is not the code as it is")
    return problems


# ----------------------------------------------------------------------------------------------------- the tables


def cell(answer: str | None) -> str:
    if answer is None:
        return "not reached"
    answer = {"works": "yes", CANNOT_MAKE_THEM: "none (the child cannot make them)"}.get(answer, answer)
    refused = re.fullmatch(r"refused \(error (\w+)\)", answer)
    if refused:
        return f"no ({refused.group(1)})"
    unreadable = re.fullmatch(r"cannot be read \(error (\w+)\)", answer)
    if unreadable:
        return f"unreadable ({unreadable.group(1)})"
    return answer.replace("|", "\\|")


def table_of_tokens(rows: list[Row]) -> list[str]:
    answers = answers_of(rows)
    out = [
        "| What the child tried | " + " | ".join(f"`{token}`" for token in TOKENS) + " |",
        "| --- |" + " --- |" * len(TOKENS),
    ]
    for name in TRANSPORT:
        cells = [cell(answers.get(("administrator", token, name))) for token in TOKENS]
        out.append(f"| {name} | " + " | ".join(cells) + " |")
    return out


def table_of_step_two(rows: list[Row]) -> list[str]:
    answers = answers_of(rows)
    out = ["| What is said of the child, in the order of its start | The answer |", "| --- | --- |"]
    for name, _ in AT_STEP_TWO:
        out.append(f"| {name} | {cell(answers.get(('administrator', WITHOUT_THE_TOKEN, name)))} |")
    return out


def table_of_broken(broken: str) -> list[str]:
    out = ["| Broken version | The tests | What failed |", "| --- | --- | --- |"]
    for line in broken.splitlines():
        parts = line.split("|")
        if parts[0] not in ("fork", "broken") or len(parts) != 5:
            continue
        where = "the fork" if parts[0] == "fork" else "`preck/process`"
        ended = {"exit 0": "passed", "exit 101": "failed"}.get(parts[2], parts[2])
        what = parts[3]
        if what.startswith("passed: "):
            what = "nothing"
        elif what.startswith("failed: "):
            what = ", ".join(f"`{test}`" for test in what.removeprefix("failed: ").split(", "))
        elif what.startswith("lines about: "):
            about = what.removeprefix("lines about: ")
            what = "nothing" if about == "nothing" else f"the probe, with lines about: {about}"
        out.append(f"| {where}: {parts[1]} | {ended} | {what} |")
    return out


def with_tables(document: str, tables: dict[str, list[str]]) -> str:
    for name, lines in tables.items():
        start, end = f"<!-- first_channel.py: {name} -->", "<!-- first_channel.py: end -->"
        if document.count(start) != 1:
            raise ValueError(f"the document has the mark of the table {name!r} {document.count(start)} times")
        head, rest = document.split(start, 1)
        _, tail = rest.split(end, 1)
        document = head + start + "\n" + "\n".join(lines) + "\n" + end + tail
    return document


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--log", help="the log of a run of trial/first-channel.yml")
    parser.add_argument("--run", help="the number of that run")
    parser.add_argument("--commit", help="the commit that it ran on")
    arguments = parser.parse_args()
    if arguments.log and not (arguments.run and arguments.commit):
        parser.error("a log needs --run and --commit")

    def read(name: str) -> str:
        path = RESULTS / name
        return path.read_text(encoding="utf-8") if path.exists() else ""

    texts = {PROBE: read(PROBE), BROKEN: read(BROKEN)}
    unmet: list[str] = []
    if arguments.log:
        log = pathlib.Path(arguments.log).read_text(encoding="utf-8", errors="replace")
        rows, unmet = probe_rows(log)
        texts[PROBE] = probe_file(rows, arguments.run, arguments.commit)
        if rows_of_probe_file(texts[PROBE]) != rows:
            print("the results file of the probe does not read back to what the log held")
            return 1
        texts[BROKEN] = broken_file(log, arguments.run, arguments.commit)

    rows = rows_of_probe_file(texts[PROBE])
    problems = problems_with(rows, unmet, texts[BROKEN])
    if problems:
        print(f"{len(problems)} things that section 5.11 relies on are not what the results say; nothing was written:")
        for problem in problems:
            print("  ", problem)
        return 1

    tables = {
        "tokens": table_of_tokens(rows),
        "step two": table_of_step_two(rows),
        "broken": table_of_broken(texts[BROKEN]),
    }
    document = DOCUMENT.read_text(encoding="utf-8")
    made = with_tables(document, tables)
    if arguments.log:
        for name in (PROBE, BROKEN):
            (RESULTS / name).write_text(texts[name], encoding="utf-8")
        DOCUMENT.write_text(made, encoding="utf-8")
        print("wrote the results and the tables of section 5.11")
        return 0
    if made != document:
        print("the tables of section 5.11 are not the ones that the results give:")
        diff = difflib.unified_diff(document.splitlines(), made.splitlines(), "the document", "from the results", n=0)
        for line in list(diff)[:60]:
            print("  ", line)
        return 1
    print(f"section 5.11: {len(rows)} answers of the probe, and the three tables are the ones that the results give")
    return 0


if __name__ == "__main__":
    sys.exit(main())
