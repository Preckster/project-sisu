# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Stops direct use of the JavaScript engine from spreading.

Usage: python3 etc/ci/check_engine_calls.py [--write] [root of the checkout]

Servo's scripting crates mostly use the engine through a small vocabulary of types (`JSContext`, `HandleObject`
and a few more). A few dozen files go further and import functions of the engine's own API from
`js::rust::wrappers2`, `js::rust::wrappers` or `js::glue`. Those files are what a replacement engine would have
to supply or rewrite, so their number must not grow without someone deciding that it should
(docs/design/boa-swap.md, section 2.1).

The script finds those files with the counter that produced the figures of the plan
(docs/design/boa-swap/measure/js_surface.py), compares them with the list kept in
`etc/ci/engine_calls.txt`, and exits with 1, naming each file, when:

* a file imports from those modules and is not on the list (a new direct use), or
* a file is on the list and no longer imports from them (the list should shrink with it).

It also prints the figures of section 2.1 of the plan, so that they can be followed over time. It only reads
source files: it needs Python and nothing else, no Rust toolchain and no build.

`--write` rewrites the list from the source files, for when the change is intended.
"""

import importlib.util
import os
import re
import sys
from types import ModuleType

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
MEASURE = os.path.join("docs", "design", "boa-swap", "measure", "js_surface.py")
LIST = os.path.join("etc", "ci", "engine_calls.txt")
# The plan's "8 most imported items" (section 2.1).
TOP = 8

HEADER = """\
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The files of Servo's scripting crates (components/script, script_bindings,
# script_webcrypto and script_webgpu) that import from `js::rust::wrappers2`,
# `js::rust::wrappers` or `js::glue`: the files that call the JavaScript engine
# directly. One path per line, relative to the root of the repository, in
# sorted order.
#
# etc/ci/check_engine_calls.py compares this list with the source files and
# fails when they differ. Do not add a file to get a check to pass: first ask
# whether the call belongs in the `preck-js` seam instead. A monthly merge of
# Servo that adds files here says so in its pull request. To rewrite the list
# after a deliberate change, run `python3 etc/ci/check_engine_calls.py --write`.
# See docs/checks.md and docs/design/boa-swap.md, section 2.1.
"""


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


def names_layer_outside_use(counter: ModuleType, path: str) -> bool:
    """Whether a file calls `js::glue::f(..)` and the like by path, which the plan's count leaves out."""
    with open(path, encoding="utf-8") as file:
        text = counter.USE.sub("", file.read())
    return any(re.search(r"(?<![A-Za-z0-9_])" + re.escape(layer), text) for layer in counter.FUNCTION_LAYERS)


def main(argv: list[str]) -> int:
    write = "--write" in argv
    args = [arg for arg in argv if arg != "--write"]
    root = os.path.abspath(args[0]) if args else DEFAULT_ROOT

    counter = load_counter(root)
    imports, _ = counter.scan(root)
    if not imports:
        print(f"error: found no Rust files under components/{{{','.join(counter.CRATES)}}} in {root}")
        print("The crates may have moved. Update CRATES in", MEASURE, "and the list.")
        return 1

    found = relative(root, counter.engine_api_files(imports))

    counts = counter.count_imports(imports)
    total = sum(counts.values())
    top = sum(n for _, n in counts.most_common(TOP))
    importing = sum(1 for seen in imports.values() if seen)
    by_name = [
        path
        for path in sorted(imports)
        if os.path.relpath(path, root).replace(os.sep, "/") not in found and names_layer_outside_use(counter, path)
    ]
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
        ("Files importing from wrappers2, wrappers or glue", f"{len(found)}"),
        ("Other files naming those modules by path (not checked)", f"{len(by_name)}"),
    ]
    print("Direct use of the JavaScript engine, as counted in section 2.1 of docs/design/boa-swap.md")
    for label, value in figures:
        print(f"  {label + ':':<62}{value}")

    if write:
        with open(os.path.join(root, LIST), "w", encoding="utf-8") as file:
            file.write(HEADER + "\n" + "".join(f"{path}\n" for path in found))
        print(f"Wrote {len(found)} files to {LIST}.")
        return 0

    listed = read_list(os.path.join(root, LIST))
    added = sorted(set(found) - set(listed))
    gone = sorted(set(listed) - set(found))
    duplicates = sorted({path for path in listed if listed.count(path) > 1})
    unsorted = listed != sorted(listed)

    if not (added or gone or duplicates or unsorted):
        print(f"OK: the {len(listed)} files on the list in {LIST} are exactly the files that call the engine directly.")
        return 0

    print()
    for path in added:
        items = sorted(item for item in imports[os.path.join(root, path)] if item.startswith(counter.FUNCTION_LAYERS))
        print(f"error: {path} imports from the engine's API and is not on the list in {LIST}:")
        print(f"       {', '.join(items)}")
    for path in gone:
        print(
            f"error: {path} is on the list in {LIST} but no longer imports from the engine's API (or no longer exists)."
        )
    for path in duplicates:
        print(f"error: {path} is on the list in {LIST} more than once.")
    if unsorted and not (added or gone or duplicates):
        print(f"error: the list in {LIST} is not in sorted order.")

    print()
    if added:
        print("A new file that calls the engine directly makes the replacement of the engine harder.")
        print("Prefer the safe wrappers in `preck-js` or in components/script_bindings/js.rs. If the call has to")
        print("stay, add the file to the list and say why in the pull request.")
    if gone:
        print("Good news: take the file off the list, so that the list keeps matching the source.")
    print("To rewrite the list from the source: python3 etc/ci/check_engine_calls.py --write")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
