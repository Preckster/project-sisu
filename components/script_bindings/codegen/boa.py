# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The Boa back end of the binding generator (`run.py --engine boa`).

What it writes is what both engines have, and a stub or a note for the rest
(docs/design/boa-swap/milestone-3.md, decisions D1 to D3 and issue 4):

* **Shared as text.** The enums, dictionaries, union types, callback types and typedefs as Rust types; the
  `...Methods` traits; the constants; and the files of the whole crate (`PrototypeList`, `InheritTypes`,
  `Globals`, `DomTypes`, `InterfaceTypes`, `UnionTypes`, ...) with the bodies that they have for SpiderMonkey.
  The classes of `codegen.py` write them; this back end does not write them again.
* **A stub where a conversion names something that is not on Boa.** The conversions that come with the types
  above (`to_jsval`, `from_jsval`, a dictionary's `new`, a union's `TryConvertTo...`, a callback's calls) are
  written by the same classes. Where the body of one names an item that Boa does not have, the body is
  replaced by `js::boa_stub!("<what>", "<issue>")` (`BoaConversions`). Which items Boa does not have is
  `boa_missing_names.txt`, which comes from `docs/design/boa-swap/measure/names_on_boa.py`. A stub falls
  when the issue that it names writes the conversion, or when the name is added to the stand-in and taken
  off the list.
* **A note where the glue is not written yet.** What is specific to an engine and that Boa does not have yet
  (the entry points of members, the member tables, interface objects, `Wrap`, proxies, ...) is not written,
  and each file says so, one line for each piece: `// boa: not yet written: <what> (issue N)`.
  `docs/design/boa-swap/measure/stub_count.py` counts the stubs and the notes.
"""

from __future__ import annotations

import os
import re
from typing import TYPE_CHECKING

from backend import Backend
from codegen import (
    CGConstant,
    CGGeneric,
    CGImports,
    CGIndenter,
    CGInterfaceTrait,
    CGList,
    CGNamespace,
    CGThing,
    CGWrapper,
    toBindingNamespace,
)
from rust_text import functions, identifiers

if TYPE_CHECKING:
    from configuration import Configuration, Descriptor

HERE = os.path.dirname(os.path.abspath(__file__))
MISSING_NAMES = os.path.join(HERE, "boa_missing_names.txt")

# The issue of docs/design/boa-swap/milestone-3.md that writes the conversions of each kind of item.
CONVERSION_ISSUES = {
    "enum": "issue 12",
    "dictionary": "issue 14",
    "union": "issue 15",
    "callback function": "issue 17",
    "callback interface": "issue 17",
}

# The functions of each kind of item that are conversions: the ones that a stub can replace. The rest of the
# text (the type, `Default`, `From`, the traits that only hold the callback) is the same on both engines.
CONVERSION_FUNCTIONS = {
    "enum": r"to_jsval|from_jsval",
    "dictionary": r"new|to_jsobject|to_jsval|from_jsval",
    "union": r"to_jsval|from_jsval|TryConvertTo\w+",
    "callback function": r"new|to_jsval|[A-Z]\w*",
    "callback interface": r"new|to_jsval|[A-Z]\w*",
}


def load_missing_names(path: str = MISSING_NAMES) -> frozenset[str]:
    """The names that generated code uses and that are not on Boa: one name for each line, `#` begins a comment."""
    names = set()
    with open(path, encoding="utf-8") as file:
        for line in file:
            line = line.split("#", 1)[0].strip()
            if line:
                names.add(line)
    return frozenset(names)


def stub_conversions(text: str, kind: str, name: str, missing: frozenset[str]) -> str:
    """`text` with the body of each conversion function that names something from `missing` replaced by a stub."""
    issue = CONVERSION_ISSUES[kind]
    names = re.compile(CONVERSION_FUNCTIONS[kind])
    # From the end, so that the indices of the functions before it stay right.
    for function, start, end in reversed(functions(text, names)):
        if not identifiers(text[start : end + 1]) & missing:
            continue
        what = f"{kind} {name}: {function}"
        text = text[: start + 1] + f'\n    js::boa_stub!("{what}", "{issue}")\n' + text[end:]
    return text


class BoaConversions(CGThing):
    """A type that both engines write, with its conversions stubbed where they name what is not on Boa."""

    def __init__(self, kind: str, name: str, thing: CGThing, missing: frozenset[str]) -> None:
        CGThing.__init__(self)
        self.kind = kind
        self.name = name
        self.thing = thing
        self.missing = missing

    def define(self) -> str:
        return stub_conversions(self.thing.define(), self.kind, self.name, self.missing)


def glue_not_written(descriptor: Descriptor) -> list[tuple[str, str]]:
    """What the Boa back end does not write yet for an interface: (what, issue of the milestone's document)."""
    interface = descriptor.interface
    pieces = []
    if not interface.isCallback():
        if any(member.isMethod() or member.isAttr() for member in interface.members):
            pieces.append(("entry points and member tables", "issue 9"))
        if descriptor.concrete:
            pieces.append(("Wrap", "issue 9"))
    if interface.hasInterfaceObject() or not (interface.isCallback() or interface.isNamespace()):
        pieces.append(("interface object and prototype object", "issue 10"))
    if interface.ctor() or interface.legacyFactoryFunctions:
        pieces.append(("constructors", "issue 11"))
    if descriptor.hasLegacyUnforgeableMembers and not descriptor.isMaybeCrossOriginObject():
        pieces.append(("unforgeable members", "issue 16"))
    if descriptor.isMaybeCrossOriginObject():
        pieces.append(("members that other origins reach", "6e"))
    if descriptor.proxy:
        pieces.append(("proxy handler", "issue 20"))
    if interface.maplikeOrSetlikeOrIterable:
        pieces.append(("iterable, maplike or setlike methods", "issue 21"))
    if descriptor.isGlobal() or interface.isNamespace():
        pieces.append(("global object or namespace", "issue 22"))
    return pieces


class BoaBackend(Backend):
    name = "boa"
    import_module = "crate::import::module"

    def __init__(self) -> None:
        self.missing = load_missing_names()

    def descriptor_root(
        self, cgDescriptor: CGThing, descriptor: Descriptor, config: Configuration, soleDescriptor: bool
    ) -> CGThing:
        """What `CGDescriptor` writes for SpiderMonkey, less everything that is the engine's glue: the constants,
        the `...Methods` trait, and a note for each piece of glue that is not written yet."""
        assert not descriptor.concrete or not descriptor.interface.isCallback()
        reexports = []
        notes = "\n".join(f"// boa: not yet written: {what} ({issue})" for what, issue in glue_not_written(descriptor))
        things: list[CGThing] = [CGGeneric(notes)]

        # The same as `CGDescriptor` does: no module for constants if there are none.
        constMembers = [CGConstant(m) for m in descriptor.interface.members if m.isConst()]
        if constMembers:
            things.append(
                CGNamespace.build([f"{descriptor.name}Constants"], CGIndenter(CGList(constMembers)), public=True)
            )
            reexports.append(f"{descriptor.name}Constants")

        if not descriptor.interface.isCallback():
            interfaceTrait = CGInterfaceTrait(descriptor, config.getDescriptorProvider())
            things.append(interfaceTrait)
            if not interfaceTrait.empty:
                reexports.append(f"{descriptor.name}Methods")

        root: CGThing = CGImports(
            CGList(things, "\n"),
            descriptors=[descriptor],
            callbacks=[],
            dictionaries=[],
            enums=[],
            typedefs=[],
            imports=[f"{self.import_module}::*"],
            config=config,
        )
        root = CGWrapper(CGNamespace(toBindingNamespace(descriptor.name), root, public=True), post="\n")

        if reexports:

            def reexportedName(name: str) -> str:
                if name.startswith(descriptor.name):
                    return name
                if not soleDescriptor:
                    return f"{name} as {descriptor.name}{name}"
                return name

            names = ", ".join([reexportedName(name) for name in reexports])
            namespace = toBindingNamespace(descriptor.name)
            root = CGList([CGGeneric(f"pub use self::{namespace}::{{{names}}};"), root], "\n")
        return root

    def shared(self, kind: str, name: str, thing: CGThing) -> CGThing:
        return BoaConversions(kind, name, thing, self.missing)

    def registration_things(self, config: Configuration) -> list[CGThing]:
        # Boa has no static tables and no proxy handlers to register before an interface is defined. Issue 10
        # (interface objects, defined eagerly in each realm) and issue 20 (proxies) say what they need.
        return [
            CGGeneric(
                "// boa: not yet written: the registration of proxy handlers (issue 20)\n"
                "pub fn RegisterProxyHandlers<D: DomTypes>() {}\n\n"
                "/// Boa has no static data to set up: interface objects are made in each realm (decision D7).\n"
                "pub fn InitAllStatics<D: DomTypes>() {}\n"
            )
        ]

    def global_root(self, name: str, config: Configuration) -> CGThing | None:
        if name == "InterfaceObjectMapData":
            # The map of the names that a global resolves lazily. Boa defines every interface in a realm when
            # it is made (D7), and has no `DefineDOMInterface` yet, so the map is empty.
            return CGGeneric("{}\n")
        return None
