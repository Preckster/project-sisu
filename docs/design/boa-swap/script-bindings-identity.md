<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The generated identity of an interface on Boa

- **Issue:** [#302](https://github.com/Preckster/project-sisu/issues/302), issue 8 of [milestone 3](milestone-3.md)
- **Code:** `components/script_bindings/codegen/boa.py` (`CGAncestors`, `CGBoaIdentity`, `CGBoaInherits`, `BoaBackend.concrete_inherit_types`), the three hook points in `backend.py` and `codegen.py`; the tests are `codegen/tests/test_boa.py` (`IdentityTests`), `tests/generator_tests/identity.rs` over `dom_boa.rs` and `structs.rs`
- **Builds on:** [`script-bindings-memory.md`](script-bindings-memory.md) (the traits of `js::dom` that the crate's `DomObject`, `HasPrototype` and `PrototypeInitializer` are bridged to), [`dom-wrappers.md`](dom-wrappers.md) (`DomObject::derives`, `unwrap_dom`) and [`dom-handles.md`](dom-handles.md) (`Inherits<P>`)

`js::dom` cannot know which interface derives from which: that is in the WebIDL files. A downcast that is wrong reads past the end of an object, so the one piece of generated code that `js::dom` leans on for memory safety is this one. This page says what the Boa back end writes for each interface, where, and what it checks.

## What is written, and where

| What | Servo's reference | Boa | Where |
| --- | --- | --- | --- |
| `PrototypeList::ID`, in depth-first order, with `Last` | `PrototypeList` (`CGNonNamespacedEnum`) | The same text | `PrototypeList.rs` |
| The table of ancestors, and the last descendant of each interface | `DOMClass::interface_chain`, which each class has | `ANCESTORS[id]` (the chain from the root to the interface, as `&[ID]`), `LAST_DESCENDANT[id]`, `ancestors(id)`, `derives(object, interface)`. They are constants; the table has no object that holds it | `PrototypeList.rs`, after the shared text |
| The check that the first field is the parent | `CGAssertInheritance` | The same text | `ConcreteInheritTypes.rs` (it was in `ConcreteBindings/<File>Binding.rs`) |
| `IDLInterface` (`PROTO_ID`, `PROTO_FIRST`, `PROTO_LAST`) | `CGIDLInterface` | The same constants. `derives(class)` compares `class.interface_chain[depth]` for every interface; SpiderMonkey compares the class's address for one with no descendant | `ConcreteInheritTypes.rs` (as above) |
| `js::dom::DomObject`, with `derives(proto_id)` as `(FIRST..=LAST).contains(&proto_id)` | `IDLInterface::derives`, `Castable::is` | New | `ConcreteInheritTypes.rs` |
| `js::dom::HasPrototype`, `js::dom::PrototypeInitializer` | `HasPrototype`, `PrototypeInitializer` that `#[dom_struct]` writes (`PrototypeList::ID`) | New: over `u16`, with `proto_id_to_id`; a `const _: () = assert!(…)` says that what `#[dom_struct]` wrote is the same id | `ConcreteInheritTypes.rs` |
| `Castable`, `DerivedFrom<P>` | The same files | The same text | `ConcreteInheritTypes.rs` |
| `js::dom::Inherits<P>`, with `is_instance(parent)` as `derives(parent's id)` | `DerivedFrom<P>` | New, for every pair of an interface and each of its ancestors (not itself): the set of `DerivedFrom` less the pairs `X`, `X` | `ConcreteInheritTypes.rs` |
| `type_id()`, which reads `DOMClass::type_id` | The same files | **Not written**: `// boa: not yet written: the type_id of each top interface (issue 9)`, once for each file with one | `ConcreteInheritTypes.rs` |

SpiderMonkey's output does not change: the digest of the generator's output on the 589 files, with `PYTHONHASHSEED=0` and `--sort-webidls`, is the one of the commit before.

### Why in `ConcreteInheritTypes.rs`

`ConcreteInheritTypes.rs` is the file of the whole crate that names every interface's struct and nothing else of the interface (no `Wrap`, no `Methods`). The test build of issue 7 cannot compile `ConcreteBindings/<File>Binding.rs` on Boa before issue 9 writes each `Wrap`; it can compile this file, over the DOM structs that `structs.rs` has. The identity is all that this file needs, so the identity of an interface (the assert, `IDLInterface`, the three traits, `Inherits`) is in the one file that the test build compiles, and the generated text is run by the tests and not only compared with a golden file. The sub-crates' files (`WebCrypto…`, `WebGPU…`, with `generic`) keep `CGAssertInheritance` and `CGIDLInterface` in `…ConcreteBindings/`, as they were, because what they import is theirs (`Equivalence`); they get the traits of `js::dom` and `Inherits` in their `…ConcreteInheritTypes.rs`, over `X<D>`. They are not built on Boa: that is milestone 4.

`CGAssertInheritance` and `CGIDLInterface` are used as they are in `codegen.py`; only the place that calls them asks the back end (`identity_in_bindings(generic)`).

### Safety

A wrong `derives` or a wrong `Inherits` is a downcast that reads past the end of an object. What keeps them right:

- `__assert_parent_type` (the compile-time assert that stayed) says the first field is the parent's type; `#[dom_struct]` makes the struct `#[repr(C)]` and asserts the alignment (at most 16, which `Dom::new` checks as well). Both stayed: a struct that breaks either does not compile.
- Each `unsafe impl` has a `// SAFETY:` comment that says what it relies on.
- The ranges are the ones of `IDLInterface`, from one place (`_proto_ranges` of the code that writes `PrototypeList`), so `derives`, `PROTO_FIRST` and `PROTO_LAST` cannot differ. `IdentityTests` (`test_boa.py`) reads the generated text of all 589 files and checks: the set of interfaces with an `IDLInterface` is SpiderMonkey's, the three traits are written for each of them, the ranges in `derives` and in `IDLInterface` are the table's, every `Inherits` pair is a `DerivedFrom` pair, the table's chains are each the parent's chain and itself, and the ranges are nested in the order of the ids.
- `tests/generator_tests/identity.rs` compiles the generated text over test structs and runs it, under `gc-stress`: up and down through one step and two (for `EventTarget`, `Node`, `Element`), a downcast to a sibling (`Document` as `Element`) and to an interface of another chain refused, `Castable::is` as one comparison, `unwrap_dom::<Parent>` on a child's wrapper, and `derives` against the table for every id that there is.

## What is not matched

| Servo | Boa |
| --- | --- |
| `IDLInterface::derives(class)` is the check that the engine runs on an object's class | There is no class object on Boa; the function is there because the trait asks for it and is what the text says, and nothing calls it. `PROTO_FIRST` and `PROTO_LAST` are what `Castable::is` compares |
| `DerivedFrom<X> for X` for an interface that others derive from | `Inherits<X> for X` is not written: nothing casts a handle to its own type |
| `type_id()` (`DOMClass::type_id`, a union of the `…TypeId` enums) | Not written; issue 9 (milestone 4 for the calls in `script`) |
| `CGIDLInterface` for an iterator interface | The same: none; `CGIteratorDerives` stays in `ConcreteBindings/` (issue 21) |
