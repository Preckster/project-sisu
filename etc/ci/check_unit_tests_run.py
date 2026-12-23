# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a test is written where Cargo will never run it: in a target with `test = false`.

Usage: python3 etc/ci/check_unit_tests_run.py [--self-test] [root of the checkout]

Cargo builds no test program for a target (`[lib]`, `[[bin]]`, `[[test]]`, `[[example]]`,
`[[bench]]`) whose `Cargo.toml` says `test = false`, so a `#[test]` in its sources is not even
compiled, and nothing says so. For every such target of every `Cargo.toml` that git tracks, the
script reads the target's root file and every file that it declares with `mod name;`, and exits
with 1 when one of them holds a test. It also exits with 1 for a `mod name;` that it cannot
follow: one whose file it does not find, or an indented one, which is inside a block and so has
its file in another folder. It does not follow `include!`.

`--self-test` runs the check on made-up crates.
"""

import os
import re
import subprocess
import sys
import tempfile
import tomllib

# `#[test]`, `#[tokio::test]`, `#[rstest]`, `#[test_case(..)]`, `proptest!` and `quickcheck!`.
TEST = re.compile(r"#\[\s*(?:\w+\s*::\s*)*(?:test|rstest|test_case)\b|\b(?:proptest|quickcheck)!")
# `mod name;`, with the attributes before it, where a `#[path = ".."]` would be.
MODULE = re.compile(r"((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?\bmod\s+(\w+)\s*;")
PATH = re.compile(r'#\[\s*path\s*=\s*"([^"]+)"')
# The folder in which Cargo looks for a target that names no `path`.
FOLDERS = {"bin": "src/bin", "test": "tests", "example": "examples", "bench": "benches"}


def targets_without_tests(manifest: dict, crate: str):
    """The root files of the targets of one `Cargo.toml` that say `test = false`."""
    for kind in ("lib", *FOLDERS):
        entries = [manifest.get(kind, {})] if kind == "lib" else manifest.get(kind, [])
        for target in entries:
            if target.get("test") is not False:
                continue
            if "path" in target:
                candidates = [target["path"]]
            elif kind == "lib":
                candidates = ["src/lib.rs"]
            else:
                name = target["name"]
                candidates = [f"{FOLDERS[kind]}/{name}.rs", f"{FOLDERS[kind]}/{name}/main.rs"]
                if kind == "bin":
                    candidates.append("src/main.rs")
            for candidate in candidates:
                path = os.path.normpath(os.path.join(crate, candidate))
                if os.path.isfile(path):
                    yield path
                    break


def read_module_tree(root_file: str) -> tuple[list[str], list[tuple[str, str]]]:
    """The files of the module tree under `root_file` that hold a test, and the declarations
    (file, module name) that cannot be followed."""
    found, lost, seen = [], [], set()
    # A root file and a `mod.rs` keep their modules beside them, any other file in a folder of its name.
    waiting = [(root_file, os.path.dirname(root_file))]
    while waiting:
        path, folder = waiting.pop()
        if path in seen:
            continue
        seen.add(path)
        with open(path, encoding="utf-8") as file:
            code = re.sub(r"^\s*//.*$", "", file.read(), flags=re.MULTILINE)
        if TEST.search(code):
            found.append(path)
        for declaration in MODULE.finditer(code):
            attributes, name = declaration.groups()
            before = code[code.rfind("\n", 0, declaration.start()) + 1 : declaration.start()]
            renamed = PATH.search(attributes)
            if renamed:
                child = os.path.normpath(os.path.join(os.path.dirname(path), renamed[1]))
                candidates = [(child, os.path.dirname(child))]
            else:
                inner = os.path.join(folder, name)
                candidates = [(f"{inner}.rs", inner), (os.path.join(inner, "mod.rs"), inner)]
            children = [candidate for candidate in candidates if os.path.isfile(candidate[0])]
            if not children or before.isspace():
                lost.append((path, name))
            waiting.extend(children)
    return sorted(found), sorted(lost)


def check(root: str, manifests: list[str]) -> list[str]:
    problems = []
    for manifest in manifests:
        with open(os.path.join(root, manifest), "rb") as file:
            content = tomllib.load(file)
        crate = os.path.dirname(os.path.join(root, manifest))
        for target in targets_without_tests(content, crate):
            found, lost = read_module_tree(target)
            where = f"{manifest} says `test = false` for the target {os.path.relpath(target, root)}"
            for path in found:
                problems.append(f"{os.path.relpath(path, root)} holds a test that never runs: {where}")
            for path, name in lost:
                problems.append(
                    f"{os.path.relpath(path, root)} declares `mod {name};`, which this check cannot "
                    f"follow, so a test there would go unseen: {where}"
                )
    return problems


def self_test() -> int:
    test = "#[test]\nfn t() {}\n"
    lib = '[lib]\npath = "lib.rs"\ntest = false\n'
    # (what is tried, the files of the crate, the files that must be reported)
    cases = [
        ("in the root file", {"Cargo.toml": lib, "lib.rs": test}, ["lib.rs"]),
        ("in a module", {"Cargo.toml": lib, "lib.rs": "pub mod a;", "a.rs": test}, ["a.rs"]),
        (
            "in a module of a module",
            {"Cargo.toml": lib, "lib.rs": "mod a;", "a/mod.rs": "pub(crate) mod b;", "a/b.rs": test},
            ["a/b.rs"],
        ),
        ("beside a file", {"Cargo.toml": lib, "lib.rs": "mod a;", "a.rs": "mod b;", "a/b.rs": test}, ["a/b.rs"]),
        ("in a renamed module", {"Cargo.toml": lib, "lib.rs": '#[path = "x.rs"]\nmod a;', "x.rs": test}, ["x.rs"]),
        ("in an inline module", {"Cargo.toml": lib, "lib.rs": "mod a { mod b; }", "a/b.rs": test}, ["lib.rs"]),
        (
            "in an inline module, with a file of the same name beside",
            {"Cargo.toml": lib, "lib.rs": "mod a {\n    mod b;\n}", "b.rs": "", "a/b.rs": test},
            ["lib.rs"],
        ),
        ("an async test", {"Cargo.toml": lib, "lib.rs": "#[tokio::test]\nasync fn t() {}"}, ["lib.rs"]),
        ("a property test", {"Cargo.toml": lib, "lib.rs": "proptest! {}"}, ["lib.rs"]),
        ("a binary", {"Cargo.toml": '[[bin]]\nname = "b"\ntest = false\n', "src/main.rs": test}, ["src/main.rs"]),
        ("a test target", {"Cargo.toml": '[[test]]\nname = "t"\ntest = false\n', "tests/t.rs": test}, ["tests/t.rs"]),
        ("the switch is on", {"Cargo.toml": '[lib]\npath = "lib.rs"\n', "lib.rs": test}, []),
        ("a test of another target", {"Cargo.toml": lib, "lib.rs": "", "tests/t.rs": test}, []),
        ("a comment", {"Cargo.toml": lib, "lib.rs": "// #[test]\n/// mod a;\n", "a.rs": test}, []),
        ("only `cfg(test)`", {"Cargo.toml": lib, "lib.rs": "#[cfg(test)]\nfn helper() {}"}, []),
    ]
    failures = 0
    for what, files, expected in cases:
        with tempfile.TemporaryDirectory() as root:
            for name, content in files.items():
                os.makedirs(os.path.dirname(os.path.join(root, name)), exist_ok=True)
                with open(os.path.join(root, name), "w", encoding="utf-8") as file:
                    file.write(content)
            reported = [problem.split(" ", 1)[0] for problem in check(root, ["Cargo.toml"])]
            if reported != expected:
                print(f"self-test failed, {what}: reported {reported}, expected {expected}")
                failures += 1
    if not failures:
        print("self-test passed")
    return 1 if failures else 0


def main(arguments: list[str]) -> int:
    if arguments[:1] == ["--self-test"]:
        return self_test()
    here = os.path.dirname(os.path.abspath(__file__))
    root = arguments[0] if arguments else os.path.dirname(os.path.dirname(here))
    listed = subprocess.run(
        ["git", "-C", root, "ls-files", "-z", "--", "Cargo.toml", "*/Cargo.toml"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    manifests = [name for name in listed.split("\0") if name]
    problems = check(root, manifests)
    for problem in problems:
        print(problem)
    if problems:
        print("\nTurn the target's tests on, or move the tests into a test target of the crate.")
        return 1
    print(f"No test is written where it never runs: {len(manifests)} manifests read.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
