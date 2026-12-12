# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts what the Boa back end of the binding generator has not written yet: the stub count of the plan (4.9).

Usage: python3 stub_count.py <output directory> [--files]

The output directory is the one that `components/script_bindings/codegen/run.py --engine boa` wrote to. Two
things are counted in the `.rs` files below it:

* **stubs**: `js::boa_stub!("<what>", "<issue>")`, which the back end writes in place of a conversion that
  names something that is not on Boa (decision D3 of docs/design/boa-swap/milestone-3.md). The macro is in
  `preck/js/src/lib.rs`; its name is the marker.
* **glue not yet written**: a line `// boa: not yet written: <what> (<issue>)`, which the back end writes in a
  file for each piece of an interface's glue that it does not write yet (entry points, tables, interface
  objects, `Wrap`, proxies).

Both fall as the issues of the milestone are done; the milestone ends with none, except the stubs marked `6a`
and `6e`. With `--files` the files with the most of them are listed too. (Issue 5 adds the library files of
`script_bindings` that are left out on Boa, with `// not yet ported: issue N`.)
"""

import collections
import os
import re
import sys

STUB = re.compile(r'js::boa_stub!\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*\)')
NOTE = re.compile(r"^\s*// boa: not yet written: (.*) \(([^()]*)\)\s*$", re.MULTILINE)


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


def main() -> int:
    arguments = [argument for argument in sys.argv[1:] if not argument.startswith("--")]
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
    print(f"total: {sum(stubs.values()) + sum(notes.values())}")
    if "--files" in sys.argv:
        print("files with the most:")
        for path, number in by_file.most_common(15):
            print(f"  {number:6d}  {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
