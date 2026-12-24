<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `js::dom`, part 2: wrappers, worlds and the `Reflector`

- **Issue:** [#141](https://github.com/Preckster/project-sisu/issues/141), issue 9 of [milestone 2](milestone-2.md)
- **Code:** `preck/js/src/boa/dom/` (`reflector.rs`, `world.rs`, `wrap.rs`), `preck/js/tests/dom_wrappers.rs` (the tests)
- **Builds on:** [the handles](dom-handles.md) (#140); the plan, [`boa-swap.md`](../boa-swap.md), 4.1 and 4.7
- **Date:** 11 December 2026

A DOM object on Boa lives in the collector and owns its wrappers: one JavaScript object for each world. This is where they are held (`Reflector`), where a world is defined (a realm with host data), and how a wrapper is made and found again (`wrap`, `unwrap_dom`).

## In brief

| Question | Answer |
| --- | --- |
| What does a DOM object hold? | A `Reflector<T>` as its first field: the page world's wrapper in a slot of its own, a table of the other worlds' wrappers (empty until used), a prototype id, and the number of bytes it has put into the collector's count. |
| What is a world? | A realm whose host data holds a `WorldData`: its number, a table from prototype id to prototype, and its document. `install_world` makes the current realm one. |
| What is a wrapper? | A `JsObject` whose data is a handle to the DOM object (read as the `ReflectorBase` it starts with), the realm it was made in, and its world's number. |
| Who keeps whom alive? | The DOM object keeps its wrappers; each wrapper keeps the DOM object. The cycle is collected when nothing outside reaches either. |
| When is the page wrapper made? | When the object is reflected (`MaybeUnreflectedDom::reflect_in`), as D4 says; so `get_jsobject()` needs no context. Other worlds' wrappers are made by `wrap` on first use. |
| Does a wrapper's realm come out right? | Yes. `AutoRealm::new` on a pointer to a wrapper of the second or third world enters that world's realm (tested). |

## 1. What is offered, beside Servo's `reflector.rs` and `root.rs`

| `js::dom` | Servo | What is different |
| --- | --- | --- |
| `Reflector<T = ()>` | `Reflector<T>` | Holds the wrappers of all worlds, not one object. `#[repr(C)]`, starts with a `ReflectorBase`. |
| `Reflector::get_jsobject()` | `get_jsobject` | A `HandleObject` to the page world's slot. Null until reflected. No context. |
| `proto_id()`, `rootable()`, `new()` | same names | `rootable()` is the page world's slot. |
| `rust_size(&D)` | `rust_size` | **Only the associated memory.** Servo's `size_of::<D>() + size_of::<Box<D>>()` is memory the engine cannot see; here the allocation is in the collector and counted already, so counting `D` again would count it twice. |
| `update_memory_size(&D, n)` | `update_memory_size` | Replaces what the reflector has counted with `n`, through `external_memory::subtract` and `add`. |
| `drop_memory(&D)` | `drop_memory` | Takes back what was counted. The reflector's `Drop` does the same, so a DOM object that forgets the call loses nothing. |
| `init_reflector(obj)` (`unsafe`) | `MutDomObject::init_reflector` | For an object that code made itself. The normal path is `reflect_in`. Takes the type argument `D` that Servo's has (not used here), since issue 6 of milestone 3; `init_reflector_without_associated_memory` is there too. |
| `AssociatedMemory`, `AssociatedMemorySize` | same | None. |
| `rooted_heap_handle(&T, f)` | `rooted_heap_handle` | None. |
| `DomObject` (`unsafe`) | `DomObject` | Adds `derives(proto_id)`, which is Servo's `IDLInterface::derives`. The generator writes it (the ranges of descendants come from it). |
| `HasPrototype`, `PrototypeInitializer` | same | The id is a `u16`; `PrototypeList::ID` does not exist before milestone 3. |
| `MaybeUnreflectedDom::from_box`, `from_rc` | `MaybeUnreflectedDom::from_box`, `from_rc` | **Move the value** into the collector (`Dom::new`). See section 4. |
| `MaybeUnreflectedDom::reflect_in`, `reflect_in_realm` | `Root<MaybeUnreflectedDom>::reflect_with` | Makes the page world's wrapper itself. |
| `reflect_dom_object(cx, Box<T>, global)` | `reflect_dom_object` | The global's handle for the `GlobalScope`. |
| `wrap(&T, cx)`, `wrap_object` | `T::WRAP` (generated) | The wrapper for the world of the current realm; `wrap_object` gives Boa's own object. |
| `unwrap_dom::<T>(&JsObject)` | `root_from_object` (generated) | By prototype id, so a `Node` method can be called on an element's wrapper. |
| `install_world`, `world_number`, `set_world_prototype`, `world_prototype`, `set_world_document`, `world_document` | None (no worlds in Servo) | Section 2. |
| `ContextAccess` | None | One name for `&mut Context`, `JSContext`, `AutoRealm` and `CurrentRealm`, so that a native function of Boa and a script thread call the same function. |
| `live_wrappers()` | None | Like `live_objects()`, for wrappers. |

## 2. Worlds

A world is a realm of Boa's context, with a `WorldData` in the realm's host data:

- its **number**: `PAGE_WORLD` (0) for the page's world, anything else for another;
- its **prototypes**, a table from a prototype id to the object that wrappers of that interface have as prototype in this world (the probe had one, for `Node`);
- its **document**, as any DOM object.

The host data is traced by the realm, so what it holds lives as long as the realm does. `wrap` reads the number, looks in the object's reflector for that world's wrapper, and makes one with the world's prototype for the object's prototype id if there is none. A wrapper is never handed to another world.

**Numbers are the embedder's.** Two realms with one number share wrappers. A window's page realm and the content-script realms of that window each need a number of their own; the page worlds of two windows must not both be 0 if one DOM object can be wrapped in both. How an object that moves from one window to another gets its wrappers is for milestone 4 (adoption); this issue does not decide it.

## 3. The lifetime, and the realm of a wrapper

The DOM object holds its wrappers through `Heap<*mut JSObject>` slots (so it reports each one to Boa's `Trace`, which makes it not a root); a wrapper holds the DOM object through a `Dom`. A property that script puts on a wrapper is therefore still there when it looks the node up again, an object out of the tree stays alive while any world holds a wrapper of it, and the whole group is freed when none does. The tests of probe checks 7 to 10 and 16 show each of these.

The stand-in cannot say which realm an object belongs to (`stand-in-slice-1.md`, row 7); it records the realm where it made or first met the object. `wrap` makes the first box of a wrapper while the current realm is the wrapper's world, so the box says the right realm, and `AutoRealm::new` on a pointer to the wrapper enters it, whichever realm asked for the pointer. The data of the wrapper holds the same realm (`wrapper_realm`) and the test compares the two.

## 4. A pointer to the box is no longer valid

`MaybeUnreflectedDom::from_box` and `from_rc` take the value out of its `Box` or `Rc` and put it into the collector. Servo keeps the box (`Box::leak`) or the `Rc` (`Rc::into_raw`), so a pointer taken to the value before is the pointer to the object after. On Boa the value is at a new address and the old one is freed. A pointer must be taken after the move, with `MaybeUnreflectedDom::as_ptr` or from the root that `reflect_in` returns.

The places in the four scripting crates that take a pointer to a box before it is put into a `Box`-based or `Rc`-based DOM object (search: `from_box`, `from_rc`, `MaybeUnreflectedDom`, `Box::into_raw`, `Box::leak`, `Rc::into_raw`, `Rc::as_ptr`, `Rc::downgrade`, `Rc::get_mut`; read each hit):

| Place | What it does | Valid on Boa? |
| --- | --- | --- |
| `script/dom/window/windowproxy.rs`, two places (`new` and `new_dissimilar_origin`) | Makes a `Box<WindowProxy>`, puts `&raw const (*window_proxy)` into the proxy's reserved slot, then `DomRoot::from_ref(&*Box::into_raw(window_proxy))` | **No.** The pointer is taken before the box is given away, and the box is not a `MaybeUnreflectedDom`. These are rewritten for milestone 4 to `Dom::new` first and the pointer taken from the handle. |
| `script_bindings/codegen/codegen.py`, `Wrap` of an interface (`from_box` or `from_rc`, then `raw.as_ptr()`) and the global's creation (`raw.as_ptr()` handed to `create_global_object`) | The pointer comes from `MaybeUnreflectedDom::as_ptr`, after `from_box` | Yes, because `as_ptr` is the address after the move. |
| `script_bindings/wrap.rs`, `wrap` and `wrap_object` | `raw.as_ptr()` stored in the wrapper's reserved slot | Yes, as above. On Boa the wrapper's data holds a handle instead. |
| `script_bindings/root.rs`, `from_box`, `from_rc` | The counterparts themselves | They are what this issue replaces. |
| `script/dom/closewatcher/internalclosewatcher.rs`, two `ptr::eq(Rc::as_ptr(watcher), self)` | Compares an `Rc` address with `&self` | Yes, after reflecting; the `Rc` of a weak-referenceable object becomes a `Dom` (issue 12), and `Dom::as_ptr` is the address of the object. |
| `script_bindings/weakref.rs`, `Rc::downgrade` and `Rc::as_ptr` | Makes the weak reference of a weak-referenceable object | Replaced by issue 12 (`WeakGc`). |
| `script_bindings/callback.rs`, two `Rc::get_mut` | Callback objects, not DOM objects | Not affected. |
| `script/event_loop/script_thread.rs`, `Rc::as_ptr`, `Rc::downgrade` | The script thread and a shared state, not DOM objects | Not affected. |
| `Box::into_raw` in `script/scripting/module_loading.rs`, `script/runtime/script_runtime.rs`, `script/runtime/job_queue.rs`, `script_bindings/interface.rs`, `script_bindings/principals.rs`; `Rc::into_raw` in `script/scripting/script_module.rs` and `script_execution.rs`; `Box::leak` in `codegen.py` | Data that is handed to the engine as a private value | Not DOM objects. |

The search finds the places that take a pointer in the same function. A DOM object whose constructor stores its own address somewhere (a pointer from a child back to its parent made in `new_inherited`) cannot be found by a search. The first build of `script` on Boa (milestone 4) will find them through crashes and leaks, not through a message: `Dom::from_ref` on a value that is not in the collector writes a count before the value, and the debug check that issue 14's registry of live objects makes possible (listed as a follow-up in `dom-handles.md`, section 3) is not here yet.

## 5. Limits

- **One wrapper per number.** See section 2.
- **A world needs its prototypes before an object is wrapped in it.** `wrap` panics, naming the prototype id, if the table has none. A generated `Wrap` calls `set_world_prototype` for every interface when it defines the interface objects in a realm.
- **`reflect_in` is for the page world.** It refuses another (a panic). An object made in a content script's world gets its page wrapper when the page first asks for it, and an object that is never reflected has a null `get_jsobject()`.
- **`init_reflector` makes no wrapper data.** `unwrap_dom` does not find the DOM object in an object that was set that way.
- **Not in a `Drop`.** As for the handles: a `Drop` of a DOM object must not call `wrap`, which dereferences handles.

## 6. The tests

`cargo test -p preck-js --no-default-features --features boa` runs them. No new command, so no new row in `checks.md`.

| Test (`tests/dom_wrappers.rs`) | What it covers |
| --- | --- |
| `check_01` to `check_10`, `check_16` | The probe's checks of the same numbers, with its scripts, on the real `Reflector`. Check 10 counts the wrappers: four before, two after. |
| `three_worlds_have_three_wrappers_that_share_nothing_but_the_dom` | A third world: identity in each, difference across all three pairs, no shared properties, globals or patches, a DOM change seen in all, and three wrappers freed with the object. |
| `autorealm_on_a_wrapper_made_in_another_world_enters_that_world`, `a_wrapper_asked_for_in_another_realm_still_enters_its_own` | Row 7: `AutoRealm::new` on a wrapper of the second and third world, and of one asked for from another realm. |
| `get_jsobject_is_not_null_after_reflecting_in_the_page_world`, `reflecting_needs_the_page_world_and_happens_once` | D4: null before, not null after, no context in the call. |
| `raising_the_associated_memory_to_20_mib_makes_the_next_allocation_collect`, `the_associated_memory_is_given_back` | The 20 MiB test, with `control::collections()`; and the bytes given back by `drop_memory` and by the `Drop`. |
| `from_box_and_from_rc_move_the_value_into_the_collector` | The pointer to the box is not the pointer to the object; `from_rc` refuses a second owner. |
| the rest | `unwrap_dom` by prototype id, the prototype table, a world without a document. |

Each test runs on a thread of its own, with a runtime and a collector of its own, and ends by checking that no DOM object and no wrapper is left alive.

**Broken on purpose.** The tests were run against six deliberately broken versions of the module, one change each, and every one is caught: a reflector whose `trace_non_roots` does not hand the call on (18 tests fail: the page wrapper is a root and nothing is freed); a lookup that gives the page world's slot for every world (9 fail); an `update_memory_size` that counts nothing (the 20 MiB test and the give-back test fail); a wrapper whose handle to the DOM object is not traced (18 fail); a `Drop` that does not give the counted bytes back (the give-back test fails); and `unwrap_dom` that does not ask the prototype id (2 fail).
