<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Observable arrays on Boa

- **Status:** done with issue 20 of [milestone 3](milestone-3.md) (#314), the half that [proxies.md](proxies.md) left to a pull request of its own
- **Date:** 17 December 2026
- **Builds on:** [indexed and named properties](proxies.md) (#385), [unforgeable members](unforgeable-members.md) (#310), [weak references](weak-refs.md)

An attribute of type `ObservableArray<T>` is an array that script can change and the interface is told about it: `document.adoptedStyleSheets.push(sheet)` adopts a style sheet, and `adoptedStyleSheets.length = 0` un-adopts every one. WebIDL calls the object an *observable array exotic object* (<https://webidl.spec.whatwg.org/#js-observable-array>). The 589 files have one such attribute, `adoptedStyleSheets` of the `DocumentOrShadowRoot` mixin, so `Document` and `ShadowRoot` have it; the generator writes the glue for each of the two. SpiderMonkey does it in `observablearray.rs` (666 lines, of which 42 of the 54 names were not on Boa).

## 1. What was written

| SpiderMonkey (`observablearray.rs`, `codegen.py`) | Boa |
| --- | --- |
| `ObservableArrayProxyHandlerConfig` (`on_delete_item`, `set_indexed_value`), one `static` for each attribute | `js::dom::observable_array::ObservableArrayOperations` (`on_set`, `on_delete`, and which interface and attribute it is), a table that the generator writes for each attribute: `BindingTables::<D>::OBSERVABLE_ADOPTED_STYLE_SHEETS` |
| the proxy's eight traps, `set_length_from_value`, `get_backing_list_object` | `preck/js/src/boa/dom/observable_array.rs`: the eight traps of the standard (`defineProperty`, `deleteProperty`, `get`, `getOwnPropertyDescriptor`, `has`, `ownKeys`, `preventExtensions`, `set`), once, over the table |
| `create_proxy_handler`, `new_proxy_object`, `get_or_create_proxy_object`: the proxy is made when the attribute is first read and kept in a reserved slot of the owner | `observable_array`: the same moment; the array is kept in a `WeakMap` of the world, one for each attribute, keyed by the object that script sees |
| the backing list: a second `Array` in a reserved slot of the proxy | the backing list is a Rust `Vec` of values that the handler holds and the collector traces. No property of any object is the list |
| the owner: a raw pointer in a reserved slot, cleared by the owner's finalizer (`clear_owner_slot`) | the handler holds the owner, and the collector traces it |
| `CGObservableArraySetterGenerator`: `set_length(proxy, 0)` and `JS_SetElement` for each item | `js::dom::observable_array::assign`, called by `generic_observable_setter` of `boa/observablearray.rs` |
| `CGObservableArrayProxyHandler_callback` (the two algorithms, written in the generated file) | the same classes write them, in `observable_<attribute>_set` and `observable_<attribute>_delete`, in the generated file's own text |
| the attribute's getter (`CGObservableArrayGetter`): a reserved-slot lookup | `generic_observable_getter` |

The generator (`codegen/boa.py`) used to name the attribute *issue 20* in three places (the type, the slot, the label); the first two now defer to the element type (an attribute whose items are `DOMString` waits for nothing; one whose items are interfaces waits for what the interface waits for), and the label is gone.

## 2. The design, and why

**The object is a `Proxy` whose target is an `Array`.** That is what the standard says (an observable array exotic object's [[Prototype]] is `Array.prototype`, `Array.isArray` is true, and every method of `Array.prototype` works on it). `list.foo = 1` puts `foo` on the target, as it does for any array, and reads go there last.

**One handler for each array, one prototype for all of them.** A Boa proxy calls a trap with the handler as `this`. The handler of an array is an ordinary object with the operations, the backing list and the owner as its Rust data. Its prototype is an object that the world makes once, which has the eight traps as its properties, so the eight functions are made once for the world and not once for each array. The prototype has no prototype: a function that script puts on `Object.prototype` (`has`, `get`, `set`, …) is never a trap. The same change was made to the handlers of #385 (`proxy.rs`: `JsObject::with_null_proto()`), and `dom_proxies.rs` has a test for it (`a_function_that_script_puts_on_object_prototype_is_not_a_trap`), because the handler of the proxies had the same hole.

**The two algorithms are generated glue, the arrays are library.** *Set an indexed value* and *delete an indexed value* are the interface's: they convert the value to the element type, call the interface's `OnSetAdoptedStyleSheets` or `OnDeleteAdoptedStyleSheets`, and (for the set) say what the list holds. The generator writes them over `generic_observable_set` and `generic_observable_delete` (`boa/observablearray.rs`), which unwrap the owner, make the `JSContext` and run the body under `wrap_panic`. What the standard says the array does around them (the order of the steps, what is refused, which error) is in `js::dom::observable_array`, once, tested once (`preck/js/tests/dom_observable_arrays.rs`).

**The list holds what the conversion made.** The set steps return the value to keep. For `DOMString` items a number that script pushes is a string in the list (`push(5)` then `list[0] === '5'`), as the standard has it; an object of the DOM stays the same object.

**The array is made when the attribute is first read, not when the object is.** The standard makes the arrays when the interface's properties are defined. Nobody can tell the difference (the first read makes the one array that every later read returns), and a page with 10,000 documents or shadow roots that never touch the attribute pays nothing. `document.adoptedStyleSheets === document.adoptedStyleSheets` is tested.

**Lifetime.** The handler holds its owner; the world's `WeakMap` keeps the array alive while the owner (the object script sees) is alive, and is an ephemeron, so the owner, its entry, the array and the handler are collected together. An array that script keeps keeps its owner alive; SpiderMonkey's finalizer-cleared pointer avoided that, at the cost of an array that can outlive its owner and has to answer for it. `an_array_keeps_its_items_and_its_owner_through_collections` and `an_array_that_script_dropped_goes_with_its_owner` run under `gc-stress` too.

**`DOMProxyShadowsResult`** is the same hint that [proxies.md](proxies.md) section 4 shows is not needed; the observable array has no such hook.

## 3. How it is tested

- **`preck/js/tests/dom_observable_arrays.rs`** (Boa, with and without `gc-stress`): a model with two interfaces, one with ordinary wrappers (`Shelf`: `books` and `magazines`) and one with proxy wrappers (`Desk`: `papers`), element type `DOMString`, a step that refuses `forbidden` and a delete step that refuses `stuck`, each step logged. The identity of the array; `Array.isArray` and the methods of `Array.prototype`; the order of the steps for a set, a replacement and a shortened length; the conversion (a symbol is a `TypeError` and changes nothing); `length` refused where it would grow the array and a `RangeError` for a length that is not a `ToUint32` of itself; deleting only from the end; `defineProperty` with a data descriptor; the own keys; what script puts on the array; `preventExtensions` refused; the `Object.prototype` hole; assigning the attribute; a second world; and collections.
- **`components/script_bindings/tests/generator_tests/observable_arrays.rs`** (6 tests, Boa, with and without `gc-stress`): `TestObservableArray` (`ObservableArray<DOMString>` and `ObservableArray<EventTarget>`) written by hand in the text that the generator writes, over `boa/observablearray.rs`.
- **`codegen/tests/test_boa.py` `ObservableArrayTests`** (7 tests) and the golden of `TestObservableArray`: the generated text itself, in the small set and in the real one (`Document` and `ShadowRoot` have the glue and no other of the 589 files has any).
