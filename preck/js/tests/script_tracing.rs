// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names that issue 3 of milestone 4 (`docs/design/boa-swap/milestone-4.md`) adds to the stand-in for the
//! tracing of `script` (`preck/js/src/boa/script/tracing.rs`, and `MutNullableDom::is_some`), in the form that
//! `script` uses them.
//!
//! - `js::rust::{Rootable, Traceable}` and `js::gc::Initialize`, at the paths that `mozjs` has them.
//! - `MutNullableDom::is_some`, which Servo's first monthly merge added.
//! - A list of weak references inside an object that is traced with `js::custom_trace!`, as `script`'s
//!   `WeakRangeVec` is on Boa: a target that is dropped is gone from the list after a collection.
//!
//! Every test runs on a thread of its own, so that it has a collector of its own, and ends by checking that it
//! leaves no allocation of the collector alive. Boa only: there is no `js::dom` under the feature `spidermonkey`.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::cell::RefCell;

use boa_engine::gc::{GcRefCell, empty_trace, force_collect};
use boa_engine::prelude::{Finalize, Trace};
use js::dom::{Dom, DomStruct, MutNullableDom, WeakRef, WeakRefVec, WeakReferenceable, testing};
use js::gc::Initialize;

thread_local! {
    /// The names of the objects of this thread that have been freed.
    static FREED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Records its name when the allocation it sits in is freed. It holds no handle.
struct Canary(&'static str);

impl Drop for Canary {
    fn drop(&mut self) {
        // When a thread ends, the collector frees what is left while the thread's other state is being
        // destroyed, and the list may be gone by then.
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

/// Runs `test` on a thread of its own, and then shuts the thread down and checks that nothing it made is alive.
#[track_caller]
fn on_a_thread_of_its_own(test: impl FnOnce() + Send + 'static) {
    let report = testing::on_a_thread_of_its_own(test);
    assert_eq!(
        report.live_allocations, 0,
        "the test leaves an allocation of the collector alive"
    );
}

// --- Rootable, Traceable, Initialize -------------------------------------------------------------

#[derive(Trace, Finalize)]
struct Rootables;

impl js::rust::Rootable for Rootables {}

/// `js::rust::Rootable` and `js::gc::Rootable` are one trait, as in `mozjs`, and `js::rust::Traceable` is the one
/// of `js::gc`.
#[test]
fn rootable_and_traceable_are_at_the_paths_that_mozjs_has_them() {
    fn rootable<T: js::gc::Rootable>() {}
    fn traceable_of_rust<T: js::rust::Traceable>() {}
    fn traceable_of_gc<T: js::gc::Traceable>() {}
    rootable::<Rootables>();
    traceable_of_rust::<Rootables>();
    traceable_of_gc::<Rootables>();
    traceable_of_rust::<Vec<Rootables>>();
}

/// `Initialize` is `mozjs`'s: an `Option` has a default of `None`, and a type without one says so.
#[test]
fn initialize_gives_none_for_the_default_of_an_option() {
    struct NoDefault;
    impl Initialize for NoDefault {
        unsafe fn initial() -> Option<Self> {
            None
        }
    }
    // SAFETY: `None` is not a value that can be collected.
    unsafe {
        assert!(matches!(<Option<u8> as Initialize>::initial(), Some(None)));
        assert!(NoDefault::initial().is_none());
    }
}

// --- MutNullableDom::is_some -----------------------------------------------------------------------

#[repr(C)]
#[derive(Trace, Finalize)]
struct Node {
    canary: Canary,
    first_child: MutNullableDom<Node>,
}

// SAFETY: `#[repr(C)]`, aligned to 8, and only made in `Dom::new`.
unsafe impl DomStruct for Node {}
impl WeakReferenceable for Node {}

fn node(name: &'static str) -> Dom<Node> {
    Dom::new(Node {
        canary: Canary(name),
        first_child: MutNullableDom::new(None),
    })
}

#[test]
fn mut_nullable_dom_is_some_says_whether_a_value_is_set_without_rooting_it() {
    on_a_thread_of_its_own(|| {
        let owner = node("owner");
        assert!(!owner.first_child.is_some());
        let child = node("child");
        owner.first_child.set(Some(&child));
        assert!(owner.first_child.is_some());
        owner.first_child.clear();
        assert!(!owner.first_child.is_some());
        owner.first_child.set(Some(&child));
        drop(child);
        force_collect();
        assert!(
            owner.first_child.is_some() && !freed("child"),
            "the cell holds it"
        );
        assert_eq!(owner.first_child.take().expect("set").canary.0, "child");
        assert!(!owner.first_child.is_some());
    });
}

// --- A list of weak references in a traced object ----------------------------------------------------

/// `script`'s `WeakRangeVec` on Boa, written as `components/script/dom/range/range.rs` writes it: a cell of a
/// `WeakRefVec`, reported with `js::custom_trace!` and `mark`, and no cleaning in `trace`.
#[derive(Default)]
struct WeakRangeVec {
    cell: GcRefCell<WeakRefVec<Node>>,
}

// SAFETY: the one field that holds handles is reported.
unsafe impl js::gc::Traceable for WeakRangeVec {
    js::custom_trace!(this, mark, {
        mark(&this.cell);
    });
}
js::impl_finalize!(WeakRangeVec);

#[repr(C)]
#[derive(Trace, Finalize)]
struct Document {
    canary: Canary,
    live_ranges: WeakRangeVec,
}

// SAFETY: `#[repr(C)]`, aligned to 8, and only made in `Dom::new`.
unsafe impl DomStruct for Document {}

/// A target that is dropped is gone from the list after a collection: it is not kept alive by the list, the
/// list's own object is traced (not a root), and the dead reference is dropped when the list is next used, as
/// `WeakRefVec::update` and `retain_alive` do (what `script` calls).
#[test]
fn a_dropped_target_is_gone_from_a_traced_list_after_a_collection() {
    on_a_thread_of_its_own(|| {
        let document = Dom::new(Document {
            canary: Canary("document"),
            live_ranges: WeakRangeVec::default(),
        });
        let first = node("first");
        let second = node("second");
        let third = node("third");
        for target in [&first, &second, &third] {
            document
                .live_ranges
                .cell
                .borrow_mut()
                .push(WeakRef::new(&**target));
        }
        assert_eq!(document.live_ranges.cell.borrow().len(), 3);

        drop(second);
        force_collect();
        assert!(freed("second"), "the list does not keep it");
        // The list is traced with the document, and the dead reference is still in it until it is used.
        assert_eq!(document.live_ranges.cell.borrow().len(), 3);
        document.live_ranges.cell.borrow_mut().retain_alive();
        assert_eq!(document.live_ranges.cell.borrow().len(), 2);
        let mut names: Vec<&str> = document
            .live_ranges
            .cell
            .borrow()
            .iter()
            .filter_map(|weak| weak.root())
            .map(|root| root.canary.0)
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["first", "third"]);

        // The document is collected with its list, and the ranges with the handles that hold them.
        drop(first);
        drop(third);
        drop(document);
        force_collect();
        assert!(freed("document") && freed("first") && freed("third"));
    });
}
