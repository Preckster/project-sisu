# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Finds the part of the generator's output that does not depend on the engine.

The plan (docs/design/boa-swap.md, 4.2) says that the half of the output that is the same for both back
ends comes out the same: the `...Methods` traits, the enums, the fields of the dictionaries, the union types, and
the lists of interfaces and their parents. This module takes that half out of a run of the generator, by the
name of each item and not by its line, so that a test can require the halves of two back ends to be equal.

An item is found by the line that opens it at the left margin (`pub trait XMethods<D: DomTypes> {`), and ends at
the brace that closes it. White space is not compared. What is inside an item is the text of the item and nothing
is left out of it, so a trait that differs in one argument is a different trait.
"""

import re

# Items at the left margin of a file. The ones inside a module are indented, and are not the shared half.
ITEM = re.compile(r"^(?P<header>pub (?P<kind>trait|enum|struct|union) (?P<name>\w+)[^\n{;]*)\{", re.MULTILINE)


def closing_brace(text: str, opening: int) -> int:
    """The index of the brace that closes the one at `opening`. Braces in string literals are skipped."""
    depth = 0
    index = opening
    while index < len(text):
        char = text[index]
        if char == '"':
            index += 1
            while text[index] != '"':
                index += 2 if text[index] == "\\" else 1
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return index
        index += 1
    raise ValueError("a brace is not closed")


def items(text: str, kinds: tuple[str, ...]) -> dict[str, str]:
    """The items of the given kinds at the left margin of `text`, by name, with white space collapsed."""
    found = {}
    for match in ITEM.finditer(text):
        if match.group("kind") not in kinds:
            continue
        end = closing_brace(text, match.end() - 1)
        found[match.group("name")] = " ".join(text[match.start() : end + 1].split())
    return found


def held_the_same(text: str) -> str:
    """A dictionary's text with a buffer-source member written as SpiderMonkey writes it.

    The one difference that the Boa back end makes in a dictionary's fields is that a member of a buffer-source type
    is held as `typedarray::HeapArrayBuffer` and not `typedarray::ArrayBuffer` (`boa.py`, `heap_buffer_members`):
    on Boa the second is a pointer for the stack, which a dictionary on the heap cannot keep a buffer alive with.
    The test of the Boa back end (`test_boa.py`) says that the member is the `Heap` form there."""
    return re.sub(r"\btypedarray::Heap([A-Z]\w*)", r"typedarray::\1", text)


def shared_half(files: dict[str, str]) -> dict[str, str]:
    """The engine-independent half of a run: `files` maps the path of each output file to its text."""
    half: dict[str, str] = {}

    def add(kind: str, path: str, found: dict[str, str]) -> None:
        for name, text in found.items():
            key = f"{kind} {name}"
            assert key not in half, f"{key} is written twice (second time in {path})"
            half[key] = text

    for path, text in sorted(files.items()):
        if path.startswith("Bindings/") and path.endswith("Binding.rs"):
            add("trait", path, items(text, ("trait",)))
            add("enum", path, items(text, ("enum",)))
            add("dictionary", path, {name: held_the_same(text) for name, text in items(text, ("struct",)).items()})
        elif path == "GenericUnionTypes.rs":
            add("union", path, items(text, ("enum",)))
        elif path in ("PrototypeList.rs", "InheritTypes.rs"):
            add("interfaces", path, items(text, ("enum", "union")))
    return half
