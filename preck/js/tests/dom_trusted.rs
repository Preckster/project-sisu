// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::dom::Trusted<T>` (issue 13 of `docs/design/boa-swap/milestone-2.md`), with real threads.
//!
//! The model is two DOM structs, `Thing` and `Sub`, where a `Sub` starts with a `Thing`, each
//! with a canary that records its name when the collector frees the allocation it sits in. Every
//! test runs on a thread of its own, which has a collector and a table of its own and is the
//! owner of what it makes; other threads are started inside the test. Each test ends by
//! checking that no DOM object is alive and that the table is empty.
//!
//! The tests that depend on the timing of threads are written so that the order they check does
//! not depend on it: where a thread must have dropped something before the owner looks, it is
//! joined, or a channel says so. `the_threads_drop_and_the_owner_sweeps_and_collects` has no
//! such order, on purpose. It is the one to run many times.
//!
//! Boa only: there is no `js::dom` under the feature `spidermonkey`.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;

use boa_engine::gc::{empty_trace, force_collect};
use boa_engine::prelude::{Finalize, Trace};
use js::dom::{
    DomObject, DomRoot, DomStruct, HasPrototype, Inherits, MaybeUnreflectedDom,
    PrototypeInitializer, Reflector, Trusted, destruct_trusted, live_objects, sweep_trusted,
    trusted_entries,
};

// --- The model ----------------------------------------------------------------------------------

const THING_ID: u16 = 1;
const SUB_ID: u16 = 2;

thread_local! {
    /// The names of the objects of this thread that have been freed.
    static FREED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records its name when the allocation it sits in is freed. It holds no handle.
struct Canary(String);

impl Drop for Canary {
    fn drop(&mut self) {
        // When a thread ends, the collector frees what is left while the thread's other state
        // is being destroyed, and the list may be gone by then.
        let _ = FREED.try_with(|freed| freed.borrow_mut().push(self.0.clone()));
    }
}

impl Finalize for Canary {}

// SAFETY: a name holds no handle of the collector.
unsafe impl Trace for Canary {
    empty_trace!();
}

fn freed(name: &str) -> bool {
    FREED.with(|freed| freed.borrow().iter().any(|n| n == name))
}

#[repr(C)]
#[derive(Trace, Finalize)]
struct Thing {
    reflector: Reflector,
    canary: Canary,
}

#[repr(C)]
#[derive(Trace, Finalize)]
struct Sub {
    thing: Thing,
}

// SAFETY (all the impls below): both structs are `#[repr(C)]`, aligned to 8, start with a
// `Reflector` (directly or through the parent), and are only made by `new_thing` and `new_sub`,
// which put them in the collector at once.
unsafe impl DomStruct for Thing {}
unsafe impl DomStruct for Sub {}

// SAFETY: see above; `Thing` is the parent of `Sub`.
unsafe impl DomObject for Thing {
    type ReflectorType = ();

    fn reflector(&self) -> &Reflector {
        &self.reflector
    }

    fn derives(proto_id: u16) -> bool {
        matches!(proto_id, THING_ID | SUB_ID)
    }
}

// SAFETY: as above.
unsafe impl DomObject for Sub {
    type ReflectorType = ();

    fn reflector(&self) -> &Reflector {
        self.thing.reflector()
    }

    fn derives(proto_id: u16) -> bool {
        proto_id == SUB_ID
    }
}

// SAFETY: a `Sub` starts with a `Thing`, and `is_instance` asks the object's prototype id.
unsafe impl Inherits<Thing> for Sub {
    fn is_instance(thing: &Thing) -> bool {
        Sub::derives(thing.reflector.proto_id())
    }
}

impl PrototypeInitializer for Thing {
    fn set_proto_id(&mut self, id: u16) {
        PrototypeInitializer::set_proto_id(&mut self.reflector, id);
    }
}

impl PrototypeInitializer for Sub {
    fn set_proto_id(&mut self, id: u16) {
        self.thing.set_proto_id(id);
    }
}

impl HasPrototype for Thing {
    const PROTOTYPE_ID: u16 = THING_ID;
}

impl HasPrototype for Sub {
    const PROTOTYPE_ID: u16 = SUB_ID;
}

fn thing_value(name: &str) -> Thing {
    Thing {
        reflector: Reflector::new(),
        canary: Canary(name.to_owned()),
    }
}

fn new_thing(name: &str) -> DomRoot<Thing> {
    MaybeUnreflectedDom::from_box(Box::new(thing_value(name))).into_root()
}

fn new_sub(name: &str) -> DomRoot<Sub> {
    MaybeUnreflectedDom::from_box(Box::new(Sub {
        thing: thing_value(name),
    }))
    .into_root()
}

/// Runs `test` on a thread of its own, and then checks on that thread that nothing it made is
/// alive and that its table is empty: every test must have dropped its `Trusted` by the time it
/// returns, and the sweep and a collection that follow free what was left.
#[track_caller]
fn on_a_thread_of_its_own(test: impl FnOnce() + Send + 'static) {
    let result = thread::spawn(move || {
        assert_eq!(live_objects(), Some(0), "a new thread has no DOM object");
        assert_eq!(trusted_entries(), 0, "a new thread has an empty table");
        test();
        sweep_trusted();
        force_collect();
        assert_eq!(
            trusted_entries(),
            0,
            "the test leaves an entry in the table"
        );
        assert_eq!(
            live_objects(),
            Some(0),
            "the test leaves a DOM object alive"
        );
    })
    .join();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

/// The message of a panic that was caught, or an empty string if there was none or it had none.
fn panic_message<T>(result: Result<T, Box<dyn std::any::Any + Send>>) -> String {
    match result {
        Ok(_) => String::new(),
        Err(payload) => payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            })
            .unwrap_or_default(),
    }
}

/// A fresh `Trusted` to a new `Thing` called `name`, with no handle to it left but the table's.
fn trusted_thing(name: &str) -> Trusted<Thing> {
    let thing = new_thing(name);
    Trusted::new(&*thing)
}

// --- What the issue asks for ------------------------------------------------------------------

/// An object held by a `Trusted` that was sent to another thread survives collections on its
/// owner, however many, while the other thread holds it (and the owner has swept).
#[test]
fn an_object_held_by_a_trusted_on_another_thread_survives_collections() {
    on_a_thread_of_its_own(|| {
        let (send, receive) = mpsc::channel::<Trusted<Thing>>();
        let (holding, hold) = mpsc::channel::<()>();
        let (release, released) = mpsc::channel::<()>();
        let other = thread::spawn(move || {
            let trusted = receive.recv().expect("the Trusted");
            holding.send(()).expect("the owner is waiting");
            // Held while the owner collects.
            released.recv().expect("the owner says when");
            drop(trusted);
        });

        send.send(trusted_thing("held")).expect("the other thread");
        hold.recv().expect("the other thread has it");

        for _ in 0..5 {
            force_collect();
            assert_eq!(sweep_trusted(), 0, "a count above zero is not swept");
            force_collect();
            assert!(!freed("held"), "kept by the other thread's Trusted");
        }
        assert_eq!(trusted_entries(), 1);
        assert_eq!(live_objects(), Some(1));

        release.send(()).expect("the other thread");
        other.join().expect("the other thread ends");

        // Dropped on the other thread: freed by the first collection after the next sweep, and
        // not before.
        force_collect();
        assert!(!freed("held"), "the table still holds the handle");
        assert_eq!(sweep_trusted(), 1);
        force_collect();
        assert!(freed("held"), "freed within one sweep after the drop");
        assert_eq!(trusted_entries(), 0);
    });
}

/// The same, with the owner rooting the object again on its own thread after the `Trusted` came
/// back: the thread that holds a `Trusted` has not changed what it points at.
#[test]
fn a_trusted_that_comes_back_still_roots_the_object() {
    on_a_thread_of_its_own(|| {
        let (there, other_receives) = mpsc::channel::<Trusted<Thing>>();
        let (back, owner_receives) = mpsc::channel::<Trusted<Thing>>();
        let other = thread::spawn(move || {
            let trusted = other_receives.recv().expect("the Trusted");
            back.send(trusted).expect("the owner");
        });

        there
            .send(trusted_thing("round-trip"))
            .expect("the other thread");
        other.join().expect("the other thread ends");
        force_collect();
        force_collect();
        let trusted = owner_receives.recv().expect("it came back");
        let root = trusted.root();
        assert_eq!(root.canary.0, "round-trip");
        assert!(!freed("round-trip"));
        drop(trusted);
        drop(root);
    });
}

/// The last `Trusted` dropped on another thread frees the object within one sweep after it, and
/// the sweep that `Trusted::new` makes is one of them.
#[test]
fn the_last_trusted_dropped_on_another_thread_frees_the_object_within_one_sweep() {
    on_a_thread_of_its_own(|| {
        let trusted = trusted_thing("gone");
        let clone = trusted.clone();
        thread::spawn(move || drop(trusted))
            .join()
            .expect("the other thread ends");
        force_collect();
        sweep_trusted();
        force_collect();
        assert!(!freed("gone"), "a clone is still held here");
        assert_eq!(trusted_entries(), 1);

        thread::spawn(move || drop(clone))
            .join()
            .expect("the other thread ends");
        // Not swept yet: the table's handle is still there.
        assert_eq!(trusted_entries(), 1);
        force_collect();
        assert!(!freed("gone"));

        // The sweep of the next `Trusted::new`, of another object.
        let other = new_thing("bystander");
        let bystander = Trusted::new(&*other);
        assert_eq!(trusted_entries(), 1, "`gone` is swept, `bystander` is new");
        force_collect();
        assert!(
            freed("gone"),
            "freed by the first collection after that sweep"
        );
        assert!(!freed("bystander"));
        drop(bystander);
        drop(other);
    });
}

/// `root()` on a thread other than the owner's panics, as `script_bindings/refcounted.rs` does,
/// and the object is not harmed by it.
#[test]
fn root_on_the_wrong_thread_panics() {
    on_a_thread_of_its_own(|| {
        let trusted = trusted_thing("owned-here");
        let trusted = thread::spawn(move || {
            let panicked = catch_unwind(AssertUnwindSafe(|| {
                let _ = trusted.root();
            }));
            assert!(
                panic_message(panicked).contains("not the thread that owns the object"),
                "root() on the wrong thread panics, and says why"
            );
            trusted
        })
        .join()
        .expect("the other thread ends");

        force_collect();
        assert!(!freed("owned-here"));
        assert_eq!(
            trusted.root().canary.0,
            "owned-here",
            "it still roots at home"
        );
        drop(trusted);
    });
}

/// A thread that has never made a `Trusted` is not the owner of anything either.
#[test]
fn root_on_a_thread_that_owns_nothing_panics() {
    on_a_thread_of_its_own(|| {
        let trusted = trusted_thing("not-yours");
        let result = thread::spawn(move || {
            // This thread has no table yet; root() makes one and finds it is not the owner.
            let panicked = catch_unwind(AssertUnwindSafe(|| {
                let _ = trusted.root();
            }));
            (
                panic_message(panicked).contains("not the thread that owns the object"),
                trusted_entries(),
                trusted,
            )
        })
        .join()
        .expect("the other thread ends");
        assert!(result.0);
        assert_eq!(result.1, 0);
        drop(result.2);
    });
}

/// The table is empty after `destruct_trusted`, and what it held is free to go.
#[test]
fn the_table_is_empty_after_destruct() {
    on_a_thread_of_its_own(|| {
        let first = trusted_thing("first");
        let second = trusted_thing("second");
        assert_eq!(trusted_entries(), 2);
        force_collect();
        assert!(!freed("first") && !freed("second"));

        destruct_trusted();
        assert_eq!(trusted_entries(), 0);
        force_collect();
        assert!(freed("first") && freed("second"), "the table held them");

        // A `Trusted` that outlives its table cannot be rooted: its object may be gone.
        let panicked = catch_unwind(AssertUnwindSafe(|| first.root()));
        assert!(
            panic_message(panicked).contains("emptied"),
            "a Trusted from before destruct_trusted panics and says why"
        );
        drop(first);
        drop(second);

        // And the table goes on working afterwards.
        let third = trusted_thing("third");
        assert_eq!(trusted_entries(), 1);
        force_collect();
        assert_eq!(third.root().canary.0, "third");
        drop(third);
    });
}

// --- The rest of the design ---------------------------------------------------------------------

/// The count decides, across clones and threads: the object is kept until the last of them goes.
#[test]
fn clones_on_several_threads_keep_the_object_until_the_last_one_goes() {
    on_a_thread_of_its_own(|| {
        let trusted = trusted_thing("shared");
        let (hold_send, hold_receive) = mpsc::channel::<()>();
        let mut others = Vec::new();
        let mut releases = Vec::new();
        for _ in 0..4 {
            let clone = trusted.clone();
            let (release, released) = mpsc::channel::<()>();
            let hold = hold_send.clone();
            releases.push(release);
            others.push(thread::spawn(move || {
                hold.send(()).expect("the owner");
                released.recv().expect("the owner says when");
                drop(clone);
            }));
        }
        for _ in 0..4 {
            hold_receive.recv().expect("each thread holds one");
        }
        drop(trusted);

        for release in releases {
            sweep_trusted();
            force_collect();
            assert!(!freed("shared"), "some clone is still held");
            release.send(()).expect("the thread");
            // The thread ends after the drop, so by the time of the join its clone is gone.
            others.remove(0).join().expect("the thread ends");
        }
        sweep_trusted();
        force_collect();
        assert!(freed("shared"));
    });
}

/// The count went to zero on another thread, and the owner makes a `Trusted` to the object
/// before it has swept: the sweep that `Trusted::new` starts with drops the old entry, the new
/// `Trusted` gets a new one, and the object, which the owner holds all the while, is not lost.
/// (The window in which `new` meets an entry whose count is zero and whose key has not been
/// told yet is a few instructions wide; the test with the replaced anchors, below, tries for it.)
#[test]
fn a_new_trusted_after_the_last_was_dropped_elsewhere_keeps_the_object() {
    on_a_thread_of_its_own(|| {
        let object = new_thing("revived");
        let trusted = Trusted::new(&*object);
        thread::spawn(move || drop(trusted))
            .join()
            .expect("the other thread ends");
        // The count is zero, the owner has been told, and has not swept.

        let again = Trusted::new(&*object);
        drop(object);
        assert_eq!(trusted_entries(), 1, "one entry, and it is the new one");
        assert_eq!(sweep_trusted(), 0, "its count is above zero");
        force_collect();
        force_collect();
        assert!(!freed("revived"));
        assert_eq!(again.root().canary.0, "revived");

        thread::spawn(move || drop(again))
            .join()
            .expect("the other thread ends");
        assert_eq!(sweep_trusted(), 1);
        force_collect();
        assert!(freed("revived"));
    });
}

/// The owner drops its own last `Trusted`: the same path as another thread's, one sweep later.
#[test]
fn the_owner_dropping_the_last_trusted_is_swept_like_any_other() {
    on_a_thread_of_its_own(|| {
        let trusted = trusted_thing("own-drop");
        drop(trusted);
        force_collect();
        assert!(!freed("own-drop"), "kept until the sweep");
        assert_eq!(sweep_trusted(), 1);
        force_collect();
        assert!(freed("own-drop"));
        assert_eq!(sweep_trusted(), 0, "nothing more to do: an atomic read");
    });
}

/// A `Trusted<Sub>` and a `Trusted<Thing>` to the same object share one entry and one count.
#[test]
fn a_trusted_to_the_parent_and_one_to_the_child_share_an_entry() {
    on_a_thread_of_its_own(|| {
        let sub = new_sub("sub");
        let as_sub = Trusted::new(&*sub);
        let thing = DomRoot::upcast::<Thing>(sub);
        let as_thing = Trusted::new(&*thing);
        drop(thing);
        assert_eq!(trusted_entries(), 1);

        drop(as_sub);
        sweep_trusted();
        force_collect();
        assert!(!freed("sub"), "the Trusted<Thing> is alive");
        assert_eq!(as_thing.root().canary.0, "sub");

        drop(as_thing);
        sweep_trusted();
        force_collect();
        assert!(freed("sub"));
    });
}

/// A thread that ends with entries in its table does not crash: the table does not give its
/// handles back among the thread's other destructors, and the `Trusted` that went away can be
/// dropped afterwards.
#[test]
fn a_thread_that_ends_with_entries_in_its_table_ends_in_order() {
    let trusted = thread::spawn(|| {
        let trusted = trusted_thing("left-behind");
        assert_eq!(trusted_entries(), 1);
        trusted
    })
    .join()
    .expect("the thread ends without a crash");
    // The owner is gone. Dropping tells nobody, and does not touch the freed heap.
    drop(trusted.clone());
    drop(trusted);

    // And a thread that ends in order, having emptied the table, with the object freed.
    on_a_thread_of_its_own(|| {
        let trusted = trusted_thing("in-order");
        destruct_trusted();
        drop(trusted);
    });
}

/// A `Trusted` is `Send` for any DOM object, and is not `Sync`.
#[test]
fn trusted_is_send_and_not_sync() {
    fn is_send<T: Send>() {}
    is_send::<Trusted<Thing>>();
    is_send::<Trusted<Sub>>();

    // A type that is `Sync` has two impls to choose from and the compiler cannot infer which
    // is meant; a type that is not has one. So this compiles only while `Trusted` is not `Sync`.
    trait AmbiguousIfSync<A> {
        fn check() {}
    }
    impl<T: ?Sized> AmbiguousIfSync<()> for T {}
    impl<T: ?Sized + Sync> AmbiguousIfSync<u8> for T {}
    <Trusted<Thing> as AmbiguousIfSync<_>>::check();
}

// --- The ones with no order -----------------------------------------------------------------------

/// The owner replaces the `Trusted` that keeps each object alive by a new one, over and over,
/// and hands the old one to another thread to be dropped, so that the other thread's drop and
/// the owner's `Trusted::new` for the same object come close together. Whatever the order, an
/// object that a `Trusted` is held for is never freed, and none is left when they are gone.
#[test]
fn the_owner_replaces_its_trusted_while_other_threads_drop_the_old_ones() {
    const SLOTS: usize = 8;
    const ROUNDS: usize = 3000;

    on_a_thread_of_its_own(|| {
        let (dropper, drops) = mpsc::channel::<Trusted<Thing>>();
        let drops = std::sync::Arc::new(std::sync::Mutex::new(drops));
        let workers: Vec<_> = (0..2)
            .map(|_| {
                let drops = std::sync::Arc::clone(&drops);
                thread::spawn(move || {
                    loop {
                        let next = drops.lock().expect("the list").recv();
                        match next {
                            Ok(trusted) => drop(trusted),
                            Err(_) => break,
                        }
                    }
                })
            })
            .collect();

        let mut names: Vec<String> = Vec::new();
        let mut retired: Vec<String> = Vec::new();
        let mut anchors: Vec<Option<Trusted<Thing>>> = Vec::new();
        for slot in 0..SLOTS {
            names.push(format!("slot-{slot}-0"));
            anchors.push(Some(trusted_thing(&names[slot])));
        }

        for round in 1..=ROUNDS {
            let slot = round % SLOTS;
            // The owner holds the object, gives the only `Trusted` to a worker to be dropped,
            // and makes a new one at once. The worker may or may not have dropped the old one
            // by then.
            let root = anchors[slot].as_ref().expect("an anchor").root();
            let old = anchors[slot].take().expect("an anchor");
            dropper.send(old).expect("a worker");
            if round % 3 == 0 {
                thread::yield_now();
            }
            anchors[slot] = Some(Trusted::new(&*root));
            drop(root);

            if round % 16 == 0 {
                sweep_trusted();
                force_collect();
                for name in &names {
                    assert!(!freed(name), "{name} was freed while a Trusted is held");
                }
            }
            if round % 256 == 0 {
                // A new object in this slot: the old one goes when its last `Trusted` does.
                retired.push(std::mem::replace(
                    &mut names[slot],
                    format!("slot-{slot}-{round}"),
                ));
                let old = anchors[slot].replace(trusted_thing(&names[slot]));
                dropper.send(old.expect("an anchor")).expect("a worker");
            }
        }

        drop(dropper);
        for worker in workers {
            worker.join().expect("a worker ends");
        }
        for (slot, anchor) in anchors.iter().enumerate() {
            let anchor = anchor.as_ref().expect("an anchor");
            assert_eq!(anchor.root().canary.0, names[slot]);
        }
        drop(anchors);
        sweep_trusted();
        force_collect();
        for name in names.iter().chain(&retired) {
            assert!(freed(name), "{name} is freed at the end");
        }
    });
}

/// Worker threads clone, drop and send back `Trusted` to objects that the owner makes, while the
/// owner sweeps and collects at the same time. Nothing that a `Trusted` is held for is ever
/// freed, and when the last one is gone everything is.
#[test]
fn the_threads_drop_and_the_owner_sweeps_and_collects() {
    const WORKERS: usize = 4;
    const OBJECTS: usize = 150;

    on_a_thread_of_its_own(|| {
        let (back, owner_receives) = mpsc::channel::<Trusted<Thing>>();
        let mut senders = Vec::new();
        let mut workers = Vec::new();
        for worker in 0..WORKERS {
            let (send, receive) = mpsc::channel::<Trusted<Thing>>();
            let back = back.clone();
            senders.push(send);
            workers.push(thread::spawn(move || {
                let mut kept: Vec<Trusted<Thing>> = Vec::new();
                for (turn, trusted) in receive.into_iter().enumerate() {
                    kept.push(trusted.clone());
                    kept.push(trusted.clone());
                    if kept.len() > 5 {
                        // Dropped here, on a thread that does not own it.
                        kept.remove(0);
                    }
                    if (turn + worker) % 3 == 0 {
                        back.send(trusted).expect("the owner");
                    } else {
                        drop(trusted);
                    }
                }
                drop(kept);
            }));
        }
        drop(back);

        let mut returned = 0;
        for index in 0..OBJECTS {
            let name = format!("object-{index}");
            let trusted = trusted_thing(&name);
            senders[index % WORKERS]
                .send(trusted.clone())
                .expect("a worker");
            senders[(index + 1) % WORKERS]
                .send(trusted)
                .expect("a worker");

            if index % 4 == 0 {
                sweep_trusted();
                force_collect();
            }
            while let Ok(trusted) = owner_receives.try_recv() {
                force_collect();
                let root = trusted.root();
                assert!(!freed(&root.canary.0), "freed while a Trusted is held");
                returned += 1;
            }
        }

        drop(senders);
        for worker in workers {
            worker.join().expect("a worker ends");
        }
        for trusted in owner_receives.try_iter() {
            force_collect();
            assert!(!freed(&trusted.root().canary.0));
            returned += 1;
        }
        assert!(returned > 0, "the workers sent some back");

        sweep_trusted();
        force_collect();
        for index in 0..OBJECTS {
            assert!(freed(&format!("object-{index}")), "object-{index} is freed");
        }
    });
}
