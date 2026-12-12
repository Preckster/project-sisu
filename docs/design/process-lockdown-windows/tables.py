# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The tables of docs/design/process-lockdown-windows.md, made from the answers of the probe.

To check, with nothing but this checkout and Python:

    python3 docs/design/process-lockdown-windows/tables.py

It reads the answers that are kept in `results/probe-administrator.txt` and `results/probe-other-user.txt`, compares
with them every outcome that the prose of the document relies on (the list `RELIED_ON` and the function
`problems_with` below), makes the tables of sections 5.1 to 5.5 from them, and says whether the tables in the document
are those. It also counts the first three columns of the table of section 5.7 from `results/engine.txt`; the last
column of that table is words, and is not made here. It exits with 1, saying what differs, if anything does.

To make the results and the tables from the log of a run of the probe (`trial/probe.yml`):

    gh run view RUN --repo Preckster/project-sisu --log > probe.log
    python3 docs/design/process-lockdown-windows/tables.py --log probe.log --run RUN --commit COMMIT

It cuts the lines that begin `probe|` out of the two steps of the log, as the runner's administrator and as a user who
is no administrator, and compares the outcomes that the prose relies on with them. If one differs it prints the
difference and writes nothing. Otherwise it writes the two results files, reads them back to see that they hold what
the log held, and puts the tables into the document, each between its two marks (`<!-- tables.py: NAME -->` and
`<!-- tables.py: end -->`). No cell of those tables is typed by hand.

In the results, and so in the tables, numbers of processes, names of temporary files and the user's folder are
replaced by N, X and U, so that two runs can be compared.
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

# The steps of `trial/probe.yml` whose lines are the probe's, by a part of their names.
STEPS = {
    "administrator": "The probe (cargo",
    "other user": "no administrator",
}
FILES = {
    "administrator": "probe-administrator.txt",
    "other user": "probe-other-user.txt",
}
WHO = {
    "administrator": "the runner's administrator",
    "other user": "a user who is no administrator",
}
STEP_NAMES = {
    "administrator": "The probe (cargo test -p preck-process --test windows_lockdown)",
    "other user": "The probe as a user who is no administrator",
}

# The two shapes of section 6 of the document.
WITH_AN_ENGINE_THAT_WRITES_CODE = "lockdown,untrusted,job,job-ui,policies,no-child,strict-handles"
WITHOUT_ONE = "lockdown,untrusted,job,job-ui,policies,no-new-code,no-win32k,system-fonts,no-child,strict-handles"

LIMITS = "about: limits of the innermost job"
LIMITS_ON_THE_WINDOW_SYSTEM = "about: limits of the innermost job on the window system"
ITS_OWN_JOB = "0x408, processes at most: 1"
# The job that the launcher puts every child in (issue #87): it ends its processes when its handle is closed
# (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, 0x2000), and has no number of processes.
THE_JOB_OF_THE_LAUNCHER = "0x2000, processes at most: no limit"

# One answer of the probe: how the child was started, the description of the pieces, what was tried or asked, and
# the answer in its short form (see `short`).
Row = tuple[str, str, str, str]
# The answers by the first three of those. Where a child answered the same thing twice, the last answer counts.
Answers = dict[tuple[str, str, str], str]

KEY = [
    "How to read this: one block for each way of starting the child. In a block, a row is something",
    "that the child tried or that Windows was asked, and a column is a description of pieces, by the",
    "number in the list at the head of the block. yes: Windows allowed it. E5: Windows refused it",
    "with error 5. A dot: the child gave no answer for it. *1, *2: a longer answer, written out",
    "under the block. Numbers of processes, names of temporary files and the user's folder are",
    "replaced by N, X and U.",
    "",
]


def lines_of_step(log: str, part_of_name: str) -> list[str]:
    """The lines of the steps whose name holds `part_of_name`, from a log as `gh run view --log` prints it: the job,
    the step and the line, with tabs between them, and the line begins with the time."""
    lines = []
    for line in log.splitlines():
        parts = line.split("\t", 2)
        if len(parts) < 3 or part_of_name not in parts[1]:
            continue
        text = parts[2].lstrip("\ufeff")
        if len(text) >= 28 and text[4] == "-" and text[10] == "T" and text[13] == ":":
            text = text.split(" ", 1)[1] if " " in text else ""
        # PowerShell colours some of its own lines.
        lines.append(re.sub(r"\x1b\[[0-9;]*m", "", text))
    return lines


def short(answer: str) -> str:
    """An answer as the results keep it: without what differs from run to run, `yes` for `works`, and `E5` for
    `refused (error 5)`."""
    answer = re.sub(r"process \d+ ", "process N ", answer)
    answer = re.sub(r"\.tmp\w+", ".tmpX", answer)
    answer = re.sub(r"C:\\Users\\[^\\]+\\", r"C:\\Users\\U\\", answer)
    if answer == "works":
        return "yes"
    refused = re.fullmatch(r"refused \(error (\w+)\)", answer)
    if refused:
        return "E" + refused.group(1)
    return answer.strip()


def rows_of(lines: list[str]) -> list[Row]:
    """The probe's answers among `lines`. A line of the test harness can stand before one on its line."""
    rows = []
    for text in lines:
        at = text.find("probe|")
        if at < 0:
            continue
        parts = text[at:].split("|", 4)
        if len(parts) == 5:
            rows.append((parts[1], parts[2], parts[3], short(parts[4])))
    return rows


def answers_of(rows: list[Row]) -> Answers:
    return {(how, description, name): answer for how, description, name, answer in rows}


def grid(rows: list[Row]) -> list[str]:
    """Every answer of `rows` as text: for each way of starting, a row for each thing and a column for each
    description."""
    out = []
    ways = list(dict.fromkeys(how for how, _, _, _ in rows))
    for way in ways:
        descriptions: list[str] = []
        names: list[str] = []
        table = {}
        for how, description, name, answer in rows:
            if how != way:
                continue
            if description not in descriptions:
                descriptions.append(description)
            if name not in names:
                names.append(name)
            table[(name, description)] = answer
        out.append(f"== {way}")
        if descriptions != [""]:
            out += [f"   [{number}] {description}" for number, description in enumerate(descriptions)]
        long: list[str] = []
        for name in names:
            cells = []
            for description in descriptions:
                cell = table.get((name, description), ".")
                if len(cell) > 7 or not re.fullmatch(r"[\w.,-]+", cell):
                    if cell not in long:
                        long.append(cell)
                    cell = f"*{long.index(cell) + 1}"
                cells.append(cell)
            if len(set(cells)) == 1 and len(cells) > 1:
                out.append(f"{name}: all {cells[0]}")
            else:
                out.append(f"{name}: " + " ".join(f"{cell:>6}" for cell in cells))
        out += [f"   *{number + 1}: {cell}" for number, cell in enumerate(long)]
        out.append("")
    return out


def rows_from_grid(text: str) -> list[Row]:
    """The answers that a text of `grid` holds. The order of the rows is that of the text."""
    rows: list[Row] = []
    blocks = re.split(r"^== ", text, flags=re.MULTILINE)[1:]
    for block in blocks:
        lines = block.splitlines()
        way = lines[0]
        descriptions = [""]
        listed = [re.fullmatch(r"   \[(\d+)\] (.*)", line) for line in lines[1:]]
        if any(listed):
            descriptions = [found.group(2) for found in listed if found]
        long = {}
        for line in lines[1:]:
            found = re.fullmatch(r"   (\*\d+): (.*)", line)
            if found:
                long[found.group(1)] = found.group(2)
        for line in lines[1:]:
            if not line or line.startswith("   "):
                continue
            name, cells_text = line.rsplit(": ", 1)
            cells = cells_text.split()
            if cells[0] == "all":
                cells = [cells[1]] * len(descriptions)
            if len(cells) != len(descriptions):
                raise ValueError(f"{way}: {name}: {len(cells)} answers for {len(descriptions)} descriptions")
            for description, cell in zip(descriptions, cells):
                if cell != ".":
                    rows.append((way, description, name, long.get(cell, cell)))
    return rows


def results_file(who: str, rows: list[Row], count: int, run: str, commit: str) -> str:
    head = [
        f"The probe of the Windows lockdown, as {WHO[who]}: {count} answers.",
        f'Run {REPOSITORY}/actions/runs/{run}, step "{STEP_NAMES[who]}", commit {commit}.',
        "",
    ]
    return "\n".join(head + KEY + grid(rows)) + "\n"


def count_in(text: str) -> int:
    """The number of answers that the first line of a results file gives."""
    found = re.match(r"The probe of the Windows lockdown, as [^:]+: (\d+) answers\.", text)
    if not found:
        raise ValueError("the first line of a results file does not give the number of answers")
    return int(found.group(1))


# ------------------------------------------------------------------------------------------------ the prose

YES, NO5, PANIC = "yes", "E5", "panicked: assertion `left == right` failed"

# The outcomes that the prose of the document relies on, as the administrator: how the child was started, the
# description, what was tried, and the answer.
RELIED_ON: list[Row] = [
    # 5.1, point 1
    ("alone", "low", "open another program of the user to end it", YES),
    ("alone", "low", "read a file of the user", YES),
    ("alone", "low", "list the user's folder", YES),
    ("alone", "low", "read the user's registry", YES),
    ("alone", "low", "open another child to read its memory", YES),
    ("alone", "low", "open another child to duplicate handles", YES),
    # point 2
    ("alone", "lockdown", "read a file of Windows that everybody may read", NO5),
    ("alone", "lockdown", "read the user's registry", NO5),
    ("alone", "lockdown", "make a pipe with a name", NO5),
    ("alone", "lockdown", "make a pipe without a name", NO5),
    ("alone", "lockdown", "make an event with a name", NO5),
    ("alone", "lockdown", "open another program of the user to end it", NO5),
    ("alone", "lockdown", "make shared memory", YES),
    ("alone", "lockdown", "start a thread", YES),
    # points 3 and 4
    ("alone", "lockdown", "connect to a port of this computer", PANIC),
    ("alone", "lockdown", "load a library of Windows that was not loaded yet (version.dll)", "E126"),
    ("alone", "lockdown", "about: token", "cannot be read (error 5)"),
    # point 5
    ("alone", "appcontainer,profile", "open another program of the user to end it", NO5),
    ("alone", "appcontainer,profile", "open another child to read its memory", NO5),
    ("alone", "appcontainer,profile", "read a file of the user", NO5),
    ("alone", "appcontainer,profile", "read a file of Windows that everybody may read", YES),
    ("alone", "appcontainer,profile", "read the user's registry", YES),
    ("alone", "lpac,profile", "read the user's registry", NO5),
    ("alone", "appcontainer,profile", "make a pipe with a name", NO5),
    ("alone", "appcontainer,profile", "make a pipe with a name under LOCAL", YES),
    ("alone", "appcontainer,profile", "make a pipe without a name", YES),
    ("alone", "appcontainer,profile", "make an event with a name", YES),
    ("alone", "appcontainer,profile", "load the library of the window system (user32.dll)", YES),
    ("alone", "appcontainer,profile", "open the clipboard and ask for its text", NO5),
    ("alone", "appcontainer,profile", "make a desktop", NO5),
    ("alone", "appcontainer,profile", "listen on a port", YES),
    ("alone", "appcontainer,profile", "connect to a port of this computer", "failed (connection timed out)"),
    ("alone", "lpac,profile", "listen on a port", PANIC),
    # point 6
    ("alone", "low,untrusted", "enter", YES),
    ("alone", "low,untrusted", "about: integrity level", "0x0"),
    ("alone", "low,untrusted", "make a pipe with a name", NO5),
    ("alone", "low,untrusted", "make an event with a name", NO5),
    ("alone", "low,untrusted", "make a pipe without a name", YES),
    ("alone", "low,untrusted", "load the library of the window system (user32.dll)", "E1114"),
    ("alone", "restricted,untrusted", "make a pipe with a name", NO5),
    ("alone", "restricted,untrusted", "load the library of the window system (user32.dll)", "E1114"),
    # point 7
    ("alone", "restricted", "make a pipe with a name", YES),
    ("alone", "restricted", "open a pipe that this process made", NO5),
    ("alone", "restricted", "open a pipe that this process made, to read only", YES),
    ("alone", "restricted", "open by its name an event that this process made", YES),
    # point 8
    ("alone", "low", "start a program", YES),
    ("alone", "restricted", "start a program", YES),
    # 5.2
    ("alone", "low,job", "start a program", "E1816"),
    ("alone", "low,no-child", "start a program", "E367"),
    ("alone", "low,no-new-code", "memory that is writable and executable at once", "E1655"),
    ("alone", "low,no-new-code", "writable memory made executable", "E1655"),
    ("alone", "low,no-win32k", "load the library of the window system (user32.dll)", "E1114"),
    ("alone", "low", "open the clipboard and ask for its text", YES),
    ("alone", "low,job", "open the clipboard and ask for its text", YES),
    ("alone", "low,job,job-ui", "open the clipboard and ask for its text", NO5),
    ("alone", "low,job,job-ui", "make a desktop", NO5),
    ("alone", "low,job", "make a desktop", YES),
    ("alone", "low", "make a desktop", YES),
    ("alone", "low", "set a setting of the system to the value that it has (the mouse speed)", NO5),
    ("launcher", "low,job,job-ui", "open the clipboard and ask for its text", NO5),
    ("launcher", "low,job,job-ui", "make a desktop", NO5),
    ("alone", "low,no-win32k", "start a program", YES),
    ("alone", "low,no-win32k", "the child ended", "with code 0"),
    # 5.2, the job: "in any job" is yes without the piece, and the limits are what tells the child's own job
    ("alone", "low", "about: in any job", YES),
    ("launcher", "low", "about: in any job", YES),
    ("launcher", "low", "from outside: in any job", YES),
    ("alone", "low,job", LIMITS, ITS_OWN_JOB),
    ("alone", "low,job", LIMITS_ON_THE_WINDOW_SYSTEM, "0x0"),
    ("alone", "low,job,job-ui", LIMITS, ITS_OWN_JOB),
    ("alone", "low,job,job-ui", LIMITS_ON_THE_WINDOW_SYSTEM, "0xff"),
    ("launcher", "low,job", LIMITS, ITS_OWN_JOB),
    ("launcher", "low,job,job-ui", LIMITS_ON_THE_WINDOW_SYSTEM, "0xff"),
    # 5.3 and 5.4
    ("launcher", WITH_AN_ENGINE_THAT_WRITES_CODE, "the launcher starts the child", YES),
    ("launcher", WITHOUT_ONE, "the launcher starts the child", YES),
    ("launcher", WITH_AN_ENGINE_THAT_WRITES_CODE, "from outside: integrity level", "0x0"),
    ("launcher", WITH_AN_ENGINE_THAT_WRITES_CODE, "from outside: restricted token", YES),
    ("launcher", WITH_AN_ENGINE_THAT_WRITES_CODE, LIMITS, ITS_OWN_JOB),
    ("launcher", WITH_AN_ENGINE_THAT_WRITES_CODE, LIMITS_ON_THE_WINDOW_SYSTEM, "0xff"),
    ("launcher", WITHOUT_ONE, LIMITS, ITS_OWN_JOB),
    ("launcher", WITHOUT_ONE, LIMITS_ON_THE_WINDOW_SYSTEM, "0xff"),
    ("launcher", WITH_AN_ENGINE_THAT_WRITES_CODE, "handles from the first process to the child", "ok"),
    (
        "launcher",
        WITH_AN_ENGINE_THAT_WRITES_CODE,
        "handles from the child to the first process",
        "none: the child could not make them",
    ),
    ("launcher", WITH_AN_ENGINE_THAT_WRITES_CODE, "about: token", "cannot be read (error 5)"),
    ("launcher", "low,untrusted", "the launcher starts the child", YES),
    ("launcher", "lockdown", "the launcher starts the child", YES),
    ("launcher", "low", "the child hears on a channel that it made", "ok"),
    # 5.5
    ("alone", "appcontainer,profile", "start", YES),
    ("alone, a program of Windows", "appcontainer,profile", "start", YES),
    ("alone, from the folder", "lpac,profile", "start", YES),
    # the first process
    ("the first process", "", "integrity level", "0x3000"),
    ("the first process", "", "text was put in the clipboard", YES),
    ("the first process", "", "a folder that every AppContainer may read", YES),
]


def problems_with(administrator: Answers, other_user: Answers) -> list[str]:
    """Every outcome that the prose relies on and that the answers do not give."""
    problems = []
    for how, description, name, expected in RELIED_ON:
        got = administrator.get((how, description, name))
        if got != expected:
            problems.append(f"[{how}] {description}: {name}: the prose relies on {expected!r}, the answer is {got!r}")

    # What a child reads of the innermost job that it is in, for both users. With the piece `job` it is the job of
    # its own. Without, it is somebody else's: started by the launcher, the job of issue #87; started alone, the job
    # that the probe itself runs in, whose limits the first process prints.
    for who, answers in [("the administrator", administrator), ("the other user", other_user)]:
        of_the_probe = answers.get(("the first process", "", LIMITS[len("about: ") :]))
        if of_the_probe in (None, ITS_OWN_JOB):
            problems.append(f"as {who}, the first process: the limits of the innermost job are {of_the_probe!r}")
        for (how, description, name), answer in answers.items():
            if name != LIMITS:
                continue
            if "job" in description.split(","):
                expected = ITS_OWN_JOB
            elif how.startswith("launcher"):
                expected = THE_JOB_OF_THE_LAUNCHER
            else:
                expected = of_the_probe
            if answer != expected:
                problems.append(f"as {who}: [{how}] {description}: {name}: {answer!r} and not {expected!r}")
        # The limits on the window system are all there with `job-ui`, and none without.
        for (how, description, name), answer in answers.items():
            if name == LIMITS_ON_THE_WINDOW_SYSTEM:
                expected = "0xff" if "job-ui" in description.split(",") else "0x0"
                if answer != expected:
                    problems.append(f"as {who}: [{how}] {description}: {name}: {answer!r} and not {expected!r}")
    if administrator.get(("the first process", "", LIMITS[len("about: ") :])) != THE_JOB_OF_THE_LAUNCHER:
        problems.append("as the administrator, the probe itself is not in a job with the limits 0x2000")
    if other_user.get(("the first process", "", LIMITS[len("about: ") :])) != "0x0, processes at most: no limit":
        problems.append("as the other user, the probe itself is not in a job without limits")
    # Under these the launcher does not start the child, and without a profile nothing starts in an AppContainer.
    for description in ["restricted", "appcontainer,profile", "lpac,profile"]:
        got = administrator.get(("launcher", description, "the launcher starts the child"), "")
        if "ended before it could connect" not in got:
            problems.append(f"the launcher under {description}: {got!r}")
    for how in ["alone", "alone, a program of Windows", "alone, from the folder"]:
        for description in ["appcontainer", "lpac"]:
            got = administrator.get((how, description, "start"), "")
            if "os error 2" not in got:
                problems.append(f"a start without a profile, {how}, {description}: {got!r}")
    # Four pieces show in no row but those of the policies.
    plain = {
        name: answer
        for (how, description, name), answer in administrator.items()
        if how == "alone" and description == "low" and not name.startswith("about: policy")
    }
    for description in ["low,policies", "low,microsoft-only", "low,system-fonts", "low,strict-handles"]:
        for name, answer in plain.items():
            if administrator.get(("alone", description, name)) != answer:
                problems.append(f"{description} shows in a row: {name}")
    # Where Rust's library could not open the null device, the error was 5; and under the two shapes that is how
    # starting a program fails, so that row shows nothing of the job there.
    null_device = [answer for answer in administrator.values() if "NUL device" in answer]
    if not null_device or any("os error 5" not in answer for answer in null_device):
        problems.append(f"the null device and error 5: {sorted(set(null_device))}")
    for shape in [WITH_AN_ENGINE_THAT_WRITES_CODE, WITHOUT_ONE]:
        if "NUL device" not in administrator.get(("launcher", shape, "start a program"), ""):
            problems.append(f"[launcher] {shape}: start a program: the null device is not what stopped it")
    # 21 descriptions, each started both ways.
    for how in ["alone", "launcher"]:
        count = len({description for (way, description, _) in administrator if way == how})
        if count != 21:
            problems.append(f"{how}: {count} descriptions and not 21")

    # The other user: the same answers, but for the first process's own level, the limits of the job that the probe
    # itself runs in (above), and one child.
    different: dict[str, list[str]] = {}
    for key in set(administrator) | set(other_user):
        if key[2] != LIMITS and administrator.get(key) != other_user.get(key):
            different.setdefault(key[1], []).append(key[2])
    if set(different) - {"low,no-win32k", ""}:
        problems.append(f"the other user's answers differ under {sorted(set(different) - {'low,no-win32k', ''})}")
    if sorted(different.get("", [])) != ["integrity level", "limits of the innermost job"]:
        problems.append(f"the other user's first process differs in {sorted(different.get('', []))}")
    if other_user.get(("the first process", "", "integrity level")) != "0x2000":
        problems.append("the other user's first process is not at medium integrity")
    if not other_user.get(("alone", "low,no-win32k", "the child ended"), "").startswith("it was ended after"):
        problems.append("the child under low,no-win32k, alone, as the other user, was not ended by the probe")
    if other_user.get(("alone", "low,no-win32k", "start a program")) is not None:
        problems.append("the child under low,no-win32k, alone, as the other user, answered about starting a program")
    if other_user.get(("alone", "low,no-win32k", "listen on a port")) is None:
        problems.append("the child under low,no-win32k, alone, as the other user, did not get to listening on a port")
    if other_user.get(("launcher", "low,no-win32k", "the child's reports")) != "stopped: Empty":
        problems.append("the reports of the launcher's child under low,no-win32k as the other user")
    sent = other_user.get(("launcher", "low,no-win32k", "handles from the first process to the child"), "")
    if "timeout period expired" not in sent:
        problems.append("the send of handles to the launcher's child under low,no-win32k as the other user")
    return problems


def problems_with_the_log(lines: dict[str, list[str]], rows: dict[str, list[Row]]) -> list[str]:
    """What the prose relies on and only the log can say, because it is not in an answer."""
    problems = []
    # Every panic is Rust's library finding that Winsock did not start, with error 10107.
    left = [line.strip() for line in lines["administrator"] if line.strip().startswith("left:")]
    panics = [row for row in rows["administrator"] if row[3].startswith("panicked:")]
    if set(left) != {"left: 10107"} or len(left) != len(panics):
        problems.append(f"{len(panics)} answers are panics, and the log has {len(left)} of {sorted(set(left))}")
    for who in STEPS:
        if not any("test result: ok. 2 passed; 0 failed" in line for line in lines[who]):
            problems.append(f"as {WHO[who]}: the log does not say that both tests passed")
    ended = "the probe as a user who is no administrator ended with 0"
    if not any(line.startswith(ended) for line in lines["other user"]):
        problems.append("the pass as the other user did not end with 0")
    return problems


# ------------------------------------------------------------------------------------------------ the tables


def cell(answer: str | None) -> str:
    """An answer in the few words of a cell of a table."""
    if answer is None:
        return "not reached"
    if re.fullmatch(r"E\w+", answer):
        return f"no ({answer[1:]})"
    if answer in ("failed (it was not made)", "failed (the library was not loaded)"):
        return "–"
    if answer.startswith("panicked: "):
        return "no (panic)"
    if "failed to open NUL device" in answer:
        return "no (NUL)"
    if answer == "failed (connection timed out)":
        return "no (timed out)"
    if answer.startswith("cannot be read (error "):
        return "unreadable (" + answer[len("cannot be read (error ") : -1] + ")"
    if "ended before it could connect" in answer:
        return "no (the child ends before it connects)"
    if answer == "none: the child could not make them":
        return "none (the child cannot make them)"
    if answer.startswith("could not be sent: ") and "timeout period expired" in answer:
        return "not sent (the limit of 30 s)"
    if answer.startswith("it was ended after "):
        return "ended by the probe after 60 s"
    if answer == "stopped: Empty":
        return "none came in 60 s"
    return answer


def table(
    answers: Answers,
    how: str,
    columns: list[str],
    names: list[str],
    headings: list[str] | None = None,
    only_where_different_from: str | None = None,
) -> str:
    """A table of `names` by `columns`, which are descriptions, of the children that were started `how`."""
    head = headings or [f"`{column}`" for column in columns]
    lines = ["| What the child tried | " + " | ".join(head) + " |", "| --- |" + " --- |" * len(columns)]
    for name in names:
        cells = [cell(answers.get((how, column, name))) for column in columns]
        if all(one == "not reached" for one in cells):
            continue
        if only_where_different_from is not None:
            plain = cell(answers.get((how, only_where_different_from, name)))
            if all(one == plain for one in cells):
                continue
        lines.append(f"| {name} | " + " | ".join(cells) + " |")
    return "\n".join(lines)


def tables(rows: list[Row]) -> dict[str, str]:
    """The tables of sections 5.1 to 5.5, by the names of their marks in the document."""
    answers = answers_of(rows)
    names: dict[str, list[str]] = {}
    for how, _, name, _ in rows:
        if name not in names.setdefault(how, []):
            names[how].append(name)
    tried = [
        name
        for name in names.get("alone", [])
        if not name.startswith("about: ") and name not in ("start", "enter", "the child ended")
    ]
    made = {}

    # 5.1: the tokens, each child started through the hook alone.
    made["tokens"] = table(
        answers,
        "alone",
        [
            "low",
            "low,untrusted",
            "restricted",
            "restricted,untrusted",
            "lockdown",
            "appcontainer,profile",
            "lpac,profile",
        ],
        ["start", "enter"] + tried,
    )

    # 5.2: the other pieces, each on the plainest token; only the rows in which a piece changes something. The
    # limits of the innermost job are what the child reads, and come first.
    made["pieces"] = table(
        answers,
        "alone",
        [
            "low",
            "low,job",
            "low,job,job-ui",
            "low,policies",
            "low,no-new-code",
            "low,no-win32k",
            "low,microsoft-only",
            "low,system-fonts",
            "low,no-child",
            "low,strict-handles",
        ],
        [LIMITS, LIMITS_ON_THE_WINDOW_SYSTEM] + tried,
        only_where_different_from="low",
    )

    # 5.2: the policies that Windows reports for a child, read from outside after the child has entered.
    launched = names.get("launcher", [])
    columns = ["low", "low,policies", "low,strict-handles", WITH_AN_ENGINE_THAT_WRITES_CODE, WITHOUT_ONE]
    lines = [
        "| Policy, as Windows reports it | `low` | `low,policies` | `low,strict-handles` "
        "| with an engine that writes code | without one |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for name in launched:
        if name.startswith("from outside: policy: "):
            cells = [answers.get(("launcher", column, name), "not reached") for column in columns]
            lines.append(f"| {name[len('from outside: policy: ') :]} | " + " | ".join(cells) + " |")
    made["policies"] = "\n".join(lines)

    # 5.3: the two shapes, started by the launcher.
    left_out = ("about: integrity level", "about: restricted token", "about: AppContainer")
    made["shapes"] = table(
        answers,
        "launcher",
        ["low", WITH_AN_ENGINE_THAT_WRITES_CODE, WITHOUT_ONE],
        [name for name in launched if "policy" not in name and name not in left_out],
        headings=["`low`", "with an engine that writes code", "without one"],
    )

    # 5.4: whether the launcher starts a child under each token, and what crossed.
    made["launcher"] = table(
        answers,
        "launcher",
        [
            "low",
            "low,untrusted",
            "restricted",
            "lockdown",
            "lockdown,untrusted",
            "appcontainer,profile",
            "lpac,profile",
        ],
        [
            "the launcher starts the child",
            "handles from the first process to the child",
            "handles from the child to the first process",
            "the child hears on a channel that it made",
        ],
    )

    # 5.5: an AppContainer, started in five ways.
    lines = [
        "| Started | `appcontainer` | `lpac` | `appcontainer,profile` | `lpac,profile` |",
        "| --- | --- | --- | --- | --- |",
    ]
    for how, label in [
        ("alone", "the probe's child, where Cargo put it"),
        ("alone, a program of Windows", "`cmd.exe` from `System32`"),
        ("alone, from the folder", "the probe's child, in a folder that every AppContainer may read"),
        ("launcher", "by the launcher, where Cargo put it"),
        ("launcher, from the folder", "by the launcher, from that folder"),
    ]:
        cells = []
        for description in ["appcontainer", "lpac", "appcontainer,profile", "lpac,profile"]:
            name = "the launcher starts the child" if how.startswith("launcher") else "start"
            answer = answers.get((how, description, name))
            if answer is None:
                cells.append("not reached")
            elif answer == "yes":
                cells.append("starts")
            elif "os error 2" in answer:
                cells.append("no (error 2)")
            else:
                cells.append(cell(answer))
        lines.append(f"| {label} | " + " | ".join(cells) + " |")
    made["appcontainer"] = "\n".join(lines)
    return made


def marked(document: str, name: str) -> str | None:
    """What stands in the document between the marks of the table `name`."""
    found = re.search(rf"<!-- tables\.py: {name} -->\n(.*?)\n<!-- tables\.py: end -->", document, flags=re.DOTALL)
    return found.group(1) if found else None


def with_table(document: str, name: str, text: str) -> str:
    """The document with `text` between the marks of the table `name`."""
    begin, end = f"<!-- tables.py: {name} -->\n", "<!-- tables.py: end -->"
    at = document.index(begin) + len(begin)
    return document[:at] + text + "\n" + document[document.index(end, at) :]


# ------------------------------------------------------------------------------------------------ the engine


def engine_columns(results: str) -> dict[str, tuple[str, str]]:
    """For each shape of `results/engine.txt`: how the empty page ended, and what the smoke test said."""
    columns = {}
    for block in re.split(r"^== ", results, flags=re.MULTILINE)[1:]:
        lines = block.splitlines()
        shape = lines[0]
        codes, smoke, passed = [], "", ""
        for line in lines[1:]:
            found = re.fullmatch(r"   an empty page, (\d+) times: exit codes: ([\d ]+)", line)
            if found:
                codes = found.group(2).split()
            found = re.fullmatch(r"   the smoke test: (.*)", line)
            if found:
                smoke = found.group(1)
            found = re.fullmatch(r"   smoke: smoke: (\d+ passed, \d+ failed)", line)
            if found:
                passed = found.group(1)
        if len(set(codes)) == 1:
            page = f"exit code {codes[0]}, {len(codes)} times of {len(codes)}"
        else:
            page = "exit codes " + " ".join(codes)
        columns[shape] = (page, passed if smoke == "exit code 0" else smoke)
    return columns


def problems_with_the_engine(document: str) -> list[str]:
    """Where the first three columns of the table of section 5.7 are not what `results/engine.txt` gives."""
    text = marked(document, "engine")
    if text is None:
        return ["the document has no table between the marks of `engine`"]
    columns = engine_columns((RESULTS / "engine.txt").read_text(encoding="utf-8"))
    problems = []
    in_table = []
    for line in text.splitlines()[2:]:
        cells = [one.strip() for one in line.strip("|").split("|")]
        shape = "(the test token)" if cells[0].startswith("the test token") else cells[0].strip("`")
        in_table.append(shape)
        if (cells[1], cells[2]) != columns.get(shape):
            problems.append(f"5.7, {shape}: the table has {(cells[1], cells[2])}, the results {columns.get(shape)}")
    if in_table != list(columns):
        problems.append(f"5.7: the shapes of the table are {in_table}, those of the results {list(columns)}")
    return problems


# ------------------------------------------------------------------------------------------------ the two ways


def check() -> int:
    """From the results files: the prose, and the tables of the document."""
    rows, counts = {}, {}
    for who, name in FILES.items():
        text = (RESULTS / name).read_text(encoding="utf-8")
        rows[who], counts[who] = rows_from_grid(text), count_in(text)
    problems = problems_with(answers_of(rows["administrator"]), answers_of(rows["other user"]))
    document = DOCUMENT.read_text(encoding="utf-8")
    for who, count in counts.items():
        if f"{count:,} answers" not in document:
            problems.append(f"the document does not give the {count:,} answers of the pass as {WHO[who]}")
    for name, text in tables(rows["administrator"]).items():
        in_document = marked(document, name)
        if in_document is None:
            problems.append(f"the document has no table between the marks of `{name}`")
        elif in_document != text:
            problems.append(f"the table `{name}` of the document is not the one that the results give:")
            problems += list(
                difflib.unified_diff(
                    in_document.splitlines(), text.splitlines(), "the document", "the results", lineterm="", n=0
                )
            )
    problems += problems_with_the_engine(document)
    if problems:
        print("\n".join(problems))
        print("tables.py: the document and the results do not agree")
        return 1
    print(f"tables.py: {len(RELIED_ON)} outcomes that the prose relies on are those of the results, and the rest of")
    print("the comparisons hold; the tables tokens, pieces, policies, shapes, launcher and appcontainer of the")
    print("document are those that the results give; the first three columns of the table engine are those of")
    print(
        f"results/engine.txt. Answers: {counts['administrator']:,} as the administrator, "
        f"{counts['other user']:,} as the other user."
    )
    return 0


def write(log_path: str, run: str, commit: str) -> int:
    """From the log of a run: the results files, and the tables in the document."""
    log = pathlib.Path(log_path).read_text(encoding="utf-8", errors="replace")
    lines = {who: lines_of_step(log, part) for who, part in STEPS.items()}
    rows = {who: rows_of(lines[who]) for who in STEPS}
    for who in STEPS:
        if not rows[who]:
            print(f"tables.py: the log has no answers of the probe as {WHO[who]}; nothing was written")
            return 1
    problems = problems_with(answers_of(rows["administrator"]), answers_of(rows["other user"]))
    problems += problems_with_the_log(lines, rows)
    if problems:
        print("\n".join(problems))
        print(f"tables.py: {len(problems)} outcome(s) are not what the prose relies on; nothing was written")
        return 1
    texts = {who: results_file(who, rows[who], len(rows[who]), run, commit) for who in STEPS}
    for who, text in texts.items():
        # What is read back from the file is what the log held, or the check of another day would check less.
        if answers_of(rows_from_grid(text)) != answers_of(rows[who]):
            print(f"tables.py: the results as {WHO[who]} do not read back as they were written; nothing was written")
            return 1
    for who, text in texts.items():
        (RESULTS / FILES[who]).write_text(text, encoding="utf-8")
        print(f"written: results/{FILES[who]}, {len(rows[who]):,} answers")
    document = DOCUMENT.read_text(encoding="utf-8")
    for name, text in tables(rows["administrator"]).items():
        document = with_table(document, name, text)
        print(f"written: the table {name}, {len(text.splitlines()) - 2} rows")
    DOCUMENT.write_text(document, encoding="utf-8")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("--log", help="the log of a run of the probe, as `gh run view RUN --log` prints it")
    parser.add_argument("--run", help="the number of that run")
    parser.add_argument("--commit", help="the commit that the run was of")
    arguments = parser.parse_args()
    if arguments.log is None:
        return check()
    if not arguments.run or not arguments.commit:
        parser.error("--log needs --run and --commit, which the results files name")
    return write(arguments.log, arguments.run, arguments.commit)


if __name__ == "__main__":
    sys.exit(main())
