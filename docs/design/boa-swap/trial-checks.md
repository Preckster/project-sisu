<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The trial's checks as unit tests

- **Status:** landed with issue #148 (issue 16 of [milestone 2](milestone-2.md))
- **Builds on:** [`dom-wrappers.md`](dom-wrappers.md) (the reflector and the worlds), [`dom-structs.md`](dom-structs.md) (the macros), [`dom-cells.md`](dom-cells.md), [`teardown.md`](teardown.md)

[Milestone 2's check](../boa-swap.md) asks for "checks of what phase 0's trial covered (inheritance, wrapper identity, events, collection, jobs, realms and proxies)". The trial is not in the repository, and its 18 checks cannot be reproduced (milestone 2, section 3, item 7). This is a set of tests written from the seven areas, not a copy of it, and the number 18 is not claimed. The crate is `preck/dom-trial` (`preck-dom-trial`); the tests are `preck/dom-trial/tests/trial.rs`.

## What is in the crate

| File | What it is |
| --- | --- |
| `src/model.rs` | The model: an `EventTarget`, a `Node`, an `Element` and a `Document`, written with the real `#[dom_struct]` and `#[derive(JSTraceable)]`, on the real `js::dom::Reflector`. A node links to its parent, first child and next sibling through `MutNullableDom`, as Servo's `Node` does; an element has attributes in a `DomRefCell` and a handle that only elements have; an event target keeps the listeners that script registered (a function in a `Heap`, and the realm it came from). |
| `src/page.rs` | A page around the model: a Boa context built with a job executor and host hooks of ours, one realm for each world, and the natives that script calls (`addEventListener`, `appendChild`, `tick`, `proxyOf` and the others). |
| `src/lib.rs` | The names that the macros write and that only the scripting crates have, in miniature, as `preck-dom-check` has them. |
| `tests/trial.rs` | One test for each area, named for it, and one more that runs the collection test under stress. |

It is not `preck/dom-check`. That crate holds the same macros on a miniature reflector of its own, so that one source builds with either engine. This one has no miniature: the reflector, the worlds, the wrappers, the cells and the shutdown are those of `js::dom`, and it is empty without the feature `boa`.

## The tests, and the probe's 16 checks

The probe's checks are numbered as in `preck/js/tests/dom_wrappers.rs` and `dom_handles.rs` (the names there carry the numbers). "Repeats" says which check the test makes again, on the model of this crate; "adds" says what the probe did not cover.

| Test | Repeats | Adds |
| --- | --- | --- |
| `inheritance` | 11 (an object held only through a reference to its parent type is traced as what it is), 12 (a reference to a node can be read as its element) | Three levels (an element is a node, which is an event target), up by two steps and by one, and down again; a downcast that is refused for a plain node and for a document; the macro-written structs, not hand-written ones; a method that is resolved on the prototype of an ancestor, two levels up, from the wrapper of an element, and refuses an object that is not an event target; the wrapper of an element and of a document read from Rust as each of their ancestors |
| `wrapper_identity` | 1 (the same object gives the same wrapper), 7 (a wrapper that script no longer holds keeps its properties while its DOM object lives) | The same wrapper from Rust, from script and across a collection; an object that Rust made, wrapped first by Rust, with a property that Rust set, is the same wrapper after a collection |
| `events` | 10 (with no reference left, the object and what it holds are freed), 13 (dropping the last traced reference frees the target), for a function that a `Heap` holds | A listener registered from script, called by a dispatch written in Rust, with `this` the target's wrapper and the argument the event; it is called again after two collections, while nothing but the target's `Heap` holds the function; it is freed with the target, and so is the element that the function holds |
| `collection` | 8 to 10 (an object out of the tree lives while a wrapper is held, and is freed with it), 13, 16 (a cycle through DOM references and wrappers is collected), in the page world only | A mixed tree: a document, elements, a plain node and a text; wrappers on some; a listener and a property that holds an element on two of them; a subtree is detached and freed with its wrappers while the rest stays; then the rest goes when the last wrapper that held it does. Collected where the test asks |
| `collection_at_every_allocation` | the same | The same test, with a collection at every allocation (threshold 0, growth rule off) from the moment the tree is built |
| `jobs` | none (the probe ran a promise job under the ban of machine code, which `no_new_machine_code.rs` repeats) | A promise job queued from a native method; the node it holds stays alive until the job runs; the job runs at the checkpoint (`run_jobs`), through the executor of ours; the jobs of script go through the same executor, in order, and a job queued by a job runs in the same checkpoint; the host's rejection hook hears of a rejection with no handler, of the handler that comes later, and of one that never gets one |
| `realms` | 1 to 6 (the same wrapper within a world, different across worlds, properties and globals not shared, patched prototypes not reaching the other worlds, a DOM change seen in the others), with a third world, which the probe did not have | A listener in each of three worlds on one document; a dispatch from Rust calls each in the realm that registered it, with that world's wrapper as `this` |
| `proxies` | none | A `JsProxyBuilder` with traps written in Rust around the wrapper of an element: a trap reads the element through the handle (a tag, and a count of children that only the trap has), one writes an attribute through it, `has` answers for what only the trap has, a method of the DOM called on the proxy is refused with a `TypeError`, Rust sees what the trap wrote and the trap sees what Rust does to the tree, and the proxy holds the element and its children until it is dropped |

**What the probe checked that this does not repeat.** Checks 14 and 15 (a handle that the collector is not told about keeps its target alive; clearing it lets the target go) are tests of `dom_handles.rs`, and the leak that the count must name is a test of `dom_teardown.rs` (issue 14). Checks 8 and 9 in *two* worlds, and 16 with wrappers in two worlds, are in `dom_wrappers.rs`. Repeating them here would repeat the test, not widen it.

## Every test ends in the thread's orderly shutdown

Each test runs on a thread of its own (`js::dom::testing::on_a_thread_of_its_own`), in the test mode of issue 14: when the test returns, the thread's tables are dropped, a collection runs, `shutdown()` of `collector-control` runs, and a count of live DOM objects or of wrappers above zero fails the test, naming the type of each.

## What the crate needed that was not there

- **`js::interop::object_to_pointer_in(&mut Context, &JsObject)`**: the step from a function of the script to the `*mut JSObject` that a `Heap` holds, for a native function of Boa, which has Boa's context and no `JSContext`. `addEventListener` is such a function. It is `object_to_pointer` without the `JSContext`; one function of `preck/js/src/boa/interop.rs`.
- **A `Reflector` of the crate's own around `js::dom::Reflector`.** `#[dom_struct]` writes `init_reflector::<Actual>(obj)`, with a type argument, as Servo's reflector has it. `js::dom::Reflector::init_reflector` takes none, so on that type the macro's output does not compile. Milestone 3's `script_bindings/reflector.rs` will have the same gap to close, either by giving `js::dom::Reflector` the argument or by writing the thin type there; the pull request that lands this lists it so that it is not found twice. **Closed** by issue 6 of milestone 3 ([`script-bindings-memory.md`](script-bindings-memory.md)): `js::dom::Reflector::init_reflector` takes the type argument (and `init_reflector_without_associated_memory` is there), so `script_bindings` uses the type as it is and the crate-level traits are bridged to those of `js::dom` by `script_bindings::bridge!`.
- **A bridge to the traits of `js::dom`.** The macros implement the safe traits of the crate's root (`DomObject`, `MutDomObject`, `HasPrototype`, `PrototypeInitializer`, with the interface ids of a generated enum). `js::dom` has `unsafe` ones of its own, with `u16` ids and a table of which id derives from which. `model.rs` writes the second set from the first with one macro (`bridge!`); it is what `script_bindings` will write in milestone 3, and the binding generator writes `Inherits` as `model.rs` does by hand.

## A limit of the model, on purpose

A listener is called in the realm that registered it, with `this` the target's wrapper in that realm, and an event object made in that realm. That is what a browser does for the listeners of different worlds. The dispatch has no notion of a *current target* that differs from `this`, of capture and bubbling, or of the listener's options: it is the least that the area needs, and it is not an event model.

## How to run it

```sh
cargo test -p preck-dom-trial --features boa
```

Under the mode that collects at every allocation (issue 15, `gc-stress`) the same tests are run by the command of that issue, `cargo test -p preck-js --no-default-features --features boa,gc-stress`, together with `-p preck-dom-trial`; see `docs/checks.md`.
