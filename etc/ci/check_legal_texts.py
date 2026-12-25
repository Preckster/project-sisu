# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails a build that shows the first-run screen by default while a legal text is a marked place.

Usage: python3 etc/ci/check_legal_texts.py [--self-test] [root of the checkout]

A release build runs this (rule FN9 of docs/design/first-run.md): nobody may get a program
whose privacy notice or terms of use are still to be written. The legal wording of the screen is
all in one file, preck/shell/src/strings/legal.rs. A marked place says PLACEHOLDER or STILL TO
BE WRITTEN. While the screen is off by default (`SHOWN_BY_DEFAULT` in first_run.rs) nobody is
shown a marked place, and the check passes. A tree that has the screen and not that line or not
that file fails.

`--self-test` shows on made-up trees that each case is told from the others.
"""

import re
import sys
import tempfile
from pathlib import Path

FILE = "preck/shell/src/strings/legal.rs"
SCREEN = "preck/shell/src/first_run.rs"
MARKS = ["PLACEHOLDER", "STILL TO BE WRITTEN"]


def problems(root: Path) -> list[str]:
    legal = root / FILE
    screen = root / SCREEN
    if not screen.is_file():
        # A tree from before the screen holds no wording of it.
        return []
    setting = re.search(r"^pub const SHOWN_BY_DEFAULT: bool = (true|false);$", screen.read_text(encoding="utf-8"), re.M)
    if not setting:
        return [f"{SCREEN} does not say whether the screen is shown by default"]
    if setting[1] == "false":
        return []
    if not legal.is_file():
        return [f"{FILE} is not there, and the screen is shown"]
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
    on = {SCREEN: "pub const SHOWN_BY_DEFAULT: bool = true;\n"}
    off = {SCREEN: "pub const SHOWN_BY_DEFAULT: bool = false;\n"}
    marked = {FILE: 'pub const A: &str = "[PLACEHOLDER: terms]";\n'}
    unwritten = {FILE: 'pub const A: &str = "[THE TERMS, STILL TO BE WRITTEN]";\n'}
    written = {FILE: '//! A PLACEHOLDER in a comment.\npub const A: &str = "Terms.";\n'}
    cases = [
        ("on, written", on | written, 0),
        ("on, placeholder", on | marked, 1),
        ("on, still to be written", on | unwritten, 1),
        ("on, without the file", on, 1),
        ("off, still to be written", off | unwritten, 0),
        ("no setting", {SCREEN: ""} | written, 1),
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
    tree = Path(__file__).resolve().parents[2]
    if not (tree / FILE).is_file():
        print(f"self-test: {FILE} is not in this tree")
        failed = 1
    # The setting of this tree can be read.
    if any("does not say" in problem for problem in problems(tree)):
        print(f"self-test: the setting in {SCREEN} cannot be read")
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
        print("check_legal_texts: no marked place is shown")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
