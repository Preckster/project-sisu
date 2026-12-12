# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts, for each WebIDL file, which features of the binding generator it needs.

Usage: python3 generator_features.py <checkout>/components/script_bindings [--files]

It parses the 589 files with the generator's own parser and its own `Configuration` (so that
`Bindings.conf` decides what is a descriptor, as it does in a build), and then looks at what
`CGBindingRoot` would be given for each file: the descriptors defined in it, with their members
(after partial interfaces and mixins have been merged in, as the generator sees them), and its
dictionaries, callbacks, enums and typedefs. Every optional feature (`skip-unless`) is kept in.
The CSS property attributes that the build adds to `CSSStyleProperties` are not added.

The output has three parts: for each feature, the number of files, definitions and uses; the
step of the plan (docs/design/boa-swap.md, 4.2) that each feature belongs to; and how many files
need nothing beyond step a, a and b, and so on. With `--files`, each file and its features follow.
"""

import collections
import os
import re
import sys
from typing import Any

BLOCK = re.compile(r"\s*// skip-unless ([A-Z_]+) (begin|end)\n")

# Feature -> step of the plan's table in 4.2. Steps a to i are the plan's, with one change: the plan's
# step i is two things here, `i` for the [LegacyUnforgeable] members and `j` for the members that
# other origins may reach, which is the part that waits for milestone 6e. `x` is for constructs
# that the generator handles and the plan's table does not name.
STEP_OF = {
    "interface": "a",
    "parent interface": "a",
    "constructor": "a",
    "named constructor": "a",
    "constant": "a",
    "attribute": "a",
    "attribute, read-write": "a",
    "static member": "a",
    "operation": "a",
    "operation with overloads": "a",
    "type: number or boolean": "a",
    "type: string": "a",
    "type: enum": "a",
    "type: interface": "a",
    "enum defined": "a",
    "type: dictionary": "b",
    "dictionary defined": "b",
    "type: union": "b",
    "type: sequence": "b",
    "type: record": "b",
    "type: any": "b",
    "type: object": "b",
    "type: callback function": "c",
    "type: callback interface": "c",
    "callback function defined": "c",
    "callback interface defined": "c",
    "type: Promise": "d",
    "type: buffer source": "e",
    "indexed or named properties": "f",
    "[Global]": "g",
    "namespace": "g",
    "iterable": "h",
    "iterator interface (generated)": "h",
    "maplike or setlike": "h",
    "[LegacyUnforgeable]": "i",
    "cross-origin members": "j",
    "[PutForwards]": "x",
    "[Replaceable]": "x",
    "[LegacyLenientSetter]": "x",
    "[LegacyLenientThis]": "x",
    "stringifier": "x",
    "toJSON (default)": "x",
    "legacycaller": "x",
    "observable array": "x",
    "FrozenArray": "x",
    "[Unscopable]": "x",
    "[LegacyWindowAlias]": "x",
    "[LegacyNoInterfaceObject]": "x",
    "[Serializable] or [Transferable]": "x",
    "[LegacyNullToEmptyString]": "x",
    "[Inline] interface": "x",
    "async iterable": "x",
}
STEPS = "abcdefghixj"

# Interface extended attributes and member extended attributes that are only counted.
MEMBER_EXTENDED = {
    "PutForwards": "[PutForwards]",
    "Replaceable": "[Replaceable]",
    "LegacyLenientSetter": "[LegacyLenientSetter]",
    "LegacyLenientThis": "[LegacyLenientThis]",
    "Unscopable": "[Unscopable]",
}
INTERFACE_EXTENDED = {
    "LegacyWindowAlias": "[LegacyWindowAlias]",
    "LegacyNoInterfaceObject": "[LegacyNoInterfaceObject]",
    "Serializable": "[Serializable] or [Transferable]",
    "Transferable": "[Serializable] or [Transferable]",
    "Inline": "[Inline] interface",
}


class Needs:
    """What one file needs: for each feature, the number of definitions or uses."""

    def __init__(self) -> None:
        self.counts: collections.Counter[str] = collections.Counter()

    def add(self, feature: str, n: int = 1) -> None:
        self.counts[feature] += n

    def type(self, idl_type: Any) -> None:  # noqa: ANN401
        """Records the kinds of type in one signature or member, as the generator's converters see them."""
        if idl_type is None:
            return
        if idl_type.nullable() and hasattr(idl_type, "inner"):
            self.type(idl_type.inner)
        elif idl_type.isPromise():
            self.add("type: Promise")
            self.type(idl_type.promiseInnerType())
        elif idl_type.isUnion():
            self.add("type: union")
            for member in idl_type.flatMemberTypes:
                self.type(member)
        elif idl_type.isSequence():
            self.add("type: sequence")
            self.type(idl_type.inner)
        elif idl_type.isRecord():
            self.add("type: record")
            self.type(idl_type.inner)
        elif idl_type.isObservableArray():
            self.add("observable array")
        elif idl_type.isAny():
            self.add("type: any")
        elif idl_type.isObject():
            self.add("type: object")
        elif idl_type.isSpiderMonkeyInterface():
            self.add("type: buffer source")
        elif idl_type.isCallback():
            self.add("type: callback function")
        elif idl_type.isCallbackInterface():
            self.add("type: callback interface")
        elif idl_type.isDictionary():
            self.add("type: dictionary")
        elif idl_type.isEnum():
            self.add("type: enum")
        elif idl_type.isInterface():
            self.add("type: interface")
        elif idl_type.isString():
            self.add("type: string")
        elif idl_type.isPrimitive():
            self.add("type: number or boolean")

    def member(self, member: Any) -> None:  # noqa: ANN401
        for name, feature in MEMBER_EXTENDED.items():
            if member.getExtendedAttribute(name) is not None:
                self.add(feature)
        if member.isConst():
            self.add("constant")
        elif member.isAttr():
            self.add("attribute")
            if not member.readonly:
                self.add("attribute, read-write")
            if member.isStatic():
                self.add("static member")
            if member.type.isObservableArray():
                self.add("observable array")
            self.type(member.type)
        elif member.isMethod():
            self.method(member)
        elif member.isMaplikeOrSetlikeOrIterable():
            if member.isMaplike() or member.isSetlike():
                self.add("maplike or setlike")
            elif member.isAsyncIterable():
                self.add("async iterable")
            else:
                self.add("iterable")

    def method(self, member: Any) -> None:  # noqa: ANN401
        if member.isStringifier():
            self.add("stringifier")
        if member.isLegacycaller():
            self.add("legacycaller")
        if member.isDefaultToJSON():
            self.add("toJSON (default)")
        if member.isIdentifierLess():
            # A special operation has no name of its own: its signatures are those of the proxy's hooks.
            for return_type, arguments in member.signatures():
                self.type(return_type)
                for argument in arguments:
                    self.type(argument.type)
            return
        self.add("operation")
        if member.isStatic():
            self.add("static member")
        signatures = member.signatures()
        if len(signatures) > 1:
            self.add("operation with overloads")
        for return_type, arguments in signatures:
            self.type(return_type)
            for argument in arguments:
                self.type(argument.type)


def needs_of_file(config: Any, filename: str) -> Needs:  # noqa: ANN401
    """What `CGBindingRoot` would have to write for the file."""
    from configuration import MemberIsLegacyUnforgeable

    needs = Needs()
    descriptors = config.getDescriptors(webIDLFile=filename, hasInterfaceObject=True)
    descriptors.extend(
        config.getDescriptors(webIDLFile=filename, hasInterfaceObject=False, isCallback=False, register=True)
    )
    for descriptor in descriptors:
        interface = descriptor.interface
        if interface.isNamespace():
            needs.add("namespace")
        elif interface.isIteratorInterface():
            needs.add("iterator interface (generated)")
        else:
            needs.add("interface")
        if interface.parent is not None:
            needs.add("parent interface")
        if interface.ctor() is not None:
            needs.add("constructor")
        if interface.legacyFactoryFunctions:
            needs.add("named constructor")
        if descriptor.isGlobal():
            needs.add("[Global]")
        if descriptor.isMaybeCrossOriginObject() or descriptor.emitsCrossOriginPropertyTable():
            needs.add("cross-origin members")
        for name, feature in INTERFACE_EXTENDED.items():
            if interface.getExtendedAttribute(name) is not None:
                needs.add(feature)
        for member in interface.members:
            needs.member(member)
            if MemberIsLegacyUnforgeable(member, descriptor):
                needs.add("[LegacyUnforgeable]")
        # Counted once for each descriptor: an interface that inherits an indexed or named
        # operation is a proxy too (the generator sets `proxy` for it).
        if descriptor.proxy or any(
            descriptor.operations[name] for name in descriptor.operations if name != "Stringifier"
        ):
            needs.add("indexed or named properties")
    for callback_descriptor in config.getDescriptors(webIDLFile=filename, isCallback=True):
        needs.add("callback interface defined")
        for member in callback_descriptor.interface.members:
            if member.isMethod():
                for return_type, arguments in member.signatures():
                    needs.type(return_type)
                    for argument in arguments:
                        needs.type(argument.type)
    for dictionary in config.getDictionaries(webIDLFile=filename):
        needs.add("dictionary defined")
        for member in dictionary.members:
            needs.type(member.type)
    for callback in config.getCallbacks(webIDLFile=filename):
        needs.add("callback function defined")
        for return_type, arguments in callback.signatures():
            needs.type(return_type)
            for argument in arguments:
                needs.type(argument.type)
    if config.getEnums(filename):
        needs.add("enum defined", len(config.getEnums(filename)))
    return needs


def load(root: str) -> tuple[Any, list[str]]:
    """Parses every file as `codegen/run.py` does, and returns the `Configuration` and the file paths."""
    root = os.path.abspath(root)
    sys.path.insert(0, os.path.join(root, "third_party", "WebIDL", "parser"))
    sys.path.insert(0, os.path.join(root, "third_party", "ply"))
    sys.path.insert(0, os.path.join(root, "codegen"))
    import WebIDL
    from configuration import Configuration

    cache = os.path.join(os.environ.get("TMPDIR", "/tmp"), "generator_features_cache")
    os.makedirs(cache, exist_ok=True)
    os.chdir(os.path.join(root, "codegen"))
    parser = WebIDL.Parser(cache)
    directory = os.path.join(root, "webidls")
    names = sorted(name for name in os.listdir(directory) if name.endswith(".webidl"))
    paths = []
    for name in names:
        path = os.path.join(directory, name)
        with open(path, encoding="utf-8") as file:
            text = "".join(line for line in file.readlines() if not BLOCK.fullmatch(line))
        parser.parse(text, path)
        paths.append(path)
    return Configuration("Bindings.conf", parser.finish()), paths


def main(root: str, show_files: bool) -> None:
    config, paths = load(root)
    per_file = {os.path.basename(path): needs_of_file(config, path) for path in paths}

    files_with_code = {name: needs for name, needs in per_file.items() if needs.counts}
    print(f"WebIDL files: {len(paths)}; files for which the generator writes something: {len(files_with_code)}")

    features = sorted(STEP_OF, key=lambda feature: (STEPS.index(STEP_OF[feature]), feature))
    unknown = {f for needs in per_file.values() for f in needs.counts} - set(STEP_OF)
    assert not unknown, unknown

    print("\nFeature: files that need it, and how many times it occurs (definitions or uses)")
    print(f"{'step':4}  {'files':>5}  {'times':>6}  feature")
    for feature in features:
        files = sum(1 for needs in files_with_code.values() if needs.counts[feature])
        times = sum(needs.counts[feature] for needs in files_with_code.values())
        print(f"{STEP_OF[feature]:4}  {files:5d}  {times:6d}  {feature}")

    # The step a file waits for is the last step among the features it needs, in the plan's order.
    # The extras (x) are small members that go with the interface itself, so they count as step a.
    order = "abcdefghij"

    def last_step(needs: Needs) -> str:
        steps = {"a" if STEP_OF[f] == "x" else STEP_OF[f] for f, n in needs.counts.items() if n}
        return max(steps, key=order.index) if steps else "a"

    waits: collections.Counter[str] = collections.Counter(last_step(n) for n in files_with_code.values())
    print("\nFiles that can be generated once the steps up to and including each one are done")
    print("(the extras, x, are counted with step a):")
    print(f"{'step':4}  {'wait for this step':>18}  {'generable':>9}  share")
    running = 0
    for step in order:
        running += waits[step]
        print(f"{step:4}  {waits[step]:18d}  {running:9d}  {100 * running / len(files_with_code):.1f}%")

    # The same, in the order that the issues of milestone-3.md take the steps: the cheap step i
    # (a handful of members, but in 66 files) after the dictionaries, unions and sequences that
    # the files that carry it also need, and the proxies and globals last.
    proposed = "abicdefhgj"
    waits_proposed: collections.Counter[str] = collections.Counter()
    for needs in files_with_code.values():
        steps = {"a" if STEP_OF[f] == "x" else STEP_OF[f] for f, n in needs.counts.items() if n}
        waits_proposed[max(steps, key=proposed.index) if steps else "a"] += 1
    print(f"\nThe same, in the order {' '.join(proposed)}:")
    print(f"{'step':4}  {'wait for this step':>18}  {'generable':>9}  share")
    running = 0
    for step in proposed:
        running += waits_proposed[step]
        print(f"{step:4}  {waits_proposed[step]:18d}  {running:9d}  {100 * running / len(files_with_code):.1f}%")

    # The order in which each next step unlocks the most files (greedy; costs are not in it).
    needed = [
        {"a" if STEP_OF[f] == "x" else STEP_OF[f] for f, n in needs.counts.items() if n} or {"a"}
        for needs in files_with_code.values()
    ]
    done = {"a"}
    print("\nThe step that unlocks the most files next, at each point (greedy), with the files it unlocks:")
    while len(done) < len(order):
        before = sum(1 for steps in needed if steps <= done)
        best = max((s for s in order if s not in done), key=lambda s: sum(1 for steps in needed if steps <= done | {s}))
        done.add(best)
        after = sum(1 for steps in needed if steps <= done)
        print(f"{best:4}  +{after - before:4d}  {after:4d}  {100 * after / len(files_with_code):.1f}%")

    # What the two halves of the plan's step i hold: the interfaces that carry them.
    unforgeable = sorted(d.name for d in config.descriptors if d.hasLegacyUnforgeableMembers)
    cross_origin = sorted(
        d.name for d in config.descriptors if d.isMaybeCrossOriginObject() or d.emitsCrossOriginPropertyTable()
    )
    globals_ = sorted(d.name for d in config.descriptors if d.isGlobal())
    print(f"\n[Global] interfaces ({len(globals_)}): {', '.join(globals_)}")
    print(f"Interfaces with members that other origins may reach ({len(cross_origin)}): {', '.join(cross_origin)}")
    not_cross_origin = len(set(unforgeable) - set(cross_origin))
    print(
        f"Interfaces with a [LegacyUnforgeable] member of their own ({len(unforgeable)}), "
        f"of which not cross-origin: {not_cross_origin}"
    )

    if show_files:
        print("\nFiles and the features they need:")
        for name, needs in sorted(files_with_code.items()):
            print(f"{name}: {last_step(needs)}: " + "; ".join(f"{f} {n}" for f, n in sorted(needs.counts.items())))


if __name__ == "__main__":
    main(sys.argv[1], "--files" in sys.argv[2:])
