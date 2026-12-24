# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Checks that docs/checks.md and the workflows agree: about the `cargo test` commands of the build
workflows, and about the steps of the Style check.

Usage: python3 etc/ci/check_checks_doc.py [root of the checkout]

`./mach test-unit` does not run the tests of the crates under `preck/`, so each of them has a step of its own in
`.github/workflows/build-linux.yml` or `build-windows.yml`, and a row in the table "Tests of each crate" of
`docs/checks.md`. A row holds one command, so that two pull requests that each add a test add different lines and
do not conflict. This script keeps the table honest. It exits with 1, saying what is wrong, when:

* a workflow runs a `cargo test` command that the table has no row for, or a row names a command that no workflow
  runs;
* a row says that a command runs on Linux or on Windows, and that workflow does not run it, or the other way round;
* the rows, or the steps in a workflow, are not in alphabetical order of the command, or a command appears twice.

A command is compared as the workflow writes it, less `--locked` and anything after a lone `--` (so less
`-- --nocapture`).

The page also has a list of the steps of `.github/workflows/style.yml`, under the heading "The steps of the
Style check", one item for each step: `- `name of the step`: what it does`. The list counts and numbers
nothing, so that two pull requests that each add a step do not conflict over a number. It exits with 1 when
a step has no item, an item names no step, a name is there twice, or a step has no `name:`.

It only reads text files: it needs Python and nothing else, no Rust toolchain and no build.
"""

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
DOC = os.path.join("docs", "checks.md")
HEADING = "### Tests of each crate"
STYLE_WORKFLOW = os.path.join(".github", "workflows", "style.yml")
STYLE_HEADING = "#### The steps of the Style check"
# An item of the list of the Style check's steps: the name of the step in backticks, then a colon.
ITEM = re.compile(r"^- `([^`]+)`:")
# The first line of a step of style.yml, and the name that it should give.
STYLE_STEP = re.compile(r"^      - (?:name:\s*(.*?)\s*$)?")
WORKFLOWS = {
    "Linux": os.path.join(".github", "workflows", "build-linux.yml"),
    "Windows": os.path.join(".github", "workflows", "build-windows.yml"),
}
# A row of the table: the command in backticks, then the systems it runs on.
ROW = re.compile(r"^\| `(cargo test[^`]*)` \| ([^|]*) \|")
# A line of a workflow that starts a `cargo test` command, in a one-line `run:` or in a block.
STEP = re.compile(r"^\s*(?:run:\s+)?(cargo test\b.*)$")


def normalise(command: str) -> str:
    words = []
    for word in command.split():
        if word == "--":
            break
        if word != "--locked":
            words.append(word)
    return " ".join(words)


def workflow_commands(path: str) -> list[str]:
    commands = []
    with open(path, encoding="utf-8") as file:
        for line in file:
            match = STEP.match(line.rstrip("\n"))
            if match:
                commands.append(normalise(match.group(1)))
    return commands


def document_rows(path: str) -> list[tuple[str, set[str]]]:
    """The rows of the table, in the order of the document: each command, and the systems it runs on."""
    rows = []
    in_section = False
    with open(path, encoding="utf-8") as file:
        for line in file:
            line = line.rstrip("\n")
            if line.startswith("#"):
                in_section = line == HEADING
                continue
            match = ROW.match(line) if in_section else None
            if match:
                systems = {name for name in WORKFLOWS if name in match.group(2)}
                rows.append((match.group(1), systems))
    return rows


def order_problems(commands: list[str], where: str) -> list[str]:
    problems = []
    for command in sorted(set(commands)):
        if commands.count(command) > 1:
            problems.append(f"{where}: `{command}` appears more than once.")
    for before, after in zip(commands, commands[1:]):
        if before > after:
            problems.append(f"{where}: `{after}` must come before `{before}` (alphabetical order of the command).")
    return problems


def style_steps(path: str) -> list[str | None]:
    """The name of each step of the workflow, or None for a step that does not begin with its name."""
    names = []
    in_steps = False
    with open(path, encoding="utf-8") as file:
        for line in file:
            line = line.rstrip("\n")
            if line == "    steps:":
                in_steps = True
                continue
            match = STYLE_STEP.match(line) if in_steps else None
            if match:
                name = match.group(1)
                if name and name[0] == name[-1] and name[0] in "\"'":
                    name = name[1:-1]
                names.append(name or None)
    return names


def document_steps(path: str) -> list[str]:
    """The names in the items of the page's list of the Style check's steps."""
    names = []
    in_section = False
    with open(path, encoding="utf-8") as file:
        for line in file:
            line = line.rstrip("\n")
            if line.startswith("#"):
                in_section = line == STYLE_HEADING
                continue
            match = ITEM.match(line) if in_section else None
            if match:
                names.append(match.group(1))
    return names


def style_problems(root: str) -> list[str]:
    steps = style_steps(os.path.join(root, STYLE_WORKFLOW))
    items = document_steps(os.path.join(root, DOC))
    problems = []
    if not steps:
        problems.append(f"{STYLE_WORKFLOW}: no step found.")
    if None in steps:
        problems.append(f"{STYLE_WORKFLOW}: a step does not begin with `- name:`.")
    named = [name for name in steps if name is not None]
    for where, names in ((STYLE_WORKFLOW, named), (DOC, items)):
        for name in sorted(set(names)):
            if names.count(name) > 1:
                problems.append(f"{where}: the step `{name}` appears more than once.")
    for name in sorted(set(named) - set(items)):
        problems.append(f"{DOC}: no item under `{STYLE_HEADING}` for the step `{name}` of {STYLE_WORKFLOW}.")
    for name in sorted(set(items) - set(named)):
        problems.append(f"{DOC}: the item `{name}` names no step of {STYLE_WORKFLOW}.")
    return problems


def check(root: str) -> list[str]:
    rows = document_rows(os.path.join(root, DOC))
    in_doc = {command: systems for command, systems in rows}
    problems = []
    if not rows:
        problems.append(f"{DOC}: no row found under the heading `{HEADING}`.")
    problems += order_problems([command for command, _ in rows], f"{DOC}, table of tests of each crate")

    in_workflows: dict[str, set[str]] = {}
    for system, path in WORKFLOWS.items():
        commands = workflow_commands(os.path.join(root, path))
        problems += order_problems(commands, path)
        for command in commands:
            in_workflows.setdefault(command, set()).add(system)

    for command in sorted(set(in_doc) | set(in_workflows)):
        documented = in_doc.get(command)
        running = in_workflows.get(command)
        if documented is None:
            problems.append(
                f"`{command}` runs on {' and '.join(sorted(running or []))} but has no row in the table of "
                f"tests of each crate in {DOC}."
            )
        elif running is None:
            problems.append(f"{DOC} has a row for `{command}`, which no workflow runs.")
        elif documented != running:
            problems.append(
                f"`{command}`: {DOC} says it runs on {' and '.join(sorted(documented)) or 'no system'}, "
                f"the workflows run it on {' and '.join(sorted(running))}."
            )
    return problems + style_problems(root)


def main() -> int:
    root = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_ROOT
    problems = check(root)
    for problem in problems:
        print(f"error: {problem}")
    if problems:
        print(f"{DOC} and the workflows disagree (etc/ci/check_checks_doc.py).")
        return 1
    count = len(document_rows(os.path.join(root, DOC)))
    print(f"{DOC} and the workflows agree: {count} `cargo test` commands, one row each, and every step of Style.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
