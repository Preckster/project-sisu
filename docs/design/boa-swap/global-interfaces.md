<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Boa: global interfaces and namespaces

- **Issue:** [#316](https://github.com/Preckster/project-sisu/issues/316), issue 22 of [milestone 3](milestone-3.md)
- **Where:** `components/script_bindings/codegen/boa.py` (`CGBoaWrapGlobal`, `has_entry_points`), `components/script_bindings/boa/{interface,utils}.rs`, `preck/js/src/boa/{jobs.rs,dom/wrap.rs}`, the test build `tests/generator_tests/globals.rs`

Step g of the plan: the 8 interfaces with `[Global]` and the 6 namespaces of the real set (10 declarations of them, with the test set's). A global is the one DOM object whose wrapper is not made from a prototype but is the object of a new realm; a namespace is an ordinary object with static members.

## The global

| Job | SpiderMonkey | Boa |
|---|---|---|
| the generated `Wrap` | `create_global_object` makes a `JSClass` global with reserved slots, then enters its realm | `create_global_object` (`boa/interface.rs`) makes a realm, whose global object **is the wrapper** of the DOM object, and enters it |
| the global object | the instance of the class `JSCLASS_DOM_GLOBAL` | an ordinary object that carries the `WrapperData` of any wrapper, made by the host hook `create_global_object` (`jobs.rs`): `MaybeUnreflectedDom::reflect_as_global` puts the DOM object in `Hooks.pending_global` for the one call that `Context::create_realm` makes, because that call takes no argument |
| what makes the realm a world | `JS_SetReservedSlot` and the class's `global` bits | `install_world(cx, number)` and `set_world_exposure(cx, exposure)`; the number is the next on the thread (the first is `PAGE_WORLD`, and a number is never given twice, so a DOM object wrapped in two globals has two wrappers) |
| the interface objects | the lazy hooks `resolve_global`, `may_resolve_global` and `enumerate_global`, filled on first use | none: `define_all_exposed_interfaces::<D>` defines every interface the global exposes when `Wrap` runs (D7 in [`interface-objects.md`](interface-objects.md)) |
| the prototype | `JS_SetPrototype`, then `JS_SetImmutablePrototype` | `set_global_prototype`; **not immutable**: an immutable prototype needs the `WindowProxy` that SpiderMonkey has, which is 6e's |
| the separate `this` | `WindowProxy`: `this` of the global's code is the proxy, not the global object | none: the `Hooks` implement `create_global_object` only, so Boa's default `create_global_this` gives `this` = the global object. That holds until `WindowProxy` (6e), which will implement `create_global_this` as well and is what also makes the prototype immutable |
| the global's members | defined on the global object, not on the prototype object (WebIDL: members of a global interface) | `define_global_properties(cx, global, MEMBERS, CONSTANTS, UNFORGEABLE_MEMBERS)`: the members, then the constants, then the `[LegacyUnforgeable]` members (not configurable), as properties of the global object. No holder is made for a global |
| `trace_global` | traces the reserved slots | none: Boa's collector traces the object and its `WrapperData`; the tables are the world's (`world.rs`) |
| `this` of a plain call | the global of the function's realm | `this_or_global` in `boa/utils.rs`: null or undefined is the global of the realm that is running, in the entry point of every member (`unwrap_this`, `unwrap_this_leniently`) |

### What replaced each lazy hook

| Hook | Replaced by |
|---|---|
| `resolve_global` | `define_all_exposed_interfaces` (eager), run by `Wrap` |
| `enumerate_global` | the same: the interface objects are own properties, so `Object.getOwnPropertyNames` finds them |
| `may_resolve_global` | nothing is needed: no property is resolved lazily |
| `trace_global` | the engine's tracing of the global object |

### What stays a stub (D11, marked `6e`)

`Window`'s named properties (`WindowProxy` is the object that has them), the `WindowProxy` type itself and the cross-origin `Location` and `DissimilarOriginWindow`. The marker of each says `6e`; `docs/design/boa-swap/milestone-3.md` section 6 counts them.

### Known limits for milestone 4

The world number of a global comes from `next_global_world`, a counter of its own on each thread, apart from `install_world`'s. Two things follow, and `script` has to settle them in milestone 4:

- In the tests, the realm that `with_page` makes and the first global that `Wrap` makes are both world 0 (`PAGE_WORLD`).
- In `script`, a second `Window` on the same script thread (a same-origin iframe, or the next document after a navigation) is world 1, 2 and so on. The wrappers of its DOM objects then sit in the world's side table, and `Reflector::get_jsobject`, which reads the page slot, is null for them. Same-origin frames would therefore not share wrappers. In [`boa-swap.md`](boa-swap.md) §4.7 a world is an *isolated* world of one page, which is not what a frame of the same origin is; the design question is raised separately and belongs in the list of milestone 4 (#317).

No code changes for it here; nothing tests the numbering of a second global yet.

## Exposure

`[Exposed=...]` of an interface is checked against the world's exposure, the `Globals` bits that `Wrap` passes to `create_global_object`. A worker's or worklet's global exposes the interfaces that say `Exposed=*` or name it, and nothing else; a global that is a `Window` has no `DedicatedWorkerGlobalScope` and a worker has no `Window`. The test build has a window and a second global, `TestWorkerGlobalScope` (`Global=(Worker,TestWorker)`), for it.

## Namespaces

A namespace is `create_namespace_interface_objects` with a `NamespaceInit { members, constants, constructor_name, name }`: an ordinary object whose prototype is `Object.prototype`, with the members as writable, enumerable and configurable properties, and `Symbol.toStringTag` the name. It is a non-enumerable property of every global that exposes it. The entry point of a member reads the DOM object of the current realm's global (`D::GlobalScope::from_current_realm`), so a member that is called detached still finds the global of its own realm.

## Checked by

`generator_tests/globals.rs` (hand copies of the generated text, run on Boa and under `gc-stress`; the page there is a global that `Wrap` made), `test_boa.py` (`GlobalTests`, and the goldens of the small set), and the stub count (`docs/design/boa-swap/measure/stub_count.py`).
