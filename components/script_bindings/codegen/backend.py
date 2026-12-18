# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The places where what the generator writes depends on the JavaScript engine.

`run.py --engine` picks a `Backend` and hands it to the `Configuration`; `codegen.py` asks it at the
hook points below and nowhere else. `SpiderMonkeyBackend` is what the generator did before there was
a choice, and its output is byte for byte the same.

The design is in `docs/design/boa-swap/milestone-3.md` (decisions D1 and D2, issue 1). The Boa back
end is issue 4 of that document and will be in `boa.py`.
"""

from __future__ import annotations

from collections.abc import Sequence
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from codegen import CGDescriptor, CGThing
    from configuration import Configuration, Descriptor


class Backend:
    """What the generator asks of an engine. The base class holds no behaviour of its own."""

    name: str

    # The module that the code generated for a descriptor imports with `use <module>::*`. It is
    # in `import.rs` of `script_bindings`, and its list of names is the engine's.
    import_module: str

    # Whether the per-interface identity (`CGAssertInheritance`, `CGIDLInterface`) is written into the file of each
    # WebIDL file in `ConcreteBindings/`, as it always was, or into `ConcreteInheritTypes.rs` with the rest of the
    # identity (`concrete_inherit_types`). `generic` is for the sub-crates' files.
    def identity_in_bindings(self, generic: bool) -> bool:
        return True

    def iterator_derives(self, descriptor: Descriptor, generic: bool) -> CGThing | None:
        """What `CGConcreteBindingRoot` writes for an iterator interface to tell its iterators from other objects
        (`IteratorDerives`, which compares the class of an object with the iterator interface's); `None` for
        nothing."""
        from codegen import CGIteratorDerives

        return CGIteratorDerives(descriptor, generic=generic)

    def iterator_derives_required(self) -> bool:
        """Whether `DomTypes` asks the struct of an interface that has an iterator interface for `IteratorDerives`,
        which is what `iterator_derives` writes."""
        return True

    def prototype_list_things(
        self, config: Configuration, protos: list[str], proto_ranges: dict[str, tuple[int, int]]
    ) -> list[CGThing]:
        """What `PrototypeList.rs` has after its enums and functions. `protos` are the names of the interfaces in
        the order of their ids and `proto_ranges` the first and the last id of each one and its descendants."""
        return []

    def concrete_inherit_types(
        self,
        config: Configuration,
        only_interfaces: set[str],
        generic: bool,
        imports: Sequence[CGThing],
        typeIdCode: Sequence[CGThing],
        allprotos: Sequence[CGThing],
    ) -> list[CGThing]:
        """The things that `ConcreteInheritTypes.rs` (and its two sub-crate versions) is made of: its imports,
        the `type_id` accessors and the `Castable` and `DerivedFrom` impls, in the order that they are written."""
        return [*imports, *typeIdCode, *allprotos]

    def descriptor_root(
        self, cgDescriptor: CGDescriptor, descriptor: Descriptor, config: Configuration, soleDescriptor: bool
    ) -> CGThing:
        """The tree that `CGDescriptor` writes for one interface: the list of things it appends
        (entry points, tables, interface objects, hooks, proxies), with their imports and namespace.
        """
        raise NotImplementedError

    def binding_root_things(
        self, config: Configuration, webIDLFile: str, descriptors: list[Descriptor]
    ) -> list[CGThing]:
        """Things that `CGBindingRoot` adds to the file of one WebIDL file after its descriptors."""
        return []

    def concrete_root_things(
        self, config: Configuration, webIDLFile: str, descriptors: list[Descriptor], generic: bool
    ) -> list[CGThing]:
        """Things that `CGConcreteBindingRoot` adds to the file of one WebIDL file after its descriptors."""
        return []

    def registration_things(self, config: Configuration) -> list[CGThing]:
        """What `GlobalGenRoots.RegisterBindings` writes: the one-time set-up of the whole crate."""
        raise NotImplementedError

    def shared(self, kind: str, name: str, thing: CGThing) -> CGThing:
        """What `CGBindingRoot` (and the union types) write for something that both engines have as a Rust type
        and that carries conversions to and from JavaScript: an `enum`, a `dictionary`, a `union`, a
        `callback function` or a `callback interface`. `name` is its name in the WebIDL file. The back end may
        change the conversions of `thing` and must leave the type as it is."""
        return thing

    def global_root(self, name: str, config: Configuration) -> CGThing | None:
        """A root of `GlobalGenRoots` (`name` is its method) that the engine writes differently, or `None`
        for the one that `GlobalGenRoots` writes."""
        return None


class SpiderMonkeyBackend(Backend):
    """SpiderMonkey's glue: classes, hooks, JIT information, property tables and proxy handlers."""

    name = "spidermonkey"
    import_module = "crate::import::module"

    def descriptor_root(
        self, cgDescriptor: CGDescriptor, descriptor: Descriptor, config: Configuration, soleDescriptor: bool
    ) -> CGThing:
        # The list is built by `CGDescriptor.spidermonkey_root`, which is where it always was:
        # `codegen.py` is Servo's file and the monthly merge changes it, so the 200 lines stay
        # where Servo's side of the merge expects them (decision D2).
        return cgDescriptor.spidermonkey_root(descriptor, config, soleDescriptor)

    def registration_things(self, config: Configuration) -> list[CGThing]:
        from codegen import CGInitAllStatics, CGRegisterProxyHandlers

        return [CGRegisterProxyHandlers(config), CGInitAllStatics(config)]


def for_engine(name: str) -> Backend:
    """The back end for a value of `--engine`."""
    if name == "spidermonkey":
        return SpiderMonkeyBackend()
    if name == "boa":
        from boa import BoaBackend

        return BoaBackend()
    raise ValueError(f"no back end for the engine {name!r}")
