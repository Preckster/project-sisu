<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `[LegacyUnforgeable]` members on Boa, and what they cost

- **Status:** done with issue 16 of [milestone 3](milestone-3.md) (#310)
- **Date:** 16 December 2026
- **Builds on:** [the wrappers](dom-wrappers.md) (#141), [interface objects](interface-objects.md) (#304, issue 10 of milestone 3) and [the check of milestone 2](milestone-2-check.md) (#149), section 10, which is the program that measured the cost

An interface that has `[LegacyUnforgeable]` members gives every object of it those members as properties of the object itself, which script cannot delete, redefine or replace. `Event.isTrusted` is the one that matters: 66 of the 589 files have such a member on an interface that is not cross-origin (`Event` and its 60 descendants, `FontFaceSet`, `WebGPU`, `Document`, `HTMLDocument` and `XMLDocument`), which is step i of the plan. 63 of them are written now.

## 1. What was written

| SpiderMonkey (`codegen.py`) | Boa |
| --- | --- |
| `PropertyArrays.unforgeable_attrs` and `unforgeable_methods`, flags `JSPROP_ENUMERATE \| JSPROP_PERMANENT \| JSPROP_READONLY` | `BindingTables::<D>::UNFORGEABLE_MEMBERS`, one table of `js::dom::interface::Member`: the attributes first, then the operations, as `InitLegacyUnforgeablePropertiesOnHolder` defines them; `Attributes::UNFORGEABLE_ATTRIBUTE` and `UNFORGEABLE_OPERATION` (enumerable, not configurable, not writable) |
| `InitLegacyUnforgeablePropertiesOnHolder` in `CreateInterfaceObjects`, and the holder in a reserved slot of the prototype object | `create_unforgeable_holder`, the last call of `CreateInterfaceObjects`: an ordinary object with no prototype, the members defined on it with the conditions of each member, and the world's table of holders (`js::dom::set_world_unforgeable_holder`, by prototype id) |
| `CopyLegacyUnforgeablePropertiesToInstance` in `Wrap`, with `JS_InitializePropertiesFromCompatibleNativeObject` | `js::dom::wrap` (`wrapper_in`): a new wrapper is given the properties of the holder of its own interface, with the attributes that the holder has. Every wrapper creation goes through it (`wrap`, `wrap_with_proto`, `reflect_dom_object`, a constructor with a `new.target`), so no generated code has to remember to call it |
| the getter function objects of the holder, shared by the objects of the realm | the same: the holder's own getter, setter and method objects are what each wrapper's property holds, so a realm has one set for each interface and a wrapper pays for its property storage only |

The entry points of the members (`get_isTrusted` and the rest) are written by the same classes as the entry points of the other members (`CGBoaGetter`, `CGBoaSetter`, `CGBoaMethod`). A descendant has its own, because the parser repeats the member in it and SpiderMonkey writes them for it too: the getter of a `UIEvent` unwraps its `this` as a `UIEvent`.

**The holder is the one of the object's own interface**, by its prototype id, and not of the prototype that a constructor was given (`class A extends Event {}`). SpiderMonkey takes the canonical prototype's, too.

**What was left, and says so in the files.** The three that wait: `Document` and its two descendants are proxies, which issue 20 has written since ([proxies.md](proxies.md): the target of the proxy is the wrapper that this document describes, so the holder's members are its own properties and the proxy's traps never see them), and the `location` of `Document` needed its forwarding setter (issue 13, written since: [small-members.md](small-members.md)). `Window`, `Location` and `DissimilarOriginWindow` have members that other origins can reach, and carry the marker `6e` with no holder. The 133 notes of the files that said `(issue 16)` are gone: the stub count fell from 788 to 663 (on the head that #309 had made; 1,146 to 1,036 before it).

## 2. The bytes that the properties cost

The program of section 10 of [milestone-2-check.md](milestone-2-check.md) has two modes more. `events` makes `n` events (a model of `Event`: a reflector, two handles, the type, the flags, the time stamp and the phase), each reflected with its page wrapper, in a world whose interface has no unforgeable member. `events-unforgeable` is the same in a world whose interface has `[LegacyUnforgeable] readonly attribute boolean isTrusted`, with the holder that `create_unforgeable_holder` makes, and the program asserts that the wrapper has the property in that mode and has not in the other. The difference is what the property costs.

```sh
# In the build container, as the team's notes describe, from the root of a checkout:
cargo run --release -p preck-js --no-default-features --features boa,dom-live-count --example dom_nodes -- \
    --modes eager,events,events-unforgeable --sizes 100000 --runs 5 --raw
```

Five processes for each row, in the team's build container with the lock held (the same machine and settings as section 1 of the check), `eager` as the control that is in the check of milestone 2:

| 100,000 | pause, ms | bytes for each, resident | bytes for each, `malloc` | bytes for each, collector | allocations for each | build, ms |
| --- | --- | --- | --- | --- | --- | --- |
| `eager`, a wrapped node, before this change | 18.77 [17.63 to 21.35] | 525.2 [525.0 to 525.9] | 538.1 | 424 | 3.00 | 74 |
| `events`, before | 5.23 [5.09 to 5.85] | 440.3 [440.1 to 440.6] | 449.8 | 368 | 3.00 | 40 |
| `events-unforgeable`, before | 8.82 [8.55 to 9.41] | 761.2 [760.8 to 761.6] | 769.8 | 368 | 3.00 | 82 |
| `eager`, a wrapped node, after (on the head as it was merged: 394.2 B, 2 allocations, see below) | 11.04 [9.86 to 12.48] | 380.8 [380.6 to 381.6] | 382.2 | 328 | 2.00 | 49 |
| `events`, after | 3.89 [3.58 to 4.77] | 320.1 [319.9 to 320.4] | 334.6 | 272 | 2.00 | 35 |
| `events-unforgeable`, after | 4.54 [4.40 to 5.76] | 369.0 [368.6 to 370.4] | 382.6 | 272 | 2.00 | 60 |

**What the property costs, after: 48.9 bytes for each event** (resident; 48.0 by `malloc`; none of it in the collector's own allocations), against the **525.6 bytes of a wrapped node** (section 11 of the check, 525.2 here with the old wrapper). A collection that frees nothing takes 0.65 ms longer at 100,000 events (3.89 to 4.54 ms), and making the wrapper takes about 0.25 microseconds longer (the build of 100,000 events takes 25 ms longer).

**What it cost before: 320.9 bytes for each event.** The first measurement, with the wrapper made as `JsObject::from_proto_and_data` makes it, gave this: almost two thirds of the 525 bytes of a wrapped node. Boa makes each such object with a shape of its own (`PropertyMap::from_prototype_unique_shape`), and the first property that is defined on it gives that shape a table of keys, about 320 bytes that nothing shares. The wrapper is now made with `ObjectInitializer::with_native_data_and_proto`, which uses the shared shape of an ordinary object with that prototype (`from_prototype_with_shared_shape`): the table of keys is the shape's and every wrapper that has the same properties in the same order shares it, and what a wrapper holds is the slots of its properties. Nothing in Boa changed: the function is public.

**The same change makes every wrapper smaller.** The wrapper of a node does not need a shape of its own either: `eager` falls from 525.2 to 380.8 bytes for each node (−144, −27.5%), from 3 allocations to 2, and the pause of one collection of 100,000 nodes from 18.77 to 11.04 ms (−41%). So the 525.6 bytes of section 11 of the check of milestone 2 are 381 now (394.2 on the merged head, which also holds what #309 and the later steps added to a wrapper; the reviewer's three runs of the program gave 394.2 B for `eager`, 320.8 for `events` and 369.0 for `events-unforgeable`, so the property costs 48.2 B, and the 48.9 above is this run's), and the cost of D4 (a wrapper on every node) against none, +305 bytes in that section, is about +160. A property that script puts on a wrapper (the `expando` that `eager` puts on one node in ten, an `isTrusted` on every event) now costs its slots, and shares the keys with every other wrapper that has the same ones.

Every run of every mode ended with no DOM object and no wrapper alive and a clean shutdown of the thread (`teardown_clean=true`, `live_after=0`, `wrappers_after=0`, `allocations_left=0`).

## 3. How it is tested

`components/script_bindings/tests/generator_tests/unforgeable.rs`, in the test build of issue 7, with `Event`, `UIEvent` (which derives from it) and `TestUnforgeable` (an attribute that is read only, one that is not, an operation, a member behind a preference, and a member that is not unforgeable, `codegen/tests/webidls/`). The glue is written by hand in the text that the generator writes, as in the tests of the other steps, and what runs is the library's: the holder, `wrap`, `create_unforgeable_holder`.

- `Object.getOwnPropertyDescriptor(e, "isTrusted")` is an accessor, enumerable, **not configurable**, with a getter named `get isTrusted` and no setter; it is the wrapper's own, and the interface's other member stays on the prototype object.
- `delete` is refused in strict code with a `TypeError` and answers `false` in sloppy code; `Object.defineProperty` throws for another getter, a value, `configurable`, `enumerable` and a setter, and is no change for the same getter and attributes; assignment is ignored, or a `TypeError` in strict code; a property of the same name on the prototype object does not shadow it; what script adds to one wrapper is not on another.
- **A descendant's wrapper has it too**, with the getter of the descendant, which refuses an `Event` as `this`; a `class Sub extends Event {}` object has it and has `Sub.prototype`.
- The wrappers of an interface have **the same getter object**, and two interfaces and two worlds have holders of their own; an interface without members has no holder.
- The attributes come first and then the operations; an attribute that is not read only has its setter; an operation is not writable and not configurable; a member behind a preference is in the holders of the realms made while it is on.
- The properties and the holder are there after a collection, and for a wrapper made after it.
- All of them run under `gc-stress` with no object alive at the end.

**Checked by breaking it.** With the call that copies the holder's properties to a new wrapper taken out of `wrapper_in`, 9 of the 9 tests fail. With `UNFORGEABLE_ATTRIBUTE` made configurable, 7 of 9 fail. With the generator writing `Attributes::ATTRIBUTE` for the unforgeable table, 2 of the 7 tests of `UnforgeableTests` in `test_boa.py` fail.

## 4. The global, since issue 18 of milestone 4

`unforgeable_issue` no longer makes the `[LegacyUnforgeable]` members of a **global** wait for 6e: a window's own `Wrap` defines them on the global (`define_global_properties`), with no holder to copy from, so `Window`'s `document` is written; the `[CrossOriginReadable]` ones (`window`, `location`, `top`) still wait through `attribute_issue`. The first real `Window` of a test found it ([`milestone-4-glue.md`](milestone-4-glue.md), section 3).
