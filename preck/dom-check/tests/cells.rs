// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cells of `js::dom` (`MutNullableDom`, `DomRefCell`, `DomOnceCell`, issue 11 of
//! `docs/design/boa-swap/milestone-2.md`) in a struct that `#[dom_struct]` wrote, traced by the
//! `Trace` that `#[derive(JSTraceable)]` writes for it.
//!
//! `preck/js/tests/dom_cells.rs` has the tests of the cells themselves, on a struct derived with
//! Boa's own `Trace`. This file is about the other half: the macros' output, which is what
//! `script` will have, must accept the cells as fields and report them. A cell that the derive did
//! not report would be a root, and the tree below would not be collected.
//!
//! Every test runs on a thread of its own, so that it has a collector and a count of its own, and
//! ends by checking that it leaves no DOM object alive.
//!
//! Boa only: there is no `js::dom` under the feature `spidermonkey`.

#![cfg(all(
    feature = "boa",
    not(feature = "spidermonkey"),
    target_pointer_width = "64"
))]
#![deny(unsafe_code)]

use boa_engine::gc::force_collect;
use dom_struct::dom_struct;
use js::dom::{Dom, DomOnceCell, DomRefCell, DomRoot, MutNullableDom, live_objects};
use malloc_size_of_derive::MallocSizeOf;
use preck_dom_check::model::{Canary, was_dropped};
use preck_dom_check::{
    DomObject, HasParent, JSTraceable, MutDomObject, Reflector, malloc_size_of, script_bindings,
};

/// A node with the cells that Servo's `Node` has, written with the real macros. (It is called
/// `Other` because the macros look for its prototype id in the model's `PrototypeList::ID`, which
/// has a variant of that name for the structs of tests.)
#[dom_struct]
struct Other {
    reflector_: Reflector,
    #[no_trace]
    canary: Canary,
    #[ignore_malloc_size_of = "a cell of handles"]
    parent: MutNullableDom<Other>,
    #[ignore_malloc_size_of = "a cell of handles"]
    first_child: MutNullableDom<Other>,
    #[ignore_malloc_size_of = "a cell of handles"]
    next_sibling: MutNullableDom<Other>,
    #[ignore_malloc_size_of = "a cell of handles"]
    kids: DomRefCell<Vec<Dom<Other>>>,
    #[ignore_malloc_size_of = "a cell of a handle"]
    once: DomOnceCell<Other>,
}

fn other(name: &'static str) -> Dom<Other> {
    Dom::new(Other {
        reflector_: Reflector::default(),
        canary: Canary(name),
        parent: MutNullableDom::default(),
        first_child: MutNullableDom::default(),
        next_sibling: MutNullableDom::default(),
        kids: DomRefCell::new(Vec::new()),
        once: DomOnceCell::default(),
    })
}

fn live() -> usize {
    live_objects().expect(
        "this build does not count live DOM objects: test a debug build, or add --features dom-live-count",
    )
}

/// Runs `test` on a thread of its own, and then checks on that thread that nothing it made is
/// alive.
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

/// Appends `child` as the last child of `parent`: the child's parent, the parent's first child
/// or the last child's next sibling.
fn append_child(parent: &Other, child: &Other) {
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

#[test]
fn a_tree_through_the_cells_of_a_dom_struct_is_collected_where_it_is_detached() {
    on_a_thread_of_its_own(|| {
        let root = other("root");
        for name in ["first", "second", "third"] {
            append_child(&root, &other(name));
            force_collect();
        }
        let second = root
            .first_child
            .get()
            .and_then(|first| first.next_sibling.get())
            .expect("second");
        append_child(&second, &other("grandchild"));
        force_collect();
        for name in ["root", "first", "second", "third", "grandchild"] {
            assert!(!was_dropped(name), "{name} is attached");
        }

        // Cut the second out: the first's next sibling is the third now.
        let first = root.first_child.get().expect("first");
        first
            .next_sibling
            .set(second.next_sibling.take().as_deref());
        second.parent.clear();
        drop(second);
        force_collect();

        assert!(
            was_dropped("second") && was_dropped("grandchild"),
            "what was detached, with what hangs from it"
        );
        for name in ["root", "first", "third"] {
            assert!(!was_dropped(name), "{name} is attached");
        }
        assert_eq!(live(), 3);
    });
}

#[test]
fn the_cells_of_a_dom_struct_survive_a_collection_while_they_are_borrowed_or_filled() {
    on_a_thread_of_its_own(|| {
        let owner = other("owner");

        // While a `DomRefCell` is borrowed mutably.
        {
            let mut kids = owner.kids.borrow_mut();
            kids.push(other("kid"));
            force_collect();
            assert!(!was_dropped("kid"));
        }
        force_collect();
        assert!(!was_dropped("kid"));

        // While a `MutNullableDom` is being filled, and a `DomOnceCell` too.
        let lazy = owner.first_child.or_init(|| {
            let lazy = DomRoot::from(other("lazy"));
            force_collect();
            lazy
        });
        let once = owner.once.init_once(|| {
            let once = DomRoot::from(other("once"));
            force_collect();
            once
        });
        assert!(lazy.canary.0 == "lazy" && once.canary.0 == "once");
        drop(lazy);
        force_collect();
        assert!(!was_dropped("lazy") && !was_dropped("once") && !was_dropped("kid"));

        owner.kids.borrow_mut().clear();
        owner.first_child.clear();
        force_collect();
        assert!(was_dropped("kid") && was_dropped("lazy"));
        assert!(!was_dropped("once"), "a once cell is not emptied");
        drop(owner);
        force_collect();
        assert!(was_dropped("once"));
    });
}
