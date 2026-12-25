# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails while the first-run screen holds a marked place for legal wording.

Usage: python3 etc/ci/check_legal_texts.py [--self-test] [root of the checkout]

A release build runs this (rule FN9 of docs/design/first-run.md): nobody may get a program
whose privacy notice or terms of use are still to be written. The legal wording of the screen is
all in one file, preck/shell/src/strings/legal.rs. A marked place says PLACEHOLDER or STILL TO
BE WRITTEN. A tree that has the screen and not that file fails too.

`--self-test` shows on made-up trees that each case is told from the others.
"""

import sys
import tempfile
from pathlib import Path

FILE = "preck/shell/src/strings/legal.rs"
SCREEN = "preck/shell/src/first_run.rs"
MARKS = ["PLACEHOLDER", "STILL TO BE WRITTEN"]


def problems(root: Path) -> list[str]:
    legal = root / FILE
    if not legal.is_file():
        # A tree from before the screen holds no wording of it.
        return [f"{FILE} is not there, and the screen is"] if (root / SCREEN).is_file() else []
    found = []
    for number, line in enumerate(legal.read_text(encoding="utf-8").splitlines(), 1):
        # A comment is not shown to anyone.
        if line.lstrip().startswith("//"):
            continue
        if any(mark in line.upper() for mark in MARKS):
            found.append(f"{FILE}:{number}: legal wording is still to be written")
    return found


def self_test() -> int:
    failed = 0
    cases = [
        ("written", {FILE: '//! A PLACEHOLDER in a comment.\npub const A: &str = "Terms.";\n'}, 0),
        ("placeholder", {FILE: 'pub const A: &str = "[PLACEHOLDER: terms]";\n'}, 1),
        ("still to be written", {FILE: 'pub const A: &str = "[THE TERMS, STILL TO BE WRITTEN]";\n'}, 1),
        ("screen without the file", {SCREEN: ""}, 1),
        ("before the screen", {}, 0),
    ]
    for name, files, expected in cases:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for path, text in files.items():
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text, encoding="utf-8")
            found = len(problems(root))
            if found != expected:
                print(f"self-test, {name}: {found} problems, not {expected}")
                failed = 1
    if not (Path(__file__).resolve().parents[2] / FILE).is_file():
        print(f"self-test: {FILE} is not in this tree")
        failed = 1
    if not failed:
        print("self-test: every case was told apart")
    return failed


def main(arguments: list[str]) -> int:
    if arguments[:1] == ["--self-test"]:
        return self_test()
    root = Path(arguments[0]) if arguments else Path(".")
    found = problems(root)
    for problem in found:
        print(problem)
    if not found:
        print("check_legal_texts: no marked place is left")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
