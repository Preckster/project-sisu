# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a call to `OpenProcess` could be reached from a content process on Windows.

Usage: python3 etc/ci/check_no_openprocess.py [--self-test] [root of the checkout]

A content process is to run under a token that cannot open the first process, or any other
(docs/decisions/0004-windows-transport.md, issue #91). Code that calls `OpenProcess` in a content
process therefore either fails there or, worse, works because the lockdown has a hole. So the
function is not to be called from anything that is built into a program that can be a content
process.

Which code that is cannot be read off the source exactly, so the script reads more than that: the
source of every workspace member, and of every crate that a workspace member depends on, for the
target `x86_64-pc-windows-msvc`, through ordinary dependencies (not build dependencies and not
dependencies of tests). It asks Cargo for that list (`cargo metadata --locked`), so the crates
have to be in Cargo's cache; in the `Dependencies` check `cargo deny` has just put them there.

In each `.rs` file it looks for the word `OpenProcess`, and for `NtOpenProcess` and
`ZwOpenProcess`, the system call under it, outside `//` comments. Every place where it finds the
word has to be covered by a line of `etc/ci/openprocess_allowed.txt`, which names the crate, the
files and the reason why that use is not a call that a content process can reach. It exits with 1
when:

* the word is in a file that no line of the list covers: a new use, which is either removed or
  argued for with a new line;
* a line of the list covers nothing any more: the list shrinks with the code.

It does not read C or C++ code, and it does not see a function that is looked up by a name put
together at run time. docs/checks.md says more.

`--self-test` checks the script's own reading and matching on made-up input, without Cargo.
"""

import fnmatch
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
ALLOWED = os.path.join("etc", "ci", "openprocess_allowed.txt")
TARGET = "x86_64-pc-windows-msvc"
# The function, and the system call under it by its two names (`NtOpenProcess`, `ZwOpenProcess`).
WORD = re.compile(r"\b(?:Nt|Zw)?OpenProcess\b")
# Directories of a crate from the registry that are not built into what depends on it.
NOT_BUILT = {"tests", "benches", "examples", "target", ".git"}


def uses_in(text: str) -> list[int]:
    """The numbers of the lines of a Rust source text that hold the word outside a `//` comment."""
    lines = []
    for number, line in enumerate(text.split("\n"), start=1):
        code = line.split("//", 1)[0]
        if WORD.search(code):
            lines.append(number)
    return lines


def read_allowed(text: str) -> list[tuple[str, str, str]]:
    """The lines of the list: (crate, pattern for the path inside the crate, reason)."""
    entries = []
    for number, line in enumerate(text.split("\n"), start=1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = [part.strip() for part in line.split("|")]
        if len(parts) != 3 or not all(parts):
            raise ValueError(f"{ALLOWED}:{number}: not `crate | files | reason`: {line}")
        entries.append((parts[0], parts[1], parts[2]))
    return entries


def judge(
    uses: list[tuple[str, str, int]], entries: list[tuple[str, str, str]]
) -> tuple[list[tuple[str, str, int]], list[tuple[str, str, str]], dict[tuple[str, str, str], int]]:
    """Sort the uses (crate, path, line) into those that no entry covers, and count the others
    by entry. Also the entries that cover nothing."""
    counts = {entry: 0 for entry in entries}
    uncovered = []
    for use in uses:
        crate, path, _line = use
        covering = [e for e in entries if e[0] == crate and fnmatch.fnmatchcase(path, e[1])]
        if covering:
            for entry in covering:
                counts[entry] += 1
        else:
            uncovered.append(use)
    stale = [entry for entry in entries if counts[entry] == 0]
    return uncovered, stale, counts


def crates_of_content_processes(metadata: dict) -> list[dict]:
    """The packages that the workspace members reach through ordinary dependencies."""
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    seen = set()
    queue = list(metadata["workspace_members"])
    while queue:
        package_id = queue.pop()
        if package_id in seen:
            continue
        seen.add(package_id)
        for dependency in nodes[package_id]["deps"]:
            if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
                queue.append(dependency["pkg"])
    return [package for package in metadata["packages"] if package["id"] in seen]


def source_files(package: dict, is_member: bool) -> list[str]:
    """The `.rs` files of a package, relative to its directory, with `/` between the parts."""
    directory = os.path.dirname(package["manifest_path"])
    files = []
    for current, directories, names in os.walk(directory):
        relative = os.path.relpath(current, directory)
        if relative == ".":
            # A workspace member's tests and helper programs are read too: a helper program is
            # started as a child. A crate from outside has only its library built.
            skipped = {"target", ".git"} if is_member else NOT_BUILT
        else:
            skipped = {"target", ".git"}
        directories[:] = [name for name in directories if name not in skipped]
        for name in names:
            if name.endswith(".rs"):
                files.append(os.path.normpath(os.path.join(relative, name)).replace(os.sep, "/"))
    return sorted(files)


def find_uses(metadata: dict) -> tuple[list[tuple[str, str, int]], int, int]:
    members = set(metadata["workspace_members"])
    packages = crates_of_content_processes(metadata)
    uses = set()
    file_count = 0
    for package in packages:
        directory = os.path.dirname(package["manifest_path"])
        for relative in source_files(package, package["id"] in members):
            file_count += 1
            with open(os.path.join(directory, relative), "rb") as file:
                data = file.read()
            if b"OpenProcess" not in data:
                continue
            for line in uses_in(data.decode("utf-8", errors="replace")):
                uses.add((package["name"], relative, line))
    return sorted(uses), len(packages), file_count


def self_test() -> int:
    text = "\n".join(
        [
            "use windows_sys::Win32::System::Threading::OpenProcess;",
            "// OpenProcess is not called here.",
            "let token = OpenProcessToken(process);  // not OpenProcess",
            "let handle = unsafe { OpenProcess(PROCESS_DUP_HANDLE, 0, pid) };",
            "//! Nothing in this crate calls `OpenProcess`.",
            'let name = "OpenProcess";',
            "fn MyOpenProcess() {}",
            "let status = NtOpenProcess(&mut handle, access, &attributes, &client);",
        ]
    )
    assert uses_in(text) == [1, 4, 6, 8], uses_in(text)

    entries = read_allowed(
        "\n# a comment\n\n"
        "bindings | src/**/mod.rs | a declaration\n"
        "probe | test-support/*.rs | the test asks\n"
        "old | src/gone.rs | no longer there\n"
    )
    assert len(entries) == 3
    uses = [
        ("bindings", "src/Windows/Win32/System/Threading/mod.rs", 10),
        ("probe", "test-support/token_child.rs", 5),
        ("probe", "src/lib.rs", 7),
        ("engine", "src/process.rs", 99),
    ]
    uncovered, stale, counts = judge(uses, entries)
    assert uncovered == [("probe", "src/lib.rs", 7), ("engine", "src/process.rs", 99)], uncovered
    assert stale == [("old", "src/gone.rs", "no longer there")], stale
    assert counts[entries[0]] == 1 and counts[entries[1]] == 1

    for bad in ("only | two", "a | | reason"):
        try:
            read_allowed(bad)
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted: {bad}")

    metadata = {
        "workspace_members": ["member"],
        "packages": [{"id": i, "name": i} for i in ("member", "normal", "deep", "build-only", "dev-only", "unused")],
        "resolve": {
            "nodes": [
                {
                    "id": "member",
                    "deps": [
                        {"pkg": "normal", "dep_kinds": [{"kind": None}]},
                        {"pkg": "build-only", "dep_kinds": [{"kind": "build"}]},
                        {"pkg": "dev-only", "dep_kinds": [{"kind": "dev"}]},
                    ],
                },
                {"id": "normal", "deps": [{"pkg": "deep", "dep_kinds": [{"kind": "build"}, {"kind": None}]}]},
                {"id": "deep", "deps": []},
                {"id": "build-only", "deps": []},
                {"id": "dev-only", "deps": []},
                {"id": "unused", "deps": []},
            ]
        },
    }
    reached = sorted(package["name"] for package in crates_of_content_processes(metadata))
    assert reached == ["deep", "member", "normal"], reached
    print("check_no_openprocess.py: the self-test passed.")
    return 0


def main() -> int:
    arguments = sys.argv[1:]
    if "--self-test" in arguments:
        return self_test()
    root = os.path.abspath(arguments[0]) if arguments else DEFAULT_ROOT

    with open(os.path.join(root, ALLOWED), encoding="utf-8") as file:
        entries = read_allowed(file.read())
    result = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        print(f"check_no_openprocess.py: `cargo metadata` failed:\n{result.stderr}", file=sys.stderr)
        return 2
    uses, package_count, file_count = find_uses(json.loads(result.stdout))
    uncovered, stale, counts = judge(uses, entries)

    print(
        f"OpenProcess: {package_count} crates that a workspace member depends on for {TARGET}, "
        f"{file_count} source files read, the word found in {len(uses)} places."
    )
    for entry in entries:
        print(f"  {counts[entry]:3d}  {entry[0]} | {entry[1]} | {entry[2]}")

    if uncovered:
        print(
            f"\n{len(uncovered)} use(s) of OpenProcess that {ALLOWED} does not cover. A content process must not\n"
            "be able to reach a call to OpenProcess (docs/decisions/0004-windows-transport.md). Remove the call, or,\n"
            "if a content process cannot reach it, add a line to the list that says why:",
            file=sys.stderr,
        )
        for crate, path, line in uncovered:
            print(f"  {crate}: {path}:{line}", file=sys.stderr)
    if stale:
        print(f"\n{len(stale)} line(s) of {ALLOWED} cover nothing any more. Delete them:", file=sys.stderr)
        for crate, pattern, _reason in stale:
            print(f"  {crate} | {pattern}", file=sys.stderr)
    if uncovered or stale:
        return 1
    print("No use of OpenProcess outside the list.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
