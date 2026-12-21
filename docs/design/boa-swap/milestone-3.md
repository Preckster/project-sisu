<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 3: the generator writes Boa glue, broken into issues

- **Status:** proposed; it becomes the breakdown when its pull request is merged
- **Date:** 12 December 2026
- **Issue:** [#292](https://github.com/Preckster/project-sisu/issues/292)
- **Builds on:** [the plan](../boa-swap.md), sections 4.2, 4.6, 4.9 and 5 (milestones 3 and 4); [decision record 0003](../../decisions/0003-boa-and-wasmtime.md), section 2; [milestone 2 broken into issues](milestone-2.md) (#112) and [its check](milestone-2-check.md) (#149); [the stand-in](stand-in-slice-1.md) (#39); [the wrappers](dom-wrappers.md) (#141), [the macros](dom-structs.md) (#142) and [the trial's checks](trial-checks.md) (#148)

The plan gives milestone 3 one paragraph of work (steps a to h of its table in 4.2) and one of check. This document turns them into 23 issues, each one pull request, in the order they can be done. It also records what milestone 2 taught that bears on the generator (section 1), the decisions made to get from the plan to issues (section 2), the places where the plan's section 4.2 does not hold as written, with evidence (section 3), and a first measurement that sizes the work and fixes the order (section 4).

**What was looked at.** `dev` at `06876d9a` (the merge of #150); the generator in `components/script_bindings/codegen/` (`codegen.py` 10,422 lines, `configuration.py` 742, `run.py` 244, `Bindings.conf` 2,310); the 589 files in `components/script_bindings/webidls/`; the 48 Rust files of `script_bindings`; `preck/js/src/boa/` (the stand-in and `js::dom`); the fork of Boa `Preckster/boa` at `5174feed`. Source paths without a link are in this repository. Everything counted was counted by a script that is in [`measure/`](measure/), and section 9 gives its command and result. Two kinds of statement were not counted by a script: the sizes of the issues (section 6, a judgement) and three facts read from the code (section 9).

## In brief

| Question | Answer |
| --- | --- |
| What is the milestone, in issues? | Twenty-three, in section 6: a switch for the engine in the generator and its tests (1, 2), the bridge from a native function to `JSContext` (3), the Boa back end with everything that is not glue and stubs for the rest (4), the crate building on Boa (5, 6), a test build that runs generated glue (7), generated identity (8), the steps a to i of the plan as 14 issues (9 to 22), and the check (23). |
| Which come first? | 1 and 3 can start today, side by side. 2 follows 1, 4 follows 2, 5 follows 4. The first generated glue that runs is issue 9, which needs 3, 6, 7 and 8. |
| Does Boa have to change? | **No.** Not to start, and not to finish steps a to i except the cross-origin half of step i, which waits for milestone 6e as the plan says. Two topics of the fork may become needed, each with a test that decides it (section 5): `host-objects` (issue 20) and `function-realm` (issue 17). |
| Does the plan hold? | In outline, yes. Nine places do not hold as written (section 3). The two that cost most: the check `cargo check -p servo-script-bindings --features boa` needs 23 of the crate's 48 files to change or to be left out, not only the generator (item 1); and the generated code cannot be run in "a bare Boa context" because it is compiled inside `script_bindings` (item 3). |
| How big is it? | The 589 files need, in the order that unlocks most files per step: step a for 206 of the 570 files that generate anything (36%), b for 105 more (55%), i for 61 (65%), c for 56 (75%), d for 46 (83%), e for 33 (89%), f for 32 (95%), h for 16 (97%), g for 12 (99.5%), and the cross-origin half of i for the last 3. Of the 595 names that the scripting crates and the generator's templates take from `js`, **522 are not on Boa** (88%); of the 112 names that generated code takes, 80 are missing, and 37 of those are SpiderMonkey's own tables and hooks that no Boa glue needs. SpiderMonkey's output is 837,204 lines; 27.6% of it is JIT information with no counterpart on Boa, and one file, `CSSStyleProperties`, is 15.9% of the per-file bindings. |
| Was a first slice landed? | No code of the generator. The three measuring scripts land with the document, and so do two stale lines about finalizers that #290 left. Section 8 says which issue is first and why nothing else was landed. |

## 1. What milestone 2 taught that the generator uses

| Finding | Where | What it means for the generator | Issue |
| --- | --- | --- | --- |
| A DOM object is a Rust struct in Boa's collector; a derived struct starts with its parent, `#[repr(C)]`, aligned to at most 16. `Dom<T>` and `DomRoot<T>` are one `Gc<T>` of 8 bytes. The macros `#[dom_struct]` and `#[derive(JSTraceable)]` write Boa's `Trace`. | [dom-handles.md](dom-handles.md), [dom-structs.md](dom-structs.md) | The `…Methods` traits, which mention the engine through a few types only (`JSContext`, `NoGC`, `CurrentRealm`, `HandleObject`, `DomRoot`, `Fallible`, all of which are on Boa), can be generated as they are. Nothing in glue has to root: a local `DomRoot` is a handle. The generator's own compile-time asserts (`CGAssertInheritance`, 5,890 lines of output) stay. | 4, 8 |
| `js::dom` has `unsafe` traits of its own, `DomStruct` and `Inherits<P>`, and `DomObject::derives`, `HasPrototype` and `PrototypeInitializer`. The binding generator is to write `Inherits` for every pair of an interface and one of its ancestors, as it writes `DerivedFrom` now; the ids are `u16`, and `PrototypeList::ID` is not there before this milestone. | [dom-wrappers.md](dom-wrappers.md), section 1; [dom-structs.md](dom-structs.md) | A distinct piece of generated code that nothing else needs: the prototype ids, the ranges of descendants, `Inherits`, `derives`. Wrong output here is a wrong downcast, which reads past the end of an object. | 8 |
| `wrap(&T, cx)` makes the wrapper for the world of the current realm with the prototype that the world has for the object's prototype id, and panics if the world has none. "A generated `Wrap` calls `set_world_prototype` for every interface when it defines the interface objects in a realm." | [dom-wrappers.md](dom-wrappers.md), section 5 | Creating an interface object and registering its prototype are one step of the generator, in every realm that will hold a wrapper. | 10 |
| The page world's wrapper is made when the object is reflected (D4), at about 1.4 microseconds and 300 bytes. A pointer to a box is not valid after `from_box`; `MaybeUnreflectedDom::as_ptr` is the address after the move. | [milestone-2-check.md](milestone-2-check.md), sections 4 and 11; [dom-wrappers.md](dom-wrappers.md), section 4 | The generated `Wrap` (595 objects, 9,520 lines of output) and `CGDomObjectWrap` already take the pointer after `from_box`, so the places that take a pointer before are in `script` and are milestone 4's list. Wrapper creation is paid once for each node, not for each call, so the cost of glue is not a cost for each node. | 9 |
| A native function of Boa gets `&mut Context` and has no `JSContext`; `ContextAccess` is the one name for the two; `js::interop::object_to_pointer_in` is the step that a native function takes to a `*mut JSObject`. The stand-in's `JSContext` points at a struct that owns the `Context` and the pending exception. | [trial-checks.md](trial-checks.md); `preck/js/src/boa/context.rs`; [stand-in-slice-1.md](stand-in-slice-1.md), row 21 | Every method of every `…Methods` trait takes `&mut JSContext`, `&NoGC` or `&mut CurrentRealm`. The generated entry point has only `&mut Context`. There is no way from one to the other today; section 3, item 1 and issue 3. | 3 |
| The trial wrote by hand what the generator is to write: native functions of the shape `fn(&JsValue, &[JsValue], &mut Context) -> JsResult<JsValue>`, a prototype built with `ObjectInitializer` and `FunctionObjectBuilder` for each world, getters, a `JsProxyBuilder` around a wrapper with traps that read the DOM object through its handle. | `preck/dom-trial/src/page.rs` (700 lines), [trial-checks.md](trial-checks.md) | The shape of the Boa output exists and runs under the collection tests and under `gc-stress`; it is the model for issue 9, and its tests are the model for the tests of the generated code. | 9, 20 |
| The trial's `Reflector` is its own, because `#[dom_struct]` writes `init_reflector::<Actual>(obj)` with a type argument and `js::dom::Reflector::init_reflector` has none. "Milestone 3's `script_bindings/reflector.rs` will have the same gap to close." | [trial-checks.md](trial-checks.md), "What the crate needed" | Part of the thin versions of the memory files; without it nothing generated compiles on Boa. | 6 |
| The stand-in has conversions for booleans, numbers, strings, `Option` and `JSVal` only: none for sequences, records, objects, `Finite`, `Rc`, `Box` or typed arrays; no functions, native calls, property descriptors, ids or `JSString` functions. | [stand-in-slice-1.md](stand-in-slice-1.md), rows 15 and 16 | These are most of what dictionaries, unions and the library need; section 4.3 counts them. | 14, 15, 19 |
| `AutoRealm::new` on an object that script made enters the current realm, not the object's: Boa keeps `get_function_realm` `pub(crate)`. A new topic of the fork "would be the better answer". | [stand-in-slice-1.md](stand-in-slice-1.md), row 7; #290's review | Servo enters the realm of a callback before calling it (`call_setup`, `callback.rs`). Whether the wrong realm shows is a test, in issue 17, and decides whether the topic `function-realm` is opened. | 17 |
| A class's finalizer is given the dying object's address; the first argument is null. A mutation that gave null again failed no test. | [stand-in-slice-1.md](stand-in-slice-1.md), row 10; the review of #290 | **The Boa glue does not use it** (decision D9), so no test is added here: a DOM object is a `Gc` value that the collector drops, and `CGClassFinalizeHook` and `CGClassTraceHook` (11,481 lines of output) have no Boa counterpart. A later use of `JSClassOps.finalize` adds the test with it. | none |
| Every test of `js::dom` ends in the thread's orderly shutdown with no live DOM object, and runs again under `gc-stress`. The collection pause of a tree is 254 ms at a million wrapped nodes. | [teardown.md](teardown.md), [gc-stress.md](gc-stress.md), [milestone-2-check.md](milestone-2-check.md) | The tests of generated glue use the same helper (`js::dom::testing::on_a_thread_of_its_own`) and run under the stress mode. A glue test that leaks is a failed test. | 7 to 22 |
| `crown`'s rule against unrooted values is not run on Boa (D5); a forgotten trace is a leak that the teardown count names (D5, issue 14 of milestone 2). | [milestone-2.md](milestone-2.md), D5 | Generated code under Boa has no `rooted!` of its own to get wrong; it has `Dom` fields that the macros trace. | 4 |

## 2. Decisions made here

The plan leaves these open or does not see them. They are written down once, so that no issue decides them again.

**D1. One generator and two back ends, chosen by an argument; SpiderMonkey's output stays byte for byte as it is.** `run.py` gets `--engine spidermonkey|boa` (default `spidermonkey`), and the lists that `CGDescriptor` builds today (`codegen.py`, lines 8007 to 8203) and the other places where the output depends on the engine (section 4.2) go through a `Backend` object that has SpiderMonkey's behaviour for the default. The proof is a digest of the whole output directory before and after (the command is in issue 1), and the check that the default build is unchanged. The alternative, a copy of `codegen.py` for Boa, loses the half that must come out the same (the plan, 4.2).

**D2. The Boa back end is in new files, and `codegen.py` gets only the hook points.** `codegen.py` is Servo's file, and the monthly merge (the plan, R8) touches it. No class is moved or renamed; the lines changed in it are counted in issue 1's pull request, with a proposed budget of 150. The Boa classes are in `codegen/boa.py` and beside it.

**D3. What is shared is shared as text, and what cannot compile yet is a counted stub.** The enums, dictionaries, unions and callbacks as Rust types, and the `…Methods` traits, are written by the classes that write them today. Where the shared text names something that is not on Boa (section 4.3), the Boa back end writes a stub in its place, `js::boa_stub!("what", "issue N")`, which compiles and panics if run, and `measure/stub_count.py` counts. The count only falls: it is the plan's "stub count" (4.9), started a milestone early for this crate. This is what lets `cargo check -p servo-script-bindings` pass from issue 5 on, and every step then remove stubs instead of adding a crate that does not build.

**D4. The stand-in does not grow SpiderMonkey's glue interface.** Of the 80 names that generated code takes and Boa lacks, 37 are the tables and hooks that table-driven glue is made of (`JSJitInfo`, `JSPropertySpec`, `JSFunctionSpec`, proxy traps, reserved slots, class flags). Boa has no counterpart and the Boa glue has no use for them. The library files that are about them (`interface.rs`, the `generic_*` functions of `utils.rs`, `proxyhandler.rs`, `observablearray.rs`, `constructor.rs`, `namespace.rs`, `finalize.rs`, `principals.rs`) get Boa versions in `components/script_bindings/boa/`, chosen by the feature and written against Boa through `preck-js`. The stand-in grows by the vocabulary that engine-neutral code shares, step by step, each name tested where it exists on both engines. The Boa files call the engine through safe functions in `preck-js` (`js::dom`), not through `js::rust::wrappers2` or `js::glue`, so that the census of direct engine calls (`etc/ci/check_engine_calls.py`) does not grow; the check counts them like any other file.

**D5. An entry point on Boa is one `fn` for each member, with the conversions that SpiderMonkey's entry point has.** A generated entry point is a `NativeFunctionPointer`, `fn(&JsValue, &[JsValue], &mut Context) -> JsResult<JsValue>` (Boa has no way for such a pointer to carry data; a closure with captures is possible, and not needed for members). It unwraps `this` by prototype id with `js::dom::unwrap_dom_value`, makes the `JSContext` (issue 3), converts each argument with `FromJSValConvertible` into a local slot, calls the `…Methods` method and converts the result with `ToJSValConvertible`. The conversion text is the one that SpiderMonkey's entry point has now (`CGArgumentConverter`, `getJSToNativeConversionInfo`, 700 lines of templates that name `FromJSValConvertible::from_jsval(cx, HandleValue::from_raw(args.get(0)), …)`), so that it is shared and the Boa shell is small. A member table for each interface (name, length, function pointer, attributes of the property, condition) replaces `JSFunctionSpec` and `JSPropertySpec`, and a builder in `preck-js` (`js::dom::interface`, which knows nothing of `Globals` or preferences) makes the prototype and interface objects of a realm from it.

**D6. Indexed and named properties (step f) go through `JsProxyBuilder` first; the topic `host-objects` stays at milestone 6e unless issue 20 says otherwise.** Section 3, item 6.

**D7. Interface objects are defined eagerly in each realm that needs them.** SpiderMonkey defines them lazily through a resolve hook on the global (`InterfaceObjectMap`, `resolve_global`). Boa has no such hook on a global without `host-objects`. Issue 10 measured the time and bytes of defining every interface of one realm (5.8 ms and 5.0 MB for the page's realm of the 589 files, against the threshold of 20 ms; [`interface-objects.md`](interface-objects.md)), and the decision stands.

**D8. Generated glue is tested in two ways.** (a) At the level of text, in the generator's own tests: one small WebIDL file for each construct, with the output of each back end as a golden file, and a comparison of the engine-independent half (issue 2). (b) By running it: a test build of `script_bindings` itself with the same small files and a test `DomTypes` (issue 7), because the generated code is compiled inside that crate (section 3, item 3).

**D9. The Boa glue does not use `JSClassOps.finalize`, `trace` or `JSClass`.** A DOM object is a `Gc` value that the collector traces through `Trace` and drops itself. The reviewer's note from #150, that nothing tests that a class's finalizer gets the dying object's address, therefore does not apply to the generator, and no test is added here. The two stale lines that #290 left (the doc of `JS_NewObject`, the first row of the finding table of `milestone-2.md`) are corrected in this pull request, with the same words in the doc of `JSClassOps::finalize`, which said the same.

**D10. The plan's step i is two issues.** Members that are `[LegacyUnforgeable]` on ordinary interfaces (issue 16) and the members that other origins may reach (`Window`, `Location`, `DissimilarOriginWindow`), which wait for milestone 6e as the plan says. Section 3, item 5.

**D11. Window's named properties and every `WindowProxy` wait for 6e.** A global with named properties is a host object; the three stubs that remain at the end of this milestone carry the marker `6e`, and `Window`'s named properties carry it too.

## 3. Where the plan does not hold as written

Each item says what the plan says, what was found, the evidence, and what changes.

**1. The check needs the library, not only the generator (plan, milestone 3, Check; 4.2).** The work is "steps a to h of 4.2", all of them in the generator. The check is `cargo check -p servo-script-bindings --features boa`, which compiles the 48 files of the crate as well as the generated bindings. [`measure/names_on_boa.py`](measure/names_on_boa.py) asked the compiler which of the names that the crate takes from `js` exist on Boa. **333 names, 266 missing. 23 of the 48 files name something that is not there, 12 of them more than five** (`import.rs` 80 of 112, `proxyhandler.rs` 60 of 75, `interface.rs` 44 of 62, `utils.rs` 42 of 60, `observablearray.rs` 42 of 54, `buffer_source.rs` 39 of 50, `conversions.rs` 21 of 34, `js.rs` 16 of 27, `wrap.rs` 11 of 18, `record.rs` 8 of 17, `constructor.rs` 7 of 15, `init.rs` 7 of 13). 19 files name only what exists, and 6 name nothing from `js`. The nine memory files that milestone 2's D1 promised thin versions of are among the 19 and the 23: they resolve their names and still have to be pointed at `js::dom`. *What changes:* the library is a second half of the milestone. Issues 3, 5 and 6 are the part that the plan does not name, and every step owns the Boa version of the library files that its constructs use (section 6).

**2. "The engine-independent half comes out the same for both engines" is true of the text and not yet of what compiles (plan, 4.2).** The `…Methods` traits mention the engine through a few types only (`JSContext`, `NoGC`, `CurrentRealm`, `HandleObject`, `DomRoot`), and the plan is right about them. But the half that the plan lists as the same, the dictionaries, enums and unions as Rust types, carries the conversions between those types and JavaScript, written in SpiderMonkey's names (`CGDictionary` writes the struct and the `FromJSValConvertible` and `ToJSValConvertible` impls in one class, 47,827 lines of output; `CGEnum`, 11,796; unions, 9,204 lines in `GenericUnionTypes.rs`). The same text compiles on Boa only when the names it uses exist, and **80 of the 112 names of `import.rs`, the vocabulary of the generated code, do not; 3 of the 12 names in `codegen.py`'s own templates do not.** The text is identical (D3); what differs is how much of it is a stub, and the count of stubs is the measure of progress.

**3. The generated code is not self-contained, so "a bare Boa context" is not available (plan, 4.2, "Testing it without a browser").** The plan wants a set of small WebIDL files, "generated and run in a bare Boa context with assertions written in JavaScript", with hand-written Rust implementations. The generated bindings of an interface are generic over `D: DomTypes` and compiled inside `script_bindings` (`lib.rs` includes `Bindings/mod.rs`), and `DomTypes` has one associated type for every interface in the set (615 today, `DomTypes.rs`, 1,238 lines), each bound by `Castable`, `DerivedFrom`, `MutDomObject`, `DomGlobalGeneric` and more, besides `DomHelpers`. The crate's own code names 13 of them (`D::GlobalScope` 39 times, `Promise`, `WindowProxy`, `Window`, `NodeList`, `Location`, `HTMLOptionsCollection`, `HTMLFormControlsCollection`, `HTMLCollection`, `FileList`, `EventTarget`, `Element`, `DOMTokenList`) and three generated modules (`WindowBinding`, `EventModifierInitBinding`, `IterableIteratorBinding`). So a test of generated glue needs `script_bindings` built with a different set of WebIDL files and a `DomTypes` of its own, which `run.py` and `build.rs` cannot do today (the directory, the configuration file and the output path are fixed). *What changes:* issue 2 makes them arguments and tests the text; issue 7 builds the crate with the small set and the 13 interfaces, with a test `DomTypes`, and runs generated code in it. The same test build can be made with SpiderMonkey's back end, so that the two are compared as the plan wants, but the plan's phrase "generated and run in a bare Boa context" is a build of the crate.

**4. The command of the check is not the command that works (plan, milestone 3, Check).** `cargo check -p servo-script-bindings --features boa` with the crate's default features is `spidermonkey` and `boa` together, and `preck-js` then offers SpiderMonkey and not Boa ("`spidermonkey` wins", [stand-in-slice-1.md](stand-in-slice-1.md), row 17). The check is `--no-default-features --features boa`, and the crate gets the two features first (issue 5). The other three scripting crates and `servo` keep the default.

**5. Step i is two things, and only one of them waits for milestone 6e (plan, 4.2, step i).** The plan puts `[LegacyUnforgeable]` (10 written, 73 members once the parser has repeated them) with "members other origins may reach (3 interfaces)", "with milestone 6e". The files say where the first is written: `Event.isTrusted` and `Document.location` on ordinary interfaces, and `window`, `document`, `location` and `top` of `Window` and `DissimilarOriginWindow` and `Location` itself. [`measure/generator_features.py`](measure/generator_features.py) finds 69 descriptors with such a member (the parser repeats `isTrusted` on every descendant of `Event`), **66 of them not cross-origin**. Of those 66, 61 are `Event` and its descendants and 5 are `Document`, `HTMLDocument`, `XMLDocument`, `FontFaceSet` and `WebGPU`; by the highest other step a file needs, 7 need only a, 54 need b, 3 need f and 2 need h. None needs 6e. Only `DissimilarOriginWindow`, `Location` and `Window` need internal methods. *What changes:* two issues (D10): 16 for the 66, and the 3 stay stubs marked `6e`.

**6. Step f needs a topic of the fork that the record schedules for 6e (plan, 4.6 and 4.2, step f).** The plan says "the 32 interfaces get internal methods written by the generator (step f)", and the record's table gives `host-objects` as first needed by milestone 6e, "Asked for in an issue that a maintainer closed as AI-generated … A pull request is open and waits for review". Step f comes in this milestone. 37 descriptors are proxies today: 31 declare an indexed or named operation (`NodeList`, `HTMLCollection`, `DOMTokenList`, `FileList`, `Storage`, `Document`, and the like) and 6 inherit one or are cross-origin (`CSSStyleProperties`, `CSSFontFaceDescriptors`, `CSSPositionTryDescriptors`, `RadioNodeList`, `XMLDocument` and `Location`). `Window` has named properties and is a global, not a proxy (D11). Boa offers `JsProxyBuilder` with traps in Rust (`core/engine/src/object/builtins/jsproxy.rs`), one `NativeFunctionPointer` for each trap, and the trial wrote one around a wrapper (`proxies`). It works for these interfaces because the properties that WebIDL gives them are configurable, so the proxy's invariants should not forbid what the traps report (issue 20 tests that); the plan's argument against proxies (4.6) is about `WindowProxy`'s willful violations, which are 6e's. It costs a trap call for every read of an index, which the plan names as the cost. *What changes:* D6. Issue 20 builds step f on `JsProxyBuilder`, measures the cost of a read, and says whether `host-objects` should move up; the proxy's target is the wrapper, so `wrap` must give the proxy and `unwrap_dom` see through it, which issue 20 owns.

**7. Constructors need the prototype of `new.target` (plan, 4.2, step a "constructors"; milestone 2, D4).** 241 interfaces have a constructor (235 of the files), and `reflect_dom_object_with_proto` is how SpiderMonkey's glue makes the object with the prototype of the class that script is extending (`class X extends HTMLElement`). `js::dom::wrap` takes the prototype from the world's table by id and has no such argument. For a native function made as a constructor, Boa passes `new.target` as `this` when it is called with `new` (`native_function_construct`) and `undefined` when called without (`native_function_call`, which passes `undefined` if the function is a constructor), and makes an ordinary object if the function returns a value that is not an object. *What changes:* issue 11 adds `wrap_with_proto` to `js::dom` and tests a subclass written in script; the `[HTMLConstructor]` of 69 interfaces is the same code path and is part of it.

**8. Interface objects cannot be lazy (plan, 4.2 says nothing; the output has `InterfaceObjectMap`).** SpiderMonkey's `Window` defines no interface object until script asks: a resolve hook on the global (`resolve_global`, `may_resolve_global`, `enumerate_global`) looks the name up in a perfect hash of 595 entries (`InterfaceObjectMapData.json`). Boa has no resolve hook on a global. The only way without `host-objects` is to define all of them when the realm is made (D7). That is up to 595 prototype objects and as many interface objects, with their functions, for every global, every worker and every second world. It is not measured here, and it is the largest cost of the generator's output at run time that nobody has a figure for; issue 10 gives one.

**9. The output will not be "far smaller" by much, and one file is a sixth of it (plan, 4.2: "the output should be far smaller than 840,000 lines").** The classes of the generator that have no Boa counterpart are `CGMemberJITInfo` (6,021 objects, 228,961 lines, **27.5%**), the trace and finalize hooks and the `JSClass` tables (`CGClassTraceHook`, `CGClassFinalizeHook`, `CGDOMJSClass`, `CGPrototypeJSClass`, `CGInterfaceObjectJSClass`: 41,671 lines, 5%). The property tables (102,218 lines, 12.3%) shrink to a table of names and function pointers. What stays is the entry points of members (244,206 lines, 29.4%): they are a shell and the conversions, and D5 keeps the conversions. So the output is a little over half of today's if nothing else is done. **`CSSStyleProperties` alone is 130,522 lines, 15.9% of the 822,917 in the per-file bindings:** 1,006 attributes, each with a getter and a setter, at about 130 lines for each attribute. The attributes that the build adds from Stylo's output are not in the plan's counts (nor in `measure/webidl_stats.py`). A shell of eight lines for each getter and each setter would make the file about 16,000. This is a number for issue 23 to record, not a reason to start with it.

## 4. A first measurement: what the files and the generator need

### 4.1 Which features the 589 files need

[`measure/generator_features.py`](measure/generator_features.py) parses the files with the generator's own parser and `Configuration` (so that `Bindings.conf` decides what is a descriptor), and looks at what `CGBindingRoot` would be given for each file: the descriptors defined in it with their members after partials and mixins are merged in, and its dictionaries, callbacks, enums and typedefs. 570 files give the generator something to write; the other 19 hold only mixins, typedefs or partial interfaces that merge into other files. "Times" is the number of definitions or uses. The attributes that the build adds to `CSSStyleProperties` are not in these counts.

| Step | Feature | Files | Times |
| --- | --- | ---: | ---: |
| a | interfaces (descriptors) | 553 | 605 |
| a | attributes (read-write) | 404 (163) | 2,973 (1,475) |
| a | operations (with overloads; static members, attributes and operations together) | 273 (28; 26) | 2,114 (73; 87) |
| a | constants | 33 | 1,051 |
| a | constructors (named) | 235 (3) | 241 (3) |
| a | parent interface | 331 | 337 |
| a | in signatures: numbers and booleans; strings; interfaces; enums | 362; 288; 298; 82 | 3,472; 1,760; 1,749; 288 |
| a | `[PutForwards]`, `[Replaceable]`, `[LegacyLenientSetter]`, `[LegacyLenientThis]` | 23, 5, 2, 5 | 25, 31, 4, 11 |
| a | stringifier, default `toJSON`, `[Unscopable]`, `[LegacyWindowAlias]`, `[LegacyNoInterfaceObject]` | 17, 17, 5, 4, 39 | 17, 17, 23, 4, 43 |
| b | dictionaries defined; used in signatures | 177; 91 | 334; 347 |
| b | `any`; `object`; sequences; records; unions | 95; 51; 86; 6; 70 | 270; 147; 298; 40; 381 |
| c | callback functions defined; used in signatures | 27; 75 | 43; 746 |
| c | callback interfaces defined; used | 3; 7 | 3; 17 |
| d | `Promise` | 64 | 189 |
| e | buffer sources | 35 | 173 |
| f | indexed or named properties (37 proxies, and `Window`, a global that is not one) | 38 | 38 |
| g | `[Global]`; namespaces | 8; 6 | 8; 10 |
| h | `iterable<>` declarations; maplike or setlike declarations; iterator interfaces (made by the generator for both kinds, so not declarations in a WebIDL file; the unlock tables below do not change, as all three are step h) | 9; 8; 13 | 9; 9; 14 |
| i | `[LegacyUnforgeable]` | 69 | 87 |
| j | members that other origins may reach | 3 | 3 |
| x | observable arrays; `[Inline]`; `[Serializable]` or `[Transferable]` (markers only) | 2; 1; 20 | 4; 1; 21 |

A file needs the steps of all its features, so a file can be generated once the last of them is done. The plan's order gives this (x, the small extras, counted with a):

| After step | a | b | c | d | e | f | g | h | i | j |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Files that can be generated, plan's order | 206 | 311 | 367 | 413 | 446 | 475 | 486 | 501 | 567 | 570 |
| Share of the 570 | 36.1% | 54.6% | 64.4% | 72.5% | 78.2% | 83.3% | 85.3% | 87.9% | 99.5% | 100% |

The step that unlocks the most files next, taken greedily at each point, gives a different order, and this is the order of the issues: **a, b, i, c, d, e, f, h, g, j**.

| After step | a | b | i | c | d | e | f | h | g | j |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Files unlocked by the step | 206 | 105 | 61 | 56 | 46 | 33 | 32 | 16 | 12 | 3 |
| Files that can be generated | 206 | 311 | 372 | 428 | 474 | 507 | 539 | 555 | 567 | 570 |
| Share of the 570 | 36.1% | 54.6% | 65.3% | 75.1% | 83.2% | 88.9% | 94.6% | 97.4% | 99.5% | 100% |

Step i is the cheapest step by far (a few members, in one pass over a wrapper). Done before b it would unlock 7 files and not 61, because 54 of the 61 also need dictionaries or unions (they are the descendants of `Event`, whose constructors take a dictionary). Step g, which the plan puts before h, unlocks the fewest files and costs the most (a global is a realm), so it goes last. Steps e and f are the plan's hard cases (4.3) and have limits written into their issues.

### 4.2 What SpiderMonkey's back end writes

[`measure/generator_output.py`](measure/generator_output.py) runs the generator in-process, with every optional feature kept in and Stylo's `css-properties.json`, and counts the lines that each class of `codegen.py` writes for the per-file bindings. The output is 837,204 lines (the per-file bindings are 822,917 of them). The classes are grouped here by what a Boa back end would do with them; the share is of the 831,106 lines that the classes add up to (each class's text is counted on its own, joiners left out, so the sum is 1% more than the 822,917 in the files).

| Group | Lines | Share | On Boa |
| --- | ---: | ---: | --- |
| `CGMemberJITInfo`, `CGStaticMethodJitinfo` | 229,129 | 27.6% | Nothing: SpiderMonkey's compilers' tables. |
| Entry points of members (`CGSpecializedMethod` 93,013, `…Setter` 76,443, `…Getter` 65,616, static, promise wrappers, forwarding and replaceable setters, `toJSON`) | 244,206 | 29.4% | Written again as a shell (D5); the conversions are the same text. Issues 9, 12, 13, 18. |
| Property tables (`PropertyArrays`: `JSFunctionSpec` and `JSPropertySpec`) | 102,218 | 12.3% | A short table of names and function pointers (D5). |
| Interface objects, classes, hooks and constants (`CGCreateInterfaceObjectsMethod` 24,773, `CGDOMJSClass` 15,848, `CGClassConstructHook` 13,126, the prototype and interface classes, `CGInitStatics`, the trace and finalize hooks, `CGConstant`) | 97,885 | 11.8% | A builder in `preck-js` and a call for each interface; no classes or hooks (D9). Issues 10, 11. |
| Dictionaries, enums, records | 59,651 | 7.2% | Shared (D3); the conversions are stubs until issues 12, 14 and 15. |
| Fixed text (`CGGeneric`: the `BindingTables` struct, the `use` lines, the statics) | 39,701 | 4.8% | Mostly shared. |
| Identity, `Wrap`, the drop guard, markers (`CGWrapMethod` 9,520, `CGIDLInterface` 7,274, `CGAssertInheritance` 5,890, `CGDomObjectWrap`, `CGForbidDrop`, …) | 33,026 | 4.0% | The asserts and traits shared; `Wrap` and `derives` written again. Issues 8, 9. |
| Proxies (`CGDOMJSProxyHandler_*`, `CGDefineProxyHandler`, the cross-origin tables, …) | 10,221 | 1.2% | Rewritten on `JsProxyBuilder`. Issue 20 (cross-origin: 6e). |
| The `…Methods` trait (`CGInterfaceTrait`) | 9,965 | 1.2% | Shared, identical. |
| Callbacks (`CGCallbackFunction` and the rest) | 5,104 | 0.6% | Shared types; the call is written again. Issue 17. |

The whole-crate files add 14,000 lines: `GenericUnionTypes.rs` 9,204 (118 union types, each with a struct and a conversion), `DomTypes.rs` 1,238, `RegisterBindings.rs` 870 (`init_statics` and the registration of the proxy handlers: engine-specific), `PrototypeList.rs` 786, `InheritTypes.rs` 683, `DomTypeHolder.rs` 622, `InterfaceTypes.rs` 617. The three crates that the generator writes for are in `ConcreteBindings/` (`script`, 34,996 lines), and for `script_webgpu` (4,265) and `script_webcrypto` (3,107).

### 4.3 What the generated code and the library take from `js`

[`measure/names_on_boa.py`](measure/names_on_boa.py) writes one `use js::path::Name as _;` for each name that the four scripting crates and the templates of `codegen.py` take from `js`, by `use` or by path, and `cargo check` on the stand-in with `--features boa` says which do not resolve. A name that resolves is not thereby right (the stand-in's own list of differences says where it behaves differently). **595 names; 73 resolve; 522 do not (88%).**

| Module of `js` | Missing of used |
| --- | ---: |
| `rust::wrappers2` (the functions of the engine) | 205 of 214 |
| `jsapi` (the types of the C++ interface) | 190 of 206 |
| `glue` (proxies, tracers, principals, jobs) | 45 of 46 |
| `rust` | 35 of 47 |
| `typedarray` | 24 of 24 |
| `gc`, `conversions`, `jsid`, `panic`, `error`, `jsval`, `offthread`, the crate root | 4 of 16, 3 of 7, 2 of 2, 2 of 2, 1 of 2, 1 of 11, 2 of 2, 8 of 11 |

For milestone 3, the 48 files of `script_bindings`: 19 name only what exists, 6 name nothing, 11 miss one to five names, 12 miss more (item 1 of section 3). For milestone 4, all 1,010 files: 700 name only what exists (mostly the 8 names that the plan counted as most imported), 193 name nothing, 82 miss one to five, 35 miss more. The 80 missing names of `import.rs` fall into two sets that D4 treats differently: **37 are SpiderMonkey's tables and hooks** and are not to be offered; **43 are names that Boa glue may need** (`CallArgs`, the raw handles, `jsid`, `PropertyDescriptor`, `ObjectOpResult`, `Call`, `GetArrayLength`, `JS_GetElement`, `JS_SetElement`, `JS_DefinePropertyById2`, `GetWellKnownSymbol`, `RUST_SYMBOL_TO_JSID`, the typed arrays) and are added by the step that needs them.

## 5. Changes to Boa

The rules are those of record 0003, section 2, as in milestone 2: one topic for each change, a pull request in `Preckster/boa` into `preck-0.22`, a row in `PRECK.md`, the Test262 totals, signed-off commits. **Nothing is opened, commented on or reacted to in `boa-dev` or `bytecodealliance`.**

**No change to Boa is needed to start this milestone or to finish it up to the three stubs marked `6e`.** Two topics may become needed, and each has a test that decides it, in the issue named. The orchestrator opens an issue in `Preckster/boa` only when that test says so.

| Topic | What it does | Needed by | The test that decides | In record 0003? |
| --- | --- | --- | --- | --- |
| `host-objects` | Objects whose internal methods are Rust functions (get, set, define, delete, own keys, prototype, extensibility) | Step f if proxies cost too much (issue 20); `WindowProxy`, `Location` and the named properties of `Window` in 6e | Issue 20's measurement of a read of an indexed property, against the figure given in the issue | Yes, for milestone 6e; offerable |
| `function-realm` | Makes `get_function_realm` public, so that `AutoRealm::new` on a function that script made enters the function's realm (stand-in, row 7) | Callbacks called across realms (issue 17); second worlds in milestone 9 | Issue 17's test: a callback made in a second realm, whose exception must be reported to that realm's global | **No: new.** Small (one function made public); offerable |

Not needed before this milestone ends: `foreign-buffers` (6a and 8: step e here stays at what Boa's array buffers own), `interrupt` (milestone 7). The topics of milestone 2 are in the pin already (`5174feed`).

## 6. The issues

Twenty-three, in the order they can be done. "Depends on" names issues of this list. **Size** is a judgement of the pull request's own lines, goldens left out: **S** under 300, **M** 300 to 900, **L** 900 to 2,000; an L is one pull request that a reviewer can read in a sitting, and an issue that grows past it is split by its author in the pull request's text, not silently. Every pull request of this repository passes the six checks and has signed-off commits, says in its text how to repeat what it ran, and:

- under SpiderMonkey, changes nothing: the digest of the generator's output is the one of issue 1, and `./mach build`, `./mach test-unit` and the build-check page are as before;
- adds a row to `docs/checks.md` and to the workflow for every new `cargo test` or `python3` command (`etc/ci/check_checks_doc.py` passes);
- leaves `etc/ci/check_engine_calls.py` with its lists unchanged or shorter (D4);
- from issue 5, gives the stub count (`measure/stub_count.py`, issue 4) before and after, and removes the "not yet ported" markers that it replaces.

### Issue 1: A switch for the engine in the generator, with SpiderMonkey's output unchanged

**Goal.** Put the choice of engine in one place without changing what the generator writes (D1, D2).

**Acceptance criteria.**

- [ ] `codegen/run.py` takes `--engine spidermonkey|boa`, default `spidermonkey`. A new `codegen/backend.py` has a `Backend` base class and `SpiderMonkeyBackend`, which holds what depends on the engine: the list of things that `CGDescriptor` appends (`codegen.py` 8007 to 8203), the extra roots of `CGBindingRoot` and `CGConcreteBindingRoot`, `CGInitAllStatics` and `CGRegisterProxyHandlers` in `GlobalGenRoots`, and the module that the generated code imports (`crate::import::module`).
- [ ] **The output of `--engine spidermonkey` is byte for byte what it was.** The pull request gives `(cd $OUT && find . -type f | sort | xargs sha256sum) | sha256sum` for a run before and a run after, with the eight `CARGO_FEATURE_*` variables set and Stylo's `css-properties.json`, and the two are equal. The default build, `./mach test-unit` and the build-check page are as before.
- [ ] `codegen.py` is changed only at the hook points: no class is moved or renamed, and the pull request gives the lines added and removed in `codegen.py` and in `run.py` (proposed budget: 150 and 40). It says which classes were left alone and why.
- [ ] `--engine boa` is accepted and stops at once with a message that names issue 4. `build.rs` passes the engine from an environment variable that issue 5 sets from the Cargo feature; until then it passes `spidermonkey`.

**Depends on.** Nothing. **Boa.** None. **Size.** M.

### Issue 2: Tests of the generator: small WebIDL files, golden output, the shared half

**Goal.** The generator tests of 4.2, at the level of text, and the harness that every later issue adds to (D8, a).

**Acceptance criteria.**

- [ ] `run.py` takes `--webidls <directory>`, `--conf <file>` and an output directory, with the present locations as defaults; the output is unchanged (issue 1's digest).
- [ ] `components/script_bindings/codegen/tests/` has a `Bindings.conf` and one small WebIDL file for each construct of section 4.1: interface, inheritance, constructor, attributes, operations, overloads, constants, static members, enums, dictionaries, unions, sequences and records, callbacks, promises, buffer sources, indexed and named properties, a global and a namespace, iterable, maplike, setlike, unforgeable members, and the small extras. Each is a few lines, with the interface names of the real set where one exists.
- [ ] A Python test (`python3 -m unittest` on the directory; one row in `docs/checks.md`) generates the set with each back end and compares each file with a golden file under `tests/golden/<engine>/`. SpiderMonkey's goldens are committed now; each later issue adds its own Boa goldens, and a golden that changes says so in the pull request.
- [ ] A second test extracts, from the output of each back end, the engine-independent half: the `…Methods` traits, the enums, the fields of the dictionaries, the union types, the lists of interfaces and parents; it finds them by item name and not by line, and requires the two to be equal. Today it compares SpiderMonkey with itself, which shows that it works; from issue 4 it is the plan's "a diff of the trait definitions is empty".
- [ ] The test set is the input of issue 7.

**Depends on.** 1. **Boa.** None. **Size.** M.

### Issue 3: A `JSContext` for a native function of Boa

**Goal.** Give a native function, which has `&mut Context`, the `&mut JSContext` that every method of every `…Methods` trait asks for (section 1; D5). Also `Runtime::get()`, which `permanent_root.rs` needs ([stand-in-slice-1.md](stand-in-slice-1.md), row 21).

**Acceptance criteria.**

- [ ] `js::context` has a function that runs a closure with a `JSContext` made from the `&mut Context` of a native function (the name is the pull request's). The pull request says why it is sound. Today `JSContext` points at a struct that owns the `Context` and the pending exception, so a pointer cast from `&mut Context` to the struct reaches memory outside what the reference covers; the pull request either moves the pending exception and the other state out of that struct, so that a `JSContext` is a pointer to the `Context` alone, or keeps a per-thread pointer to the runtime's context and says what stops two `&mut` from existing, and which of the two it chose and why.
- [ ] Re-entrancy: script calls a native function that makes the `JSContext`, runs script that calls the same native function, and a collection (`JS_GC`) runs inside both; a second `&mut JSContext` for the same context at the same time is refused (an assertion that names the cause). A test in `preck/js/tests/`, Boa only, that also runs under `gc-stress`.
- [ ] A pending exception set through the `JSContext` inside a native function is thrown to script when the function returns, and an error that script threw through a call made with the `JSContext` is pending in it afterwards: the mechanism that issue 12 uses, tested without the generator.
- [ ] `Runtime::get()` is offered where `mozjs` has it, with a test; row 21 of `stand-in-slice-1.md` is updated.
- [ ] `preck-js-check` still passes under both engines, unchanged.

**Depends on.** Nothing. **Boa.** None. **Size.** M.

### Issue 4: The Boa back end: everything that is not glue, and stubs for the rest

**Goal.** `--engine boa` writes all 589 files and the whole-crate files, so that the output exists from now on, and every later issue removes stubs (D3).

**Acceptance criteria.**

- [ ] `codegen/boa.py` has `BoaBackend`. For each file it writes what is shared (section 4.2): the enums, dictionaries, union types, callback types and typedefs as types; the `…Methods` traits; the constants; and the whole-crate files (`PrototypeList`, `InheritTypes`, `Globals`, `DomTypes`, `InterfaceTypes`, `UnionTypes`) with the engine-independent bodies they have now. The per-interface glue of section 4.2 that the Boa back end does not write yet (entry points, tables, interface objects, `Wrap`, proxies) is not written, and the files that need it say so in a comment.
- [ ] A conversion that names something that is not on Boa is written as `js::boa_stub!("<what>", "<issue>")`, a macro of `preck-js` that expands to a `panic!` with the two strings and carries a marker that `measure/stub_count.py <output directory>` counts. The pull request uses `names_on_boa.py` to decide which, lists every stubbed class with the issue that replaces it, and gives the count.
- [ ] All 589 files generate under `--engine boa`, and the concrete bindings of `script`, `script_webcrypto` and `script_webgpu` too (they need not compile before milestone 4). Under `--engine spidermonkey` the digest of issue 1 is unchanged.
- [ ] The test of issue 2 that compares the engine-independent half now compares two back ends, on the small set and on the 589 files, and passes.
- [ ] Goldens for the Boa output of the small set are added.

**Depends on.** 1, 2. **Boa.** None. **Size.** M.

### Issue 5: `servo-script-bindings` builds with `--no-default-features --features boa`

**Goal.** The crate's check, from the first slice on, with stubs (section 3, items 1 and 4; D3, D4).

**Acceptance criteria.**

- [ ] The crate has the features `spidermonkey` (default) and `boa`, each handed on to `js`, and `build.rs` passes the engine to the generator. The workspace is otherwise as before: `./mach build`, `./mach test-unit` and the build-check page, and `script`, `script_webcrypto`, `script_webgpu` and `servo` keep SpiderMonkey. The pull request says how `js` is declared for this crate, given that the workspace entry has the default feature on.
- [ ] `cargo check -p servo-script-bindings --no-default-features --features boa` passes, and has a row in `docs/checks.md` and a step in the Clippy-style job that runs it (as the stand-in's lint has).
- [ ] `import.rs` is two lists chosen by the feature; the Boa list has only names that exist on Boa (D4).
- [ ] A library file that does not compile on Boa yet is left out under `boa` with a marker `// not yet ported: issue N`, and the pull request has the table: each of the 23 files that name something missing, the marker, the issue that removes it. `measure/stub_count.py` counts these markers with the stubs.
- [ ] The Boa output of issue 4 compiles in the crate.
- [ ] The census of direct engine calls passes with its lists unchanged.

**Depends on.** 4. **Boa.** None. **Size.** M.

### Issue 6: The memory files of `script_bindings` on Boa, over `js::dom`

**Goal.** The thin versions that milestone 2's D1 promised: the nine files that hold the model on SpiderMonkey are re-exports and shims over `js::dom` on Boa.

**Acceptance criteria.**

- [ ] `root.rs`, `dom.rs`, `cell.rs`, `reflector.rs`, `weakref.rs`, `refcounted.rs`, `finalize.rs`, `permanent_root.rs` and `trace.rs` have Boa versions in `components/script_bindings/boa/`. The pull request names each public item with the `js::dom` item that stands behind it, as issue 8 of milestone 2 did for the handles, and says what is not matched.
- [ ] The gap that the trial found is closed once, here: `init_reflector::<Actual>(obj)` with a type argument on the crate's `Reflector`, and the bridge from the crate's `DomObject`, `MutDomObject`, `HasPrototype` and `PrototypeInitializer` to the `unsafe` traits of `js::dom` ([trial-checks.md](trial-checks.md), the `bridge!` macro).
- [ ] The types are the same types: `script_bindings::root::Dom<T>` is `js::dom::Dom<T>`, asserted; `size_of::<Dom<T>>()` and `size_of::<Option<Dom<T>>>()` are 8, asserted in the crate for an alignment of 8 and 16.
- [ ] The markers of these files in issue 5's table are removed. `cargo check` passes and the crate's own tests (`benches/dom_partial_eq.rs` is not one; the pull request adds the few tests that the shims need, under `gc-stress` too) pass.

**Depends on.** 3, 5. **Boa.** None. **Size.** L.

### Issue 7: A test build of `script_bindings` that runs generated glue

**Goal.** What the plan calls "generated and run in a bare Boa context", given that the generated code is compiled inside the crate (section 3, item 3; D8, b).

**Acceptance criteria.**

- [ ] A feature of the crate (`generator-tests`) makes `build.rs` read the small set of issue 2 plus the 13 interfaces that the crate's own code names (`GlobalScope`, `Promise`, `WindowProxy`, `Window`, `NodeList`, `Location`, `HTMLOptionsCollection`, `HTMLFormControlsCollection`, `HTMLCollection`, `FileList`, `EventTarget`, `Element`, `DOMTokenList`, each as small as the crate allows) and the three generated modules the crate names, with a configuration of their own. With the feature off, nothing changes.
- [ ] A test-only `DomTypes` for that set, with test structs written with `#[dom_struct]`, in `components/script_bindings/tests/`, and a helper that starts a Boa context with a world, defines the generated interface objects, evaluates JavaScript and asserts, in the style of `preck/dom-trial/src/page.rs`. The helper ends every test with the thread's orderly shutdown and its count of live objects (`js::dom::testing::on_a_thread_of_its_own`) and runs under `gc-stress`.
- [ ] One test that proves the harness without any glue (the crate builds with the set, a context starts, a global exists); `cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests` has a row in `docs/checks.md`.
- [ ] The same set builds with SpiderMonkey's back end. The pull request says whether the helper can also start a SpiderMonkey runtime for the same JavaScript assertions; if it can, the assertions that are the same are run under both, and if not, the reason.

**Depends on.** 2, 5. **Boa.** None. **Size.** L.

### Issue 8: Generated identity: prototype ids, `Inherits`, `derives`

**Goal.** What `js::dom` needs to know about each interface, written by the generator (section 1).

**Acceptance criteria.**

- [ ] The Boa back end writes `PrototypeList::ID` and the table of ancestors, `HasPrototype` and `PrototypeInitializer` for each concrete interface, `DomObject::derives` with the range of descendants (so that `Castable::is` is a comparison), `DerivedFrom`, `IDLInterface` and `Inherits<P>` for every pair of an interface and each of its ancestors (`CGIDLInterface` and `CGAssertInheritance`: 13,164 lines of SpiderMonkey's per-file output, and the `InheritTypes` files).
- [ ] The compile-time asserts stay: alignment at most 16, the parent at offset 0.
- [ ] Tests in issue 7's build, on a chain of three interfaces: up and down through one and two steps, a downcast refused for a sibling, `unwrap_dom::<Parent>` on a child's wrapper, and the ranges of ids; under `gc-stress`.
- [ ] Goldens for the Boa output are added; the stub count falls by what this issue replaces.

**Depends on.** 4, 5, 6, 7. **Boa.** None. **Size.** M.

### Issue 9: Step a, the first interface: attributes and operations

**Goal.** The first generated glue that runs: the shape of the trial's `page.rs`, written by the generator (D5).

**Acceptance criteria.**

- [ ] For each attribute (getter and setter) and each operation of a non-global interface with number, boolean, string and interface types, `Option` of them, the Boa back end writes one `NativeFunctionPointer` that unwraps `this` by prototype id and throws `TypeError` for an object that is not of the interface (what `generic_getter` and `generic_method` do), makes the `JSContext` (issue 3), converts the arguments with the shared converters into slots, calls the `…Methods` method and converts the result. What a Rust panic does at this boundary is decided in the pull request and tested.
- [ ] A member table for each interface (name, length, function pointer, attributes of the property, condition) in the order of SpiderMonkey's tables, and `js::dom::interface` in `preck-js`, which makes the prototype object of a realm from a table with `ObjectInitializer` and `FunctionObjectBuilder`, and knows nothing of `Globals` or preferences (a function pointer decides a condition).
- [ ] Tests in issue 7's build against a hand-written interface: the property names in order, their descriptors (`enumerable` and `configurable`; a getter named `get x`; the `name` and `length` of each function), a getter on the wrong `this`, a result of each type, an attribute written and read back, under `gc-stress` with no object alive at the end.
- [ ] The library files of this step have Boa versions or are written fresh in `components/script_bindings/boa/`: the generic accessors of `utils.rs` and the conversions of numbers, strings and interfaces from `conversions.rs`; each marker they replace is removed.
- [ ] The stand-in names that the shared converters use and Boa lacks are added, each with its `mozjs` path, and tested in `preck-js-check` where the name exists on both engines.
- [ ] Goldens; the stub count falls.

**Depends on.** 3, 6, 7, 8. **Boa.** None. **Size.** L.

### Issue 10: Step a, interface objects: prototypes, constants, conditions, and every interface on a global

**Goal.** What makes an interface visible, in every realm that needs it (section 3, item 8; D7).

**Acceptance criteria.**

- [ ] The generator writes, for each interface, the creation of its interface object and prototype object in a realm: `name`, `length`, `prototype` (not writable, not configurable), `constructor` on the prototype, `Symbol.toStringTag`, the constants on both, the prototype chain between interface objects and between prototypes, and `set_world_prototype` for the interface (so that `wrap` works).
- [ ] The conditions `Exposed(Globals)`, `Pref` and `SecureContext` are checked as they are for SpiderMonkey (`guard.rs`, Boa version) when an interface is defined on a global.
- [ ] `DefineDOMInterface` for each interface that the global exposes, **eager** (D7). The pull request gives the time and the bytes of defining every interface of one realm and of a second, with the real 589 files (a program under `measure/`, built as `dom_nodes` is; the figures in the pull request), and says what a lazier way would need. A proposed threshold, to be set again when the number is known: 20 ms for the page's realm.
- [ ] Tests in issue 7's build: the chain of `Object.getPrototypeOf` on both, the constants, `toStringTag`, an interface hidden by a preference, a second world has its own objects and its own prototypes (the trial's `realms` test, with the generated objects).
- [ ] Boa versions of what `interface.rs` does for this (729 lines; 44 of its 62 names are missing) and of `namespace.rs`'s common part; markers removed; goldens; the stub count falls.

**Depends on.** 9. **Boa.** None. **Size.** L.

### Issue 11: Step a, constructors: `new.target`, factory functions, HTML constructors

**Goal.** `new X(…)` for the 235 files with a constructor, and subclasses written in script (section 3, item 7).

**Acceptance criteria.**

- [ ] The generated constructor is a native constructor that treats its `this` as `new.target`, throws `TypeError` when `this` is `undefined` (called without `new`), makes the object with the prototype of `new.target`, and passes `proto` to the `Constructor` method of the trait as `Option<HandleObject>` as SpiderMonkey's does.
- [ ] `js::dom` gets `wrap_with_proto` (and `reflect_dom_object_with_proto`) that takes the prototype of `new.target.prototype` and falls back on the world's. A test: `class A extends Foo {}`, `new A()` has `A.prototype` as prototype, and the wrapper is the same object across a collection.
- [ ] `[LegacyFactoryFunction]` (3 files) and `[HTMLConstructor]` (69 interfaces: `call_html_constructor` of the `DomHelpers` trait in `interfaces.rs`, and `call_default_constructor` in `constructor.rs`, 216 lines, 7 of 15 names missing) work, with the custom-element registry replaced by the one test double that the test build needs; the real one is milestone 4's, and the pull request says what it left.
- [ ] A constructor that fails (`Fallible` error) throws the right kind of error; tests in issue 7's build; markers removed; goldens; the stub count falls.

**Depends on.** 10. **Boa.** None. **Size.** M.

### Issue 12: Step a, errors, overloads, optional arguments and enums

**Goal.** What happens when something goes wrong or arguments vary.

**Acceptance criteria.**

- [ ] `Fallible<T>` and the crate's `Error` become JavaScript exceptions on Boa (`error.rs`, Boa version: `TypeError`, `RangeError`, `DOMException` made through the interface that `D` names, `JSFailed` for an exception already pending in the `JSContext`), through the mechanism of issue 3.
- [ ] Too few arguments throw `TypeError` with a message that names the member, as SpiderMonkey's glue does; optional arguments and default values; variadic arguments; `[Throws]`.
- [ ] Overload resolution (28 files, 73 overloads) as `CGMethodCall` does it, by argument count and then by the distinguishing types, with a test for each rule that the small set holds.
- [ ] Enums as arguments and results (82 files; 152 enums): `FromJSValConvertible` and `ToJSValConvertible` for each, with `TypeError` for a value that is not a member, and the `[Clamp]` and `[EnforceRange]` conversions of the integer types.
- [ ] Tests in issue 7's build; the names added to the stand-in; markers removed; goldens; the stub count falls.

**Depends on.** 9. **Boa.** None. **Size.** M.

### Issue 13: Step a, the small members

**Goal.** The members that are cheap and common: `[PutForwards]` (23 files), `[Replaceable]` (5), `[LegacyLenientSetter]` (2) and `[LegacyLenientThis]` (5), stringifiers (17), the default `toJSON` (17), `[Unscopable]` (5), `[LegacyWindowAlias]` (4), `[LegacyNoInterfaceObject]` (39), static attributes and operations (26).

**Acceptance criteria.**

- [ ] Each is written by the Boa back end as the plan's step a, with a test in issue 7's build that checks the property it makes (a forwarding setter writes through to the other attribute; a replaceable one can be replaced by script; `Symbol.unscopables` has the names; the alias is on the global).
- [ ] `toJSON` collects the attributes in the order SpiderMonkey's `CGCollectJSONAttributesMethod` does.
- [ ] The `[Serializable]` and `[Transferable]` markers (20 files, concrete bindings) need no glue and are shared; the pull request says so and shows the golden.
- [ ] Markers removed; goldens; the stub count falls.

**Depends on.** 10, 12. **Boa.** None. **Size.** M.

### Issue 14: Step b, dictionaries

**Goal.** 334 dictionaries (177 files) to and from script, with the stand-in names they need.

**Acceptance criteria.**

- [ ] `Dictionary::new(cx, value)` reads the members in the order the standard gives (ancestors first, then by name), throws `TypeError` for a missing required member and applies defaults; `ToJSValConvertible` writes an object. The library parts (`get_dictionary_property` and `set_dictionary_property` of `utils.rs`) have Boa versions.
- [ ] The names that these conversions take from `js` and Boa lacks (`jsid`, the handles of ids, `JS_GetPropertyById`, `JS_DefineProperty` and the property attributes, `JS_HasPropertyById`, `ObjectOpResult`) are added to the stand-in with the paths of `mozjs`, and tested in `preck-js-check` where they exist on both engines.
- [ ] Members of type `any` (`Heap<JSVal>`, traced), enums, interfaces, nested dictionaries and their defaults work; members that need unions, sequences, callbacks or typed arrays stay stubs, and the pull request gives their number: the stubs of `CGDictionary` fall from 334 to those.
- [ ] Tests in issue 7's build, under `gc-stress`; markers removed; goldens.

**Depends on.** 12. **Boa.** None. **Size.** M.

### Issue 15: Step b, sequences, records, `any`, `object` and unions

**Goal.** The rest of step b: sequences (86 files), records (6), `object` (51), `any` (95) and the unions: 70 files use them, 381 times (`generator_features.py`, table 4.1), and the generator writes 118 union types into `GenericUnionTypes.rs` (`generator_output.py`). The plan's figure of 107 distinct union types comes from `webidl_stats.py`; this document does not use it, and the two counts are not reconciled here.

**Acceptance criteria.**

- [ ] Sequences are read through the iterator protocol (`Symbol.iterator`, the names that need adding to the stand-in are listed) and written as arrays; records through the own keys of an object, in the order the standard gives; `object` and `any` as handles.
- [ ] Union conversion by the algorithm of the standard (`CGUnionConversionStruct`, 6,872 lines of output): interface objects by prototype id, callbacks, dictionaries, sequences, objects, then strings, numbers and booleans. A test for each distinguishing rule that the set holds.
- [ ] `RootedTraceableBox` and `RootedVec` of the arguments work as milestone 2's issue 6 left them.
- [ ] The stubs of issue 14 that named these fall; tests under `gc-stress`; markers removed; goldens.

**Depends on.** 14. **Boa.** None. **Size.** L.

### Issue 16: Step i, `[LegacyUnforgeable]` on ordinary interfaces

**Goal.** The 66 files whose interface has an unforgeable member and no part of the cross-origin rules: `Event.isTrusted` and its descendants, `Document.location` and its (section 3, item 5; D10).

**Acceptance criteria.**

- [ ] The Boa `wrap` defines the unforgeable members as own properties of each wrapper, non-configurable, as SpiderMonkey's `CopyLegacyUnforgeablePropertiesToInstance` does, and the functions of the accessors are shared by the objects of a holder made once for each realm (`InitLegacyUnforgeablePropertiesOnHolder`).
- [ ] Tests in issue 7's build: `Object.getOwnPropertyDescriptor(e, "isTrusted")` is non-configurable, `delete` is refused in strict mode, `defineProperty` throws, and a descendant's wrapper has it too.
- [ ] **The bytes that the properties cost** for 100,000 events, measured with the program of milestone 2's check (section 10 of [milestone-2-check.md](milestone-2-check.md)), and put in the pull request beside the 525.6 bytes of a wrapped node.
- [ ] `Window`, `Location` and `DissimilarOriginWindow` stay stubs with the marker `6e`; markers removed; goldens.

**Depends on.** 10. **Boa.** None. **Size.** S.

### Issue 17: Step c, callback functions and callback interfaces

**Goal.** 43 callback functions defined in 27 files, used 746 times in 75 files, and 3 callback interfaces used 17 times, including the event handlers.

**Acceptance criteria.**

- [ ] `callback.rs` has a Boa version: a callback object holds its function in a `Heap`, and a call enters the callback's realm and the settings stack (`call_setup`, `settings_stack.rs`), calls the function with the `this` and arguments, and handles an exception as `ExceptionHandling` says (report or rethrow).
- [ ] `CGCallbackFunction`, `CGCallbackFunctionImpl`, `CGCallbackInterface` and `CallbackMember` write the shared types; the call is written again. The event-handler callbacks (`EventHandlerNonNull`, `OnErrorEventHandlerNonNull`, `OnBeforeUnloadEventHandlerNonNull`) with `[LegacyTreatNonObjectAsNull]` work.
- [ ] **The test that decides the topic `function-realm`** (section 5): a callback made in a second realm, called from the first, throws; the pull request says to which global the exception was reported. If it is the wrong one, the pull request says so and gives the exact request for the fork, and the orchestrator decides; if it is the right one, the pull request says why `AutoRealm::new` made no difference.
- [ ] Tests in issue 7's build: a callback function and a callback interface (one operation, and with several), a callback that throws, a callback kept in a field and freed with its owner, under `gc-stress`.
- [ ] Callback-typed members of dictionaries and arguments (stubs of issues 12 and 14) are replaced; markers removed; goldens.

**Depends on.** 12, 15. **Boa.** Possibly `function-realm`. **Size.** L.

### Issue 18: Step d, promises

**Goal.** 64 files whose members return or take a `Promise`, 189 uses (`generator_features.py`, table 4.1; the plan's 180 is from `webidl_stats.py`, which counts the signatures of attributes, operations and dictionary members only).

**Acceptance criteria.**

- [ ] `CGMethodPromiseWrapper` and `CGGetterPromiseWrapper` have Boa counterparts: the entry point of a member that returns a promise calls the trait method and returns the promise `D::Promise` made, or a rejected promise for an error and for a wrong `this` (the standard says a promise-returning operation rejects and does not throw); `exception_to_promise` (`utils.rs`) has a Boa version.
- [ ] A `Promise<T>` argument is converted as the standard says (`Promise.resolve` of the value).
- [ ] Tests in issue 7's build with the job executor of the trial: a method that resolves later, one that rejects, a wrong `this`, an error from the trait method; and the unhandled-rejection hook is not told about a rejection that a handler takes.
- [ ] Markers removed; goldens; the stub count falls.

**Depends on.** 12. **Boa.** None. **Size.** M.

### Issue 19: Step e, buffer sources

**Goal.** `ArrayBuffer`, views and the typed arrays in signatures (35 files, 173 uses): to and from script, with what Boa's array buffers own and nothing more.

**Acceptance criteria.**

- [ ] `buffer_source.rs` (1,000 lines; 39 of its 50 names are missing) has a Boa version over a `preck-js` module (`js::typedarray`, 24 names): `HeapArrayBuffer` and the typed arrays that `import.rs` names, creation from a `Vec`, reading the bytes while `NoGC` is held, detaching, resizable and shared buffers.
- [ ] The rules for a borrow while script could detach or resize are written in the pull request, with a test that a detached buffer gives `TypeError` or an empty view as the standard says, and that nothing hands out a slice past a call that can run script.
- [ ] Unions that mix buffers with other types (`ArrayBufferViewOrArrayBuffer`) work through issue 15.
- [ ] Buffers over memory that Boa does not own (WebGPU's `datablock.rs`, WebAssembly) stay stubs marked `6a`; markers removed; goldens.

**Depends on.** 15. **Boa.** None before 6a (the topic `foreign-buffers`). **Size.** L.

### Issue 20: Step f, indexed and named properties through `JsProxyBuilder`

**Goal.** The 37 descriptors that are proxies today (31 declare indexed or named operations, 6 inherit them or are cross-origin; `Location` is the cross-origin one and waits for 6e), and the two observable arrays (section 3, item 6; D6). This is the largest issue: if the pull request would pass about 2,000 lines, the observable arrays (`observablearray.rs`, 666 lines; 2 files, 4 uses) go to a follow-up pull request of their own, after the proxies, and the pull request says so.

**Acceptance criteria.**

- [ ] The Boa back end writes, for each such interface, the traps (one `NativeFunctionPointer` each: `get`, `set`, `has`, `get_own_property_descriptor`, `define_property`, `delete_property`, `own_keys`, `get_prototype_of`) over the interface's indexed and named getters, setters and deleters, with the order of keys that the standard gives (indices ascending, then names), `[LegacyOverrideBuiltIns]`, `[LegacyUnenumerableNamedProperties]` and the expando object (the proxy's target holds what script sets).
- [ ] `wrap` gives the proxy for such an interface, and `unwrap_dom` sees through it to the wrapper that holds the DOM object; a test that a method called on the proxy finds its object.
- [ ] `proxyhandler.rs` (1,166 lines; 60 of 75 names missing) and `observablearray.rs` (666 lines) have Boa versions; `DOMProxyShadowsResult` has an answer or is shown to be unneeded.
- [ ] **The cost of a read**, measured: a million reads of `list[i]` through the proxy against a million of a plain property of a wrapper, in a program under `measure/`; the pull request gives the figures and says whether `host-objects` should move up (proposed threshold: a read through the proxy more than 50 times a plain read).
- [ ] Tests in issue 7's build: an indexed getter, a named getter, a setter, a deleter, `in`, `Object.keys` and the key order, `hasOwnProperty`, an out-of-range index, an expando; the proxy's invariants hold (Boa raises `TypeError` otherwise, and no test is allowed to meet that); under `gc-stress`.
- [ ] Markers removed; goldens; the stub count falls.

**Depends on.** 10, 12. **Boa.** Possibly `host-objects`. **Size.** L.

### Issue 21: Step h, iterable, maplike and setlike

**Goal.** 9 `iterable<>` declarations in 9 files, 9 maplike or setlike declarations in 8 files, and the 14 iterator interfaces (in 13 files) that the generator makes for them: 5 for the pair iterables and 9 for the maplike and setlike declarations. The 17 files are the 9 and the 8 together.

**Acceptance criteria.**

- [ ] `CGIterableMethodGenerator` and `CGMaplikeOrSetlikeMethodGenerator` write the methods (`entries`, `keys`, `values`, `forEach`, `size`, `has`, `get`, `set`, `delete`, `clear`, `add`) and `Symbol.iterator`; `iterable.rs` (223 lines) and `like.rs` (237 lines) have Boa versions; the iterator prototype is the realm's `%IteratorPrototype%`.
- [ ] Tests in issue 7's build: `for…of`, spread, the `next()` protocol and its end, `forEach` with `this` and the callback's arguments, a map and a set being changed while iterated, under `gc-stress`.
- [ ] Markers removed; goldens; the stub count falls.

**Depends on.** 10, 15. **Boa.** None. **Size.** M.

### Issue 22: Step g, global interfaces and namespaces

**Goal.** The 8 `[Global]` interfaces and the 6 namespaces (10 declarations).

**Acceptance criteria.**

- [ ] `CGWrapGlobalMethod` and `create_global_object` have Boa counterparts: a realm made with the host's global object and its separate `this` (`Context::create_realm` and the host hooks of the record's table 2.2), `install_world` for it, the interface objects of issue 10 defined on it, its own properties, `JSCLASS_DOM_GLOBAL`'s role. The lazy hooks (`resolve_global`, `enumerate_global`, `may_resolve_global`, `trace_global`) are not used on Boa (D7) and the pull request says what replaced each.
- [ ] Namespaces (`namespace.rs`) with their members and `toStringTag`.
- [ ] A global of each kind that the small set can have is made; `globalThis` is the global; a second world shares no object with the first (the trial's `realms`, with generated globals); workers' and worklets' globals expose what their `[Exposed]` says and nothing else.
- [ ] `Window`'s named properties, `WindowProxy` and `Location` stay stubs marked `6e` (D11). Markers removed; goldens; the stub count falls.

**Depends on.** 10, 13. **Boa.** None before 6e. **Size.** L.

### Issue 23: The milestone's check

**Goal.** Record the figures that the plan's check asks for, and the ones it does not.

**Acceptance criteria.**

- [ ] `milestone-3-check.md`, in this directory, with the table of the plan's check items and the issue and the command or figure that covers each (section 7), and every item that is not met, with the reason. The milestone ends on that table.
- [ ] All 589 files generate with both back ends in one build; `cargo check -p servo-script-bindings --no-default-features --features boa` passes; the test of the engine-independent half passes on the 589 files; the generator tests pass on both back ends.
- [ ] The stub count: zero, except the markers `6a` and `6e`, which are listed with their files.
- [ ] **The size of the Boa output**, by the same script as section 4.2 (`generator_output.py`, extended to the Boa back end), beside SpiderMonkey's 837,204 lines, and the time and memory of the crate's check, and of the check with the SpiderMonkey build for comparison.
- [ ] `generator_features.py` and `names_on_boa.py` are run again; the number of missing names is given.
- [ ] Milestone 4's check gains the items that this milestone cannot meet (a note in section 7): the concrete bindings of `script` compile on Boa; the markers `6a` and `6e` are removed in their milestones.

**Depends on.** 1 to 22. **Boa.** None. **Size.** M.

## 7. Coverage

**The milestone's "Work", item by item.**

| Item of the Work in plan 5 | Issue |
| --- | --- |
| Step a: interfaces, inheritance, constructors, attributes, operations and overloads, constants; numbers, strings, enums, interface types | 8 to 13 |
| Step b: dictionaries, unions, sequences, records, `any`, `object` | 14, 15 |
| Step c: callback functions and callback interfaces | 17 |
| Step d: promises | 18 |
| Step e: array buffers and typed arrays | 19 (and 6a) |
| Step f: indexed and named properties | 20 |
| Step g: global interfaces and namespaces | 22 |
| Step h: iterable, maplike, setlike | 21 |
| Step i: `[LegacyUnforgeable]` and the members that other origins may reach | 16 (the first); the second waits for 6e |
| (not in the plan) The switch, the tests, the context bridge, the back end's skeleton, the crate and its memory files, the test build | 1 to 7 |

**The milestone's "Check", reachable from them.**

| Item of the Check | Issue |
| --- | --- |
| All 589 WebIDL files generate with both back ends in one build | 4 (with stubs), 23 |
| `cargo check -p servo-script-bindings --features boa` passes (with `--no-default-features`, section 3, item 4) | 5 (with markers), 23 |
| The engine-independent half of the output is identical between the back ends (a diff of the trait definitions is empty) | 2, 4, 23 |
| The generator tests of 4.2 pass on both back ends | 2 (text), 7 (running), every step's tests |
| The size of the Boa output is recorded | 23 |

**Order.** 1 and 3 start together. 2 follows 1; 4 follows 2; 5 follows 4. 6 and 7 follow 5 (6 also needs 3, 7 needs 2) and can go side by side. 8 follows 4, 5, 6, 7. Then 9, then 10 and 12 together, then 11, 13 and 14, then 15, 16 and 18 together, 17 and 19, 20 and 21, 22, and 23.

**What milestone 4's check gains.** The concrete bindings (`CGConcreteBindingRoot`, `CGDomObjectWrap`, the lists of `DomTypeHolder`) compile in `script` on Boa; the markers `6a` and `6e` of this milestone are gone from their files; the figures of issue 23, repeated with the real `Node` where they are about size (the plan's table 4.9, "speed and memory").

*Added by issue 23 ([`milestone-3-check.md`](milestone-3-check.md), section 8, which has the detail and the pages):* the generated glue of the real interfaces runs, not only that of the small set (milestone 3 compiles it and has not called it); the size, time and memory of this milestone's check are repeated for `script` (the Boa check of `servo-script-bindings` is 11.8 to 12.4 s and 1.46 GiB, SpiderMonkey's 23.0 to 23.6 s and 2.52 GiB; Boa's output is 459,905 lines against 834,833), with the missing names counted again from 413 of 705; the one stub marked `6a` (`preck/js/src/boa/buffers.rs`, which `stub_count.py` does not read) and the 27 marked `6e` are removed in their milestones; the decision whether the `Window`s of a page share the page world (`global-interfaces.md`); the `function-realm` topic of the fork, for the orchestrator; the changes in `script` that the pages of this milestone name (`throw_dom_exception`, `trace_roots`, `as_ref_slice`, the places that take a pointer before `from_box`, the `DomObject` bounds, `type_id()`, the custom element registry, and the realm creation that calls `define_all_exposed_interfaces`).

**What milestone 5 gets from this.** The output of the Boa back end for all 589 files, a crate that builds on Boa with the count of what is not ported, and a test build that runs generated glue under the stress mode.

## 8. The first slice

None of the generator's code was landed with this document. The first code that follows from it fixes two things that this pull request should not fix before it is read: that the back end is chosen by an argument and `codegen.py` is edited only at hook points (D1, D2), and that the stand-in does not grow SpiderMonkey's glue interface (D4). Both change what every later issue writes.

What lands with the document is the measurement (three scripts in `measure/`) and the two lines that #290 left stale (`rust.rs` and `jsapi.rs`: the doc of `JS_NewObject` and of `JSClassOps::finalize`; the first row of the finding table of `milestone-2.md`), which are words and not behaviour.

**The first issues to start**, in this order of value:

1. **Issue 1**, the switch, and **issue 3**, the context bridge, together. They do not touch each other. Issue 1 is the only issue that edits Servo's file `codegen.py`, so the sooner it merges the fewer conflicts it has with the monthly merge due around 1 January 2027. Issue 3 is the one place where an unsafe design decision has to be taken and explained, and everything that runs glue waits for it.
2. **Issue 2** straight after 1: it is the harness that every later issue's goldens go into.
3. **Issue 9** is the first issue to produce something that runs, and the first slice of glue; it is behind five issues (3, 6, 7, 8 and the chain 1 to 5), so it is not a first slice of this document.

## 9. What was run for this document

All three scripts were run on 12 December 2026 from the root of a checkout of `dev` at `06876d9a`, and their output is the source of every figure above. Python is 3.14 on the host; the generator is run as the build runs it (`PYTHONDONTWRITEBYTECODE=1`). The scripts use the parser that the tree carries; nothing is installed.

```sh
# 1. Which features the 589 files need
python3 docs/design/boa-swap/measure/generator_features.py components/script_bindings

# 2. What the SpiderMonkey back end writes, by class (the second argument is the file
#    css-properties.json from the build output of the `stylo` crate, or a file that holds `{}`
#    to leave out the attributes of CSSStyleProperties that the build adds)
python3 docs/design/boa-swap/measure/generator_output.py components/script_bindings css-properties.json

# 3. Which names that the scripting crates take from `js` exist on Boa. The probe is written to
#    the examples of `preck-js`, and the compiler reads it with Boa's side of the crate (in the
#    team's build container, as /root/browser/build-environment.md describes):
python3 docs/design/boa-swap/measure/names_on_boa.py probe . preck/js/examples/names_probe.rs
cargo check -p preck-js --no-default-features --features boa --example names_probe \
    --message-format=short 2> compiler-output.txt
python3 docs/design/boa-swap/measure/names_on_boa.py report . compiler-output.txt
rm preck/js/examples/names_probe.rs

# 4. The names that the Boa back end of the generator stubs on (issue 4; written to codegen/boa_missing_names.txt
#    after its licence header), and what the Boa back end has not written, in the output of `run.py --engine boa`:
python3 docs/design/boa-swap/measure/names_on_boa.py names . compiler-output.txt
python3 docs/design/boa-swap/measure/stub_count.py <output directory>
```

Results (abridged; the three outputs are the source of every figure above):

```console
$ python3 generator_features.py components/script_bindings
WebIDL files: 589; files for which the generator writes something: 570
…
Interfaces with a [LegacyUnforgeable] member of their own (69), of which not cross-origin: 66
$ python3 generator_output.py components/script_bindings css-properties.json
   780549  generic bindings (Bindings/, compiled in script_bindings)
    34996  concrete bindings (ConcreteBindings/, compiled in script)
…
   837204  total
$ python3 names_on_boa.py report . compiler-output.txt
names: 595; resolve on Boa: 73; do not: 522
…
Names in script_bindings/import.rs, the vocabulary of generated code: 112; missing on Boa: 80, of which 37 are SpiderMonkey's tables and hooks … and 43 are not
Names in the files of script_bindings: 333; missing on Boa: 266
```

Three further facts were read from the code and not measured: the generated bindings are generic over `DomTypes` and compiled inside `script_bindings` (`lib.rs`, the `codegen` module); Boa passes `new.target` as `this` to a native constructor called with `new` and `undefined` to one called without (`core/engine/src/native_function/mod.rs`, `native_function_construct` and `native_function_call`, in the fork at `5174feed`); `JsProxyBuilder`'s traps are plain `NativeFunctionPointer`s (`jsproxy.rs`).

**Not run, and said so:** anything on the Boa back end (it does not exist); the cost of a read through a proxy (issue 20); the bytes of an unforgeable property (issue 16); the compile time and memory of `script_bindings` on Boa (issue 23); the real `Window`, which carries the most. The names that resolve were not checked for what they do, only that they are there; the 37 names counted as SpiderMonkey's machinery are chosen by a pattern in the script (`MACHINERY` in `names_on_boa.py`), and a name that the pattern misses is counted as one that Boa glue may need.
