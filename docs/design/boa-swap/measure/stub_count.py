# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts what the Boa back end of the binding generator has not written yet: the stub count of the plan (4.9).

Usage: python3 stub_count.py <output directory> [--files] [--library <directory> | --no-library]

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
"""

import collections
import os
import re
import sys

STUB = re.compile(r'js::boa_stub!\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)')
NOTE = re.compile(r"^\s*// boa: not yet written: (.*) \(([^()]*)\)\s*$", re.MULTILINE)
# `// not yet ported: issue 9`, or `// not yet ported: 6e`; the text may go on after the issue.
PORTED = re.compile(r"// not yet ported: (issue \d+|6[ae])\b")
LIBRARY = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "..", "components", "script_bindings"
)
# The directories of the crate's own Rust code that are counted, below the crate's: its files, the Boa versions of
# some of them, and the test build of issue 7 (the root of its test and the files that the root includes).
LIBRARY_DIRECTORIES = ((), ("boa",), ("tests", "generator_tests"))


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


def main() -> int:
    argv = sys.argv[1:]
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
    arguments = [argument for argument in argv if not argument.startswith("--")]
    if len(arguments) != 1:
        print(__doc__)
        return 2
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
    print(f"total: {total}")
    if "--files" in sys.argv:
        print("files with the most:")
        for path, number in by_file.most_common(15):
            print(f"  {number:6d}  {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
