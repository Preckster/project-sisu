# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Stops direct use of the JavaScript engine from spreading.

Usage: python3 etc/ci/check_engine_calls.py [--write] [root of the checkout]

Servo's scripting crates mostly use the engine through a small vocabulary of types (`JSContext`, `HandleObject`
and a few more). A few dozen files go further and use functions of the engine's own API, which live in
`js::rust::wrappers2`, `js::rust::wrappers` and `js::glue`. Those files are what a replacement engine would have
to supply or rewrite, so their number must not grow without someone deciding that it should
(docs/design/boa-swap.md, section 2.1).

The script finds those files with the counter that produced the figures of the plan
(docs/design/boa-swap/measure/js_surface.py), compares them with two lists, and exits with 1, naming each file,
when a file is on the wrong side of either:

* `etc/ci/engine_calls.txt`: the files that import from those modules (`use js::glue::f;`) or import a module
  itself (`use js::rust::wrappers2;`). These are the 49 files of the plan.
* `etc/ci/engine_calls_by_path.txt`: the other files that call them by path, without importing from them
  (`js::rust::wrappers2::f(..)`, or `wrappers2::f(..)` after an import of `js::rust`). The plan did not count these.

A file that is on neither list but belongs on one is a new direct use. A file that is on a list but no longer
belongs there is good news, and the list should shrink with it.

It also prints the figures of section 2.1 of the plan, so that they can be followed over time. It only reads
source files: it needs Python and nothing else, no Rust toolchain and no build.

`--write` rewrites both lists from the source files, for when the change is intended.
"""

import importlib.util
import os
import sys
from types import ModuleType

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
MEASURE = os.path.join("docs", "design", "boa-swap", "measure", "js_surface.py")
LIST = os.path.join("etc", "ci", "engine_calls.txt")
LIST_BY_PATH = os.path.join("etc", "ci", "engine_calls_by_path.txt")
# The plan's "8 most imported items" (section 2.1).
TOP = 8

LICENCE = """\
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""

HEADER = (
    LICENCE
    + """
# The files of Servo's scripting crates (components/script, script_bindings,
# script_webcrypto and script_webgpu) that import from `js::rust::wrappers2`,
# `js::rust::wrappers` or `js::glue`, or import one of those modules: the
# files that call the JavaScript engine directly. One path per line, relative
# to the root of the repository, in sorted order.
#
# etc/ci/check_engine_calls.py compares this list with the source files and
# fails when they differ. Do not add a file to get a check to pass: first ask
# whether the call belongs in the `preck-js` seam instead. A monthly merge of
# Servo that adds files here says so in its pull request. To rewrite the list
# after a deliberate change, run `python3 etc/ci/check_engine_calls.py --write`.
# See docs/checks.md and docs/design/boa-swap.md, section 2.1.
"""
)

HEADER_BY_PATH = (
    LICENCE
    + """
# The files of Servo's scripting crates (components/script, script_bindings,
# script_webcrypto and script_webgpu) that call the JavaScript engine's own
# API by path, without importing from `js::rust::wrappers2`,
# `js::rust::wrappers` or `js::glue`: for example
# `js::rust::wrappers2::JS_GetElement(..)`. They are not on the main list,
# etc/ci/engine_calls.txt, and the plan counted only the files on that list.
# One path per line, relative to the root of the repository, in sorted order.
#
# etc/ci/check_engine_calls.py compares this list with the source files and
# fails when they differ, in the same way as for the main list. Do not add a
# file to get a check to pass: first ask whether the call belongs in the
# `preck-js` seam instead. To rewrite the list after a deliberate change, run
# `python3 etc/ci/check_engine_calls.py --write`. See docs/checks.md.
"""
)


def load_counter(root: str) -> ModuleType:
    """Loads the plan's measuring script, so that the check and the plan cannot count differently."""
    path = os.path.join(root, MEASURE)
    spec = importlib.util.spec_from_file_location("js_surface", path)
    if spec is None or spec.loader is None:
        raise SystemExit(f"error: cannot load {MEASURE}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def read_list(path: str) -> list[str]:
    with open(path, encoding="utf-8") as file:
        lines = [line.strip() for line in file]
    return [line for line in lines if line and not line.startswith("#")]


def relative(root: str, paths: list[str]) -> list[str]:
    return sorted(os.path.relpath(path, root).replace(os.sep, "/") for path in paths)


def compare(listed: list[str], found: list[str], list_path: str, new: str, gone: str) -> list[str]:
    """The errors for one list: what the source has that the list lacks, and the reverse.

    `new` and `gone` say what each of the two cases means, as the end of a sentence about the file.
    """
    errors = []
    for path in sorted(set(found) - set(listed)):
        errors.append(f"error: {path} {new}, and is not on the list in {list_path}.")
    for path in sorted(set(listed) - set(found)):
        errors.append(f"error: {path} is on the list in {list_path} but {gone}.")
    for path in sorted({path for path in listed if listed.count(path) > 1}):
        errors.append(f"error: {path} is on the list in {list_path} more than once.")
    if not errors and listed != sorted(listed):
        errors.append(f"error: the list in {list_path} is not in sorted order.")
    return errors


def write_list(root: str, list_path: str, header: str, paths: list[str]) -> None:
    with open(os.path.join(root, list_path), "w", encoding="utf-8") as file:
        file.write(header + "\n" + "".join(f"{path}\n" for path in paths))
    print(f"Wrote {len(paths)} files to {list_path}.")


def main(argv: list[str]) -> int:
    write = "--write" in argv
    args = [arg for arg in argv if arg != "--write"]
    root = os.path.abspath(args[0]) if args else DEFAULT_ROOT

    counter = load_counter(root)
    imports, _, layer_by_path = counter.scan(root)
    if not imports:
        print(f"error: found no Rust files under components/{{{','.join(counter.CRATES)}}} in {root}")
        print("The crates may have moved. Update CRATES in", MEASURE, "and the lists.")
        return 1

    importers = counter.engine_api_files(imports)
    found_imports = relative(root, importers)
    found_by_path = relative(root, [path for path, named in layer_by_path.items() if named and path not in importers])

    counts = counter.count_imports(imports)
    total = sum(counts.values())
    top = sum(n for _, n in counts.most_common(TOP))
    importing = sum(1 for seen in imports.values() if seen)
    half, running = 0, 0
    for _, n in counts.most_common():
        running, half = running + n, half + 1
        if running * 2 >= total:
            break
    figures = [
        ("Rust files in the four scripting crates", f"{len(imports)}"),
        ("Files with a `use js::` statement", f"{importing}"),
        ("Distinct items imported from `js`", f"{len(counts)}"),
        (f"Share of all imports made by the {TOP} most imported items", f"{100 * top / total:.1f}% ({top} of {total})"),
        ("Fewest items that make up half of all imports", f"{half}"),
        ("Files importing from wrappers2, wrappers or glue", f"{len(found_imports)}"),
        ("Other files calling those modules by path", f"{len(found_by_path)}"),
    ]
    print("Direct use of the JavaScript engine, as counted in section 2.1 of docs/design/boa-swap.md")
    for label, value in figures:
        print(f"  {label + ':':<62}{value}")

    if write:
        write_list(root, LIST, HEADER, found_imports)
        write_list(root, LIST_BY_PATH, HEADER_BY_PATH, found_by_path)
        return 0

    errors = compare(
        read_list(os.path.join(root, LIST)),
        found_imports,
        LIST,
        "imports from the engine's API (`js::rust::wrappers2`, `js::rust::wrappers` or `js::glue`)",
        "no longer imports from the engine's API (or no longer exists)",
    )
    errors += compare(
        read_list(os.path.join(root, LIST_BY_PATH)),
        found_by_path,
        LIST_BY_PATH,
        "calls the engine's API by path, as in `js::rust::wrappers2::f(..)` or `wrappers2::f(..)`",
        "no longer calls the engine's API by path (or no longer exists)",
    )
    if not errors:
        print(
            f"OK: the {len(found_imports)} files on the list in {LIST} and the {len(found_by_path)} files on the list "
            f"in {LIST_BY_PATH} are exactly the files that call the engine directly."
        )
        return 0

    print()
    print("\n".join(errors))
    print()
    if any("is on the list" not in error and "sorted" not in error for error in errors):
        print("A new file that calls the engine directly makes the replacement of the engine harder.")
        print("Prefer the safe wrappers in `preck-js` or in components/script_bindings/js.rs. If the call has to")
        print("stay, add the file to the right list and say why in the pull request.")
    if any("is on the list" in error for error in errors):
        print("Good news: take the file off the list, so that the lists keep matching the source.")
    print("To rewrite both lists from the source: python3 etc/ci/check_engine_calls.py --write")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
