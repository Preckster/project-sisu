<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 2: wrappers and memory on Boa, broken into issues

- **Status:** proposed; it becomes the breakdown when its pull request is merged
- **Date:** 10 December 2026
- **Issue:** [#112](https://github.com/Preckster/project-sisu/issues/112)
- **Builds on:** [the plan](../boa-swap.md), sections 4.1, 4.7, 5 (milestones 2 and 3) and 7; [decision record 0003](../../decisions/0003-boa-and-wasmtime.md), sections 2 and 4; [the first slice of the stand-in](stand-in-slice-1.md) (#39); [Test262 on our Boa](test262.md) (#38)

The plan gives milestone 2 one paragraph of work and one of check. This document turns them into 18 issues, each one pull request, in the order they can be done, with the changes to Boa that some of them need. It also records what milestone 1 taught that bears on the work, the places where the plan does not hold as written (section 3, with evidence), and the decisions that were made to get from the plan to issues (section 2).

**What was looked at.** `dev` at `47cd6bc`; the fork of Boa `Preckster/boa`, branch `preck-0.22`, at `8098e86`. Source paths without a link are in this repository; paths into Boa are in the fork at that commit. Counts are over the four scripting crates (`components/script`, `script_bindings`, `script_webcrypto`, `script_webgpu`) as in the plan, section 9. One claim of section 3 was tested by running code, [`probe/src/bin/hazards.rs`](probe/src/bin/hazards.rs); section 8 gives the result and the command.

## In brief

| Question | Answer |
| --- | --- |
| What is the milestone, in issues? | Eighteen, in section 5: three changes to Boa (1 to 3), one refactor of the default build (4), two fixes to the stand-in (5, 6), the move of Boa's pin (7), and then the memory model itself (8 to 14), the collector's stress mode (15), the trial's checks (16), the milestone's own check (17) and one conditional change (18). |
| Which come first? | Four can start today, in parallel: 1, 2, 4 and 5. Issue 3 follows 2. Nothing of the model itself (8 onwards) can start before the pin has moved (7), because it needs `Gc::from_ref` from issue 1. |
| Does Boa have to change? | Yes, three new topics for this milestone: `gc-from-ref`, `collector-control` and `gc-external-memory`; and one known topic, `raw-handles`, conditionally. The plan and record 0003 name `collector-control` only; `gc-from-ref` is new, see section 3, item 1. |
| Does the plan hold? | In outline, yes. Seven places do not hold as written or need a decision the plan does not make (section 3). The two that cost most: a handle cannot be made from a plain reference with Boa 0.22, and the milestone's "real `Node` structs" cannot be built before milestone 4. |
| Was a first slice landed? | No. Section 7 says which issue is first and why none was landed with this document. |

## 1. What milestone 1 taught that the milestone uses

| Finding | Where | What it means for milestone 2 | Issue |
| --- | --- | --- | --- |
| *Before #150:* `*mut JSObject` on Boa was a box of the stand-in's own that held a `JsObject`, found again through a table per thread; *since #150* it is the object itself (the fork's topic `raw-handles`). Objects do not move; a class's finalizer is given the dying object's address (the first argument, the `GCContext`, is null). | [stand-in-slice-1.md](stand-in-slice-1.md), rows 1, 3 and 10 | A DOM wrapper reached through `Reflector::get_jsobject` cost a box and a table entry on top of the `JsObject`; the measurement of issue 17 decided to remove them, and issue 18 did ([milestone-2-check.md](milestone-2-check.md), section 11). | 17, 18 |
| `Heap<T>` holds a counted handle next to the value and its `Traceable::trace` does nothing. | stand-in-slice-1.md, row 4; `preck/js/src/boa/gc.rs:509-511` | Right for a `Heap` on the stack or in a `Box`, wrong inside an object that lives in Boa's collector: see section 3, item 3. | 5 |
| `Traceable` is SpiderMonkey's trait, with its signature (`trace(&self, *mut JSTracer)`); the test suite implements it by hand. | stand-in-slice-1.md, row 4; `preck/js-check/tests/heap.rs:36-43` | A struct in Boa's collector needs Boa's `Trace`. One source cannot hold both signatures; section 3, item 4. | 4, 10 |
| `Handle::from_marked_location` and `MutableHandle::set` need the value to sit in a stand-in slot. | stand-in-slice-1.md, row 5 | Handles to fields of DOM objects (`rooted_heap_handle`, `Reflector::get_jsobject`) must point into a `Heap`, which they do. | 9 |
| Boa cannot say which realm an object belongs to; the stand-in records the realm where it made or first saw the object. | stand-in-slice-1.md, row 7 | For DOM wrappers the realm can be recorded by us, in the wrapper's data; for other objects it stays a limit. | 9 |
| The first run on the fork reproduces the upstream totals: 43,759 passed, 8,038 failed, 1,781 ignored, 0 panics of 53,578 (`ours`). | [test262.md](test262.md), sections 3 and 6; Preckster/boa pull request 10 | These are the figures every change to the fork is compared with (issues 1 to 3). The fork's pull request runs the script with `BOA_REPOSITORY`, `BOA_REF` and `BOA_COMMIT` set. | 1, 2, 3 |
| Boa has no `intl` or `temporal` here; the kernels run 7.8 times slower than SpiderMonkey's interpreter as pinned. | record 0003, section 6; plan, 2.5 | Nothing in this milestone depends on either. The pause figures of issue 17 are of a build without them, like the probe's. | 17 |

## 2. Decisions made here

The plan leaves these open or does not see them. They are written down once, so that no issue decides them again.

**D1. The memory model is written in `preck-js`, not in `script_bindings`.** The plan says milestone 2 is "in `preck-js` and `script_bindings`". `script_bindings` cannot be compiled on Boa until milestone 3: its files import items from `js` that the stand-in does not offer yet (`root.rs` alone needs `Handle` from `js::gc`; `trace.rs` needs `CallObjectTracer`, `GCTraceKindToAscii` and `TraceKind`; `permanent_root.rs` needs `AddRawValueRoot` and `RemoveRawValueRoot`; `reflector.rs` needs `AddAssociatedMemory`, `RemoveAssociatedMemory` and `MemoryUse`). Code that cannot be compiled cannot be tested. So the whole model is written once, in a module `js::dom` of `preck-js` (feature `boa` only, in `preck/js/src/boa/dom/`), with its own tests; the files of `script_bindings` (`root.rs`, `dom.rs`, `reflector.rs`, `finalize.rs`, `trace.rs`, `weakref.rs`, `refcounted.rs`, `cell.rs`, `permanent_root.rs`) get thin Boa versions over it in milestone 3 and 4, when the crate builds. This is also what the plan's section 8 says carries over if the fallback is taken: "the collector model and the wrapper table".

**D2. `JSTraceable` is Boa's `Trace` on Boa, and hand-written impls go through one macro.** `script_bindings/lib.rs:107` makes `JSTraceable` an alias of `js::gc::Traceable`. On Boa that name becomes Boa's `Trace`, because only a `Trace` type can be put in a `Gc`. The 44 hand-written impls (section 3, item 4) are rewritten once, in the shape of Boa's own `custom_trace!(this, mark, { mark(&this.field); })`, so that the same text compiles against both traits. On SpiderMonkey the macro expands to the code that is there now. (Issue 4, then 10.)

**D3. `Dom<T>` and `DomRoot<T>` stay two names, with one representation.** A handle outside Boa's heap is a root, and one inside a traced field is not, so the type does not have to say which it is. Keeping both names keeps the source of the 512 `DomRoot::from_ref` and 600 `Dom::from_ref` calls, and of `as_traced` and `as_rooted`, as it is. (Issue 8.)

**D4. The page world's wrapper is made when the object is reflected; other worlds' wrappers are made on first use.** The probe made every wrapper on first use. In Servo, `Reflector::get_jsobject(&self)` takes no context and has 55 call sites, so it cannot create anything; `reflect_dom_object` (`script_bindings/reflector.rs:302`) takes `cx` and can. Lazy creation for the page world would also be possible through `JSContext::get_from_thread()`, which `reflector.rs:252` already uses, and would save one `JsObject` for every node that script never touches. Whether to do that is decided by issue 17's bytes per node, not now. (Issue 9.)

**D5. `crown` on Boa.** The plan leaves open whether to keep the plug-in's rule against unrooted values (4.1, "decided in milestone 2"). Decision: under `boa` the lint `unrooted_must_root` (`support/crown/src/unrooted_must_root.rs`) is not run, because it forbids what is legal on Boa: a `Dom<T>` (marked `must_root`) as a function argument or as a local that is not bound by `let`, `for` or `match` (its own documentation, lines 31-40); on Boa a `Dom<T>` is a handle like any other. The lints `trace_in_no_trace`, `jscontext_first_arg` and `manual_domstring_new` do not depend on the engine and stay. The guard against forgotten traces becomes the count of live DOM objects at teardown (issue 14) and the derive's own compile-time assertion that a `#[no_trace]` field is not traceable (`components/jstraceable_derive/lib.rs`, `assert_not_impl_traceable`), which issue 10 keeps. Running `crown` itself on a Boa build needs the scripting crates to build on it, so that part waits for milestone 4.

**D6. Few places name `boa_gc`.** Today three files do: `preck/js/src/boa/gc.rs`, `object.rs` (the pointers: the data of a class, and the strings that were handed out) and `rust.rs` (the two calls of `force_collect` behind `JS_GC`). The new code adds `preck/js/src/boa/dom/`, and nothing else. Record 0003 says that a Boa release that replaces `boa_gc` needs a decision record of its own and "redoing milestone 2 on the new model or keeping the present collector in our fork". The less of `preck-js` that names the collector, the smaller either choice is. Every issue from 8 on has this as a criterion, checked by `grep -rl boa_gc preck/ --include='*.rs'`, which lists those four places and no other (issue 18 may shorten the list).

**D7. The fork's topics go in one after another, and the pin moves once.** Record 0003, section 4, allows a move "to a newer commit of the same branch" with the pull requests of the fork as evidence. Three topics make three pull requests in the fork and one in this repository (issue 7), not three pin moves.

**D8. Real `Node` structs are measured in milestone 4.** See section 3, item 2. Milestone 2 measures a model with the same field types and size.

## 3. Where the plan does not hold as written

Each item says what the plan says, what was found, the evidence, and what changes.

**1. A handle cannot be made from a plain reference (plan, 4.1, "On Boa").** The plan says `Dom<T>` becomes one handle and `DomRoot<T>` a clone of it. Servo makes both from references: `Dom::from_ref(&T)` 600 times and `DomRoot::from_ref(&T)` 512 times (occurrences over the four crates, counted with `git grep -h -o -E '(^|[^A-Za-z_])Dom::from_ref'` and `git grep -h -o 'DomRoot::from_ref'`, which leaves out the 33 of `UnrootedDom::from_ref`), in every method that hands out `self` (`script_bindings/root.rs:198`, `:328`), and `WeakRef::root` and `Trusted::root` do the same (`weakref.rs`, `refcounted.rs:116`). A `Gc<T>` is a pointer to a `GcBox<T>`, not to the `T` (`core/gc/src/pointers/gc.rs:155-158`). The `GcBox` is `#[repr(C)]` with a header, a table pointer and then the value, and its fields are private (`core/gc/src/internals/gc_box.rs:5-12`), so nothing public gets from `&T` back to the handle. `Gc::from_raw` wants a pointer to the `GcBox`. The only ways round it are to store a second pointer to the allocation in every DOM object (8 bytes each) or to compute the offset ourselves from a layout that Boa does not promise. [`hazards.rs`](probe/src/bin/hazards.rs) measures that offset, 16 bytes for any alignment up to 16, which agrees with the plan's 16-byte rule and shows how small the change is. *What changes:* a new topic of the fork, `gc-from-ref` (issue 1), which gives the offset to Boa's own code, where it belongs. It is not among the four in the plan or the six in record 0003.

**2. "A tree of 100,000 and of 1,000,000 real `Node` structs" cannot be built in milestone 2 (plan, milestone 2, Check).** `Node` is in `components/script`, and so is everything it holds: `owner_doc: MutNullableDom<Document>`, `rare_data: DomRefCell<Option<Box<NodeRareData>>>`, an `EventTarget` and more (`script/dom/node/node.rs:135-173`). That crate builds on Boa at milestone 4. Today's size test goes through the same crate (`tests/unit/script/size_of.rs` uses `script::test::size_of`; `Node` is 136 bytes and `EventTarget` 32 there). The plan's own table of tests (4.9) agrees: pictures come at milestone 4. *What changes:* issue 17 measures a model with the fields of `Node` in the same types (five `MutNullableDom<Node>`, one `MutNullableDom<Document>`, a rare-data box, three `Cell`s, a boxed layout slot, an event-target parent), which is 136 bytes today with the reflector inside the event target, and the model's size is printed next to that figure. Issue 17's figures are repeated with the real struct in milestone 4, which gets that as an item of its check. The `size_of.rs` assertions for Boa are written in milestone 4 too.

**3. "Rooting becomes automatic" is not true of the slice's `Heap<T>` (plan, 4.1; stand-in, row 4).** Boa decides what is a root by counting: a handle is a root when its count of owners is higher than the count of owners found while tracing the heap's own objects (`core/gc/src/internals/gc_header.rs:108-110`, `core/gc/src/lib.rs:280-295`). A handle that sits in a heap object but is not reported by the object's `Trace` is therefore a root, and what it points at is never freed. The probe shows this for `Dom` (checks 14 and 15, "a leak and not a dangling pointer"). The stand-in's `Heap<T>` is exactly that: it holds a counted handle and `Traceable for Heap` reports nothing (`preck/js/src/boa/gc.rs:508-511`: "a `Heap` holds its own counted handle, so there is nothing to report"). That is right on the stack or in a `Box`; in a DOM object that lives in the collector, as the plan wants, any cycle through a `Heap` is a leak that no collection ends. Servo has 130 `Heap<` in 67 files. *What changes:* issue 5, before any DOM object is placed in the collector.

**4. The derive is not enough for `JSTraceable` (plan, 4.1).** The plan says "the derive in `components/jstraceable_derive` (194 lines) writes the impl". The derive writes the impl of every struct that has `#[derive(JSTraceable)]`, and it writes SpiderMonkey's signature (`unsafe fn trace(&self, tracer: *mut js::jsapi::JSTracer)`, `jstraceable_derive/lib.rs`, the `tokens` block). Beside that there are 44 hand-written `unsafe impl … Traceable for` in 17 files (`grep -rE 'unsafe impl[^{]*(JSTraceable|Traceable|CustomTraceable) for'`): in `script_bindings` `cell.rs`, `refcounted.rs`, `reflector.rs`, `root.rs`, `tasks.rs`, `trace.rs`, `weakref.rs`; in `script` `dom/bindings/root.rs`, `trace.rs` and `weakref.rs`, `dom/element/attributes/storage.rs`, `dom/macros.rs`, `dom/range/range.rs`, `dom/servoparser/prefetch.rs`, `dom/window/window.rs`, `dom/worklet/worklet.rs` and `runtime/job_queue.rs`. Boa's trait has three methods (`trace`, `trace_non_roots`, `run_finalizer`) and a different tracer type (`core/gc/src/trace.rs`), and needs `Finalize` as well. *What changes:* the one macro of D2 (issue 4 in the default build, issue 10 for Boa), which edits 17 Servo files once; that is a new place for merge conflicts and is flagged in the issue.

**5. A handle must be reached by exactly one traced path (plan, 4.1; the probe's cycle check).** `non_root_count` counts every visit, and a handle visited twice is counted twice, up to the number of owners (`gc_header.rs:40-62`, "`non_root_count` must not exceed `ref_count`"). If the handle is held once, inside something shared, and a second real owner exists (the stack, a `rooted!`), two traced visits make the counts equal and the real owner is no longer seen. [`hazards.rs`](probe/src/bin/hazards.rs) builds exactly that, with an `Rc<Gc<T>>` traced from two heap objects and one more handle on the stack: with one owner the target survives, with two it is freed while the stack still holds it (section 8). The plan's cycle check does not touch this. In Servo's code the shape that could do it is a shared owner that is traced from each of its owners: `ServoArc<T: JSTraceable>` is (`script_bindings/trace.rs:131`); `Rc` is not traced anywhere, which is why `Rc` fields carry `#[no_trace]`. *What changes:* a rule for issue 10 (a shared owner of handles is traced from one place only), an audit of the `ServoArc`, `RwLock` and `AtomicRefCell` fields that hold a `Dom` (listed in the pull request), and the stress mode of issue 15, which is the only thing that would find a violation we did not think of.

**6. Collector control is more than a threshold (plan, 4.1, "When the collector runs").** The plan says Boa has no way to say how much Rust memory hangs off an object and its threshold cannot be set. Both are true (`core/gc/src/lib.rs:63`, "TODO: Add a configure later"; `:131-146`, which counts only `size_of::<GcBox<T>>`). But the plan's check wants "the mode that collects at every allocation", and a threshold of 0 would not give it: after each collection, `manage_state` raises the threshold to 100/70 of what is still allocated (`lib.rs:188-200`), so the next allocation does not collect. Stress mode needs the growth rule switched off as well. Two more things come from reading `Trusted` and the thread's end: Boa has no callback before or after a collection (Servo has three, `script/runtime/script_runtime.rs:614-634`, one of which traces `Trusted`'s table), and the heap is torn down by a destructor at an unspecified point among the thread's other destructors (`core/gc/src/lib.rs:89`, the probe's crash at thread exit, plan 4.1). *What changes:* `collector-control` (issue 2) has four parts, not one: threshold, growth switch, counters, and a shutdown the caller can time; external memory is a separate topic (`gc-external-memory`, issue 3), because it changes what the heap counts and the other does not. A callback is not proposed: `Trusted` is swept by us instead (issue 13). Milestone 5 may need one for `debug_gc_callback`; it is a fourth candidate topic, noted here so that it is not lost.

**7. The phase 0 trial is not in the repository (plan, milestone 2, Check).** The check names "checks of what phase 0's trial covered (inheritance, wrapper identity, events, collection, jobs, realms and proxies)". `ROADMAP.md:52` describes the trial as a 570-line program with 18 checks. Neither the program nor a list of its checks is in the repository (no file under `docs/` or `preck/` mentions it besides these two sentences). The probe's 16 checks are a different set (the plan, 2.5). *What changes:* issue 16 writes the trial's checks from the seven areas, as tests, and says in its pull request which of the probe's 16 each one repeats. The 18 is not reproducible and is not claimed.

**Not a contradiction, but worth saying:**

- `Dom<T>` and `Option<Dom<T>>` can be 8 bytes, as the plan says: `Gc<T>` is a `NonNull` and a `PhantomData` (`pointers/gc.rs:155-158`). The same `PhantomData<Rc<T>>` makes it neither `Send` nor `Sync`. The plan's debug assertion against cloning a handle on another thread (4.1, "Layout must not touch handles") is therefore a compile-time fact for handles, and what remains is code that has an `unsafe impl Send` of its own; milestone 4's reference tests run with the plan's assertion for that.
- Each object in the collector costs 16 bytes more than a `Box` (the header, 8 bytes, and the table pointer, 8), and 8 bytes in the collector's list (`lib.rs:141`), and the wrapper is a `JsObject` of its own. The plan's "same 8 bytes" is about the handle. Issue 17 measures the total.
- `DomSlice::as_ref_slice` (`script_bindings/root.rs:466-480`, 19 uses) transmutes `[Dom<T>]` to `[&T]`, which assumes that a `Dom<T>` points at the value. A handle that points at the `GcBox` does not. Issue 8 decides between the two representations by measurement; `Dom<T>` as a pointer to the value, with `gc-from-ref`'s offset applied on clone, drop and trace, would keep `as_ref_slice`, `Dom::as_ptr` and `LayoutDom` as they are. *Decided in issue 8: a `Gc<T>`. The measurement and what it costs `as_ref_slice` are in [dom-handles.md](dom-handles.md), section 2.*

## 4. Changes to Boa

The rules are those of record 0003, section 2: one topic per change, commits starting with `[topic]`, a row in `PRECK.md` in the same commit, a pull request in `Preckster/boa` into `preck-0.22` with the Test262 totals and Boa's own tests, signed-off commits. **Nothing is opened, commented on or reacted to in `boa-dev` or `bytecodealliance`.** The orchestrator files the three issues below in `Preckster/boa`; the developer works from them.

| Topic | What it does | Needed by | Offerable upstream (the owner's decision, record 0003, questions 2 and 3) | In record 0003? |
| --- | --- | --- | --- | --- |
| `gc-from-ref` | A function that makes a counted handle from a reference to the value inside a `Gc` allocation | Issues 8 to 14 | In principle, yes: it is not specific to a browser | **New** |
| `collector-control` | Threshold, growth switch, counters and a timed shutdown for the thread's heap | Issues 14, 15, 17 | No: Boa's maintainers have declined it for this collector, which they intend to replace ([record 0003, section 2](../../decisions/0003-boa-and-wasmtime.md#boas-collector-is-to-be-replaced-and-that-touches-the-plan)) | Yes, as one topic with external memory; **narrowed** here |
| `gc-external-memory` | Adds and subtracts bytes that the collector counts for an allocation | Issue 9 (the `Reflector`'s associated memory), 17 | No, for the same reason | **New**, split from `collector-control` |
| `raw-handles` | `*mut JSObject` from `JsObject` and back, and the same for symbols and big integers | Issue 18, if the measurement says so | Yes (record 0003) | Yes |

**How each goes through the fork.**

1. The orchestrator files an issue in `Preckster/boa` per topic, with the goal and the acceptance criteria of issues 1 to 3 below, and the developer is assigned.
2. The developer clones the fork, cuts `topic/<name>` from `preck-0.22`, and makes the commits (`[gc-from-ref] …`), the row in `PRECK.md` and the tests, in new files where the change allows it. Edits to Boa's own files are kept to the lines that declare and export the new module and the fields it must reach.
3. A pull request in the fork, `--repo Preckster/boa --base preck-0.22`, never at the parent: record 0003, section 5, item 6, says why. It gives the Test262 `ours` totals, from `bash docs/design/boa-swap/measure/run_test262.sh <directory> ours` with `BOA_REPOSITORY=https://github.com/Preckster/boa.git`, `BOA_REF=topic/<name>` and `BOA_COMMIT=<full id>`, and the result of `cargo test -p boa_gc`. The totals must equal 43,759 passed, 8,038 failed, 1,781 ignored, 0 panics of 53,578, or the difference is explained.
4. After all three are merged, issue 7 moves the pin once, with the evidence of record 0003, section 4.

**What the new collector does to this.** Boa's project is building one in `boa-dev/oscars` whose handles are "rooted", with collection only at safepoints (record 0003, section 2). Three things in this milestone assume the present one: counting roots (issue 8's handles, issue 5), allocation as the trigger (issue 15) and the three topics. A release that replaces `boa_gc` is not taken by moving the pin; it needs its own record, and the work of this milestone that would be redone is limited by D6 to the files it lists and the three topics. The plan's first observation of a wall (plan, section 8) is read from issues 15 and 17: if the stress mode and the teardown count cannot both pass on this collector, the question is the plan's, not these issues'.

## 5. The issues

Eighteen, in the order they can be done. "Depends on" names issues of this list. Where an issue says "both engines", it means the test suite `preck/js-check`, built once with each feature as in `stand-in-slice-1.md`. Every pull request of this repository passes the six checks, has signed-off commits, and says in its text how to repeat what it ran. The commands are in [`stand-in-slice-1.md`](stand-in-slice-1.md), "How to run it"; tests specific to Boa are `cargo test -p preck-js --no-default-features --features boa`.

### Issue 1 (fork): topic `gc-from-ref`: a handle from a reference to the value

**Goal.** Let code that holds `&T`, got by dereferencing a `Gc<T>`, get a counted handle to the same allocation. Servo does this about 1,100 times: 512 `DomRoot::from_ref` and 600 `Dom::from_ref` (section 3, item 1).

**Acceptance criteria.**

- [ ] `boa_gc` offers an `unsafe` function from `&T` to `Gc<T>`, in a new file. It counts the new handle as `Clone` does.
- [ ] It works when `T` is the parent type of the allocation's real type, reached through `Gc::cast_unchecked`: the test makes a `#[repr(C)]` struct with a parent as first field, upcasts, and gets a handle through `&Parent` that keeps the allocation alive through a collection after the original handles are dropped.
- [ ] A compile-time assertion refuses `T` with an alignment above 16, with a test that shows the message. The tests cover alignments 1, 8 and 16.
- [ ] No existing function of Boa changes behaviour; the diff to existing files is the lines that declare and export the module and nothing else. No Cargo feature.
- [ ] A row in `PRECK.md`, state "ours only; not offered".
- [ ] The pull request in the fork gives the Test262 `ours` totals (equal to the baseline) and `cargo test -p boa_gc`.

**Depends on.** Nothing. **Boa.** This is the change.

### Issue 2 (fork): topic `collector-control`: threshold, growth, counters, shutdown

**Goal.** Give the embedder what stress mode, the pause measurement and orderly shutdown need (section 3, item 6).

**Acceptance criteria.**

- [ ] On the calling thread's heap: set the threshold in bytes; switch the growth rule of `manage_state` (`lib.rs:188-200`) off and on; read the bytes allocated, the number of collections and the number of live allocations; and `shutdown()`, which does what dropping the heap does now (`dump`) at the moment the caller chooses, and leaves the heap empty and usable.
- [ ] A test with threshold 0 and the growth rule off shows one collection per allocation over 1,000 `Gc::new` calls (the counter says so).
- [ ] With none of the new functions called, behaviour is as in 0.22.0: a test records the number of collections for a fixed allocation pattern, measured on the commit before the change, and compares.
- [ ] A test of `shutdown()`: an object whose `Drop` uses a thread-local; ending the thread after `shutdown()` does not panic or crash; the same object without the call is shown to be the case the plan's 4.1 describes, in a comment, not in a failing test.
- [ ] No Cargo feature: the hot path (`bytes_allocated > threshold`) is unchanged. The pull request says so, with the diff.
- [ ] A row in `PRECK.md`, state "ours only; not offered", with the sentence of record 0003 about the new collector. Test262 totals and `cargo test -p boa_gc` as in issue 1.

**Depends on.** Nothing. **Boa.** This is the change.

### Issue 3 (fork): topic `gc-external-memory`: bytes that the collector should count

**Goal.** The equivalent of SpiderMonkey's `AddAssociatedMemory` and `RemoveAssociatedMemory` (`script_bindings/reflector.rs`, 7 uses, and `AssociatedMemory` in 25 places): a page holding large Rust-side buffers must not be collected too rarely.

**Acceptance criteria.**

- [ ] Functions to add and to subtract a number of bytes from the thread's `bytes_allocated`; subtraction saturates at zero.
- [ ] A test using the counters of issue 2: one object, 10 MiB added, and the next `Gc::new` runs a collection (the counter rises by one); the same without the addition does not.
- [ ] `PRECK.md` says what the growth rule does with external bytes still held after a collection (it raises the threshold, `lib.rs:191-199`), and a test shows it.
- [ ] Nothing else in Boa changes; no Cargo feature. Test262 totals and `cargo test -p boa_gc` as in issue 1.

**Depends on.** 2. **Boa.** This is the change.

### Issue 4: Hand-written trace impls go through one macro

**Goal.** Make the 44 hand-written impls (section 3, item 4) compile against either engine's trait, without changing what the default build does.

**Acceptance criteria.**

- [ ] `preck-js` under both features has `js::custom_trace!(this, mark, { mark(&this.a); … })`, the same shape as Boa's macro (`core/gc/src/trace.rs`, `custom_trace!`). Under `spidermonkey` it expands to `unsafe fn trace(&self, tracer: *mut JSTracer)` with `mark(x)` calling `x.trace(tracer)`; under `boa` it has the same expansion for now, on the stand-in's `Traceable` (issue 10 changes that).
- [ ] All 44 impls use it, or the pull request lists each one that cannot, with the reason; those stay as files that get a Boa version in issue 10 (the impls for html5ever's `TreeBuilder` and `Tokenizer` in `script_bindings/trace.rs` call back through a tracer of html5ever's and are the likely ones).
- [ ] The default build is unchanged: `./mach build` and `./mach test-unit` pass; the build-check page renders byte for byte as before; `./mach test-tidy --no-progress --all` and `cargo deny --locked --all-features check` pass. The expansion of the macro for three of the impls is shown to read the same fields in the same order as the code it replaced.
- [ ] `preck/js-check/tests/heap.rs` uses the macro for its hand-written impl and passes under both features.
- [ ] The pull request lists the 17 Servo files it changes, says that this widens the surface for the monthly merge (plan, R8), and gives the number of lines changed in each.

**Depends on.** Nothing. **Boa.** None.

### Issue 5: `Heap<T>` and the rooting slots report their handles

**Goal.** Fix the stand-in so that a `Heap` inside an object in Boa's collector is not a root (section 3, item 3).

**Acceptance criteria.**

- [ ] Under `boa`, `Heap<T>`, `Rooted<T>` and `Keep` implement Boa's `Trace`: they report the one counted handle they hold (`trace`, `trace_non_roots`, `run_finalizer`). `Traceable` as the stand-in has it stays, so that code written for SpiderMonkey still compiles.
- [ ] A test in `preck/js/tests/` (Boa only): an object in the collector with a `Heap<*mut JSObject>` field whose target holds a reference back to it is freed after its outside handles are dropped and a collection runs, counted by a canary that records its drop. The same with the `Heap` in a `Box` outside the collector is not freed (it is a root there), and a `rooted!` value on the stack keeps its object through a collection and is freed after its scope.
- [ ] The test suite of #39 still passes under both engines, unchanged.
- [ ] The functions of `JSTracer`, `Traceable` and `Heap::trace` that Servo's files call (`trace_object`, `CallObjectTracer`, `GCTraceKindToAscii`, `TraceKind`, from `script_bindings/trace.rs`) exist under `boa` as no-ops that say so, so that milestone 3's files compile; each is listed in the pull request.

**Depends on.** Nothing. **Boa.** None.

### Issue 6: Rooted containers and permanent roots on Boa

**Goal.** The remaining rooting names that the memory files import: `RootedTraceableBox` (248 uses in 61 files), `rooted_vec!` and `RootedVec` (47 and 26 uses), and the raw value roots of `permanent_root.rs` (`AddRawValueRoot`, `RemoveRawValueRoot`).

**Acceptance criteria.**

- [ ] Each is offered at the path where `mozjs` has it, under `boa`, as a plain owner (a box, a vector, a leaked slot), which is a root by being outside the heap.
- [ ] A test for each, in the suite for both engines where the names allow it: the value survives a collection while the container is alive and is freed after it is dropped; the permanent root survives until it is removed.
- [ ] The pull request lists each place where SpiderMonkey's behaviour is not matched, as #39 did.

**Depends on.** 5. **Boa.** None.

### Issue 7: Move Boa to the commit with issues 1 to 3

**Goal.** One move of the pin, as record 0003, section 4, describes.

**Acceptance criteria.**

- [ ] The pull request only changes the two `rev` entries in the root `Cargo.toml`, what `Cargo.lock` needs for them, and `deny.toml` if the duplicates changed; its title is `Move Boa to <short id>`.
- [ ] Its text has the three pull requests of the fork, the Test262 totals before and after, the both-engines tests passing under each feature, and `cargo deny --locked --all-features check`.
- [ ] Record 0003's table of changes (section 2) gets rows for `gc-from-ref` and `gc-external-memory`, and the row of `collector-control` says what it does now; the record's "Six topics" becomes eight. That is the only edit to the record.

**Depends on.** 1, 2, 3. **Boa.** None.

### Issue 8: `js::dom`, part 1: the handles

**Goal.** `Dom<T>` and `DomRoot<T>` on Boa: allocation, references, inheritance, equality, size.

**Acceptance criteria.**

- [ ] A module `js::dom` under `boa` in `preck/js/src/boa/dom/` with `Dom<T>` and `DomRoot<T>` (D3), `Dom::new`, `from_ref`, `as_rooted`, `as_traced`, `as_ptr`, `upcast` and `downcast` (by an `unsafe` trait that the macro of issue 10 implements for a struct whose first field is its parent, `#[repr(C)]`), `Clone`, `PartialEq`, `Eq`, `Hash` and `Deref`: the methods of `Dom` and `DomRoot` in `script_bindings/root.rs`, each named in the pull request with its Servo counterpart.
- [ ] Decision, with a measurement in the pull request: `Dom<T>` holds a `Gc<T>` (the plan) or a pointer to the value (section 3, last item). The measurement is the cost of 10 million clone-and-drop pairs and of the same number of derefs. Whichever is chosen, `DomSlice::as_ref_slice` has a counterpart or is shown to be unneeded on Boa.
- [ ] `size_of::<Dom<T>>() == 8`, `size_of::<Option<Dom<T>>>() == 8` and the same for `DomRoot<T>`, for a `T` of alignment 8 and of 16, asserted at compile time. A struct with alignment above 16 does not compile as a DOM object, with a test showing the message.
- [ ] `Dom<T>` and `DomRoot<T>` are neither `Send` nor `Sync`, asserted at compile time.
- [ ] The probe's checks 11 to 15 are unit tests under `preck/js/tests/`: an object held only as `Dom<Node>` is traced as the `Element` it is; a `Dom<Node>` read as its `Element`; dropping the last traced reference frees the target; an untraced `Dom` keeps its target alive and clearing it lets it go (check 16, the cycle, needs wrappers and is issue 9's).
- [ ] A live-object counter (a thread-local count, up in `Dom::new` and down in the allocation's `Drop`; on in debug and test builds, off in release, behind a feature of `preck-js` so that its cost can be measured) with a test.
- [ ] No file outside the list of D6 names `boa_gc`.

**Depends on.** 7. **Boa.** Uses `gc-from-ref`.

### Issue 9: `js::dom`, part 2: wrappers, worlds and the `Reflector`

**Goal.** One wrapper per world for each DOM object, as plan 4.1 and 4.7 describe, behind `Reflector`.

**Acceptance criteria.**

- [ ] `Reflector<T>` on Boa holds the page world's wrapper (made when the object is reflected, D4) and a small table for the other worlds, a `proto_id`, and the associated-memory size. Its API is that of `script_bindings/reflector.rs`: `get_jsobject()` returning a `HandleObject`, `proto_id()`, `rootable()`, `rust_size`, `update_memory_size`. `update_memory_size` and `drop_memory` call `gc-external-memory`; a test shows that raising the size to 10 MiB makes the next allocation collect.
- [ ] A world is a realm with host data (its number, its `Node` prototype, its document), as in the probe; `wrap(dom, cx)` returns the wrapper for the world of the current realm. The wrapper's data holds the handle and the realm it was made in, so that `AutoRealm::new` on a wrapper enters the right one (stand-in, row 7), with a test on a wrapper made in the second world.
- [ ] `MaybeUnreflectedDom::from_box` and `from_rc` have counterparts that move the value into the collector (`Dom::new`); the pull request says that a pointer taken to the box before this is no longer valid, and lists the places in `script` that take one (a search of `from_box` and `Box::into_raw` over the four crates).
- [ ] The probe's checks 1 to 10 and 16 are unit tests: wrapper identity within a world and difference across worlds; properties and globals not shared; patched prototypes not reaching the other world; a DOM change seen in both; a wrapper with no script reference keeping its properties; an object out of the tree alive while one world holds its wrapper, and freed with both wrappers when none does; the cycle.
- [ ] A test that makes three worlds, not two.
- [ ] `get_jsobject()` is not null after reflecting, in the page world, with no `cx` in the call (D4).
- [ ] No file outside the list of D6 names `boa_gc`.

**Depends on.** 5, 8. **Boa.** Uses `gc-external-memory`.

### Issue 10: `JSTraceable`, `#[no_trace]` and `#[dom_struct]` write Boa's `Trace`

**Goal.** The structs that carry `JSTraceable` (635 mentions in 258 files) and the 613 `#[dom_struct]`s compile on Boa from the same source (plan, 4.1; D2).

**Acceptance criteria.**

- [ ] `js::custom_trace!` under `boa` forwards to Boa's, and `js::gc::Traceable` is Boa's `Trace` (D2). `preck/js-check/tests/heap.rs`, which uses the macro since issue 4, passes under both engines.
- [ ] `#[derive(JSTraceable)]` writes an impl that both engines accept, with `Finalize` where Boa needs it. Either the derive's output goes through `js::custom_trace!`, so that the proc-macro crate needs no feature, or the derive crate gets a feature; the pull request says which and why. Under `spidermonkey` the output traces the same fields in the same order as before, shown on three structs, and `./mach build`, `./mach test-unit` and the build-check page are as before.
- [ ] `#[no_trace]` and `#[custom_trace]` keep their meaning, and the compile-time assertion that a `#[no_trace]` type is not traceable stays (D5), shown by a test that does not compile.
- [ ] `#[dom_struct]` under `boa` writes what it writes now, `#[repr(C)]` and the `Reflector` first field included, plus the compile-time assertion that the alignment is at most 16 and that the parent sits at offset 0; the macro's own unit tests (`dom_struct/lib.rs:89` and following) pass for both.
- [ ] The impls that issue 4 left as files get Boa versions, split by feature.
- [ ] The audit of section 3, item 5 is in the pull request: every `ServoArc`, `RwLock` and `AtomicRefCell` field that holds a `Dom`, and for each, that it is traced from one place.
- [ ] A test crate under `preck/` defines four DOM-shaped structs with the real macros (a node, an element deriving from it, a document, an event target) and the probe's inheritance checks run on them under `boa`.

**Depends on.** 4, 5, 8. **Boa.** None.

### Issue 11: `MutNullableDom<T>`, `MutDom<T>`, `DomOnceCell` and `DomRefCell`

**Goal.** The cells that DOM objects keep their references in (342 `MutNullableDom<`, 575 `DomRefCell<`).

**Acceptance criteria.**

- [ ] The methods of `script_bindings/dom.rs` (`MutDom`, `MutNullableDom`: `new`, `set`, `get`, `get_unrooted`, `or_init`, `take`, `clear`, `if_is_some`, `as_ref_unsafe`) and of `cell.rs` and `DomOnceCell` exist under `js::dom`, traced through Boa's `Trace`.
- [ ] A collection runs while a `DomRefCell` is borrowed mutably, and while a `MutNullableDom` is being initialised by `or_init`: what the cell holds is still alive afterwards. If this needs a rule (the cell is traced by reading its contents without the borrow flag, as SpiderMonkey's tracing does), the pull request says so, with the test.
- [ ] A tree of linked nodes through `MutNullableDom` (parent, first child, next sibling) is built, partly detached and collected: what is detached is freed and what is attached is not.
- [ ] `UnrootedDom<'a, T>` (292 uses) works as it is, over the new handles, and still borrows the `NoGC` token: shown by a test that does not compile if a collection is requested while one is alive.

**Depends on.** 8, 10. **Boa.** None.

### Issue 12: Weak references

**Goal.** `WeakRef<T>`, `MutableWeakRef` and the other weak users (180 occurrences) on Boa's `WeakGc`.

**Acceptance criteria.**

- [ ] `WeakRef<T>` is made from `&T` with `downgrade`, and has `root`, `unrooted`, `is_alive`, `PartialEq` and `Hash` as `script_bindings/weakref.rs` has them. On SpiderMonkey's side only an `Rc`-allocated type is weak-referenceable (`weakref.rs:19-37`); on Boa every DOM object can be, and the pull request says whether `WeakReferenceable` is kept as a marker.
- [ ] Tests: a weak reference to an object that is held is alive and rooted to a new handle; after the last strong handle is dropped and a collection runs it is dead and `root()` returns none; a dead reference does not come back to life; the weak reference of a wrapper does not keep its object alive; a cycle with a weak edge is collected.
- [ ] The cost is measured and put in the pull request: bytes and time for 100,000 weak references, because each is an ephemeron in the collector's list (`pointers/gc.rs`, `new_cyclic`).
- [ ] `WeakRangeVec` (`script/dom/range/range.rs:1484`) has a Boa version or is shown to need none.

**Depends on.** 8, 10. **Boa.** None.

### Issue 13: `Trusted<T>`

**Goal.** A reference that may cross threads and keeps its object alive (79 uses in 36 files), without a callback from the collector.

**Acceptance criteria.**

- [ ] `Trusted<T>` keeps its design (a table on the owning thread; the `Arc` count decides): `new`, `root`, `Clone`, `Send`. The table holds strong handles, which are roots because the table is outside the heap.
- [ ] The table is swept by us, not by the collector: when an entry's count reaches zero on any thread, the owning thread is told (a flag or message) and drops the handle on the next sweep, which runs at each `Trusted::new` and at each turn of the event loop, through a function that the script thread calls. A handle is never dropped on another thread (it is not `Send`).
- [ ] Tests with threads: an object held by a `Trusted` sent to another thread survives collections on the owning thread; the last `Trusted` dropped on the other thread frees the object within one sweep after it; `root()` on the wrong thread panics, as the current code asserts (`script_bindings/refcounted.rs:110-115`).
- [ ] The table is empty after `shutdown` (issue 14 completes this).

**Depends on.** 8, 10. **Boa.** None. (A callback before collection would make the sweep unnecessary; it is not proposed, section 3, item 6.)

### Issue 14: Orderly shutdown of a thread, and the teardown count

**Goal.** A script thread ends with no DOM object alive and no crash (plan, 4.1, "Leaving a thread in order"; the milestone's last check).

**Acceptance criteria.**

- [ ] One function that a thread calls before it ends: it drops the thread's tables (`Trusted`'s, the worlds'), runs a collection, calls `collector-control`'s `shutdown()`, and reports the live-object count of issue 8.
- [ ] A test mode in which a count above zero at that point fails the test, naming the type of each live object (a registry of type names kept in debug builds).
- [ ] A regression test for the crash the probe found: a DOM object whose `Drop` uses a thread-local, on a thread that ends without calling the function, is shown to fail as described in the plan, and with the call is clean. Servo's own guard against touching DOM objects from `Drop` during shutdown (`script_bindings/inheritance.rs`, the comment in `Castable::is`) is kept and has a test.
- [ ] A test that makes a leak on purpose (an untraced `Dom`, as in probe check 14) and shows that the count names its type.
- [ ] The live-object count is zero at the end of every test of issues 8 to 13, checked by a helper that all of them use.

**Depends on.** 2, 9, 11, 12, 13. **Boa.** Uses `collector-control`.

### Issue 15: Collect at every allocation

**Goal.** The mode that the milestone's check names, and every earlier test run in it.

**Acceptance criteria.**

- [ ] A function and a Cargo feature of `preck-js` (`gc-stress`) that set threshold 0 with the growth rule off (issue 2); test binaries of issues 5 to 14 run in it with one command, `cargo test -p preck-js --no-default-features --features boa,gc-stress`, and all pass; the pull request gives the time compared with the normal run.
- [ ] A test that proves the mode is on: the number of collections after N allocations is N or more.
- [ ] Every failure found in the mode is a bug of the code under test, fixed in this pull request, or is listed with its cause. A passing run that finds nothing is not believed until the mode has been run against two deliberately broken versions (a trace that forgets a field; a `Heap` that is not reported), each of which fails some test, as #39 did.
- [ ] The first observation of the plan's section 8 ("the memory model cannot be made sound on Boa's collector") is stated in the pull request as true or not, on this evidence.

**Depends on.** 2, 5, 6, 9, 10, 11, 12, 13, 14. **Boa.** Uses `collector-control`.

### Issue 16: The trial's checks as unit tests

**Goal.** Cover what the phase 0 trial covered (section 3, item 7): inheritance, wrapper identity, events, collection, jobs, realms and proxies.

**Acceptance criteria.**

- [ ] A test crate under `preck/` with a model DOM written with the real macros of issue 10 (event target, node, element, document), run in a Boa context, with one test per area, each named for the area, and a table in the pull request saying for each which of the probe's 16 checks it repeats and what it adds.
- [ ] *Inheritance*: upcast and downcast through three levels, and a method resolved on a parent's prototype from a child's wrapper. *Wrapper identity*: the same object, the same wrapper, across a collection. *Events*: a listener registered from script (a JavaScript function held in a `Heap`) is called by a dispatch written in Rust, with `this` and the argument right, survives a collection, and is freed with the target. *Collection*: a mixed tree collected as in issue 11, and the same under stress (issue 15). *Jobs*: a promise job queued from a native method runs at the checkpoint, through a `JobExecutor` of ours, and an unhandled rejection reaches the host hook. *Realms*: two worlds on one model. *Proxies*: a `JsProxyBuilder` with Rust traps wrapping a DOM wrapper, with a trap that reads through the handle.
- [ ] All pass in normal mode and under `gc-stress`.

**Depends on.** 5, 9, 10, 11, 15. **Boa.** None.

### Issue 17: The milestone's check: sizes, pauses and bytes per node

**Goal.** Record the numbers that the plan's check asks for, and the one it does not.

**Acceptance criteria.**

- [ ] A measuring program under `docs/design/boa-swap/measure/` builds trees of 100,000 and 1,000,000 nodes of the model of section 3, item 2 (same field types and size as `Node`), reflects every node with a wrapper (D4), one in ten reached from script as the probe's `gcpause` did, and records: the time of one full collection that frees nothing (median of five), the bytes per node (the process's resident memory difference over the nodes, and the collector's counters), and the same for a tree where no node has a wrapper.
- [ ] The figures are put beside the probe's (0.2 to 0.3 ms at 10,000 objects, 2.6 to 4.0 ms at 100,000, 72 to 73 ms at 1,000,000), after re-running `gcpause` on the same machine, because the plan has no bytes-per-node figure to put them beside (plan, section 9, "Not measured").
- [ ] The result says what D4 costs (page wrappers made eagerly against none), and whether the boxes of the stand-in (section 1) are a large part of the bytes; that decides issue 18.
- [ ] After each tree is dropped and collected, the live-object count is zero (issue 14).
- [ ] The sizes of `Dom<T>` and `Option<Dom<T>>` are asserted (issue 8) and the model's size is printed.
- [ ] A table in the pull request lists every item of the milestone's Check in the plan, with the issue and the test or figure that covers it, and every item that is not met, with the reason. The milestone ends on that table.
- [ ] Milestone 4's check gains two items (a note in this document's section 6): the same measurement with the real `Node`, and `size_of.rs`'s assertions for Boa.

**Depends on.** 3, 9, 14, 15. **Boa.** None.

### Issue 18 (conditional): Apply `raw-handles`, and remove the stand-in's boxes

**Goal.** Make `*mut JSObject` the object itself (stand-in, "What the fork of Boa would change"), if issue 17 shows that the boxes cost enough to matter.

**Acceptance criteria.**

- [ ] Only started if issue 17 says the boxes are more than 10% of the bytes per wrapped node, or a test needs pointer identity that the table cannot give (*proposed* threshold; set again when the number is known).
- [ ] The fork gets the topic `raw-handles` as record 0003 describes it, by the process of section 4; the pin moves; the stand-in's `ObjBox`, `StrBox` and table are removed; the suite for both engines passes unchanged except where `stand-in-slice-1.md`'s rows 3 and 10 are now matched, which the pull request says.
- [ ] Issue 17's figures are repeated and the difference is stated.

**Depends on.** 17. **Boa.** `raw-handles`.

## 6. Coverage

**The milestone's "Work", item by item.**

| Item of the Work in plan 5 | Issue |
| --- | --- |
| `Dom` | 8 |
| `DomRoot` | 8 |
| `MutNullableDom` | 11 |
| `Reflector` | 9 |
| `Heap` on Boa | 5 (and 6 for the rooted containers) |
| The `JSTraceable` derive and `#[dom_struct]` writing Boa's `Trace` | 4, 10 |
| The table of wrappers per world | 9 |
| Weak references | 12 |
| `Trusted` | 13 |
| Orderly shutdown of a thread | 14 |
| The changes to Boa for collector control | 1, 2, 3, 7 (and 18, if needed) |
| The live-object count | 8 (the counter), 14 (the check at teardown) |

**The milestone's "Check", reachable from them.**

| Item of the Check | Issue |
| --- | --- |
| The probe's 16 checks as unit tests | 8 (11 to 15), 9 (1 to 10 and 16) |
| Checks of what the trial covered | 16 |
| Passing again in the mode that collects at every allocation | 15 (needs 2) |
| `Dom<T>` and `Option<Dom<T>>` are 8 bytes, asserted | 8 |
| A tree of 100,000 and of 1,000,000 real `Node` structs is built and collected; pause and bytes per node recorded beside the probe's | 17, with the model of section 3, item 2; the real struct in milestone 4 |
| No DOM object is alive after teardown | 14, and the helper in every test |

**Order.** 1, 2, 4 and 5 can start together. 3 follows 2, 6 follows 5. 7 waits for 1 to 3. Then 8, 9, 10, in that order (9 and 10 can overlap once 8 has landed), then 11, 12 and 13 together, 14, 15, 16, 17, and 18 if it is needed.

**What milestone 4's check gains.** Two items, which the plan's check for it does not have: the measurement of issue 17 repeated with the real `Node` (section 3, item 2), and the assertions of `tests/unit/script/size_of.rs` for the Boa build, with the sizes that `Dom<T>` and the `Reflector` give there. Issue 17's figures, for the model, and the sizes to compare with (the model's `Node` is 184 bytes and its `Reflector` 72, against 136 and 16 on SpiderMonkey) are in [`milestone-2-check.md`](milestone-2-check.md), section 7.

**What milestone 3 gets from this.** The names that `script_bindings`' memory files need and that now exist (D1, issues 5 and 6), the rule for hand-written trace impls, and the list of files that take a pointer to a box before reflecting. Milestone 3's check, `cargo check -p servo-script-bindings --features boa`, includes the thin versions of those files over `js::dom`.

## 7. The first slice

None was landed with this document. The document is a proposal, and the first code that follows from it fixes two things that this pull request should not fix before it is read: where the model lives (D1) and what `Traceable` means on Boa (D2). Both change what every later issue writes.

The first issues to start, in this order of value, are:

1. **Issue 1, 2 and 4 together.** Three people could take them; they do not touch each other. 1 and 2 are the changes to Boa that everything waits for, and 4 is the only issue that edits Servo's files, so the sooner it merges the fewer conflicts it has with the monthly merge due around 1 January 2027.
2. **Issue 5**, which needs no change to Boa and is the smallest piece of the model: one trait implementation and one test, on code that is in the tree already. It is the one that would have been landed here if D2 had been settled.

## 8. What was run for this document

[`probe/src/bin/hazards.rs`](probe/src/bin/hazards.rs) is a probe of the same kind as the plan's, and is built the same way. It runs against `boa_gc` 0.22.0 from crates.io, which is the same code as the tag. It makes three checks: a handle held in an `Rc` and traced from one heap object survives while the stack holds it; the same handle traced from two heap objects is freed although the stack still holds it (section 3, item 5); and the value sits 16 bytes into its allocation, for alignments 8 and 16 (section 3, item 1).

```sh
cd docs/design/boa-swap/probe
cargo run --release --bin hazards
```

```console
$ cargo run --release --bin hazards
PASS  1. a handle held in an Rc and traced from one owner stays alive while the stack holds it
PASS  2. the same handle traced from two owners is freed although the stack still holds it
     the value sits 16 bytes into its allocation (alignment 8) and 16 bytes (alignment 16)
PASS  3. the value sits 16 bytes in, after an 8-byte header and the table pointer, for alignments up to 16

3 checks, 0 failed.
```

It was built and run on Linux with Rust 1.99.1 on 10 December 2026 (build 1 minute 20 seconds from a clean target directory; the run itself is instant). Check 2 passing means the hazard is real in 0.22.0; a later Boa that makes it fail has changed, and section 3, item 5 has to be revised.

**Not run, and said so:** anything on the fork's changes (they do not exist yet); the collector's behaviour under the stress mode (it cannot be set in 0.22.0); the cost of `Gc::from_ref`, of weak references and of the table of wrappers; memory per node; the phase 0 trial (it is not in the repository).
