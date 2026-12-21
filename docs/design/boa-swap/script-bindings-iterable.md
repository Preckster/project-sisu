<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Iterable, maplike and setlike declarations on Boa

Issue 21 of [milestone 3](milestone-3.md) (step h). It is the last of the members of an interface that the Boa back end had left as a note (`// boa: not yet written: iterable, maplike or setlike methods (issue 21)`), and it removes the 60 notes of that name from the real set. This page says what the back end writes, how it differs from SpiderMonkey's text, and what the tests cover.

## What is written

`CGMaplikeOrSetlikeMethodGenerator` and `CGIterableMethodGenerator` are the shared text, so the Boa back end writes the same bodies as SpiderMonkey's for `entries`, `keys`, `values`, `size`, `has`, `get`, `set`, `delete`, `clear` and `add`: the method of the `Maplike`, `Setlike` or `Iterable` trait that the DOM struct implements, or an `IterableIterator` of the object. The entry points and the member table are `CGBoaMembers`'s, as for any operation. What is new is below.

| What | Boa text |
| --- | --- |
| `entries`, `keys`, `values` | `IterableIterator::new(&mut realm, this, IteratorType::…)`, converted with `to_jsval`. The iterator is made in the current realm and keeps its object alive (`Dom<T>`) |
| `forEach` | `BoaIterableMethodGenerator`: the callback is checked with `IsCallable`, and called with the value, the key and the object, with `this` of the second argument. The loop asks the length at each step, so a callback that adds or removes entries is seen. SpiderMonkey's text is `unsafe` throughout and reads `_obj`; Boa's entry point is not `unsafe` and has no `_obj`, so the calls are marked. The object that the function is given is `DomRoot::from_ref(this)` converted with `to_jsval`: the wrapper of the **current realm's** world. A DOM struct's own `to_jsval` is the page world's wrapper, which a function called from a second global must not be given |
| `set` of a maplike, `add` of a setlike | The text of `codegen.py` returns `this` (`let result = this;`), which converts through the DOM struct's own `to_jsval`, the page world's wrapper. `BoaPerSignatureCall` writes `let result = DomRoot::from_ref(this);`, so a call from a second global gives that world's wrapper |
| `[Symbol.iterator]` | A second row of the table (`Function::Alias`) that has the function object of `entries` (pair iterable and maplike) or `values` (setlike), not enumerable, as WebIDL's `[Alias=@@iterator]` says |
| A value iterable and an indexed getter | Rows with `Function::ArrayMethod`: the very functions of `%Array.prototype%` (`values`, `keys`, `entries`, `forEach`, and `[Symbol.iterator]`), as WebIDL says; SpiderMonkey writes them with self-hosted names |
| The iterator interface (`HeadersIterator`) | A prototype object whose prototype is the realm's `%IteratorPrototype%` (`PrototypeBase::Iterator`, from `Context::intrinsics().constructors().iterator().prototype()`, so a page cannot change it), with `next`, and the class string `Headers Iterator`. It has no interface object and no name on the global |
| `Wrap` of an iterator interface | `wrap_dom_object_with_prototype`, which asks the generated `GetProtoObject` first: no global defines the prototype object of an interface without an interface object, so the first iterator of a realm makes it (since issue 15 of milestone 4 every `Wrap` does this, and not only that of an iterator) |
| `PrototypeList::iterator_id` | A `const fn` of the generated ids that says the id of `HeadersIterator` for `Headers`, and so on (the ids follow the hierarchy, not the names) |

## How an iterator is told

SpiderMonkey tells an iterator from other objects by its class: the generator writes an `IteratorDerives` for each iterable interface, which compares the class with that of its iterator interface. Boa has no `Class`. `IterableIterator<D, T>` is one generic struct for every iterable interface, so its prototype id is `iterator_id(T::PROTOTYPE_ID)`, the id of the iterator interface, and `derives` says yes to that id only. The wrapper keeps it, `next` on anything else is a `TypeError`, and nothing derives from an iterator. The Boa back end therefore does not write `IteratorDerives` (`Backend.iterator_derives` returns `None`) and `DomTypes` does not ask for it (`Backend.iterator_derives_required`); the differences between the two engines' files on this point are that impl and that bound.

## What stays as SpiderMonkey has it

- The iterator walks by index and asks the object's length at each step (`Iterable::get_iterable_length`). An entry that is added is seen, and one that is removed before the iterator has got there is not. Removing the entry just visited makes the iterator skip the next one, which an ECMAScript `Map` iterator does not. That is the crate's behaviour on both engines; a test says so.
- `get` on a maplike answers `null` for a missing key (the `Option` of the trait), where WebIDL says `undefined`.
- `like.rs` is unchanged: the `Maplike` and `Setlike` traits are engine-neutral.

## Tests

`tests/generator_tests/iterables.rs`, in issue 7's build on Boa and under `gc-stress`. It uses `with_window_page`, a page whose global is made by the generated `Wrap` of `Window` with every interface of the test set defined from the generated `InterfaceObjectMap`: the test `DomTypes` (`DomTypeHolder`) is built on Boa since this issue, so the generated glue of each interface is what runs. The objects are made by the generated `Wrap` of each interface, with what they hold in `iterable_dom.rs`.

- `for…of`, spread, `keys`, `values` and `entries` of a pair iterable, a maplike, a setlike and a value iterable;
- the protocol: `next` until `done`, `done: true` with `value: undefined` again after the end, an iterator is its own `[Symbol.iterator]`, two iterators are independent, `next` on another object is a `TypeError`;
- the prototype chain (`%IteratorPrototype%`), the class string, `next`'s property attributes, no interface object;
- the iterator prototype is `Iterator.prototype` even when a page has changed `%ArrayIteratorPrototype%.[[Prototype]]` (to `null`, to another object, to an object with no prototype) before the realm's first iterator;
- `forEach` with `this` and with none, the callback's arguments, a callback that throws, a callback that is not callable;
- `forEach` of an object in a second world gives the function that world's wrapper as the third argument, and so do `set` and `add` when they give the object back;
- a map and a set changed while they are iterated (added, removed ahead, removed behind, changed, cleared), for `for…of` and for `forEach`;
- objects and iterators that are collected while script holds one and not the other.

The goldens of `Headers`, `TestMaplike`, `TestSetOfNames` and `DOMTokenList` (both bindings and `PrototypeList.rs`) are regenerated; `test_boa.py` expects no `// boa: not yet written` note in the small set and the sub-crates' files to differ from SpiderMonkey's by `IteratorDerives` only.

Stub count of the real set (`measure/stub_count.py`), before and after: 98 → 27 (stubs 4 → 4, glue not yet written 72 → 12 and library not yet ported 22 → 11, all of those left are for issue 6e; the 60 notes and the 11 markers of issue 21 are gone).
