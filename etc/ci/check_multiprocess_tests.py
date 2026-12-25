# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a test of the engine's multiprocess test program is not in its list.

Usage: python3 etc/ci/check_multiprocess_tests.py [--self-test] [root of the checkout]

`components/servo/tests/multiprocess.rs` has a test harness of its own, so nothing finds a test by
itself. Each file of `multiprocess/` names its tests in `tests![..];`, and the block
`mod multiprocess { .. }` of the root file names the files. The script exits with 1 for a file that
the block does not name (it is not even compiled), for a block that is not in the order of the names,
and for a `fn test_..()` without parameters that the `tests![..]` of its file does not name.

`--self-test` runs the check on made-up files.
"""

import os
import re
import sys
import tempfile

ROOT_FILE = "components/servo/tests/multiprocess.rs"
FOLDER = "components/servo/tests/multiprocess"
BLOCK = re.compile(r"^mod multiprocess \{\n(.*?)^\}", re.MULTILINE | re.DOTALL)
DECLARATION = re.compile(r"^\s*(?:pub\(crate\) )?mod (\w+);", re.MULTILINE)
# A test takes no parameters: a function with some is a helper that tests call.
TEST = re.compile(r"^(?:pub(?:\(crate\))? )?fn (test_\w+)\(\)", re.MULTILINE)
LIST = re.compile(r"^tests!\[(.*?)\];", re.MULTILINE | re.DOTALL)


def read(path: str) -> str:
    """The file without its comment lines."""
    with open(path, encoding="utf-8") as file:
        return re.sub(r"^\s*//.*$", "", file.read(), flags=re.MULTILINE)


def check(root: str) -> list[str]:
    block = BLOCK.search(read(os.path.join(root, ROOT_FILE)))
    if not block:
        return [f"{ROOT_FILE}: there is no block `mod multiprocess {{ .. }}`"]
    named = DECLARATION.findall(block[1])
    problems = []
    if named != sorted(named):
        problems.append(f"{ROOT_FILE}: the files in `mod multiprocess` are not in the order of their names")
    for folder, _, files in sorted(os.walk(os.path.join(root, FOLDER))):
        for name in sorted(files):
            if not name.endswith(".rs"):
                continue
            path = os.path.join(folder, name)
            shown = os.path.relpath(path, root)
            if os.path.relpath(path, os.path.join(root, FOLDER))[: -len(".rs")] not in named:
                problems.append(f"{shown}: add `pub(crate) mod {name[:-3]};` to `mod multiprocess` in {ROOT_FILE}")
                continue
            code = read(path)
            listed = {word for entries in LIST.findall(code) for word in re.findall(r"\w+", entries)}
            for test in TEST.findall(code):
                if test not in listed:
                    problems.append(f"{shown}: `{test}` never runs: add it to `tests![..]` in this file")
    return problems


def self_test() -> int:
    test = "fn test_a() {}\n"
    listed = "tests![test_a];\n" + test
    root = "mod multiprocess {\n    pub(crate) mod a;\n}\n"
    two = "mod multiprocess {\n    pub(crate) mod b;\n    pub(crate) mod a;\n}\n"
    # (what is tried, the root file, the files of the folder, the number of problems)
    cases = [
        ("all is listed", root, {"a.rs": listed}, 0),
        ("a list of several lines", root, {"a.rs": "tests![\n    test_a,\n];\n" + test}, 0),
        ("a file that is not named", root, {"a.rs": listed, "b.rs": listed}, 1),
        ("a file in a folder", root, {"a.rs": listed, "c/d.rs": listed}, 1),
        ("a test that is not listed", root, {"a.rs": listed + "fn test_b() {}\n"}, 1),
        ("a file without a list", root, {"a.rs": test}, 1),
        ("listed in a comment only", root, {"a.rs": "// tests![test_a];\n" + test}, 1),
        ("a helper with parameters", root, {"a.rs": listed + "fn test_b(x: bool) {}\n"}, 0),
        ("files out of order", two, {"a.rs": listed, "b.rs": ""}, 1),
        ("no block", "", {}, 1),
    ]
    failures = 0
    for what, root_file, files, expected in cases:
        with tempfile.TemporaryDirectory() as folder:
            made = {ROOT_FILE: root_file, **{f"{FOLDER}/{name}": text for name, text in files.items()}}
            for name, content in made.items():
                os.makedirs(os.path.dirname(os.path.join(folder, name)), exist_ok=True)
                with open(os.path.join(folder, name), "w", encoding="utf-8") as file:
                    file.write(content)
            reported = check(folder)
            if len(reported) != expected:
                print(f"self-test failed, {what}: reported {reported}, expected {expected} problem(s)")
                failures += 1
    if not failures:
        print("self-test passed")
    return 1 if failures else 0


def main(arguments: list[str]) -> int:
    if arguments[:1] == ["--self-test"]:
        return self_test()
    here = os.path.dirname(os.path.abspath(__file__))
    root = arguments[0] if arguments else os.path.dirname(os.path.dirname(here))
    problems = check(root)
    for problem in problems:
        print(problem)
    if problems:
        return 1
    print("Every test of the multiprocess test program is in its list.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
