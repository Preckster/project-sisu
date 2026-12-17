<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The memory files of `script_bindings` on Boa

- **Issue:** [#300](https://github.com/Preckster/project-sisu/issues/300), issue 6 of [milestone 3](milestone-3.md)
- **Code:** `components/script_bindings/boa/` (`root.rs`, `dom.rs`, `cell.rs`, `reflector.rs`, `weakref.rs`, `refcounted.rs`, `finalize.rs`, `permanent_root.rs`, `trace.rs`), `components/malloc_size_of/boa.rs`; the tests are `components/script_bindings/tests/generator_tests/memory.rs`
- **Builds on:** [the handles](dom-handles.md), [the wrappers](dom-wrappers.md), [the cells](dom-cells.md), [the macros](dom-structs.md), [the weak references](weak-refs.md) and [`Trusted`](trusted.md) of `js::dom`, and [the trial's checks](trial-checks.md)

Milestone 2's decision D1 said that the model is written once, in `js::dom`, and that the nine files of `script_bindings` that hold it on SpiderMonkey get thin versions over it. This is the page of those versions: which item of Servo's file is which item of `js::dom` on Boa, and what is not matched. The tables of [`dom-handles.md`](dom-handles.md) (section 1) and [`dom-wrappers.md`](dom-wrappers.md) (section 1) say what each `js::dom` item does beside Servo's; this page does not repeat them.

## In brief

| Question | Answer |
| --- | --- |
| How is a file chosen? | `lib.rs` has two declarations of each module, one for `spidermonkey` and one for Boa, with `#[path = "boa/…"]`. (`buffer_source.rs` had one until issue 19: it is a single file on both engines now, over `js::typedarray`.) `reflector.rs` and `trace.rs`, which are mostly shared text, keep their own text and include `boa/reflector.rs` and `boa/trace.rs` for the items that differ. |
| Are the types the same types? | Yes. `root::Dom<T>` and `root::DomRoot<T>` are `js::dom::Dom<T>` and `js::dom::DomRoot<T>`, and so are the cells, `DomRefCell`, `Reflector<T>`, `Trusted<T>`, `WeakRef<T>`. Each is a re-export, not a wrapper. `boa/root.rs` asserts it when the crate is compiled (a closure that is made into a function pointer only if the two types are one), and the sizes: 8 bytes for a `Dom<T>`, a `DomRoot<T>` and an `Option` of either, for a `T` of alignment 8 and 16. |
| What was the gap that the trial found? | `#[dom_struct]` writes `init_reflector::<Actual>(obj)`, with a type argument, and `js::dom::Reflector::init_reflector` had none. It has it, as Servo's does, and `init_reflector_without_associated_memory` too (`preck/js/src/boa/dom/reflector.rs`), so the crate's `Reflector` is `js::dom::Reflector` itself and no crate writes a wrapper type of its own (the trial's, in `preck/dom-trial`, is not needed any more, and stays as it is). `#[dom_struct]`'s `ToJSValConvertible` for a struct goes through `get_jsobject()`, whose handle dereferences to a `*mut JSObject`: the stand-in gets `impl ToJSValConvertible for *mut JSObject`, which `mozjs` has. |
| What is the bridge? | The crate's `DomObject`, `MutDomObject`, `HasPrototype` and `PrototypeInitializer` stay what `#[dom_struct]` writes (the macro is Servo's, and shared). `js::dom` has `unsafe` traits of its own for the same things, with `u16` ids and `derives`. They cannot be implemented for every type that has the safe ones: a foreign trait for a type parameter is refused by the orphan rules, and `derives` needs the range of descendants, which only the binding generator knows. `script_bindings::bridge!(unsafe Type: Descendant, …)` (`boa/reflector.rs`) writes the three impls of one struct; the call needs `unsafe` because the list of descendants is the caller's to get right (`# Safety` of the macro). The binding generator writes the same text for every concrete interface (issue 8, [#302](https://github.com/Preckster/project-sisu/issues/302)), with the ids as a range. |
| Who measures the handles? | `servo-malloc-size-of`, under its feature `boa` (`components/malloc_size_of/boa.rs`). `MallocSizeOf` is that crate's trait and `Dom<T>` is `js::dom`'s type, so the impl is in one of the two (the orphan rules), and `preck-js` cannot depend on a crate that brings WebRender into every test of `js::dom`. `servo-script-bindings` turns the feature on from its own `boa`; no other crate does. |

## 1. `root.rs`

| Servo's item | On Boa | Not matched |
| --- | --- | --- |
| `Dom<T>` and its impls (`Clone`, `PartialEq`, `PartialEq<&T>`, `Eq`, `Hash`, `Deref`, `Debug`, `from_ref`, `as_rooted`, `as_unrooted`, `as_ptr`) | `js::dom::Dom`: a `Gc<T>` | `T` needs `Trace + 'static` (a `DomObject` is one). Servo's `assert_in_script` is not in the methods: a handle is neither `Send` nor `Sync`. |
| `JSTraceable for Dom<T>` | Boa's `Trace` of `js::dom::Dom` | |
| `MallocSizeOf for Dom<T>` | `servo-malloc-size-of`, feature `boa`: zero, as there | |
| `DomRoot<T>` (`Root<Dom<T>>`) with `from_ref`, `as_traced`, `as_unrooted`, `upcast`, `downcast` | `js::dom::DomRoot`. `Root<Dom<T>>` is written as the alias `root::Root<Dom<T>>`, which is the `DomRoot<T>`, so the text that names it (the generated `Wrap`, `import.rs`) is the same on both engines | `upcast` and `downcast` ask `T: Inherits<U>` (the binding generator writes it for every pair, issue 8), where Servo asks `Castable` and `DerivedFrom` |
| `MaybeUnreflectedDom<T>` with `from_box`, `from_rc` | `js::dom::MaybeUnreflectedDom`, which **moves the value into the collector** (`dom-wrappers.md`, section 4) | A pointer taken before `from_box` is not valid after it. `Root<MaybeUnreflectedDom<T>>::reflect_with(obj)` is `reflect_in_realm` or `reflect_in`, which make the wrapper themselves (decision D4) |
| `Root<T>`, `StableTraceObject`, `RootCollection`, `STACK_ROOTS`, `trace_roots` | **None** | Boa finds its roots by counting; there is no list and no function that the embedder calls at each collection. `script`'s `script_runtime.rs` stops calling `trace_roots` in milestone 4 |
| `DomSlice` and `as_ref_slice` | `js::dom::DomSlice`, `RefSlice` | `as_ref_slice` returns a `RefSlice` that holds the references in a vector (`dom-handles.md`, section 2): 17 callers change in milestone 4 |
| `rooted_heap_handle` | `js::dom::rooted_heap_handle` (its bound is `DomStruct`, widened from `DomObject`: it reads nothing of the reflector) | |

## 2. `dom.rs` and `cell.rs`

| Servo's item | On Boa | Not matched |
| --- | --- | --- |
| `MutDom<T>`, `MutNullableDom<T>`, `UnrootedDom<'a, T>` with their methods | `js::dom::MutDom`, `MutNullableDom`, `UnrootedDom` ([`dom-cells.md`](dom-cells.md)) | Bound `T: DomStruct`; every `DomObject` of the crate is one. `assert_in_script` is not in the methods |
| `DomOnceCell` (in `script`, not here) | `js::dom::DomOnceCell`, re-exported by `boa/dom.rs` | |
| `DomRefCell<T>` and its methods (`borrow`, `borrow_mut`, `try_borrow`, `try_borrow_mut`, `take`, `borrow_for_layout`, `borrow_mut_for_layout`, `borrow_for_script_deallocation`, `safe_borrow_mut`, `safe_try_borrow_mut`) | `js::dom::DomRefCell`, with `Ref`, `RefCell` and `RefMut` re-exported | `assert_in_layout` is not in the layout methods |
| `JSTraceable for DomRefCell<T>` | Boa's `Trace` of `js::dom::DomRefCell`: a cell that is borrowed mutably while the collector looks at it is left out, which keeps what it holds as roots until the borrow ends | Servo's calls `borrow()`, which panics in that case |
| `CustomTraceable for DomRefCell<T>` | `boa/cell.rs`, with the same rule, through `try_borrow` | |
| `MallocSizeOf`, `MallocConditionalSizeOf for DomRefCell<T>` | `servo-malloc-size-of`, feature `boa` | |

## 3. `reflector.rs`

| Servo's item | On Boa | Not matched |
| --- | --- | --- |
| `Reflector<T>` with `get_jsobject`, `proto_id`, `rootable`, `new`, `rust_size`, `drop_memory`, `update_memory_size`, `PartialEq` | `js::dom::Reflector`, the same type | `rust_size` and `drop_memory` count only the associated memory (the allocation is the collector's; `dom-wrappers.md`, section 1). `drop_memory` is called by the reflector's `Drop` as well |
| `MutDomObject::init_reflector::<D>`, `init_reflector_without_associated_memory` | The crate's trait, here, over the methods of `js::dom::Reflector` that have the same names and the type argument | The type argument is not used: Servo counts `size_of::<D>()`, which the collector counts already |
| `AssociatedMemory`, `AssociatedMemorySize` | `js::dom`'s | |
| `HasPrototype`, `PrototypeInitializer` | The crate's traits, with `PrototypeList::ID`; `PrototypeInitializer for Reflector` forwards to `js::dom::PrototypeInitializer` with `id as u16` | |
| `DomObject` | The crate's trait, with `js::dom::DomStruct` as a supertrait | It is not `js::dom::DomObject` (the bridge, above). Generic code that names `wrap`, `unwrap_dom` or `MaybeUnreflectedDom` of `js::dom` with a bound that says only `T: DomObject` does not satisfy `T: js::dom::DomObject`: the bound is added where such code is written (milestone 4); `Trusted` and `rooted_heap_handle` were widened to `DomStruct` for this reason |
| `DomObjectWrap`, `reflect_dom_object` and the rest | `reflector.rs`, shared text, as issue 5 left it (the `…_with_proto` forms are issue 11's) | |

## 4. `weakref.rs`, `refcounted.rs`, `finalize.rs`, `permanent_root.rs`, `trace.rs`

| Servo's item | On Boa | Not matched |
| --- | --- | --- |
| `WeakRef<T>`, `WeakReferenceable` | `js::dom::WeakRef` and `WeakReferenceable` ([`weak-refs.md`](weak-refs.md)) | The marker has no `IDLInterface` or `DomObject` supertrait; any DOM object can be weakly referenced. `unrooted` returns a `DomRoot` |
| `Trusted<T>` | `js::dom::Trusted` ([`trusted.md`](trusted.md)) | The bound is `DomStruct`. A dropped `Trusted` gives its object back at the next `sweep_trusted()`, which the script thread calls at each turn of its loop |
| `LiveDOMReferences::destruct()` | `LiveDOMReferences::destruct()` of `boa/refcounted.rs`, which is `js::dom::destruct_trusted()` | |
| `trace_live_domreferences` | **None** | The table holds strong handles, which are roots; SpiderMonkey asks the embedder to trace the table, Boa has no such call |
| `finalize_common`, `finalize_weak_referenceable`, `finalize_global`, `do_finalize_global` | **None** (decision D9) | The collector drops a DOM object, and the reflector's `Drop` gives back the bytes it counted. A global's table of prototypes is in the realm's host data (issue 22) |
| `PermanentRoot`, with `init` | `boa/permanent_root.rs`: a `Heap<JSVal>` that reports nothing to the collector, so it is a root wherever the struct that holds it lives, until it is dropped | `init` ignores its context and the name of the root. Nothing asks the runtime to drop it (`Runtime::get()` is not needed) |
| `trace_reflector`, `trace_object` | **None** | SpiderMonkey's tracer; Boa calls `Trace`, and a `Reflector` reports its wrappers there |
| `CustomTraceable` | `trace.rs`, with the three methods of Boa's `Trace` (as issue 5 left it) | |
| `CustomTraceable for TreeBuilder` and `for XmlTokenizer<XmlTreeBuilder<…>>` | `boa/trace.rs`: the closure that marks is put in a `RefCell`, because html5ever's `Tracer::trace_handle` takes `&self` and Boa's `mark` is an `FnMut` | |
| `CustomTraceable for Utf8CodeUnits`, `Utf16CodeUnits` | `trace.rs`, written with `mark_custom` for both engines | |

## 5. What was run

The markers `// not yet ported: issue 6` of these files are gone (the file or item is either the thin version or has no counterpart, as the tables say). The stub count, the digest and the commands are in the pull request.
