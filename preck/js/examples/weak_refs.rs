// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cost of `js::dom::WeakRef` (issue 12 of `docs/design/boa-swap/milestone-2.md`): the bytes
//! and the time of 100,000 weak references, because each is an ephemeron in the collector's list
//! (`WeakGc::new`, `core/gc/src/pointers/weak.rs`), where on SpiderMonkey it is a `Weak` of an
//! `Rc` and costs the collector nothing.
//!
//! It prints, for 100,000 objects and 100,000 weak references:
//!
//! 1. the bytes: what an object, a weak reference to a different object each (the usual
//!    case: a list of the ranges of a document) and a weak reference to one object each cost
//!    in the collector (`control::bytes_allocated`, headers included), and what the
//!    weak reference is outside it (`size_of`);
//! 2. the time to make 100,000 weak references, to root them, to ask if they are alive, to
//!    clone and to drop them, next to the same with `std::rc::Rc` and `Weak`;
//! 3. the time of one collection that frees nothing, with and without the weak references, and
//!    of one that frees every object, with and without them: what the ephemerons add to the
//!    collector's work.
//!
//! Run it in a release build:
//!
//! ```sh
//! cargo run --release -p preck-js --no-default-features --features boa --example weak_refs
//! ```
//!
//! Each figure is the median of seven runs, with the least and the greatest beside it. Every run
//! is on a thread of its own, so that it starts with an empty collector.

fn main() {
    #[cfg(all(
        feature = "boa",
        not(feature = "spidermonkey"),
        target_pointer_width = "64"
    ))]
    measure::run();

    #[cfg(not(all(
        feature = "boa",
        not(feature = "spidermonkey"),
        target_pointer_width = "64"
    )))]
    eprintln!(
        "weak_refs measures js::dom, which is there on Boa and on 64-bit targets only: \
         build with --no-default-features --features boa"
    );
}

#[cfg(all(
    feature = "boa",
    not(feature = "spidermonkey"),
    target_pointer_width = "64"
))]
mod measure {
    use std::hint::black_box;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use boa_engine::gc::{Finalize, Trace, control, empty_trace, force_collect};
    use js::dom::{Dom, DomRoot, DomStruct, WeakRef, WeakReferenceable};

    /// How many objects, and how many weak references.
    const COUNT: usize = 100_000;
    /// Every figure is taken this many times.
    const RUNS: usize = 7;

    /// An object of the size of a small DOM object: 64 bytes beside its header.
    #[repr(C)]
    struct Object {
        data: [u64; 8],
    }

    impl Finalize for Object {}

    // SAFETY: it holds no handle of the collector.
    unsafe impl Trace for Object {
        empty_trace!();
    }

    // SAFETY: `#[repr(C)]` and aligned to 8.
    unsafe impl DomStruct for Object {}
    impl WeakReferenceable for Object {}

    fn object(n: usize) -> Dom<Object> {
        Dom::new(Object {
            data: [n as u64; 8],
        })
    }

    /// Runs `body` on a thread of its own, and returns what it returns.
    fn on_a_thread<R: Send + 'static>(body: impl FnOnce() -> R + Send + 'static) -> R {
        std::thread::spawn(move || {
            let result = body();
            force_collect();
            result
        })
        .join()
        .expect("the measurement does not panic")
    }

    fn time<R>(body: impl FnOnce() -> R) -> (Duration, R) {
        let start = Instant::now();
        let result = body();
        (start.elapsed(), result)
    }

    /// Median, least and greatest of a row of figures.
    fn summary(mut row: Vec<f64>) -> (f64, f64, f64) {
        row.sort_by(f64::total_cmp);
        (row[row.len() / 2], row[0], row[row.len() - 1])
    }

    /// Prints a row of milliseconds, and the time for one item in nanoseconds.
    fn print_ms(name: &str, row: Vec<Duration>, items: usize) {
        let (median, least, greatest) =
            summary(row.iter().map(|d| d.as_secs_f64() * 1000.0).collect());
        println!(
            "  {name:<58} {median:>8.2} ms ({:>6.1} ns each)  [{least:.2} to {greatest:.2}]",
            median * 1e6 / items as f64
        );
    }

    fn runs(mut one: impl FnMut() -> Duration) -> Vec<Duration> {
        (0..RUNS).map(|_| one()).collect()
    }

    pub fn run() {
        println!(
            "100,000 objects of {} bytes, release build",
            size_of::<Object>()
        );
        bytes();
        println!();
        operations();
        println!();
        collections();
    }

    // --- 1. Bytes -----------------------------------------------------------------------------

    fn bytes() {
        let (objects, to_distinct, to_one, vec_bytes) = on_a_thread(|| {
            let before = control::bytes_allocated();
            let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
            let objects = control::bytes_allocated() - before;

            let before = control::bytes_allocated();
            let weak: Vec<WeakRef<Object>> = held.iter().map(|o| WeakRef::new(&**o)).collect();
            let to_distinct = control::bytes_allocated() - before;

            let before = control::bytes_allocated();
            let same: Vec<WeakRef<Object>> = (0..COUNT).map(|_| WeakRef::new(&*held[0])).collect();
            let to_one = control::bytes_allocated() - before;

            let vec_bytes = weak.capacity() * size_of::<WeakRef<Object>>();
            black_box((&weak, &same));
            (objects, to_distinct, to_one, vec_bytes)
        });
        let rc = std::mem::size_of::<std::rc::Weak<Object>>();
        println!("1. Bytes in the collector (control::bytes_allocated, headers included)");
        println!(
            "  100,000 objects                                  {:>10} B  ({} B each)",
            objects,
            objects / COUNT
        );
        println!(
            "  100,000 weak references, one to each object      {:>10} B  ({} B each)",
            to_distinct,
            to_distinct / COUNT
        );
        println!(
            "  100,000 weak references, all to one object       {:>10} B  ({} B each)",
            to_one,
            to_one / COUNT
        );
        println!(
            "  outside the collector: size_of::<WeakRef<_>>() = {} B, so a Vec of 100,000 is {} B; \
             std::rc::Weak is {rc} B",
            size_of::<WeakRef<Object>>(),
            vec_bytes
        );
    }

    // --- 2. Operations -------------------------------------------------------------------------

    fn operations() {
        println!(
            "2. Time of 100,000 operations (the first column is a weak reference of this crate)"
        );

        let make = runs(|| {
            on_a_thread(|| {
                let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
                let (elapsed, weak) =
                    time(|| held.iter().map(|o| WeakRef::new(&**o)).collect::<Vec<_>>());
                black_box(&weak);
                drop(weak);
                drop(held);
                elapsed
            })
        });
        print_ms("make a weak reference (WeakRef::new)", make, COUNT);

        let make_rc = runs(|| {
            let held: Vec<Rc<Object>> = (0..COUNT)
                .map(|n| {
                    Rc::new(Object {
                        data: [n as u64; 8],
                    })
                })
                .collect();
            let (elapsed, weak) = time(|| held.iter().map(Rc::downgrade).collect::<Vec<_>>());
            black_box(&weak);
            elapsed
        });
        print_ms(
            "  the same on SpiderMonkey's side (Rc::downgrade)",
            make_rc,
            COUNT,
        );

        let (root, alive, clone, drop_weak) = {
            let mut root = Vec::new();
            let mut alive = Vec::new();
            let mut clone = Vec::new();
            let mut dropped = Vec::new();
            for _ in 0..RUNS {
                let (r, a, c, d) = on_a_thread(|| {
                    let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
                    let weak: Vec<WeakRef<Object>> =
                        held.iter().map(|o| WeakRef::new(&**o)).collect();
                    let (r, roots) = time(|| {
                        weak.iter()
                            .map(WeakRef::root)
                            .collect::<Vec<Option<DomRoot<Object>>>>()
                    });
                    black_box(&roots);
                    drop(roots);
                    let (a, count) = time(|| weak.iter().filter(|w| w.is_alive()).count());
                    assert_eq!(count, COUNT);
                    let (c, clones) = time(|| weak.to_vec());
                    black_box(&clones);
                    let (d, ()) = time(|| drop(clones));
                    drop(weak);
                    drop(held);
                    (r, a, c, d)
                });
                root.push(r);
                alive.push(a);
                clone.push(c);
                dropped.push(d);
            }
            (root, alive, clone, dropped)
        };
        print_ms("root a weak reference (root, an upgrade)", root, COUNT);
        print_ms("ask if it is alive (is_alive)", alive, COUNT);
        print_ms("clone a weak reference", clone, COUNT);
        print_ms(
            "drop a clone (the count of the ephemeron goes down)",
            drop_weak,
            COUNT,
        );

        let upgrade_rc = runs(|| {
            let held: Vec<Rc<Object>> = (0..COUNT)
                .map(|n| {
                    Rc::new(Object {
                        data: [n as u64; 8],
                    })
                })
                .collect();
            let weak: Vec<_> = held.iter().map(Rc::downgrade).collect();
            let (elapsed, up) =
                time(|| weak.iter().map(std::rc::Weak::upgrade).collect::<Vec<_>>());
            black_box(&up);
            elapsed
        });
        print_ms(
            "  root on SpiderMonkey's side (Weak::upgrade)",
            upgrade_rc,
            COUNT,
        );
    }

    // --- 3. Collections ---------------------------------------------------------------------------

    /// The time of a collection in a heap of 100,000 objects, after `setup`, which gives what
    /// the heap holds for the collection.
    fn collection(setup: impl FnOnce() -> Box<dyn std::any::Any> + Send + 'static) -> Duration {
        on_a_thread(move || {
            let kept = setup();
            let (elapsed, ()) = time(force_collect);
            black_box(&kept);
            drop(kept);
            elapsed
        })
    }

    fn collections() {
        println!("3. Time of one collection (a heap of 100,000 objects)");

        let nothing_freed = runs(|| {
            collection(|| {
                let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
                Box::new(held)
            })
        });
        print_ms("frees nothing, no weak reference", nothing_freed, COUNT);

        let nothing_freed_weak = runs(|| {
            collection(|| {
                let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
                let weak: Vec<WeakRef<Object>> = held.iter().map(|o| WeakRef::new(&**o)).collect();
                Box::new((held, weak))
            })
        });
        print_ms(
            "frees nothing, 100,000 weak references",
            nothing_freed_weak,
            COUNT,
        );

        let frees_all = runs(|| {
            on_a_thread(|| {
                let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
                drop(held);
                let (elapsed, ()) = time(force_collect);
                elapsed
            })
        });
        print_ms("frees every object, no weak reference", frees_all, COUNT);

        let frees_all_weak = runs(|| {
            on_a_thread(|| {
                let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
                let weak: Vec<WeakRef<Object>> = held.iter().map(|o| WeakRef::new(&**o)).collect();
                drop(held);
                let (elapsed, ()) = time(force_collect);
                assert!(weak.iter().all(|w| !w.is_alive()));
                drop(weak);
                elapsed
            })
        });
        print_ms(
            "frees every object, 100,000 weak references",
            frees_all_weak,
            COUNT,
        );

        let frees_ephemerons = runs(|| {
            on_a_thread(|| {
                let held: Vec<Dom<Object>> = (0..COUNT).map(object).collect();
                let weak: Vec<WeakRef<Object>> = held.iter().map(|o| WeakRef::new(&**o)).collect();
                drop(weak);
                let (elapsed, ()) = time(force_collect);
                black_box(&held);
                elapsed
            })
        });
        print_ms(
            "frees the 100,000 ephemerons (references dropped)",
            frees_ephemerons,
            COUNT,
        );

        let one_object = runs(|| {
            collection(|| {
                let held = object(0);
                let weak: Vec<WeakRef<Object>> = (0..COUNT).map(|_| WeakRef::new(&*held)).collect();
                Box::new((held, weak))
            })
        });
        print_ms(
            "frees nothing, 100,000 weak references to one object",
            one_object,
            COUNT,
        );
    }
}
