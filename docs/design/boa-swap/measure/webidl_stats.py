# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts what the WebIDL files ask of a binding generator.

Usage: python3 webidl_stats.py <checkout>/components/script_bindings <cache directory>

It uses the WebIDL parser that the tree vendors and installs nothing. Every
`skip-unless` file and block is kept, so the figures are for all Cargo features
together. Members that come from an interface mixin are counted once for each
interface that includes the mixin, because the generator emits glue for each.
The CSS property attributes that the build adds to CSSStyleProperties from
Stylo's output are not included.
"""

import collections
import os
import re
import sys
from typing import Any

BLOCK = re.compile(r"\s*// skip-unless ([A-Z_]+) (begin|end)\n")
INTERFACE_ATTRIBUTES = (
    "LegacyNoInterfaceObject",
    "LegacyUnenumerableNamedProperties",
    "LegacyOverrideBuiltIns",
    "Serializable",
    "Transferable",
    "LegacyFactoryFunction",
    "SecureContext",
    "Pref",
)
MEMBER_ATTRIBUTES = (
    "CrossOriginReadable",
    "CrossOriginWritable",
    "CrossOriginCallable",
    "LegacyUnforgeable",
    "CEReactions",
    "Throws",
    "PutForwards",
    "Replaceable",
    "LegacyLenientSetter",
    "LegacyLenientThis",
    "SameObject",
    "NewObject",
    "Pref",
    "SecureContext",
    "Unscopable",
)


class Stats:
    def __init__(self) -> None:
        self.definitions: collections.Counter[str] = collections.Counter()
        self.attributes: collections.Counter[str] = collections.Counter()
        self.types: collections.Counter[str] = collections.Counter()
        self.unions: set[str] = set()
        self.special: list[tuple[str, list[str]]] = []
        self.globals: list[str] = []
        self.cross_origin: list[str] = []

    def walk_type(self, idl_type: Any) -> None:
        """Records the kinds of type that appear in a signature."""
        if idl_type is None:
            return
        if idl_type.nullable() and hasattr(idl_type, "inner"):
            self.walk_type(idl_type.inner)
        elif idl_type.isPromise():
            self.types["Promise"] += 1
            self.walk_type(idl_type.promiseInnerType())
        elif idl_type.isUnion():
            self.unions.add(str(idl_type))
            self.types["union"] += 1
            for member in idl_type.flatMemberTypes:
                self.walk_type(member)
        elif idl_type.isSequence():
            self.types["sequence"] += 1
            self.walk_type(idl_type.inner)
        elif idl_type.isRecord():
            self.types["record"] += 1
            self.walk_type(idl_type.inner)
        elif idl_type.isObservableArray():
            self.types["ObservableArray"] += 1
        elif idl_type.isAny():
            self.types["any"] += 1
        elif idl_type.isObject():
            self.types["object"] += 1
        elif idl_type.isSpiderMonkeyInterface():
            self.types["buffer source (ArrayBuffer, view or typed array)"] += 1
        elif idl_type.isCallback():
            self.types["callback function"] += 1
        elif idl_type.isCallbackInterface():
            self.types["callback interface"] += 1
        elif idl_type.isDictionary():
            self.types["dictionary"] += 1
        elif idl_type.isEnum():
            self.types["enum"] += 1
        elif idl_type.isInterface():
            self.types["interface"] += 1
        elif idl_type.isString():
            self.types["string"] += 1
        elif idl_type.isPrimitive():
            self.types["number or boolean"] += 1

    def interface(self, thing: Any) -> None:
        name = thing.identifier.name
        if thing.isNamespace():
            self.definitions["namespaces"] += 1
        elif thing.isCallback():
            self.definitions["callback interfaces"] += 1
        else:
            self.definitions["interfaces"] += 1
            if thing.parent is not None:
                self.definitions["interfaces with a parent"] += 1
            if thing.ctor() is not None:
                self.definitions["interfaces with a constructor"] += 1
        if thing.getExtendedAttribute("Global") is not None:
            self.globals.append(name)
        for attribute in INTERFACE_ATTRIBUTES:
            if thing.getExtendedAttribute(attribute) is not None:
                self.attributes["on interfaces: " + attribute] += 1
        special: set[str] = set()
        cross_origin = False
        for member in thing.members:
            for attribute in MEMBER_ATTRIBUTES:
                if member.getExtendedAttribute(attribute) is not None:
                    self.attributes["on members: " + attribute] += 1
                    cross_origin = cross_origin or attribute.startswith("CrossOrigin")
            if member.isConst():
                self.definitions["constants"] += 1
            elif member.isAttr():
                self.definitions["attributes"] += 1
                if member.readonly:
                    self.definitions["attributes, read-only"] += 1
                self.walk_type(member.type)
            elif member.isMethod():
                self.method(member, special)
            elif member.isMaplikeOrSetlikeOrIterable():
                if member.isMaplike():
                    self.definitions["maplike declarations"] += 1
                elif member.isSetlike():
                    self.definitions["setlike declarations"] += 1
                else:
                    self.definitions["iterable declarations"] += 1
        if special:
            self.special.append((name, sorted(special)))
        if cross_origin:
            self.cross_origin.append(name)

    def method(self, member: Any, special: set[str]) -> None:
        is_special = member.isGetter() or member.isSetter() or member.isDeleter()
        if member.isIdentifierLess() and not (is_special or member.isStringifier() or member.isLegacycaller()):
            return
        if is_special:
            kind = "getter" if member.isGetter() else "setter" if member.isSetter() else "deleter"
            special.add(("indexed " if member.isIndexed() else "named ") + kind)
        if not member.isIdentifierLess():
            self.definitions["operations"] += 1
            if member.isStatic():
                self.definitions["operations, static"] += 1
        for return_type, arguments in member.signatures():
            self.definitions["operation signatures (each overload counted)"] += 1
            self.walk_type(return_type)
            for argument in arguments:
                self.walk_type(argument.type)


def main(root: str, cache: str) -> None:
    sys.path.insert(0, os.path.join(root, "third_party", "WebIDL", "parser"))
    sys.path.insert(0, os.path.join(root, "third_party", "ply"))
    import WebIDL

    os.makedirs(cache, exist_ok=True)
    parser = WebIDL.Parser(cache)
    directory = os.path.join(root, "webidls")
    files = sorted(name for name in os.listdir(directory) if name.endswith(".webidl"))
    for name in files:
        path = os.path.join(directory, name)
        with open(path, encoding="utf-8") as file:
            lines = [line for line in file.readlines() if not BLOCK.fullmatch(line)]
        parser.parse("".join(lines), path)

    stats = Stats()
    for thing in parser.finish():
        if isinstance(thing, WebIDL.IDLExternalInterface):
            continue
        if thing.isInterface() or thing.isNamespace():
            stats.interface(thing)
        elif thing.isDictionary():
            stats.definitions["dictionaries"] += 1
            stats.definitions["dictionary members"] += len(thing.members)
            for member in thing.members:
                stats.walk_type(member.type)
        elif thing.isEnum():
            stats.definitions["enums"] += 1
        elif thing.isCallback():
            stats.definitions["callback functions"] += 1
        elif isinstance(thing, WebIDL.IDLTypedef):
            stats.definitions["typedefs"] += 1
        elif isinstance(thing, WebIDL.IDLInterfaceMixin):
            stats.definitions["interface mixins"] += 1

    print(f"WebIDL files parsed: {len(files)}")
    print("\nDefinitions:")
    for key in sorted(stats.definitions):
        print(f"{stats.definitions[key]:7d}  {key}")
    print(f"{len(stats.unions):7d}  distinct union types")
    print("\nTypes used in attributes, operation signatures and dictionary members:")
    for key, count in stats.types.most_common():
        print(f"{count:7d}  {key}")
    print("\nExtended attributes:")
    for key in sorted(stats.attributes):
        print(f"{stats.attributes[key]:7d}  {key}")
    print(f"\nInterfaces with indexed or named special operations ({len(stats.special)}):")
    for name, kinds in sorted(stats.special):
        print(f"  {name}: {', '.join(kinds)}")
    print(f"\n[Global] interfaces ({len(stats.globals)}): {', '.join(sorted(stats.globals))}")
    print(
        f"\nInterfaces with cross-origin members ({len(stats.cross_origin)}): {', '.join(sorted(stats.cross_origin))}"
    )


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
