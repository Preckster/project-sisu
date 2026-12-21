# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Counts the lines that each part of the binding generator writes, for either back end.

Usage: python3 generator_output.py <checkout>/components/script_bindings <css-properties.json> [--files]
       [--engine spidermonkey|boa]

`--engine` is the one of `codegen/run.py` (SpiderMonkey is the default). With `--engine boa` the classes of
`codegen/boa.py` are counted as well as those of `codegen.py`, so that the table of the classes shows what the Boa back
end writes, and the two runs can be put beside each other (milestone 3's check, issue 23).

It does what `codegen/run.py` does for the generic bindings (`Bindings/`) and the concrete ones
(`ConcreteBindings/`), in the same process and with every optional feature kept in, and counts
the lines that each class of `codegen.py` writes. A line is attributed to the outermost class
that is not only a container (a list, a wrapper, an indenter, a namespace) and not one of the
roots that put the parts of a file together; the tables of properties, which are written
before the classes run, are counted on their own. Nothing is written to disk.

The css properties file is `css-properties.json` from the build output of the `stylo` crate. It
adds the thousands of attributes of `CSSStyleProperties` that the build adds, so that the sizes
are those of a build. A `{}` leaves them out.
"""

import collections
import os
import sys
from typing import Any

CONTAINERS = {
    "CGList",
    "CGWrapper",
    "CGIndenter",
    "CGNamespace",
    "CGIfWrapper",
    "CGIfElseWrapper",
    "CGTemplatedType",
    "CGImports",
}
ROOTS = {"CGBindingRoot", "CGConcreteBindingRoot", "CGDescriptor"}

FEATURES = (
    "CARGO_FEATURE_BLUETOOTH",
    "CARGO_FEATURE_DEVTOOLS",
    "CARGO_FEATURE_GAMEPAD",
    "CARGO_FEATURE_SUBTLECRYPTO",
    "CARGO_FEATURE_TESTBINDING",
    "CARGO_FEATURE_WEBGL",
    "CARGO_FEATURE_WEBGPU",
    "CARGO_FEATURE_WEBXR",
)


def lines(text: str) -> int:
    return text.count("\n") + 1 if text else 0


class Counter:
    """Wraps `define` of the classes of `codegen.py` and counts what the outermost one writes."""

    def __init__(self) -> None:
        self.by_class: collections.Counter[str] = collections.Counter()
        self.instances: collections.Counter[str] = collections.Counter()
        self.depth = 0
        self.group = "Bindings"
        self.by_group: collections.Counter[str] = collections.Counter()
        self.tables = 0

    def install(self, codegen: Any, module: Any = None) -> None:  # noqa: ANN401
        """Counts the classes of `module` (default: `codegen` itself) that derive from `codegen.CGThing`."""
        counter = self
        module = module or codegen
        for name in dir(module):
            cls = getattr(module, name)
            if not isinstance(cls, type) or not issubclass(cls, codegen.CGThing) or "define" not in cls.__dict__:
                continue
            if cls.__module__ != module.__name__:
                # A class that the module only imports is counted with its own module.
                continue
            original = cls.__dict__["define"]

            def define(self: Any, *args: Any, _original: Any = original, **kwargs: Any) -> str:  # noqa: ANN401
                kind = type(self).__name__
                outermost = counter.depth == 0 and kind not in CONTAINERS and kind not in ROOTS
                if outermost:
                    counter.depth += 1
                try:
                    text = _original(self, *args, **kwargs)
                finally:
                    if outermost:
                        counter.depth -= 1
                if outermost:
                    counter.by_class[kind] += lines(text)
                    counter.instances[kind] += 1
                return text

            setattr(cls, "define", define)

        original_str = codegen.PropertyArrays.__str__

        def tables(self: Any) -> str:  # noqa: ANN401
            text = original_str(self)
            counter.tables += lines(text)
            return text

        setattr(codegen.PropertyArrays, "__str__", tables)


def main(root: str, css_json: str, show_files: bool, engine: str) -> None:
    root = os.path.abspath(root)
    css_json = os.path.abspath(css_json)
    for feature in FEATURES:
        os.environ[feature] = "1"
    sys.path.insert(0, os.path.join(root, "codegen"))
    sys.path.insert(0, os.path.join(root, "third_party", "WebIDL", "parser"))
    sys.path.insert(0, os.path.join(root, "third_party", "ply"))
    os.chdir(os.path.join(root, "codegen"))

    import codegen  # noqa: I001
    import run
    import WebIDL
    from backend import for_engine
    from configuration import Configuration

    cache = os.path.join(os.environ.get("TMPDIR", "/tmp"), "generator_output_cache")
    os.makedirs(cache, exist_ok=True)
    parser = WebIDL.Parser(cache)
    directory = os.path.join(root, "webidls")
    names = sorted(name for name in os.listdir(directory) if name.endswith(".webidl"))
    for name in names:
        path = os.path.join(directory, name)
        with open(path, encoding="utf-8") as file:
            contents = file.read()
        match = run.FILTER_PATTERN.search(contents)
        if match and not os.environ.get(match.group(1)):
            continue
        parser.parse(run.filter_conditional_blocks(contents), path)
    run.add_css_properties_attributes(css_json, parser)
    config = Configuration("Bindings.conf", parser.finish(), for_engine(engine))

    counter = Counter()
    counter.install(codegen)
    if engine == "boa":
        import boa

        counter.install(codegen, boa)

    all_descriptors = {d.interface.identifier.name.replace("'", "") for d in config.descriptors}
    webcrypto = set(config.sub_crates["script_webcrypto"])
    webgpu = set(config.sub_crates["script_webgpu"])
    excluding = webcrypto | webgpu

    total = collections.Counter()
    globals_total = 0
    for global_root in (
        "PrototypeList",
        "RegisterBindings",
        "Globals",
        "InterfaceObjectMap",
        "InterfaceTypes",
        "InheritTypes",
        "UnionTypes",
        "ConcreteUnionTypes",
        "DomTypes",
        "DomTypeHolder",
        "ContentEventHandlerNames",
    ):
        root_thing = config.backend.global_root(global_root, config) or getattr(codegen.GlobalGenRoots, global_root)(
            config
        )
        size = lines(root_thing.define())
        total[f"{global_root}.rs (one file for the whole crate)"] += size
        globals_total += size
    # The classes that those files use are counted on their own, and the counters start again.
    from_globals = counter.by_class.copy()
    instances_from_globals = counter.instances.copy()
    counter.by_class.clear()
    counter.instances.clear()
    counter.tables = 0

    per_file: dict[str, int] = {}
    for name in names:
        path = os.path.join(directory, name)
        generic = codegen.CGBindingRoot(config, "Bindings/%sBinding" % name[: -len(".webidl")], path).define()
        concrete = codegen.CGConcreteBindingRoot(
            config,
            "ConcreteBindings/%sBinding" % name[: -len(".webidl")],
            path,
            only_interfaces=all_descriptors - excluding,
        ).define()
        total["generic bindings (Bindings/, compiled in script_bindings)"] += lines(generic)
        total["concrete bindings (ConcreteBindings/, compiled in script)"] += lines(concrete)
        per_file[name] = lines(generic)
    for crate, only in (("WebCrypto", webcrypto), ("WebGPU", webgpu)):
        for name in names:
            path = os.path.join(directory, name)
            text = codegen.CGConcreteBindingRoot(
                config, "ConcreteBindings/%sBinding" % name[: -len(".webidl")], path, only_interfaces=only, generic=True
            ).define()
            total[f"concrete bindings for script_{crate.lower()}"] += lines(text)

    print(f"Back end: {engine}")
    print("What the generator writes (lines), by output:")
    for key, value in sorted(total.items(), key=lambda item: -item[1]):
        print(f"{value:9d}  {key}")
    print(f"{sum(total.values()):9d}  total")

    per_interface = (
        total["generic bindings (Bindings/, compiled in script_bindings)"]
        + total["concrete bindings (ConcreteBindings/, compiled in script)"]
    )
    per_interface += total["concrete bindings for script_webcrypto"] + total["concrete bindings for script_webgpu"]
    # The tables are written into a `CGGeneric` of `CGDescriptor`, so that class's count has them in it.
    counter.by_class["CGGeneric"] -= counter.tables
    counted = sum(counter.by_class.values()) + counter.tables
    print(
        f"\nWhat each class of `codegen.py`{' and `boa.py`' if engine == 'boa' else ''} writes in the per-file bindings "
        f"({per_interface} lines in the files; "
        f"the classes add up to {counted}, because each class's text is counted on its own, joiners left out):"
    )
    print(f"{'lines':>9}  {'share':>6}  {'objects':>7}  class")
    share = 100 * counter.tables / counted
    print(f"{counter.tables:9d}  {share:5.1f}%  {'':>7}  property tables (PropertyArrays; taken out of CGGeneric)")
    for kind, value in counter.by_class.most_common():
        print(f"{value:9d}  {100 * value / counted:5.1f}%  {counter.instances[kind]:7d}  {kind}")
    print(f"\nWhat each class writes in the files of the whole crate ({globals_total} lines):")
    for kind, value in from_globals.most_common():
        print(f"{value:9d}  {instances_from_globals[kind]:7d}  {kind}")

    if show_files:
        print("\nFiles, by lines of generic bindings:")
        for name, value in sorted(per_file.items(), key=lambda item: -item[1])[:40]:
            print(f"{value:9d}  {name}")


if __name__ == "__main__":
    extra = sys.argv[3:]
    engine_name = extra[extra.index("--engine") + 1] if "--engine" in extra else "spidermonkey"
    main(sys.argv[1], sys.argv[2], "--files" in extra, engine_name)
