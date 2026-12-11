// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::dom`, the cells: `MutDom`, `MutNullableDom`, `DomOnceCell`, `DomRefCell` and
//! `UnrootedDom` (issue 11 of `docs/design/boa-swap/milestone-2.md`).
//!
//! The first group is the risky case, written first: **a collection that runs while a cell is in
//! the middle of something**. A `DomRefCell` that is borrowed mutably is not traced (what it holds
//! is kept alive as roots until the borrow ends: the rule is in `preck/js/src/boa/dom/cell.rs`),
//! and a `MutNullableDom` that is being filled by `or_init` is empty, and holds nothing of what
//! its callback makes until the callback returns. The second group is a tree of linked nodes
//! (parent, first child, next sibling), built with a collection after every step, partly detached
//! and collected. The third is the methods, one behaviour to a test, and `UnrootedDom`.
//!
//! Every test runs on a thread of its own, so that it has a collector and a count of its own, and
//! ends by checking that it leaves no DOM object alive.
//!
//! The model is a `Node` with the cells that Servo's `Node` has (`MutNullableDom` for the parent,
//! the first child and the next sibling, `DomRefCell` for the rest, `DomOnceCell`), and an
//! `Element` that starts with a `Node`. It is derived with Boa's own `Trace`; the same cells,
//! derived through `#[dom_struct]` and `#[derive(JSTraceable)]`, are in
//! `preck/dom-check/tests/cells.rs`.
//!
//! Boa only: there is no `js::dom` under the feature `spidermonkey`.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::cell::RefCell;
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::{fmt, ptr};

use boa_engine::gc::{empty_trace, force_collect};
use boa_engine::prelude::{Finalize, Trace};
use js::context::NoGC;
use js::dom::{
    Dom, DomOnceCell, DomRefCell, DomRoot, DomStruct, Inherits, MutDom, MutNullableDom,
    UnrootedDom, live_objects,
};

thread_local! {
    /// The names of the objects of this thread that have been freed.
    static FREED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Records its name when the allocation it sits in is freed. It holds no handle.
struct Canary(&'static str);

impl Drop for Canary {
    fn drop(&mut self) {
        // When a thread ends, the collector frees what is left while the thread's other state
        // is being destroyed, and the list may be gone by then.
        let _ = FREED.try_with(|freed| freed.borrow_mut().push(self.0));
    }
}

impl Finalize for Canary {}

// SAFETY: a name holds no handle of the collector.
unsafe impl Trace for Canary {
    empty_trace!();
}

fn freed(name: &str) -> bool {
    FREED.with(|freed| freed.borrow().contains(&name))
}

/// A node, with the cells that a node of the DOM has.
#[repr(C)]
#[derive(Trace, Finalize)]
struct Node {
    #[unsafe_ignore_trace]
    element: bool,
    canary: Canary,
    parent: MutNullableDom<Node>,
    first_child: MutNullableDom<Node>,
    next_sibling: MutNullableDom<Node>,
    kids: DomRefCell<Vec<Dom<Node>>>,
    extra: DomRefCell<Option<Dom<Node>>>,
    once: DomOnceCell<Node>,
    holder: MutNullableDom<Holder>,
}

impl fmt::Debug for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Node {}", self.canary.0)
    }
}

impl PartialEq for Node {
    fn eq(&self, other: &Node) -> bool {
        ptr::eq(self, other)
    }
}

/// An element: a node that is derived, and has a field of its own.
#[repr(C)]
#[derive(Trace, Finalize)]
struct Element {
    node: Node,
    #[unsafe_ignore_trace]
    tag: &'static str,
}

/// An object with a `MutDom`, which needs something to hold when it is made.
#[repr(C)]
#[derive(Trace, Finalize)]
struct Holder {
    canary: Canary,
    always: MutDom<Node>,
}

// SAFETY: all three are `#[repr(C)]` and aligned to 8, and this file only makes a value in the
// call of `Dom::new` that puts it in the collector.
unsafe impl DomStruct for Node {}
// SAFETY: as above.
unsafe impl DomStruct for Element {}
// SAFETY: as above.
unsafe impl DomStruct for Holder {}

// SAFETY: an `Element` is `#[repr(C)]` and its first field is a `Node`; and only `element()`
// makes a node with `element` set, as the start of an `Element`.
unsafe impl Inherits<Node> for Element {
    fn is_instance(node: &Node) -> bool {
        node.element
    }
}

// What the module asserts for its own types, on the types of this model.
const _: () = {
    assert!(size_of::<MutDom<Node>>() == 8);
    assert!(size_of::<MutNullableDom<Node>>() == 8);
    assert!(size_of::<DomOnceCell<Node>>() == 8);
};

fn new_node(name: &'static str, element: bool) -> Node {
    Node {
        element,
        canary: Canary(name),
        parent: MutNullableDom::default(),
        first_child: MutNullableDom::default(),
        next_sibling: MutNullableDom::default(),
        kids: DomRefCell::new(Vec::new()),
        extra: DomRefCell::new(None),
        once: DomOnceCell::default(),
        holder: MutNullableDom::default(),
    }
}

fn node(name: &'static str) -> Dom<Node> {
    Dom::new(new_node(name, false))
}

fn element(name: &'static str) -> Dom<Element> {
    Dom::new(Element {
        node: new_node(name, true),
        tag: name,
    })
}

/// The count of live DOM objects. Tests are debug builds, which count; a release build of them
/// needs the feature `dom-live-count`.
fn live() -> usize {
    live_objects().expect(
        "this build does not count live DOM objects: test a debug build, or add --features dom-live-count",
    )
}

/// Runs `test` on a thread of its own, and then checks on that thread that nothing it made is
/// alive: every test must have dropped its handles by the time it returns.
#[track_caller]
fn on_a_thread_of_its_own(test: impl FnOnce() + Send + 'static) {
    let result = std::thread::spawn(move || {
        assert_eq!(live(), 0, "a new thread has no DOM object");
        test();
        force_collect();
        assert_eq!(live(), 0, "the test leaves a DOM object alive");
    })
    .join();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

/// A token from nothing, for the tests that need an `UnrootedDom` and have no context.
fn no_gc() -> NoGC {
    // SAFETY: there is no `JSContext` on these threads, and the tests that hold an
    // `UnrootedDom` do not run a collection until they have dropped it.
    unsafe { NoGC::new() }
}

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

// --- A collection while a cell is borrowed, or being filled --------------------------------

/// The case that decides the rule of `cell.rs`. The owner is on the stack, and what its cell
/// holds is held by nothing else: the handles went into the vector as they were made. The
/// collector runs while the cell is borrowed mutably, which a tracing that took the borrow flag
/// would answer with a panic, and one that read through it would answer with a shared reference
/// next to the `&mut` of the `RefMut`.
#[test]
fn a_collection_while_a_cell_is_borrowed_mutably_keeps_what_it_holds() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        {
            let mut kids = owner.kids.borrow_mut();
            kids.push(node("kid-1"));
            kids.push(node("kid-2"));
            // What a kid holds, through another cell, is reached from the kid.
            kids[0].first_child.set(Some(&node("grandchild")));

            assert!(
                owner.kids.try_borrow().is_err(),
                "the cell is borrowed mutably now"
            );
            force_collect();
            force_collect();
            assert!(!freed("kid-1") && !freed("kid-2"), "what the cell holds");
            assert!(!freed("grandchild"), "and what that holds");
            assert!(!freed("owner"));

            // A write during the borrow is seen by the next collection: a handle that is taken
            // out is given back, and its target goes.
            kids.pop();
            force_collect();
            assert!(freed("kid-2"), "taken out of the vector during the borrow");
            assert!(!freed("kid-1") && !freed("grandchild"));
        }

        // The borrow has ended: the cell is traced as any field, and keeps what it holds.
        force_collect();
        force_collect();
        assert!(!freed("kid-1") && !freed("grandchild"));
        assert_eq!(owner.kids.borrow().len(), 1);

        // And it is a field like any other: emptied, it lets go.
        owner.kids.borrow_mut().clear();
        force_collect();
        assert!(freed("kid-1") && freed("grandchild"));
        assert!(!freed("owner"));
    });
}

/// The same, for a cell that holds one handle in an `Option`, and for a collection that runs in
/// the middle of filling it: the old value is dropped and the new one is not yet in.
#[test]
fn a_collection_while_an_optional_cell_is_borrowed_mutably_keeps_what_it_holds() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        *owner.extra.borrow_mut() = Some(node("first"));
        {
            let mut extra = owner.extra.borrow_mut();
            force_collect();
            assert!(!freed("first"), "held by the cell that is borrowed");

            // The borrow replaces what is there, and a collection runs between the two.
            let old = extra.take();
            force_collect();
            assert!(
                !freed("first"),
                "the old value is in `old`, a handle on the stack"
            );
            *extra = Some(node("second"));
            drop(old);
            force_collect();
            assert!(freed("first"));
            assert!(!freed("second"));
        }
        force_collect();
        assert!(!freed("second"));
        *owner.extra.borrow_mut() = None;
        force_collect();
        assert!(freed("second"));
    });
}

/// What a cell holds goes when its owner goes, also when the cell was borrowed mutably while a
/// collection ran: once the borrow has ended, the cell is a field again, and a cycle through it
/// is freed.
#[test]
fn a_dom_ref_cell_lets_go_of_what_it_holds_when_its_owner_is_freed() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        let kid = node("kid");
        // A cycle through two cells of two kinds, and a second kid that only the cell holds.
        *kid.extra.borrow_mut() = Some(owner.clone());
        owner.kids.borrow_mut().push(kid);
        owner.kids.borrow_mut().push(node("only-in-the-cell"));
        {
            let _borrowed = owner.kids.borrow_mut();
            force_collect();
            assert!(!freed("kid") && !freed("only-in-the-cell"));
        }
        force_collect();
        assert!(!freed("owner") && !freed("kid"));

        drop(owner);
        force_collect();
        assert!(freed("owner") && freed("kid"), "the cycle");
        assert!(freed("only-in-the-cell"), "and what hung from it");
    });
}

/// The collector runs inside the callback of `or_init`, while the cell is empty. What the
/// callback has made is held by the `DomRoot` that it returns, which is a root on the stack, and
/// is in the cell afterwards.
#[test]
fn a_collection_while_a_cell_is_being_initialised_keeps_the_new_object() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");

        let made = owner.first_child.or_init(|| {
            let lazy = DomRoot::from(node("lazy"));
            // What the callback makes may be several objects.
            lazy.first_child.set(Some(&node("lazy-child")));
            force_collect();
            force_collect();
            assert!(!freed("lazy") && !freed("lazy-child"), "held on the stack");
            assert!(
                owner.first_child.get().is_none(),
                "the cell holds nothing until the callback returns"
            );
            lazy
        });
        assert_eq!(made.canary.0, "lazy");

        // Held by `made` and by the cell.
        force_collect();
        assert!(!freed("lazy"));

        // Held by the cell alone.
        drop(made);
        force_collect();
        force_collect();
        assert!(!freed("lazy") && !freed("lazy-child"));
        assert!(owner.first_child.get().is_some());

        // Let go of.
        owner.first_child.clear();
        force_collect();
        assert!(freed("lazy") && freed("lazy-child"));
        assert!(!freed("owner"));
    });
}

/// The callback of `or_init` fills the same cell itself, as Servo's would let it: the value that
/// the callback returns wins, as on SpiderMonkey, and the other is let go of.
#[test]
fn or_init_whose_callback_fills_the_cell_keeps_what_it_returns() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        let made = owner.first_child.or_init(|| {
            owner.first_child.set(Some(&node("early")));
            force_collect();
            assert!(!freed("early"), "the cell holds it");
            DomRoot::from(node("late"))
        });
        assert_eq!(made.canary.0, "late");
        assert_eq!(
            owner
                .first_child
                .get()
                .map(|held| held.canary.0)
                .expect("a value"),
            "late"
        );
        force_collect();
        assert!(freed("early"), "overwritten, so let go of");
        assert!(!freed("late"));
    });
}

/// `DomOnceCell::init_once`, with a collection in the callback.
#[test]
fn a_collection_while_a_once_cell_is_being_initialised_keeps_the_new_object() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        let once: &Node = owner.once.init_once(|| {
            let once = DomRoot::from(node("once"));
            force_collect();
            assert!(!freed("once"));
            once
        });
        assert_eq!(once.canary.0, "once");

        // The cell holds it and nothing else does.
        force_collect();
        force_collect();
        assert!(!freed("once"));
        let again = owner
            .once
            .init_once(|| panic!("a second call must not run its callback"));
        assert!(again == once);

        // Gone with its owner.
        drop(owner);
        force_collect();
        assert!(freed("owner") && freed("once"));
    });
}

// --- A tree of linked nodes ----------------------------------------------------------------

/// Appends `child` as the last child of `parent`, by the three links that a node has.
fn append_child(parent: &Node, child: &Node) {
    child.parent.set(Some(parent));
    match parent.first_child.get() {
        None => parent.first_child.set(Some(child)),
        Some(mut last) => {
            while let Some(next) = last.next_sibling.get() {
                last = next;
            }
            last.next_sibling.set(Some(child));
        },
    }
}

/// Takes `node` out of its parent's list of children: the parent's first child or the previous
/// sibling's next sibling goes to the next sibling, and the node has no parent and no next.
fn detach(node: &Node) {
    let parent = node.parent.take().expect("the node has a parent");
    let next = node.next_sibling.take();
    let first = parent.first_child.get().expect("the parent has a child");
    if ptr::eq(&*first, node) {
        parent.first_child.set(next.as_deref());
        return;
    }
    let mut previous = first;
    loop {
        let after = previous.next_sibling.get().expect("the node is a child");
        if ptr::eq(&*after, node) {
            previous.next_sibling.set(next.as_deref());
            return;
        }
        previous = after;
    }
}

/// The names of the children of `node`, in order.
fn children_of(node: &Node) -> Vec<&'static str> {
    let mut names = Vec::new();
    let mut child = node.first_child.get();
    while let Some(current) = child {
        names.push(current.canary.0);
        child = current.next_sibling.get();
    }
    names
}

/// Makes `name` a child of `parent`, with a collection after, and keeps no handle to it.
fn add(parent: &Node, name: &'static str) {
    append_child(parent, &node(name));
    force_collect();
}

/// A tree of linked nodes: a root with three children, `a`, `b` and `c`; `a` has `a1` and `a2`,
/// `b` has `b1`, and `c` has `c1`. Each of them points up to its parent, which makes a cycle with
/// the parent's first-child or next-sibling link; and it is built with a collection after each
/// step, holding only the root, so that every node is alive only because of the links.
fn tree() -> Dom<Node> {
    let root = node("root");
    add(&root, "a");
    add(&root, "b");
    add(&root, "c");
    let parent_of = |name: &'static str| -> DomRoot<Node> {
        let mut child = root.first_child.get();
        while let Some(current) = child {
            if current.canary.0 == name {
                return current;
            }
            child = current.next_sibling.get();
        }
        panic!("no child {name}");
    };
    add(&parent_of("a"), "a1");
    add(&parent_of("a"), "a2");
    add(&parent_of("b"), "b1");
    add(&parent_of("c"), "c1");
    root
}

const ALL: [&str; 8] = ["root", "a", "b", "c", "a1", "a2", "b1", "c1"];

#[test]
fn a_tree_built_with_a_collection_after_each_step_is_all_there() {
    on_a_thread_of_its_own(|| {
        let root = tree();
        force_collect();
        for name in ALL {
            assert!(!freed(name), "{name} is attached");
        }
        assert_eq!(children_of(&root), ["a", "b", "c"]);
        let a = root.first_child.get().expect("a");
        assert_eq!(children_of(&a), ["a1", "a2"]);
        assert_eq!(a.parent.get().expect("the root"), root.as_rooted());
        assert_eq!(live(), 8);
    });
}

#[test]
fn what_is_detached_from_the_tree_is_freed_and_what_is_attached_is_not() {
    on_a_thread_of_its_own(|| {
        let root = tree();

        // `b` has a child, which points back at it, so `b` and `b1` are a cycle once `b` is cut.
        let b = root
            .first_child
            .get()
            .and_then(|a| a.next_sibling.get())
            .expect("b");
        assert_eq!(b.canary.0, "b");
        detach(&b);
        force_collect();
        assert!(
            !freed("b") && !freed("b1"),
            "held by the handle on the stack"
        );
        assert!(b.parent.get().is_none() && b.next_sibling.get().is_none());
        drop(b);
        force_collect();

        // What was detached, with what hangs from it, is freed.
        assert!(freed("b") && freed("b1"), "the detached subtree");
        // What is attached is not.
        for name in ["root", "a", "c", "a1", "a2", "c1"] {
            assert!(!freed(name), "{name} is attached");
        }
        assert_eq!(children_of(&root), ["a", "c"]);

        // A leaf in the middle of a list: `a1` goes, `a2` stays and moves up.
        let a = root.first_child.get().expect("a");
        let a1 = a.first_child.get().expect("a1");
        detach(&a1);
        drop(a1);
        force_collect();
        assert!(freed("a1"));
        assert!(!freed("a") && !freed("a2") && !freed("c") && !freed("c1"));
        assert_eq!(children_of(&a), ["a2"]);

        // The last sibling, with a child of its own.
        let c = root
            .first_child
            .get()
            .and_then(|a| a.next_sibling.get())
            .expect("c");
        detach(&c);
        drop(c);
        force_collect();
        assert!(freed("c") && freed("c1"));
        assert!(!freed("a") && !freed("a2") && !freed("root"));
        assert_eq!(children_of(&root), ["a"]);

        assert_eq!(live(), 3, "root, a and a2");

        // Everything is collected once the root goes, cycles included.
        drop(a);
        drop(root);
        force_collect();
        for name in ALL {
            assert!(freed(name), "{name} goes with the tree");
        }
    });
}

/// A subtree that is let go of by its parent, but kept by a handle held elsewhere, goes when that
/// handle goes, and not before.
#[test]
fn a_subtree_that_is_held_from_outside_is_freed_when_that_goes() {
    on_a_thread_of_its_own(|| {
        let root = tree();
        let a = root.first_child.get().expect("a");
        detach(&a);
        force_collect();
        assert!(!freed("a") && !freed("a1") && !freed("a2"), "held by `a`");
        assert!(!freed("b") && !freed("root"));
        assert_eq!(children_of(&a), ["a1", "a2"]);

        drop(a);
        force_collect();
        assert!(freed("a") && freed("a1") && freed("a2"));
        assert!(!freed("b") && !freed("c") && !freed("root"));
        assert_eq!(children_of(&root), ["b", "c"]);
        drop(root);
    });
}

// --- What the cells offer -----------------------------------------------------------------

#[test]
fn mut_nullable_dom_new_set_get_take_and_clear() {
    on_a_thread_of_its_own(|| {
        let one = node("one");
        let two = node("two");

        let empty: MutNullableDom<Node> = MutNullableDom::new(None);
        assert!(empty.get().is_none());
        let filled = MutNullableDom::new(Some(&*one));
        assert_eq!(filled.get().expect("one"), one.as_rooted());

        filled.set(Some(&two));
        assert_eq!(filled.get().expect("two"), two.as_rooted());
        assert!(
            filled == Some(&*two),
            "equal to an option of a reference, by object"
        );
        assert!(filled != Some(&*one));
        assert!(filled != None);
        assert!(empty == None);

        let taken = filled.take().expect("two");
        assert_eq!(taken, two.as_rooted());
        assert!(filled.get().is_none(), "take leaves nothing");
        assert!(filled.take().is_none());

        filled.set(Some(&one));
        filled.clear();
        assert!(filled.get().is_none());

        assert!(MutNullableDom::<Node>::default().get().is_none());
    });
}

#[test]
fn mut_nullable_dom_equality_is_by_object() {
    on_a_thread_of_its_own(|| {
        let one = node("one");
        let two = node("two");
        let a = MutNullableDom::new(Some(&*one));
        let b = MutNullableDom::new(Some(&*one));
        let c = MutNullableDom::new(Some(&*two));
        let none: MutNullableDom<Node> = MutNullableDom::default();

        assert!(a == b);
        assert!(a != c);
        assert!(a != none);
        assert!(none == MutNullableDom::default());
    });
}

#[test]
fn mut_nullable_dom_or_init_runs_its_callback_once() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        let mut calls = 0;
        let first = owner.first_child.or_init(|| {
            calls += 1;
            DomRoot::from(node("lazy"))
        });
        let second = owner.first_child.or_init(|| {
            calls += 1;
            DomRoot::from(node("not wanted"))
        });
        assert_eq!(calls, 1);
        assert_eq!(first, second);
        assert!(!freed("not wanted"), "never made");
    });
}

#[test]
fn mut_nullable_dom_if_is_some_runs_the_callback_on_the_object_if_there_is_one() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        assert!(owner.first_child.if_is_some(|node| &node.canary).is_none());

        owner.first_child.set(Some(&node("child")));
        let name = owner
            .first_child
            .if_is_some(|node| &node.canary)
            .map(|canary| canary.0);
        assert_eq!(name, Some("child"));
    });
}

#[test]
fn mut_nullable_dom_as_ref_unsafe_reads_without_a_new_handle() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        // SAFETY: nothing writes to the cell and no collection runs while the references live.
        unsafe {
            assert!(owner.first_child.as_ref_unsafe().is_none());
        }
        let child = node("child");
        owner.first_child.set(Some(&child));
        // SAFETY: as above.
        let held = unsafe { owner.first_child.as_ref_unsafe() }.expect("a handle");
        assert_eq!(held, &child);
    });
}

#[test]
fn mut_dom_new_set_get_and_equality() {
    on_a_thread_of_its_own(|| {
        let one = node("one");
        let two = node("two");
        let holder = Dom::new(Holder {
            canary: Canary("holder"),
            always: MutDom::new(&*one),
        });

        assert_eq!(holder.always.get(), one.as_rooted());
        assert!(
            holder.always == *one,
            "equal to a value, by `PartialEq` of the value"
        );
        holder.always.set(&two);
        assert_eq!(holder.always.get(), two.as_rooted());
        assert!(holder.always != *one);

        // SAFETY: nothing writes to the cell and no collection runs while the reference lives.
        let held = unsafe { holder.always.as_ref_unsafe() };
        assert_eq!(held, &two);

        let other = Holder {
            canary: Canary("other"),
            always: MutDom::new(&*two),
        };
        assert!(holder.always == other.always);
        drop(other);
    });
}

/// A `MutDom` is reported: what only it holds is alive, and goes with its owner.
#[test]
fn mut_dom_keeps_its_object_alive_for_as_long_as_its_owner_is() {
    on_a_thread_of_its_own(|| {
        let holder = Dom::new(Holder {
            canary: Canary("holder"),
            always: MutDom::new(&*node("held")),
        });
        force_collect();
        force_collect();
        assert!(!freed("held"));

        holder.always.set(&node("next"));
        force_collect();
        assert!(freed("held"), "given up by `set`");
        assert!(!freed("next"));

        drop(holder);
        force_collect();
        assert!(freed("holder") && freed("next"));
    });
}

/// Owner and holder point at each other, through a `MutNullableDom` and a `MutDom`; neither is
/// a root once the handles on the stack are gone, so the cycle is collected.
#[test]
fn a_cycle_through_mut_dom_and_mut_nullable_dom_is_collected() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        let holder = Dom::new(Holder {
            canary: Canary("holder"),
            always: MutDom::new(&*owner),
        });
        owner.holder.set(Some(&holder));
        force_collect();
        assert!(!freed("owner") && !freed("holder"));

        drop(holder);
        force_collect();
        assert!(
            !freed("owner") && !freed("holder"),
            "held through the owner"
        );
        drop(owner);
        force_collect();
        assert!(freed("owner") && freed("holder"));
    });
}

#[test]
fn dom_once_cell_runs_its_callback_once_and_returns_the_same_object() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        let mut calls = 0;
        let first: *const Node = owner.once.init_once(|| {
            calls += 1;
            DomRoot::from(node("once"))
        });
        let second: *const Node = owner.once.init_once(|| {
            calls += 1;
            DomRoot::from(node("not wanted"))
        });
        assert_eq!(calls, 1);
        assert_eq!(first, second);
        assert!(!freed("not wanted"));
    });
}

#[test]
fn dom_ref_cell_borrows_as_a_ref_cell_does() {
    on_a_thread_of_its_own(|| {
        let cell = DomRefCell::new(vec![1, 2, 3]);

        {
            let first = cell.borrow();
            let second = cell.borrow();
            assert_eq!(first.len() + second.len(), 6);
            assert!(cell.try_borrow().is_ok(), "shared borrows add up");
            assert!(cell.try_borrow_mut().is_err(), "but not with a mutable one");
        }
        {
            let mut value = cell.borrow_mut();
            value.push(4);
            assert!(cell.try_borrow().is_err());
            assert!(cell.try_borrow_mut().is_err());
        }
        assert_eq!(*cell.borrow(), [1, 2, 3, 4]);

        assert_eq!(cell.take(), [1, 2, 3, 4]);
        assert!(cell.borrow().is_empty(), "take leaves the default");

        let copy = DomRefCell::new(5);
        assert_eq!(copy.clone(), copy, "cloned, and equal by value");
        assert_eq!(DomRefCell::<u8>::default(), DomRefCell::new(0));
        assert_eq!(
            format!("{:?}", DomRefCell::new(1)),
            "DomRefCell { value: RefCell { value: 1 } }"
        );
    });
}

#[test]
fn dom_ref_cell_safe_borrow_mutably_takes_the_token_and_borrows_as_borrow_mut_does() {
    on_a_thread_of_its_own(|| {
        let cell = DomRefCell::new(1);
        let no_gc = no_gc();
        {
            let mut value = cell.safe_borrow_mut(&no_gc);
            *value += 1;
            assert!(cell.safe_try_borrow_mut(&no_gc).is_err());
        }
        assert_eq!(*cell.borrow(), 2);
        assert!(cell.safe_try_borrow_mut(&no_gc).is_ok());
    });
}

#[test]
fn dom_ref_cell_borrows_for_layout_and_for_deallocation_leave_the_flag_alone() {
    on_a_thread_of_its_own(|| {
        let cell = DomRefCell::new(vec![1]);
        // SAFETY: nothing borrows the cell mutably while the references live.
        unsafe {
            assert_eq!(cell.borrow_for_layout().len(), 1);
            assert!(cell.try_borrow_mut().is_ok(), "no flag was taken");
            cell.borrow_mut_for_layout().push(2);
            assert_eq!(cell.borrow_for_script_deallocation().len(), 2);
        }
    });
}

#[test]
fn dom_ref_cell_borrow_for_layout_refuses_a_cell_that_is_borrowed_mutably() {
    on_a_thread_of_its_own(|| {
        let cell = DomRefCell::new(1);
        let guard = cell.borrow_mut();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // SAFETY: nothing else holds a reference; the call is meant to panic.
            let _ = unsafe { cell.borrow_for_layout() };
        }));
        assert!(caught.is_err(), "cell is mutably borrowed");
        drop(guard);
    });
}

// --- UnrootedDom ----------------------------------------------------------------------------

#[test]
fn unrooted_dom_reads_the_object_through_the_new_handle() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        let child = node("child");
        owner.first_child.set(Some(&child));
        let token = no_gc();

        let unrooted = owner
            .first_child
            .get_unrooted(&token)
            .expect("a first child");
        // It dereferences to the `Dom`, which dereferences to the object.
        assert_eq!(unrooted.canary.0, "child");
        let dom: &Dom<Node> = &unrooted;
        assert_eq!(*dom, child);
        assert_eq!(format!("{unrooted:?}"), "Node child");

        assert!(unrooted == *child, "equal to a value, by object");
        assert!(UnrootedDom::from_ref(&*child, &token) == unrooted);
        assert!(unrooted.clone() == unrooted);
        assert_eq!(hash_of(&unrooted), hash_of(&child));
        let set: HashSet<_> = [unrooted.clone(), unrooted.clone()].into_iter().collect();
        assert_eq!(set.len(), 1);

        // The other ways in.
        assert!(child.as_unrooted(&token) == unrooted);
        assert!(child.as_rooted().as_unrooted(&token) == unrooted);

        // And an empty cell gives none.
        assert!(child.first_child.get_unrooted(&token).is_none());
    });
}

#[test]
fn mut_dom_get_unrooted_reads_the_object_with_the_token() {
    on_a_thread_of_its_own(|| {
        let one = node("one");
        let holder = Dom::new(Holder {
            canary: Canary("holder"),
            always: MutDom::new(&*one),
        });
        let token = no_gc();
        assert!(holder.always.get_unrooted(&token) == *one);
    });
}

#[test]
fn unrooted_dom_upcasts_and_downcasts_as_the_handle_does() {
    on_a_thread_of_its_own(|| {
        let token = no_gc();
        let div = element("div");
        let as_node: UnrootedDom<'_, Node> = UnrootedDom::upcast(div.as_unrooted(&token));
        assert_eq!(as_node.canary.0, "div");

        let back: UnrootedDom<'_, Element> =
            UnrootedDom::downcast(as_node).expect("it is an element");
        assert_eq!(back.tag, "div");

        // A node that is not an element is not one.
        let plain = node("plain");
        assert!(UnrootedDom::downcast::<Element>(plain.as_unrooted(&token)).is_none());
    });
}

/// What `UnrootedDom` borrows is the token and not the object: with the token gone, the value
/// can be held by a root, and a collection can run.
#[test]
fn a_collection_runs_once_the_unrooted_dom_is_dropped() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        owner.first_child.set(Some(&node("child")));
        {
            let token = no_gc();
            let unrooted = owner.first_child.get_unrooted(&token).expect("a child");
            assert_eq!(unrooted.canary.0, "child");
        }
        force_collect();
        assert!(!freed("child"), "still held by the cell");
        owner.first_child.clear();
        force_collect();
        assert!(freed("child"));
    });
}
