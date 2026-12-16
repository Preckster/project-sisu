# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The shape of every interface object that the 589 WebIDL files make, for `define_interfaces.rs`.

Usage: python3 interface_shapes.py <checkout>/components/script_bindings <css-properties.json> > interface_shapes.tsv

It loads the files as `codegen/run.py --engine boa` does, with every optional feature kept in, and writes one
line for each descriptor that the Boa back end writes `CreateInterfaceObjects` for (`boa.has_interface_objects`):
the interfaces that have an interface object or a prototype object, the callback interfaces that have constants
and the namespaces. The fields, separated by tabs:

    name  kind  parent  exposure  interface-object  length  operations  attributes  settable  statics  constants  conditional

- `kind`: `interface`, `callback` or `namespace`.
- `parent`: the name of the parent interface, or `-`.
- `exposure`: the globals that the interface is exposed in (`Exposed=`), comma-separated and sorted: `Window`,
  `Worker`, `DedicatedWorker`, ... (`*` is every global that the generator knows).
- `interface-object`: 1 if the interface has an interface object, else 0 (`LegacyNoInterfaceObject`).
- `length`: the `length` of the interface object (the required arguments of its constructor).
- `operations`, `attributes`: the members of the prototype object, as SpiderMonkey's `MethodDefiner` and
  `AttrDefiner` count them (not static, not unforgeable; an alias of an attribute is a row of its own).
- `settable`: how many of the attribute rows have a setter (they are not read-only).
- `statics`: the static operations and attributes, which are on the interface object.
- `constants`: the constants, on both objects.
- `conditional`: the members and constants that have a condition of their own (a preference, a function, a secure
  context, or an exposure that differs from the interface's).

The program under `preck/js/examples/define_interfaces.rs` reads this file and defines objects of these shapes.
"""

import os
import sys

# The licence header of the table, as comment lines: `define_interfaces.rs` skips the lines that start with `#`.
HEADER = """# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/."""


def main(root: str, css_json: str) -> None:
    root = os.path.abspath(root)
    css_json = os.path.abspath(css_json)
    for feature in ("BLUETOOTH", "DEVTOOLS", "GAMEPAD", "SUBTLECRYPTO", "TESTBINDING", "WEBGL", "WEBGPU", "WEBXR"):
        os.environ[f"CARGO_FEATURE_{feature}"] = "1"
    sys.path.insert(0, os.path.join(root, "codegen"))
    sys.path.insert(0, os.path.join(root, "third_party", "WebIDL", "parser"))
    sys.path.insert(0, os.path.join(root, "third_party", "ply"))
    os.chdir(os.path.join(root, "codegen"))

    import boa
    import run
    import WebIDL
    from backend import for_engine
    from configuration import Configuration

    cache = os.path.join(os.environ.get("TMPDIR", "/tmp"), "interface_shapes_cache")
    os.makedirs(cache, exist_ok=True)
    parser = WebIDL.Parser(cache)
    directory = os.path.join(root, "webidls")
    for name in sorted(name for name in os.listdir(directory) if name.endswith(".webidl")):
        path = os.path.join(directory, name)
        with open(path, encoding="utf-8") as file:
            contents = file.read()
        match = run.FILTER_PATTERN.search(contents)
        if match and not os.environ.get(match.group(1)):
            continue
        parser.parse(run.filter_conditional_blocks(contents), path)
    run.add_css_properties_attributes(css_json, parser)
    config = Configuration("Bindings.conf", parser.finish(), for_engine("boa"))

    rows = []
    for descriptor in config.getDescriptors():
        interface = descriptor.interface
        if not boa.has_interface_objects(descriptor):
            continue
        kind = "namespace" if interface.isNamespace() else "callback" if interface.isCallback() else "interface"
        methods, attrs = boa.prototype_members(descriptor) if not interface.isCallback() else ([], [])
        operations = len(methods)
        attributes = sum(1 + len(a.bindingAliases) for a in attrs)
        settable = sum(1 + len(a.bindingAliases) for a in attrs if not a.readonly)
        statics = sum(1 for m in interface.members if (m.isMethod() or m.isAttr()) and m.isStatic())
        constants = [m for m in interface.members if m.isConst()]
        conditional = sum(1 for m in [*methods, *attrs, *constants] if boa.member_condition(descriptor, m) is not None)
        ctor = interface.ctor()
        length = boa.methodLength(ctor) if ctor else 0
        exposure = ",".join(sorted(interface.exposureSet)) or "-"
        rows.append(
            (
                interface.identifier.name,
                kind,
                descriptor.getParentName() or "-",
                exposure,
                1 if interface.hasInterfaceObject() else 0,
                length,
                operations,
                attributes,
                settable,
                statics,
                len(constants),
                conditional,
            )
        )
    print(HEADER)
    for row in sorted(rows):
        print("\t".join(str(field) for field in row))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(2)
    main(sys.argv[1], sys.argv[2])
