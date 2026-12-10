# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Measures how Servo's scripting crates use the `js` crate (mozjs).

Usage: python3 js_surface.py <root of the checkout>

It reads every Rust file of the four crates that depend on SpiderMonkey and
reports what they import from `js`, how concentrated those imports are, and
how many files a stand-in offering only the most imported items would cover.
"""

import collections
import os
import re
import sys
from collections.abc import Iterator

CRATES = ["script", "script_bindings", "script_webcrypto", "script_webgpu"]
USE = re.compile(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?use\s+(?:::)?js::(.*?);", re.S | re.M)
# The modules of mozjs that hold functions of the engine's API, as opposed to types.
FUNCTION_LAYERS = ("js::rust::wrappers2::", "js::rust::wrappers::", "js::glue::")
# The same modules imported as modules (`use js::rust::wrappers2;`), after which their functions are called as
# `wrappers2::f(..)`.
LAYER_MODULES = tuple(layer.removesuffix("::") for layer in FUNCTION_LAYERS)
# A call by path, outside a `use` statement, in any spelling: `js::glue::f(..)`, `rust::wrappers2::f(..)` or
# `wrappers2::f(..)`.
LAYER_BY_PATH = re.compile(r"(?<![A-Za-z0-9_])(?:wrappers2|wrappers|glue)::")


def expand(prefix: str, tree: str) -> Iterator[str]:
    """Expands a use-tree such as `a::{b, c::{d, e as f}}` into full paths."""
    tree = tree.strip()
    if not tree:
        return
    brace = tree.find("{")
    if brace == -1:
        name = re.sub(r"\s+as\s+\w+$", "", tree).strip()
        if name:
            yield re.sub(r"\s+", "", prefix + name)
        return
    head, inner = tree[:brace], tree[brace + 1 : tree.rindex("}")]
    depth, part = 0, ""
    for char in inner + ",":
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
        if char == "," and depth == 0:
            yield from expand(prefix + head, part)
            part = ""
        else:
            part += char


def scan(root: str) -> tuple[dict[str, set[str]], dict[str, bool], dict[str, bool]]:
    """Reads the Rust files of the four crates.

    Returns three dictionaries keyed by file path: the items each file imports from `js`, whether the file
    names the crate by path outside a `use` statement, and whether it names one of the modules of
    `FUNCTION_LAYERS` by path outside a `use` statement (comment lines are ignored).
    """
    imports: dict[str, set[str]] = {}
    by_path: dict[str, bool] = {}
    layer_by_path: dict[str, bool] = {}
    for crate in CRATES:
        for directory, _, names in os.walk(os.path.join(root, "components", crate)):
            for name in names:
                if not name.endswith(".rs"):
                    continue
                path = os.path.join(directory, name)
                with open(path, encoding="utf-8") as file:
                    text = file.read()
                seen: set[str] = set()
                for match in USE.finditer(text):
                    seen.update(expand("js::", match.group(1)))
                imports[path] = seen
                outside_use = USE.sub("", text)
                by_path[path] = re.search(r"(?<![A-Za-z0-9_])js::[a-z]", outside_use) is not None
                code = "\n".join(line for line in outside_use.splitlines() if not line.lstrip().startswith("//"))
                layer_by_path[path] = LAYER_BY_PATH.search(code) is not None
    return imports, by_path, layer_by_path


def is_engine_api(item: str) -> bool:
    """Whether an imported item is a function of the engine's API, or one of the modules that hold them."""
    return item in LAYER_MODULES or item.startswith(FUNCTION_LAYERS)


def engine_api_files(imports: dict[str, set[str]]) -> list[str]:
    """The files that import a function of the engine's API, or one of its modules, in path order."""
    return sorted(p for p, seen in imports.items() if any(is_engine_api(item) for item in seen))


def count_imports(imports: dict[str, set[str]]) -> collections.Counter[str]:
    """For each item imported from `js`, the number of files that import it."""
    counts: collections.Counter[str] = collections.Counter()
    for seen in imports.values():
        counts.update(seen)
    return counts


def main(root: str) -> None:
    imports, by_path, _ = scan(root)

    counts = count_imports(imports)
    ranked = [item for item, _ in counts.most_common()]
    total = sum(counts.values())
    importing = [path for path, seen in imports.items() if seen]

    print(f"Rust files: {len(imports)}")
    print(f"files with a `use js::` statement: {len(importing)}")
    print(f"files that never mention the crate: {sum(1 for p, s in imports.items() if not s and not by_path[p])}")
    print(f"files that name the crate by path outside a `use`: {sum(by_path.values())}")
    once = sum(1 for n in counts.values() if n == 1)
    print(f"distinct items imported: {len(counts)}; imported by one file only: {once}")
    for share in (50, 80, 90):
        running, needed = 0, 0
        for _, n in counts.most_common():
            running, needed = running + n, needed + 1
            if running * 100 >= share * total:
                break
        print(f"the {needed} most imported items make up {share}% of all imports")

    print("\nItems by module:")
    modules: collections.Counter[str] = collections.Counter(item.rsplit("::", 1)[0] for item in counts)
    for module, n in modules.most_common():
        print(f"{n:6d}  {module}")

    print("\nThe 25 most imported items (number of files):")
    for item, n in counts.most_common(25):
        print(f"{n:6d}  {item}")

    deep = engine_api_files(imports)
    print(f"\nfiles that import a function of the engine's API ({', '.join(FUNCTION_LAYERS)}): {len(deep)}")

    print("\nFiles whose imports all fall within the K most imported items:")
    for k in (8, 25, 50, 104, 275, len(ranked)):
        allowed = set(ranked[:k])
        covered = [p for p in importing if imports[p] <= allowed]
        clean = [p for p in covered if not by_path[p]]
        print(f"K={k:4d}: {len(covered):4d} of {len(importing)}; {len(clean):4d} of them never name the crate by path")


if __name__ == "__main__":
    main(sys.argv[1])
