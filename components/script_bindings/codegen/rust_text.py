# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A little reading of the Rust text that the generator writes: where a function's body starts and ends.

The Boa back end (`boa.py`) replaces the body of a conversion that names something that is not on Boa. It
does so on the text, because the classes of `codegen.py` that write the conversion are the ones that the
SpiderMonkey back end uses, and are not changed for it. The text is the generator's own, so the reading
only has to be right for that: braces inside string literals, character literals and comments are skipped.
"""

from __future__ import annotations

import re

IDENTIFIER = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def skip_literal(text: str, index: int) -> int:
    """If `text[index]` starts a string, a character, or a comment, the index after it; else `index`."""
    char = text[index]
    if char == '"':
        index += 1
        while text[index] != '"':
            index += 2 if text[index] == "\\" else 1
        return index + 1
    if char == "'":
        # A character literal is `'x'` or `'\x'` (or `'\u{..}'`); anything else is a lifetime.
        if text[index + 1] == "\\":
            return text.index("'", index + 2) + 1
        if text[index + 2 : index + 3] == "'":
            return index + 3
        return index
    if text.startswith("//", index):
        end = text.find("\n", index)
        return len(text) if end < 0 else end
    if text.startswith("/*", index):
        return text.index("*/", index + 2) + 2
    return index


def closing(text: str, index: int, opening: str, closing_char: str) -> int:
    """The index of the character that closes the bracket at `text[index]`."""
    assert text[index] == opening
    depth = 0
    while index < len(text):
        skipped = skip_literal(text, index)
        if skipped != index:
            index = skipped
            continue
        if text[index] == opening:
            depth += 1
        elif text[index] == closing_char:
            depth -= 1
            if depth == 0:
                return index
        index += 1
    raise ValueError("a bracket is not closed")


def functions(text: str, names: re.Pattern[str]) -> list[tuple[str, int, int]]:
    """The functions whose name matches `names`: (name, index of the `{` of the body, index of its `}`).

    A function is found by `fn name(`, and its body by the first `{` after the parenthesis of its parameters
    closes. The result is in the order of the text, and a function inside another one is not listed.
    """
    found: list[tuple[str, int, int]] = []
    position = 0
    # `fn name<T: A + B<D>>(`: the generics may hold one level of angle brackets, and a function name may end in `_`.
    pattern = re.compile(r"\bfn\s+(" + names.pattern + r")\s*(?:<(?:[^<>]|<[^<>]*>)*>)?\s*\(")
    while True:
        match = pattern.search(text, position)
        if not match:
            return found
        parameters_end = closing(text, match.end() - 1, "(", ")")
        body_start = text.index("{", parameters_end)
        body_end = closing(text, body_start, "{", "}")
        found.append((match.group(1), body_start, body_end))
        position = body_end


def identifiers(code: str) -> set[str]:
    """The identifiers in a piece of Rust text, leaving out what is in strings and comments."""
    found: set[str] = set()
    index = 0
    while index < len(code):
        skipped = skip_literal(code, index)
        if skipped != index:
            index = skipped
            continue
        match = IDENTIFIER.match(code, index)
        if match:
            found.add(match.group(0))
            index = match.end()
        else:
            index += 1
    return found
