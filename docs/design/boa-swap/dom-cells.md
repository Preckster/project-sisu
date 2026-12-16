<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `MutNullableDom<T>`, `MutDom<T>`, `DomOnceCell<T>`, `DomRefCell<T>` and `UnrootedDom<'a, T>` on Boa

- **Issue:** [#143](https://github.com/Preckster/project-sisu/issues/143), issue 11 of [milestone 2](milestone-2.md)
- **Code:** `preck/js/src/boa/dom/mutable.rs` (`MutDom`, `MutNullableDom`, `DomOnceCell`, `UnrootedDom`), `preck/js/src/boa/dom/cell.rs` (`DomRefCell`); tests in `preck/js/tests/dom_cells.rs`, `preck/dom-check/tests/cells.rs` and `preck/dom-check/tests/compile_fail.rs`
- **Date:** 11 December 2026

These are the cells that DOM objects keep their references in: 342 uses of `MutNullableDom<` and 575 of `DomRefCell<` in Servo, and the 292 uses of `UnrootedDom` that go with them. They have the methods and the names of `script_bindings/dom.rs`, `script_bindings/cell.rs` and `DomOnceCell` of `script/dom/bindings/root.rs`, so that the thin versions in `script_bindings` (decision D1 of the milestone) are a re-export, and are traced through Boa's `Trace`. They sit on the handles of [dom-handles.md](dom-handles.md): a `Dom<T>` is a counted `Gc<T>`.

## In brief

| Question | Answer |
| --- | --- |
| Which methods exist? | `MutDom`: `new`, `set`, `get`, `get_unrooted`, `as_ref_unsafe`, and `PartialEq`. `MutNullableDom`: `new`, `set`, `get`, `get_unrooted`, `or_init`, `take`, `clear`, `if_is_some`, `as_ref_unsafe`, `Default`, and `PartialEq`. `DomOnceCell`: `init_once`, `Default`. `DomRefCell`: all of Servo's, including `safe_borrow_mut`, `borrow_for_layout` and `take`. `UnrootedDom`: `from_ref`, `upcast`, `downcast`, `Deref` to the `Dom`, `Clone`, `PartialEq`, `Hash`; and `as_unrooted` on `Dom` and `DomRoot`. |
| How is a cell traced? | By reporting the handle it holds, in the three methods of Boa's `Trace`. A `Dom` in a cell of an object in the collector is not a root; it keeps its target alive for as long as the owner is alive. |
| What happens to a `DomRefCell` that is borrowed mutably when a collection runs? | It is **left out of the tracing**, and what it holds is kept alive as roots until the borrow ends. Section 1. |
| What happens to a `MutNullableDom` that `or_init` is filling when a collection runs? | Nothing special. It is empty, the callback's object is held by the `DomRoot` on the callback's stack, and the cell holds it once `or_init` has stored it. Section 2. |
| Does `UnrootedDom` still need the `NoGC` token? | Yes, and it is checked. The handle in it is counted, so the object would be alive anyhow; the type keeps the token so that a function that takes or returns one means the same on both engines. Section 3. |
| What is left out? | `assert_in_script` and `assert_in_layout`, `MallocSizeOf` and `CustomTraceable`, and the `crown` attributes. Section 4. |

## 1. A `DomRefCell` that is borrowed while the collector runs

On SpiderMonkey the cell's `JSTraceable` is `mark(&*this.borrow())`, so a collection with a `RefMut` alive would panic. Servo keeps that from happening in the types: `safe_borrow_mut` takes a `&NoGC`, and a collection needs a `&mut JSContext`. The older `borrow_mut` has no guard. The acceptance criterion asks what happens on Boa if a collection runs in the middle of a mutable borrow, and whether that needs a rule.

It does, and the rule is: **a cell that is mutably borrowed is not traced** (not in `trace`, not in `trace_non_roots`, not in `run_finalizer`), and **what it holds is kept alive all the same**. The second half is not extra work: Boa finds its roots by counting. A handle is a root unless the `Trace` of an object in the collector reports it (milestone 2, section 3, item 3). So a handle in a cell that is not reported is a root for as long as the borrow lasts, and what it points at is marked from there, with everything it reaches. When the borrow ends, the cell is reported again, and its handles are ordinary fields. Boa's own `GcRefCell` does the same (`core/gc/src/cell.rs`: each of its three methods does nothing in the state `Writing`).

Two other rules were possible, and were not chosen:

- **Trace with the borrow flag** (`this.borrow()`, as SpiderMonkey's tracing does). A collection during a mutable borrow panics. This is what the test `a_collection_while_a_cell_is_borrowed_mutably_keeps_what_it_holds` sees when the cell is changed to do it (both tests of the case fail at `cell.rs`, "already mutably borrowed").
- **Read the contents without the flag, whatever it says** (`&*cell.as_ptr()`), which is what the acceptance criterion's parenthesis describes. It would give the same result here, but it makes a shared reference to a value that a `RefMut` holds `&mut` access to, and Rust does not allow that even if nobody writes at that moment. Skipping the cell does not read it at all.

**What it costs.** A cycle that runs through a cell that is borrowed is freed one collection later than it would be, because the handles in the cell look like roots until the borrow ends. A borrow is short, and a collection that runs inside one is rare (it needs an allocation of a DOM object, or an explicit collection, inside the borrow); the cost is a delay and never a leak or a dangling handle.

**What shows it.** `preck/js/tests/dom_cells.rs`: `a_collection_while_a_cell_is_borrowed_mutably_keeps_what_it_holds` (a vector of handles, with a grandchild reached through another cell, a collection with the borrow alive, a handle taken out during the borrow and freed by the next collection, the borrow ended, the cell emptied); `a_collection_while_an_optional_cell_is_borrowed_mutably_keeps_what_it_holds` (the value taken out and put back around a collection); and `a_dom_ref_cell_lets_go_of_what_it_holds_when_its_owner_is_freed` (the other side: after the borrow, a cycle through the cell is freed).

## 2. `MutNullableDom::or_init`, and the cells that are not `RefCell`s

`MutDom`, `MutNullableDom` and `DomOnceCell` have no borrow flag. They are `UnsafeCell`s of one handle, read and written in one step by each method, and traced by reading the `UnsafeCell`. That is sound because no method keeps a reference to the contents across a call that can run a collection. The two that hand out a reference, `as_ref_unsafe` and `if_is_some`, are what they are on SpiderMonkey: the caller must not write to the cell while it has the reference, and `as_ref_unsafe` is `unsafe` for that reason. (`if_is_some` is safe as Servo's is, though a later `set` could free the object under the reference; the documentation says so.)

`or_init` calls its callback while the cell is empty. A collection inside the callback finds the new object where the callback holds it, as the `DomRoot` that it returns, which is a root on its stack; `or_init` stores it afterwards. `a_collection_while_a_cell_is_being_initialised_keeps_the_new_object` runs two collections in the callback, with an object and a child of it, checks that the cell is still empty then, and that the cell holds both after, when the stack has let go. A callback that fills the same cell itself, which Servo's does not forbid, is overwritten by the value it returns, as on SpiderMonkey (`or_init_whose_callback_fills_the_cell_keeps_what_it_returns`). `DomOnceCell::init_once` is the same, and panics on a nested call to itself, as `OnceCell` does.

## 3. `UnrootedDom` and the `NoGC` token

`UnrootedDom<'a, T>` is a `Dom<T>` and a `PhantomData<&'a ()>` that is made from a `&'a NoGC`. A collection needs `&mut JSContext`, so with an `UnrootedDom` alive, borrowing the context's token, the borrow checker refuses it. `preck/dom-check/tests/compile_fail.rs`, `unrooted_dom`, compiles four small programs, one for each way to an `UnrootedDom` (`MutNullableDom::get_unrooted`, `MutDom::get_unrooted`, `Dom::as_unrooted` and `DomRoot::as_unrooted`), with `JS_GC` called while it is alive, and checks that each is refused with "cannot borrow `*cx` as mutable because it is also borrowed as immutable". The same four with the `UnrootedDom` dropped first must compile, so the refusal is the token's and not a mistake of the programs.

On Boa the token is not what keeps the object alive. The handle in the `UnrootedDom` is counted, and is a root. The type keeps the token, and the `Deref` to `Dom<T>`, so that the 292 uses read as they do; whether to drop the token later is a decision for milestone 4, when the scripting crates build on Boa.

## 4. What is left out, and why

- **`assert_in_script` and `assert_in_layout`.** Servo's methods call them; they read `style::thread_state`, which `preck-js` does not depend on. A handle is neither `Send` nor `Sync`, so a cell that holds one cannot leave its thread (asserted at compile time for the three cells of handles, in `mutable.rs`); a `DomRefCell` of plain data can, as a `RefCell` can. The thin version in `script_bindings` puts the assertions back.
- **`MallocSizeOf` and `MallocConditionalSizeOf`.** `malloc_size_of` is not a dependency of `preck-js`. The thin version adds the impls; the model in `preck/dom-check` marks the fields `#[ignore_malloc_size_of]`.
- **`CustomTraceable for DomRefCell<T>`**, which is `script_bindings`' own trait.
- **The `crown` attributes** (`must_root`, `allow_unrooted_interior`): decision D5.

## 5. The tests

`cargo test -p preck-js -p preck-js-check -p preck-dom-check --no-default-features --features boa` runs them. No new command, so no new row in `checks.md`.

| Test | What it covers |
| --- | --- |
| `preck/js/tests/dom_cells.rs`, the first group | The risky case: a collection while a `DomRefCell` is borrowed mutably, while a `MutNullableDom` or a `DomOnceCell` is being filled, and what a cell lets go of when its owner is freed. |
| the second group | A tree of linked nodes (parent, first child, next sibling) of eight nodes, built with a collection after each step; a subtree with a child that points back at it is detached and freed, a leaf in the middle of a list and the last sibling are detached, and what is attached is not freed; a subtree held from outside stays until that handle goes. |
| the third group | The methods one behaviour to a test, `UnrootedDom` (equality, hash, `upcast`, `downcast`, the ways in) and the layout and borrow methods of `DomRefCell`. |
| `preck/dom-check/tests/cells.rs` | The cells as fields of a struct that `#[dom_struct]` and `#[derive(JSTraceable)]` wrote: a tree is collected where it is detached; a collection while a cell is borrowed and while two cells are filled. |
| `preck/dom-check/tests/compile_fail.rs` | Section 3. |

Each test runs on a thread of its own, with a collector and a count of its own, and ends by checking that no DOM object is alive.

**Broken on purpose.** The cells were run against nine deliberately broken versions, one change each, and every one is caught: a `DomRefCell` traced with `this.borrow()` (the two borrow tests panic at the cell); a `DomRefCell` that reports nothing, and one that does not report in `trace_non_roots` (the owner test fails: what the cell holds is never freed); a `MutNullableDom`, a `MutDom` and a `DomOnceCell` that report nothing (11, 4 and 2 tests fail); a `take` that leaves the value; an `or_init` that does not store; and a `set` that forgets the old handle (6 tests fail).
