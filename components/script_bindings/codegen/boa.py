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
from collections.abc import Sequence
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

# A line that imports one name by a path: `use crate::utils::find_enum_value;`, with a visibility or not.
SINGLE_USE = re.compile(
    r"^[ \t]*(?:pub(?:\([a-z]+\))? )?use (?:[A-Za-z0-9_]+::)+([A-Za-z0-9_]+);[ \t]*\n", re.MULTILINE
)

# A sequence or a record in a signature: the stand-in has no conversions for them yet (issue 15). The same goes
# for a buffer source (issue 19) and for a plain object that a union holds (`Heap<*mut JSObject>`, issue 15).
SEQUENCE = re.compile(r"\b(?:Vec|Record)<|\btypedarray::|\bHeap<\*mut JSObject>")

# The conversions that are stubbed whatever they name: a callback converts to a JavaScript value through its
# object's pointer (`self.callback().to_jsval(..)`), and the stand-in has no conversion for a raw pointer.
ALWAYS_STUBBED = {"callback function": {"to_jsval"}, "callback interface": {"to_jsval"}}


def load_missing_names(path: str = MISSING_NAMES) -> frozenset[str]:
    """The names that generated code uses and that are not on Boa: one name for each line, `#` begins a comment."""
    names = set()
    with open(path, encoding="utf-8") as file:
        for line in file:
            line = line.split("#", 1)[0].strip()
            if line:
                names.add(line)
    return frozenset(names)


def drop_missing_imports(text: str, missing: frozenset[str]) -> str:
    """`text` without the `use` lines that import a name that is not on Boa.

    The text of an enum, a dictionary or a union imports what its conversions use (an enum's module has
    `use crate::utils::find_enum_value;`). When a stub has replaced those conversions, the import is the one thing
    left that names what Boa does not have, and it fails to compile. A name that is still used after that is
    one that the stub did not cover, and the compiler says so."""
    return SINGLE_USE.sub(lambda match: "" if match.group(1) in missing else match.group(0), text)


def stub_conversions(text: str, kind: str, name: str, missing: frozenset[str]) -> str:
    """`text` with the body of each conversion function that names something from `missing`, or that converts a
    sequence or a record (which the stand-in cannot yet: issue 15), replaced by a stub."""
    issue = CONVERSION_ISSUES[kind]
    names = re.compile(CONVERSION_FUNCTIONS[kind])
    # A union that has a sequence among its members converts it in `to_jsval` as well, by a method that its
    # `match` calls on each member.
    has_sequence = kind == "union" and SEQUENCE.search(text) is not None
    # From the end, so that the indices of the functions before it stay right.
    for function, start, end in reversed(functions(text, names)):
        signature = text[text.rfind("fn ", 0, start) : start]
        names_missing = identifiers(text[start : end + 1]) & missing
        converts_sequence = SEQUENCE.search(signature) or (has_sequence and function == "to_jsval")
        if not names_missing and not converts_sequence and function not in ALWAYS_STUBBED.get(kind, ()):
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
        text = stub_conversions(self.thing.define(), self.kind, self.name, self.missing)
        return drop_missing_imports(text, self.missing)


class WithoutMissingImports(CGThing):
    """A root of the generator's output without the `use` lines of names that are not on Boa (the imports of
    `GenericUnionTypes.rs` are written by `UnionTypes` in `codegen.py`, and name `windowproxy_from_handlevalue` and
    `js::typedarray`, whose users are stubbed)."""

    def __init__(self, thing: CGThing, missing: frozenset[str]) -> None:
        CGThing.__init__(self)
        self.thing = thing
        self.missing = missing

    def define(self) -> str:
        return drop_missing_imports(self.thing.define(), self.missing)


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


def has_identity(descriptor: Descriptor) -> bool:
    """Whether a descriptor is an interface with a Rust struct of its own that has a prototype id: the ones that
    `CGIDLInterface` writes `IDLInterface` for (an iterator interface is a generic struct, a namespace has no id)."""
    interface = descriptor.interface
    return (descriptor.concrete or descriptor.hasDescendants()) and not (
        interface.isIteratorInterface() or interface.isNamespace()
    )


class CGAncestors(CGThing):
    """The table of ancestors at the end of `PrototypeList.rs`: for each interface, by id, the interfaces that it
    derives from and itself, and the last id of its descendants. The ids are in depth-first order, so the ids of an
    interface and of all that derive from it are the range `id..=LAST_DESCENDANT[id]`."""

    def __init__(self, config: Configuration, protos: list[str], proto_ranges: dict[str, tuple[int, int]]) -> None:
        CGThing.__init__(self)
        self.protos = protos
        self.proto_ranges = proto_ranges
        self.config = config

    def define(self) -> str:
        chains = []
        for name in self.protos:
            descriptor = self.config.getDescriptor(name)
            chains.append("&[" + ", ".join(f"ID::{ancestor}" for ancestor in descriptor.prototypeChain) + "]")
        last = [str(self.proto_ranges[name][1]) for name in self.protos]
        ancestors = ",\n".join(f"    {chain}" for chain in chains)
        descendants = ", ".join(last)
        return f"""
/// The interfaces that each interface derives from, and itself, root first and by id: `ANCESTORS[ID::Element as
/// usize]` is `[ID::EventTarget, ID::Node, ID::Element]`. A struct that is `Inherits<P>` for a `P` is
/// `ANCESTORS[its id]` with `P` in it.
pub const ANCESTORS: [&[ID]; ID::Last as usize] = [
{ancestors},
];

/// The last id that is an interface or derived from it, by id of the interface. The ids are in depth-first order,
/// so the ids of an interface and of every interface derived from it are `id..=LAST_DESCENDANT[id]`; this is what
/// `derives` and `IDLInterface::PROTO_LAST` say.
pub const LAST_DESCENDANT: [u16; ID::Last as usize] = [{descendants}];

/// The interfaces that the interface with id `id` derives from, and itself.
pub const fn ancestors(id: u16) -> &'static [ID] {{
    ANCESTORS[id as usize]
}}

/// Whether an object with the prototype id `object` is the interface with the id `interface`, or derived from it.
pub const fn derives(object: u16, interface: ID) -> bool {{
    object >= interface as u16 && object <= LAST_DESCENDANT[interface as usize]
}}
"""


class CGBoaIdentity(CGThing):
    """What one interface says about itself, for `js::dom` and for `Castable`: the check that its first field is
    its parent, `IDLInterface`, and the three traits of `js::dom` (`DomObject` with `derives` over the range of
    descendants, `HasPrototype`, `PrototypeInitializer`). The sub-crates' versions have the last three only."""

    def __init__(self, descriptor: Descriptor, generic: bool) -> None:
        CGThing.__init__(self)
        self.descriptor = descriptor
        self.generic = generic

    def define(self) -> str:
        import codegen

        descriptor = self.descriptor
        interface = descriptor.interface
        name = interface.identifier.name
        first, last = codegen._proto_ranges[name]
        parts = []
        if not self.generic:
            if descriptor.concrete:
                parts.append(codegen.CGAssertInheritance(descriptor, generic=False).define())
            parts.append(f"""
impl IDLInterface for {name} {{
    #[inline]
    fn derives(class: &'static DOMClass) -> bool {{
        class.interface_chain[{descriptor.prototypeDepth}] == PrototypeList::ID::{name}
    }}

    const PROTO_ID: PrototypeList::ID = PrototypeList::ID::{name};

    const PROTO_FIRST: u16 = {first};
    const PROTO_LAST: u16 = {last};
}}
""")
        decl, ty = ("<D: DomTypes>", f"{name}<D>") if self.generic else ("", name)
        parts.append(f"""
// SAFETY: `#[dom_struct]` makes `{name}` `#[repr(C)]` with its parent, or the reflector, first; the check above
// (`__assert_parent_type`) makes the compiler say if that is not so. The ids `{first}..={last}` are `{name}` and
// every interface that derives from it, and no other: they are in depth-first order (`PrototypeList::ANCESTORS`).
#[allow(unsafe_code)]
unsafe impl{decl} js::dom::DomObject for {ty} {{
    type ReflectorType = <{ty} as script_bindings::reflector::DomObject>::ReflectorType;

    #[inline]
    fn reflector(&self) -> &js::dom::Reflector<Self::ReflectorType> {{
        <{ty} as script_bindings::reflector::DomObject>::reflector(self)
    }}

    #[inline]
    fn derives(proto_id: u16) -> bool {{
        ({first}..={last}).contains(&proto_id)
    }}
}}

impl{decl} js::dom::HasPrototype for {ty} {{
    const PROTOTYPE_ID: u16 = PrototypeList::ID::{name} as u16;
}}

impl{decl} js::dom::PrototypeInitializer for {ty} {{
    #[inline]
    fn set_proto_id(&mut self, id: u16) {{
        <{ty} as script_bindings::reflector::PrototypeInitializer>::set_proto_id(
            self,
            PrototypeList::proto_id_to_id(id),
        );
    }}
}}

// What `#[dom_struct]` wrote for `{name}` (`script_bindings::reflector::HasPrototype`) says the same id.
const _: () = assert!(
    <{ty} as script_bindings::reflector::HasPrototype>::PROTOTYPE_ID as u16 == PrototypeList::ID::{name} as u16
);
""")
        return "".join(parts)


class CGBoaInherits(CGThing):
    """`Inherits<P>` for each ancestor `P` of an interface: `P` starts the struct (the check of `CGBoaIdentity`, at
    each step of the chain), and an object that says it is of `P` is of this interface if its prototype id is in
    the range of this interface's descendants."""

    def __init__(self, descriptor: Descriptor, generic: bool) -> None:
        CGThing.__init__(self)
        self.descriptor = descriptor
        self.generic = generic

    def define(self) -> str:
        descriptor = self.descriptor
        name = descriptor.name
        decl, ty = ("<D: DomTypes>", f"{name}<D>") if self.generic else ("", name)
        parts = []
        for ancestor in descriptor.prototypeChain[:-1]:
            parent = f"D::{ancestor}" if self.generic else ancestor
            parts.append(f"""
// SAFETY: `{name}` starts with `{ancestor}`, through its parents, each of which starts with its own parent; and
// `derives` is true for the ids of `{name}` and of what derives from it.
#[allow(unsafe_code)]
unsafe impl{decl} js::dom::Inherits<{parent}> for {ty} {{
    #[inline]
    fn is_instance(parent: &{parent}) -> bool {{
        <{ty} as js::dom::DomObject>::derives(
            script_bindings::reflector::DomObject::reflector(parent).proto_id(),
        )
    }}
}}
""")
        return "".join(parts)


class BoaBackend(Backend):
    name = "boa"
    import_module = "crate::import::module"

    def __init__(self) -> None:
        self.missing = load_missing_names()

    def identity_in_bindings(self, generic: bool) -> bool:
        # The identity of an interface is in `ConcreteInheritTypes.rs`, where the test build can compile it (the
        # files of `ConcreteBindings/` need `Wrap`, which is issue 9). The sub-crates' versions (`generic`) keep
        # `CGAssertInheritance` and `CGIDLInterface` where they were: what they import is theirs.
        return generic

    def prototype_list_things(
        self, config: Configuration, protos: list[str], proto_ranges: dict[str, tuple[int, int]]
    ) -> list[CGThing]:
        return [CGAncestors(config, protos, proto_ranges)]

    def concrete_inherit_types(
        self,
        config: Configuration,
        only_interfaces: set[str],
        generic: bool,
        imports: Sequence[CGThing],
        typeIdCode: Sequence[CGThing],
        allprotos: Sequence[CGThing],
    ) -> list[CGThing]:
        """`ConcreteInheritTypes.rs` for Boa: the identity of each interface, the impls that SpiderMonkey's file has
        for `Castable` and `DerivedFrom`, and `Inherits` for each pair of an interface and one of its ancestors."""
        descriptors = [
            d
            for d in config.getDescriptors(register=True, isCallback=False)
            if d.name in only_interfaces and has_identity(d)
        ]
        things: list[CGThing] = [
            CGGeneric(
                "use crate::dom::bindings::conversions::{DerivedFrom, IDLInterface};\n"
                "use crate::dom::bindings::inheritance::{Castable, HasParent};\n"
                "use crate::dom::types::*;\n"
                "use script_bindings::codegen::PrototypeList;\n"
                "use script_bindings::reflector::Reflector;\n"
                "use script_bindings::utils::DOMClass;\n\n"
            )
        ]
        if typeIdCode:
            # `type_id()` reads the `DOMClass` of the object's class, which Boa has no object of.
            things.append(CGGeneric("// boa: not yet written: the type_id of each top interface (issue 9)\n\n"))
        for descriptor in descriptors:
            things.append(CGBoaIdentity(descriptor, generic))
        things += list(allprotos)
        for descriptor in descriptors:
            things.append(CGBoaInherits(descriptor, generic))
        return things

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
        elif constMembers:
            # A callback interface with constants (`NodeFilter`) ends with their module, whose last line is a
            # comment: without a line after it, the namespace's closing brace is part of the comment.
            things.append(CGGeneric("\n"))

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
        if name == "UnionTypes":
            from codegen import GlobalGenRoots

            return WithoutMissingImports(GlobalGenRoots.UnionTypes(config), self.missing)
        return None
