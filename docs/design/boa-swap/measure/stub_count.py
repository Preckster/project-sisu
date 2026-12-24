# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts what the Boa back end of the binding generator has not written yet: the stub count of the plan (4.9).

Usage: python3 stub_count.py <output directory> [--files] [--library <directory> | --no-library]
       python3 stub_count.py [<output directory>] --scripting [--checkout <directory>] [--files]
       python3 stub_count.py --self-test

The output directory is the one that `components/script_bindings/codegen/run.py --engine boa` wrote to. Four
things are counted, the first two in the `.rs` files below it:

* **stubs**: `js::boa_stub!("<what>", "<issue>")`, which the back end writes in place of a conversion that
  names something that is not on Boa (decision D3 of docs/design/boa-swap/milestone-3.md). The macro is in
  `preck/js/src/lib.rs`; its name is the marker.
* **glue not yet written**: a line `// boa: not yet written: <what> (<issue>)`, which the back end writes in a
  file for each piece of an interface's glue that it does not write yet (entry points, tables, interface
  objects, `Wrap`, proxies).

* **library not yet ported** (issue 5): a comment `// not yet ported: issue N` (or `// not yet ported: 6e`)
  in a `.rs` file of the crate's own code (the files directly in `components/script_bindings`, in `boa/` below it,
  and in `tests/generator_tests/`, which is the test build of issue 7), which marks a file or an
  item that is left out of the build with `--features boa` because it
  names something that Boa does not have. The directory is `components/script_bindings` of the checkout that
  this script is in, unless `--library <directory>` says another, or `--no-library` leaves these out.
* **library stubs** (issue 5): a `js::boa_stub!("<what>", "<issue>")` in those same files, which the crate
  writes by hand where an item compiles on Boa but cannot do its work yet (the conversions of strings and
  DOM objects, in `conversions.rs` and `domstring.rs`). These are stubs like the generator's, counted on a
  line of their own.

All four fall as the issues of the milestone are done; the milestone ends with none, except the stubs marked
`6a` and `6e`. With `--files` the files with the most of them are listed too.

**`--scripting`** (issue 1 of milestone 4, `docs/design/boa-swap/milestone-4.md`; milestone 3's check, section 3) also
counts the stubs of the scripting crates and of the stand-in: every `js::boa_stub!("<what>", "<marker>")` (or
`crate::boa_stub!`, as `preck/js` writes it) in the `.rs` files of `components/script`, `components/script_webcrypto`,
`components/script_webgpu` and `preck/js/src` of the checkout that this script is in (or `--checkout <directory>`),
by marker. A stub that script can reach throws and does not panic (decision D6 of `milestone-5.md`); it is written
`js::boa_stub_message!("<what>", "<marker>")` and counted the same.
A line that begins with `//` is not read, and neither are the directories `tests` and `target`. Decision D3
of the document allows only the markers of a milestone that ports the path: `5`, `6a` to `6e`, `7`, `8` and `9`, and
**never an issue of milestone 4** (`issue 4`, say); a stub with any other marker is listed, and the script then exits
with status 1. The output directory is not needed with the option. The count of issue 19 is the plan's starting
figure, and from then on it only falls. The option is separate, so that the generator's tests that run this script
(`components/script_bindings/codegen/tests/test_boa.py`) read what they always read.

`--self-test` counts made-up files in a temporary directory and fails unless the count is what it should be.
"""

import collections
import os
import re
import sys

STUB = re.compile(r'js::boa_stub!\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)')
# The same call as the scripting crates and the stand-in write it: `crate::boa_stub!` is the stand-in's own.
# `boa_stub_message!` is the message of a stub that throws (decision D6 of milestone 5) and does not panic.
SCRIPTING_STUB = re.compile(
    r'\b(?:js|crate)::boa_stub(?:_message)?!\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)'
)
NOTE = re.compile(r"^\s*// boa: not yet written: (.*) \(([^()]*)\)\s*$", re.MULTILINE)
# `// not yet ported: issue 9`, or `// not yet ported: 6e`; the text may go on after the issue.
PORTED = re.compile(r"// not yet ported: (issue \d+|6[ae])\b")
LIBRARY = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "..", "components", "script_bindings"
)
CHECKOUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "..")
# The directories of the crate's own Rust code that are counted, below the crate's: its files, the Boa versions of
# some of them, and the test build of issue 7 (the root of its test and the files that the root includes).
LIBRARY_DIRECTORIES = ((), ("boa",), ("tests", "generator_tests"))
# What `--scripting` reads (below the checkout), and the markers that decision D3 allows for a stub there.
SCRIPTING_DIRECTORIES = (
    ("components", "script"),
    ("components", "script_webcrypto"),
    ("components", "script_webgpu"),
    ("preck", "js", "src"),
)
SCRIPTING_SKIPPED = ("tests", "target")
ALLOWED_MARKERS = ("5", "6a", "6b", "6c", "6d", "6e", "7", "8", "9")


def issue_key(issue: str) -> tuple[int, int, str]:
    """Orders 'issue 4' before 'issue 12', and the markers of later milestones ('6a', '6e') after them."""
    match = re.fullmatch(r"issue (\d+)", issue)
    return (0, int(match.group(1)), "") if match else (1, 0, issue)


def count(root: str) -> tuple[collections.Counter[str], collections.Counter[str], collections.Counter[str], int]:
    """Returns the stubs and the notes by issue, and both by file, and the number of `.rs` files read."""
    stubs: collections.Counter[str] = collections.Counter()
    notes: collections.Counter[str] = collections.Counter()
    by_file: collections.Counter[str] = collections.Counter()
    files = 0
    for directory, _, names in os.walk(root):
        for name in sorted(names):
            if not name.endswith(".rs"):
                continue
            path = os.path.join(directory, name)
            with open(path, encoding="utf-8") as file:
                text = file.read()
            files += 1
            found_stubs = STUB.findall(text)
            found_notes = NOTE.findall(text)
            for _, issue in found_stubs:
                stubs[issue] += 1
            for _, issue in found_notes:
                notes[issue] += 1
            if found_stubs or found_notes:
                by_file[os.path.relpath(path, root)] = len(found_stubs) + len(found_notes)
    return stubs, notes, by_file, files


def count_library(
    library: str,
) -> tuple[collections.Counter[str], collections.Counter[str], collections.Counter[str]]:
    """The markers `// not yet ported: issue N` and the `js::boa_stub!`s in the crate's own files.

    Returns the markers by issue, the stubs by issue, and both by file. Only the files directly in `library`, in
    its `boa/` directory and in its test build (`tests/generator_tests/`, issue 7) are read: the
    generator, its tests and the WebIDL files are not part of the crate's code, and `codegen/boa_missing_names.txt`
    is not Rust. A stub in a comment is not a stub.
    """
    by_issue: collections.Counter[str] = collections.Counter()
    stubs: collections.Counter[str] = collections.Counter()
    by_file: collections.Counter[str] = collections.Counter()
    for directory in LIBRARY_DIRECTORIES:
        directory = os.path.join(library, *directory)
        if not os.path.isdir(directory):
            continue
        for name in sorted(os.listdir(directory)):
            path = os.path.join(directory, name)
            if not name.endswith(".rs") or not os.path.isfile(path):
                continue
            with open(path, encoding="utf-8") as file:
                text = file.read()
            found = PORTED.findall(text)
            code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("//"))
            found_stubs = STUB.findall(code)
            for issue in found:
                by_issue[issue] += 1
            for _, issue in found_stubs:
                stubs[issue] += 1
            if found or found_stubs:
                by_file[os.path.relpath(path, library)] = len(found) + len(found_stubs)
    return by_issue, stubs, by_file


def count_scripting(checkout: str) -> tuple[collections.Counter[str], collections.Counter[str], int]:
    """The `js::boa_stub!`s of the scripting crates and the stand-in, below `checkout` (see `--scripting`).

    Returns the stubs by marker, the stubs by file, and the number of `.rs` files read. A line that begins with `//`
    is not read (a stub in a comment is not a stub), and neither are the directories `tests` and `target`.
    """
    stubs: collections.Counter[str] = collections.Counter()
    by_file: collections.Counter[str] = collections.Counter()
    files = 0
    for directory in SCRIPTING_DIRECTORIES:
        top = os.path.join(checkout, *directory)
        for current, subdirectories, names in os.walk(top):
            subdirectories[:] = sorted(d for d in subdirectories if d not in SCRIPTING_SKIPPED)
            for name in sorted(names):
                if not name.endswith(".rs"):
                    continue
                path = os.path.join(current, name)
                with open(path, encoding="utf-8") as file:
                    text = file.read()
                files += 1
                code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("//"))
                found = SCRIPTING_STUB.findall(code)
                for _, marker in found:
                    stubs[marker] += 1
                if found:
                    by_file[os.path.relpath(path, checkout)] = len(found)
    return stubs, by_file, files


def print_scripting(checkout: str, list_files: bool) -> tuple[int, int]:
    """Prints the count of `--scripting`; returns the number of stubs and the number with a marker D3 forbids."""
    stubs, by_file, files = count_scripting(checkout)
    print(f"scripting crates and stand-in (.rs files read: {files})")
    print(f"stubs (js::boa_stub!): {sum(stubs.values())}")
    for marker in sorted(stubs, key=issue_key):
        print(f"  {stubs[marker]:6d}  {marker}")
    forbidden = {marker: number for marker, number in stubs.items() if marker not in ALLOWED_MARKERS}
    if forbidden:
        allowed = ", ".join(ALLOWED_MARKERS)
        print(f"stubs with a marker that decision D3 does not allow (only {allowed}): {sum(forbidden.values())}")
        for marker in sorted(forbidden, key=issue_key):
            print(f"  {forbidden[marker]:6d}  {marker}")
    if list_files and by_file:
        print("files of the scripting crates with the most:")
        for path, number in by_file.most_common(15):
            print(f"  {number:6d}  {path}")
    return sum(stubs.values()), sum(forbidden.values())


def self_test() -> int:
    """Counts made-up files and says what went wrong."""
    import tempfile

    files = {
        # Counted: two in `script`, one marked for a later milestone and one for an issue of this one (not allowed).
        "components/script/dom/a.rs": (
            'fn a() { js::boa_stub!("running a script", "5") }\nfn b() { js::boa_stub!("an issue", "issue 4") }\n'
        ),
        # Counted: the stand-in's own spelling, over two lines.
        "preck/js/src/boa/buffers.rs": 'fn c() {\n    crate::boa_stub!("foreign memory",\n        "6a")\n}\n',
        # Counted: a stub that throws.
        "components/script/dom/b.rs": 'fn e() -> Error { error(js::boa_stub_message!("a clone", "6d")) }\n',
        # Not counted: a comment, a doc comment, a test directory, a file that is not Rust, and another crate.
        "components/script_webgpu/lib.rs": '// js::boa_stub!("no", "5")\n/// js::boa_stub!("no", "6e")\n',
        "components/script/tests/t.rs": 'fn t() { js::boa_stub!("no", "7") }\n',
        "components/script_webcrypto/notes.txt": 'js::boa_stub!("no", "7")\n',
        "components/script_bindings/lib.rs": 'fn d() { js::boa_stub!("not read", "8") }\n',
    }
    wrong = []
    with tempfile.TemporaryDirectory() as directory:
        for name, content in files.items():
            path = os.path.join(directory, *name.split("/"))
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as file:
                file.write(content)
        stubs, by_file, read = count_scripting(directory)
    if dict(stubs) != {"5": 1, "issue 4": 1, "6a": 1, "6d": 1}:
        wrong.append(f"the stubs by marker are {dict(stubs)}, not 5, issue 4, 6a and 6d once each")
    if sorted(by_file) != [
        "components/script/dom/a.rs",
        "components/script/dom/b.rs",
        "preck/js/src/boa/buffers.rs",
    ]:
        wrong.append(f"the files with a stub are {sorted(by_file)}")
    if read != 4:
        wrong.append(f"{read} .rs files were read, not 4")
    if wrong:
        print("stub_count.py --self-test: " + "; ".join(wrong))
        return 1
    print("stub_count.py --self-test: every case was counted, or left out, as it should.")
    return 0


def main() -> int:
    argv = sys.argv[1:]
    if argv == ["--self-test"]:
        return self_test()
    library: str | None = LIBRARY
    if "--no-library" in argv:
        argv.remove("--no-library")
        library = None
    if "--library" in argv:
        index = argv.index("--library")
        if index + 1 >= len(argv):
            print(__doc__)
            return 2
        library = argv[index + 1]
        del argv[index : index + 2]
    checkout = CHECKOUT
    if "--checkout" in argv:
        index = argv.index("--checkout")
        if index + 1 >= len(argv):
            print(__doc__)
            return 2
        checkout = argv[index + 1]
        del argv[index : index + 2]
    scripting = "--scripting" in argv
    arguments = [argument for argument in argv if not argument.startswith("--")]
    if len(arguments) > 1 or (len(arguments) == 0 and not scripting):
        print(__doc__)
        return 2
    total = 0
    forbidden = 0
    if arguments:
        root = arguments[0]
        stubs, notes, by_file, files = count(root)
        print(f".rs files read: {files}")
        print(f"stubs (js::boa_stub!): {sum(stubs.values())}")
        for issue in sorted(stubs, key=issue_key):
            print(f"  {stubs[issue]:6d}  {issue}")
        print(f"glue not yet written (// boa: not yet written): {sum(notes.values())}")
        for issue in sorted(notes, key=issue_key):
            print(f"  {notes[issue]:6d}  {issue}")
        total = sum(stubs.values()) + sum(notes.values())
        if library is not None:
            ported, library_stubs, library_files = count_library(library)
            print(f"library not yet ported (// not yet ported): {sum(ported.values())}")
            for issue in sorted(ported, key=issue_key):
                print(f"  {ported[issue]:6d}  {issue}")
            print(f"library stubs (js::boa_stub! in the crate's own files): {sum(library_stubs.values())}")
            for issue in sorted(library_stubs, key=issue_key):
                print(f"  {library_stubs[issue]:6d}  {issue}")
            total += sum(ported.values()) + sum(library_stubs.values())
            by_file.update({f"(library) {path}": number for path, number in library_files.items()})
    else:
        by_file = collections.Counter()
    if scripting:
        found, forbidden = print_scripting(checkout, "--files" in sys.argv)
        total += found
    print(f"total: {total}")
    if "--files" in sys.argv and arguments:
        print("files with the most:")
        for path, number in by_file.most_common(15):
            print(f"  {number:6d}  {path}")
    return 1 if forbidden else 0


if __name__ == "__main__":
    sys.exit(main())
