# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The tables of section 5.10 of docs/design/process-lockdown-windows.md (issue #270), made from the logs of its runs.

To check, with nothing but this checkout and Python:

    python3 docs/design/process-lockdown-windows/turned_on.py

It reads the three results files that are kept in `results/` (`turned-on-probe.txt`, `turned-on-broken.txt` and
`turned-on-engine.txt`), compares with them what the prose of section 5.10 relies on (the list `SHOWN_BY` and the
function `problems_with` below), makes the three tables of the section from them, and says whether the tables in the
document are those. It exits with 1, saying what differs, if anything does.

To make a results file and the tables from the log of a run of `trial/turned-on.yml`:

    gh run view RUN --repo Preckster/project-sisu --log > run.log
    python3 docs/design/process-lockdown-windows/turned_on.py --probe run.log --broken run.log --engine run.log \
        --run RUN --commit COMMIT

When the engine's jobs are of another run than the other two, `--engine-run` and `--engine-commit` say which. If
something that the prose relies on is not what the logs say, it prints the difference and writes nothing.
Otherwise it writes the results files, and puts the tables into the document, each between its two marks
(`<!-- turned_on.py: NAME -->` and `<!-- turned_on.py: end -->`). No cell of those tables is typed by hand.

`tables.py`, beside this file, does the same for the tables of sections 5.1 to 5.7, which are of the runs of
issue #96.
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
PROBE, BROKEN, ENGINE = "turned-on-probe.txt", "turned-on-broken.txt", "turned-on-engine.txt"

# The steps of the job `probe` of `trial/turned-on.yml` whose lines are the probe's, by a part of their names.
STEPS = {"administrator": "The probe (cargo", "other user": "no administrator"}
WHO = {"administrator": "the runner's administrator", "other user": "a user who is no administrator"}

SANDBOX = "--sandbox"
PIECES = "low,job,job-ui,policies,system-fonts,no-child,strict-handles"
# The descriptions whose answers are kept: the plainest piece, what `--sandbox` is, and, for the handle that is not
# one, the plainest piece with strict handle checks. The first process has none.
KEPT = ("", "low", "low,strict-handles", SANDBOX)

LIMITS = "about: limits of the innermost job"
ON_THE_WINDOW_SYSTEM = "about: limits of the innermost job on the window system"
REFUSED = "refused (error 5)"
ENDED_BY_WINDOWS = "with exit code: 0xc0000008"
# How many lines of servoshell's log are kept of a run of an empty page that did not end with exit code 0.
LOG_LINES_KEPT = 120

# What shows each piece on the child that was started as `--sandbox` starts it: the piece, how the child was started
# (by the launcher, but for the handle that is not one), what was asked or tried, and the answer. Under `low`, the
# plainest piece, the same child has to answer otherwise. This is the list of the test
# (`not_as_required_as_sandbox` in preck/process/tests/windows_lockdown.rs), and the first table is made of it.
SHOWN_BY: list[tuple[str, str, str, str]] = [
    ("low", "launcher", "from outside: integrity level", "0x1000"),
    ("job", "launcher", LIMITS, "0x408, processes at most: 1"),
    ("job-ui", "launcher", ON_THE_WINDOW_SYSTEM, "0xff"),
    ("job-ui", "launcher", "open the clipboard and ask for its text", REFUSED),
    ("job-ui", "launcher", "make a desktop", REFUSED),
    ("policies", "launcher", "from outside: policy: images are always moved", "on"),
    ("policies", "launcher", "from outside: policy: no extension points", "on"),
    ("policies", "launcher", "from outside: policy: no images from other machines", "on"),
    ("policies", "launcher", "from outside: policy: no images with a low label", "on"),
    ("policies", "launcher", "load a library that has a low label", REFUSED),
    ("system-fonts", "launcher", "from outside: policy: system fonts only", "on"),
    ("system-fonts", "launcher", "give the window system a font that is not one of its own", "refused (error 0)"),
    ("no-child", "launcher", "from outside: policy: no child processes", "on"),
    ("no-child", "launcher", "start a program", "refused (error 367)"),
    ("strict-handles", "launcher", "from outside: policy: strict handle checks", "on"),
]

# The uses of a handle that is not one that end a child under strict handle checks, by the name of the way in which
# the child was started for it. Without the piece each fails with error 6 and the child goes on.
ENDING_USES: list[str] = [
    "alone, only to ask Windows about a handle that is not one",
    "alone, only to wait for a handle that is not one",
]
# The uses that do not: the call fails with error 6 with the piece and without it.
OTHER_USES: list[str] = [
    "alone, only to close a handle that never was one",
    "alone, only to close a handle a second time",
]
USE = "use a handle that is not one"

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
    """The probe's answers that are kept, for both users, and every line about a requirement that was not met."""
    rows: list[Row] = []
    unmet = []
    for who, part in STEPS.items():
        for text in step_lines(log, "probe", part):
            at = text.find("probe-requirement|")
            if at >= 0:
                unmet.append(f"{who}: {text[at:]}")
                continue
            at = text.find("probe|")
            if at < 0:
                continue
            parts = text[at:].split("|", 4)
            if len(parts) == 5 and parts[2] in KEPT:
                rows.append((who, parts[1], parts[2], parts[3], plain(parts[4])))
    return rows, unmet


def answers_of(rows: list[Row]) -> dict[tuple[str, str, str, str], str]:
    return {(who, how, description, name): answer for who, how, description, name, answer in rows}


# ---------------------------------------------------------------------------------------------- the results files


def probe_file(rows: list[Row], run: str, commit: str) -> str:
    counts = {who: sum(1 for row in rows if row[0] == who) for who in STEPS}
    head = [
        "The probe of the Windows lockdown, with a child that is started as --sandbox starts it (issue #270).",
        f'Run {REPOSITORY}/actions/runs/{run}, job "The probe, as two users", commit {commit}.',
        f"Answers kept: {counts['administrator']} as {WHO['administrator']}, {counts['other user']} as"
        f" {WHO['other user']}.",
        "",
        "One answer to a line: who ran the probe | how the child was started | the pieces (none: the probe itself;",
        "--sandbox: the lockdown that the crate chooses when nobody names one) | what was asked or tried | the answer.",
        "Only the answers of the probe itself and of the children under low, low,strict-handles and --sandbox are",
        "kept here; the log of the run has those of every description. Numbers of processes, names of temporary",
        "files and the user's folder are replaced by N, X and U.",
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
    """The lines of the job `broken`: for each broken version, the lines about what was not as required, what the
    child that was started as `--sandbox` starts it said of the pieces, and the row of the summary."""
    lines = step_lines(log, "Broken versions", "The broken versions")
    kept = [
        line.rstrip()
        for line in lines
        if line.startswith("===== ")
        or line.startswith("    probe-requirement|")
        or line.startswith("    probe|launcher|--sandbox|")
        or line.startswith("broken|")
        or line.startswith("every broken version")
        or line.startswith("NOT AS EXPECTED")
    ]
    head = [
        "The probe on broken versions of what --sandbox is (issue #270), as the runner's administrator.",
        f'Run {REPOSITORY}/actions/runs/{run}, job "Broken versions of what --sandbox is", commit {commit}.',
        "The script is trial/turned_on_broken.py. For each broken version: the lines of the probe about what was not",
        "as required of the child that was started as --sandbox starts it, what that child said of the pieces, and,",
        "at the end, a row for each version.",
        "",
    ]
    return "\n".join(head + [plain(line) for line in kept]) + "\n"


def engine_file(log: str, run: str, commit: str) -> str:
    """The lines of the two jobs `engine`: every outcome, what the smoke test printed, and the first lines of the log
    of each run of an empty page that did not end with exit code 0."""
    kept = []
    for version in ("as it is", "with system-fonts taken out"):
        lines = step_lines(log, f"({version})", "")
        kept.append(f"== {version}")
        of_a_run: dict[str, int] = {}
        for line in lines:
            if line.startswith("engine|"):
                kept.append(plain(line.rstrip()))
            elif line.startswith("engine-log|"):
                label = line.split("|", 2)[1]
                if label.endswith("ended with 0"):
                    continue
                of_a_run[label] = of_a_run.get(label, 0) + 1
                if of_a_run[label] <= LOG_LINES_KEPT and line.rstrip().split("|", 2)[2].strip():
                    kept.append(plain(line.rstrip()))
            elif line.startswith("engine-smoke|"):
                parts = line.rstrip().split("|", 2)
                said = parts[2] if len(parts) == 3 else ""
                if (
                    said.startswith(("ok ", "FAIL", "smoke:", "    ", "user: "))
                    or "Mandatory Label" in said
                    or "servoshell log:" in said
                ):
                    kept.append(plain(line.rstrip()))
        kept.append("")
    head = [
        "servoshell under --sandbox on Windows (issue #270), built as the Windows check builds it.",
        f'Run {REPOSITORY}/actions/runs/{run}, the two jobs "The engine under --sandbox", commit {commit}.',
        "`as it is` is the code of the commit; `with system-fonts taken out` is the same with that one name taken",
        "out of the list of the pieces that are turned on in preck-process (and not out of the smoke test's own",
        "copy of the list). Lines that begin `engine|` are outcomes; lines that begin `engine-smoke|` are what",
        "`preck-headless smoke` printed, as the runner's administrator and as a user who is no administrator. Lines",
        "that begin `engine-log|` are the first lines of servoshell's log in a run of an empty page that did not end",
        f"with exit code 0, {LOG_LINES_KEPT} of each at most, without the empty ones. Numbers of processes are",
        "replaced by N.",
        "",
    ]
    return "\n".join(head + kept) + "\n"


# ------------------------------------------------------------------------------------------------------ the prose


def problems_with(rows: list[Row], unmet: list[str], broken: str, engine: str) -> list[str]:
    """What the prose of section 5.10 relies on and the results do not say."""
    problems = [f"a requirement of the probe was not met: {line}" for line in unmet]
    answers = answers_of(rows)
    for who in STEPS:
        for piece, how, name, required in SHOWN_BY:
            with_it = answers.get((who, how, SANDBOX, name))
            without = answers.get((who, how, "low", name))
            if piece == "low":
                without = answers.get((who, "the first process", "", "integrity level"))
            if with_it != required:
                problems.append(f"{who}: {piece}: {name}: as --sandbox the answer is {with_it!r}, not {required!r}")
            if without is None or without == required:
                problems.append(f"{who}: {piece}: {name}: without the piece the answer is {without!r} too")
        for uses, ends in ((ENDING_USES, True), (OTHER_USES, False)):
            for use in uses:
                for description, has_the_piece in (("low", False), ("low,strict-handles", True), (SANDBOX, True)):
                    said = (
                        answers.get((who, use, description, USE)),
                        answers.get((who, use, description, "the child ended")),
                    )
                    required = (
                        (None, ENDED_BY_WINDOWS) if ends and has_the_piece else ("refused (error 6)", "with code 0")
                    )
                    if said != required:
                        problems.append(f"{who}: {use}: under {description} the child said {said!r}, not {required!r}")
        for name in (
            "handles from the first process to the child",
            "handles from the child to the first process",
            "the child hears on a channel that it made",
        ):
            if answers.get((who, "launcher", SANDBOX, name)) != "ok":
                problems.append(f"{who}: the transport: {name}: {answers.get((who, 'launcher', SANDBOX, name))!r}")
        said = answers.get((who, "the first process", "", "the pieces that are turned on"))
        if said != PIECES:
            problems.append(f"{who}: the pieces that are turned on are {said!r}")
    # The two users gave the same answers as `--sandbox`, but for those that 5.10 names.
    for (who, how, description, name), answer in answers.items():
        if who != "administrator" or description != SANDBOX:
            continue
        other = answers.get(("other user", how, description, name))
        if other != answer:
            problems.append(f"the two users differ as --sandbox: {how}: {name}: {answer!r} and {other!r}")
    # And under `low` in the rows of the first table.
    for _, how, name, _ in SHOWN_BY:
        both = [answers.get((who, how, "low", name)) for who in STEPS]
        if both[0] != both[1]:
            problems.append(f"the two users differ under low: {how}: {name}: {both[0]!r} and {both[1]!r}")
    levels = [answers.get((who, "the first process", "", "integrity level")) for who in STEPS]
    if levels != ["0x3000", "0x2000"]:
        problems.append(f"the first process is at the levels {levels!r} for the two users")

    broken_rows = [line.split("|") for line in broken.splitlines() if line.startswith("broken|")]
    if not broken_rows:
        problems.append("there are no rows of broken versions")
    for row in broken_rows:
        if len(row) != 5 or row[4] != "as expected: True":
            problems.append(f"a broken version was not as expected: {'|'.join(row)}")
    if broken_rows and not broken_rows[0][1] == "restored":
        problems.append("the first row of the broken versions is not the code as it is")

    outcomes = engine_outcomes(engine)
    for key, required in ENGINE_RELIED_ON.items():
        if outcomes.get(key) != required:
            problems.append(f"the engine: {' | '.join(key)}: {outcomes.get(key)!r}, not {required!r}")
    return problems


# The outcomes of the engine's runs that the prose relies on: the version, who ran it, what, and the outcome.
THE_LINE = "lines about a receiver that the set does not know, in those 30 runs, option: {}"
ENGINE_RELIED_ON: dict[tuple[str, str, str], str] = {
    ("as it is", "administrator", "smoke --sandbox"): "exit code 0",
    ("as it is", "other user", "smoke, option: none"): "exit code 0",
    ("as it is", "other user", "smoke, option: sandbox"): "exit code 0",
    ("as it is", "administrator", "an empty page, 30 times, option: sandbox"): "exit codes:" + " 0" * 30,
    ("as it is", "administrator", "an empty page, 30 times, option: none"): "exit codes:" + " 0" * 30,
    ("as it is", "administrator", THE_LINE.format("sandbox")): "5",
    ("as it is", "administrator", THE_LINE.format("none")): "7",
    ("with system-fonts taken out", "administrator", "smoke --sandbox"): "exit code 1",
    ("with system-fonts taken out", "other user", "smoke, option: none"): "exit code 0",
    ("with system-fonts taken out", "other user", "smoke, option: sandbox"): "exit code 1",
}


def engine_outcomes(engine: str) -> dict[tuple[str, str, str], str]:
    outcomes = {}
    for line in engine.splitlines():
        parts = line.split("|")
        if parts[0] == "engine" and len(parts) == 5:
            outcomes[(parts[1], parts[2], parts[3])] = parts[4]
    return outcomes


# ----------------------------------------------------------------------------------------------------- the tables


def cell(answer: str | None) -> str:
    if answer is None:
        return "no answer"
    answer = {"works": "yes"}.get(answer, answer)
    refused = re.fullmatch(r"refused \(error (\w+)\)", answer)
    if refused:
        return f"no ({refused.group(1)})"
    return answer.replace("|", "\\|")


def table_of_pieces(rows: list[Row]) -> list[str]:
    answers = answers_of(rows)
    who = "administrator"
    out = [
        "| Piece | What shows it | Without the piece (`low`) | As `--sandbox` |",
        "| --- | --- | --- | --- |",
    ]
    for piece, how, name, _ in SHOWN_BY:
        without = answers.get((who, how, "low", name))
        if piece == "low":
            without = answers.get((who, "the first process", "", "integrity level"))
            without = f"{without} (the first process)"
        with_it = answers.get((who, how, SANDBOX, name))
        out.append(f"| `{piece}` | {name} | {cell(without)} | {cell(with_it)} |")
    for use in ENDING_USES + OTHER_USES:
        what = use.removeprefix("alone, only to ")

        def said(description: str) -> str:
            used = answers.get((who, use, description, USE))
            ended = answers.get((who, use, description, "the child ended"))
            if used is None:
                return f"Windows ends the child ({(ended or 'no answer').removeprefix('with exit code: ')})"
            return f"{cell(used)}; the child goes on"

        out.append(f"| `strict-handles` | a child of its own: {what} | {said('low')} | {said(SANDBOX)} |")
    return out


def table_of_broken(broken: str) -> list[str]:
    out = [
        "| Broken version | The probe | Its lines about what was not as required are about |",
        "| --- | --- | --- |",
    ]
    for line in broken.splitlines():
        parts = line.split("|")
        if parts[0] != "broken" or len(parts) != 5:
            continue
        name, ended, about = parts[1], parts[2], parts[3].removeprefix("lines about: ")
        ended = {"exit 0": "passed", "exit 101": "failed"}.get(ended, ended)
        out.append(f"| {name} | {ended} | {about} |")
    return out


def how_they_ended(outcome: str) -> str:
    """`exit codes: 0 0 -1073740791` as how many runs ended with each code, a code of Windows in its usual form."""
    if not outcome.startswith("exit codes: "):
        return outcome
    counts: dict[str, int] = {}
    for code in outcome.removeprefix("exit codes: ").split(" "):
        if code.lstrip("-").isdigit() and int(code) < 0:
            code = f"0x{int(code) & 0xFFFFFFFF:08X}"
        counts[code] = counts.get(code, 0) + 1
    return "; ".join(f"{count} with exit code {code}" for code, count in counts.items())


def table_of_engine(engine: str) -> list[str]:
    out = ["| Version | Who | What | Outcome |", "| --- | --- | --- | --- |"]
    page = "`servoshell --headless --multiprocess{} --exit about:blank`, 30 times"
    the_line = "of those, lines about a receiver that the set does not know"
    names = {
        "smoke --sandbox": "`preck-headless smoke --sandbox`",
        "smoke, option: none": "`preck-headless smoke`",
        "smoke, option: sandbox": "`preck-headless smoke --sandbox`",
        "an empty page, 30 times, option: sandbox": page.format(" --sandbox"),
        "an empty page, 30 times, option: none": page.format(""),
        THE_LINE.format("sandbox"): the_line,
        THE_LINE.format("none"): the_line,
    }
    for (version, who, what), outcome in engine_outcomes(engine).items():
        out.append(f"| {version} | {WHO.get(who, who)} | {names.get(what, what)} | {how_they_ended(outcome)} |")
    return out


def with_tables(document: str, tables: dict[str, list[str]]) -> str:
    for name, lines in tables.items():
        start, end = f"<!-- turned_on.py: {name} -->", "<!-- turned_on.py: end -->"
        if document.count(start) != 1:
            raise ValueError(f"the document has the mark of the table {name!r} {document.count(start)} times")
        head, rest = document.split(start, 1)
        _, tail = rest.split(end, 1)
        document = head + start + "\n" + "\n".join(lines) + "\n" + end + tail
    return document


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--probe", help="the log of a run whose job `probe` is to be read")
    parser.add_argument("--broken", help="the log of a run whose job `broken` is to be read")
    parser.add_argument("--engine", help="the log of a run whose jobs `engine` are to be read")
    parser.add_argument("--run", help="the number of that run")
    parser.add_argument("--commit", help="the commit that it ran on")
    parser.add_argument("--engine-run", help="the number of the run of the engine's jobs, if it is another")
    parser.add_argument("--engine-commit", help="the commit that that run was on")
    arguments = parser.parse_args()
    from_a_log = [name for name in ("probe", "broken", "engine") if getattr(arguments, name)]
    if from_a_log and not (arguments.run and arguments.commit):
        parser.error("a log needs --run and --commit")

    def read(name: str) -> str:
        path = RESULTS / name
        return path.read_text(encoding="utf-8") if path.exists() else ""

    texts = {PROBE: read(PROBE), BROKEN: read(BROKEN), ENGINE: read(ENGINE)}
    unmet: list[str] = []
    if arguments.probe:
        log = pathlib.Path(arguments.probe).read_text(encoding="utf-8", errors="replace")
        rows, unmet = probe_rows(log)
        texts[PROBE] = probe_file(rows, arguments.run, arguments.commit)
        if rows_of_probe_file(texts[PROBE]) != rows:
            print("the results file of the probe does not read back to what the log held")
            return 1
    if arguments.broken:
        log = pathlib.Path(arguments.broken).read_text(encoding="utf-8", errors="replace")
        texts[BROKEN] = broken_file(log, arguments.run, arguments.commit)
    if arguments.engine:
        log = pathlib.Path(arguments.engine).read_text(encoding="utf-8", errors="replace")
        texts[ENGINE] = engine_file(
            log, arguments.engine_run or arguments.run, arguments.engine_commit or arguments.commit
        )

    rows = rows_of_probe_file(texts[PROBE])
    problems = problems_with(rows, unmet, texts[BROKEN], texts[ENGINE])
    if problems:
        print(f"{len(problems)} things that section 5.10 relies on are not what the results say; nothing was written:")
        for problem in problems:
            print("  ", problem)
        return 1

    tables = {
        "pieces": table_of_pieces(rows),
        "broken": table_of_broken(texts[BROKEN]),
        "engine": table_of_engine(texts[ENGINE]),
    }
    document = DOCUMENT.read_text(encoding="utf-8")
    made = with_tables(document, tables)
    if from_a_log:
        for name in (PROBE, BROKEN, ENGINE):
            (RESULTS / name).write_text(texts[name], encoding="utf-8")
        DOCUMENT.write_text(made, encoding="utf-8")
        print(f"wrote the results of {', '.join(from_a_log)} and the tables of section 5.10")
        return 0
    if made != document:
        print("the tables of section 5.10 are not the ones that the results give:")
        diff = difflib.unified_diff(document.splitlines(), made.splitlines(), "the document", "from the results", n=0)
        for line in list(diff)[:60]:
            print("  ", line)
        return 1
    print(f"section 5.10: {len(rows)} answers of the probe, and the three tables are the ones that the results give")
    return 0


if __name__ == "__main__":
    sys.exit(main())
