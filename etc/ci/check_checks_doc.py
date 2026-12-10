# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Checks that docs/checks.md and the build workflows agree about the `cargo test` commands.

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
`-- --nocapture`). It only reads text files: it needs Python and nothing else, no Rust toolchain and no build.
"""

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
DOC = os.path.join("docs", "checks.md")
HEADING = "### Tests of each crate"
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
    return problems


def main() -> int:
    root = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_ROOT
    problems = check(root)
    for problem in problems:
        print(f"error: {problem}")
    if problems:
        print(f"{DOC} and the workflows disagree about the `cargo test` commands (etc/ci/check_checks_doc.py).")
        return 1
    count = len(document_rows(os.path.join(root, DOC)))
    print(f"{DOC} and the workflows agree: {count} `cargo test` commands, one row each.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
