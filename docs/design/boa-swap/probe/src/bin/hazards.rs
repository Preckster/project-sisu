// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Probe: two properties of Boa 0.22.0's collector that the memory model of the plan (4.1)
//! has to live with. See `docs/design/boa-swap/milestone-2.md`, section 3.
//!
//! 1. A handle that is reachable through more than one traced path. Boa finds roots by
//!    counting: a handle is a root when it has more owners than the heap's own objects
//!    account for. Each traced path counts once, so a handle held once (inside an `Rc`) and
//!    traced from two owners is counted twice, and a handle that script or the stack holds as
//!    well is no longer seen as a root.
//! 2. Where a value sits inside its allocation. The allocation is a `GcBox`, a `#[repr(C)]`
//!    struct with a header, a table and then the value. Boa gives no way to get from a
//!    reference to the value back to the handle, so anything that does it relies on this
//!    layout.
//!
//! A check passes when Boa behaves as this document says it does. A check that fails means
//! that Boa has changed under us, and the document has to be revised.

use std::cell::RefCell;
use std::rc::Rc;
use std::thread;

use boa_gc::{Finalize, Gc, Trace, custom_trace, force_collect};

thread_local! {
    /// Names of everything whose memory has been released.
    static FREED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn freed(name: &str) -> bool {
    FREED.with(|freed| freed.borrow().contains(&name))
}

struct Canary(&'static str);

impl Drop for Canary {
    fn drop(&mut self) {
        // At thread exit the collector frees what is left while thread-locals are being
        // torn down.
        let _ = FREED.try_with(|freed| freed.borrow_mut().push(self.0));
    }
}

#[derive(Trace, Finalize)]
struct Target {
    #[unsafe_ignore_trace]
    _canary: Canary,
}

/// A heap object that holds a handle through an `Rc`, as a struct that shares part of itself
/// with another would, and traces it.
#[derive(Finalize)]
struct Owner {
    shared: Rc<Gc<Target>>,
}

// SAFETY: it reports the one handle it holds, through the usual macro.
unsafe impl Trace for Owner {
    custom_trace!(this, mark, {
        mark(&*this.shared);
    });
}

/// Builds `owners` heap objects that share one handle to a target, keeps one more handle to
/// the target on the stack, drops the owners and collects. Returns whether the target was
/// freed while the stack handle was still there.
fn target_freed_with_stack_handle(owners: usize, name: &'static str) -> bool {
    thread::spawn(move || {
        let shared = Rc::new(Gc::new(Target {
            _canary: Canary(name),
        }));
        let held_by_stack = Gc::clone(&shared);
        let owners: Vec<Gc<Owner>> = (0..owners)
            .map(|_| {
                Gc::new(Owner {
                    shared: Rc::clone(&shared),
                })
            })
            .collect();
        drop(shared);
        drop(owners);
        force_collect();
        let was_freed = freed(name);
        // If the target has been freed, dropping the handle would write to freed memory.
        std::mem::forget(held_by_stack);
        was_freed
    })
    .join()
    .expect("the probe's thread ended normally")
}

#[repr(align(16))]
#[allow(dead_code)] // only its size and alignment matter
#[derive(Trace, Finalize)]
struct Aligned16(#[unsafe_ignore_trace] u8);

#[allow(dead_code)] // only its size and alignment matter
#[derive(Trace, Finalize)]
struct Aligned8(#[unsafe_ignore_trace] u64);

/// How far the value sits from the start of its allocation.
fn offset_of_value<T: Trace + 'static>(value: T) -> usize {
    let handle = Gc::new(value);
    let value_address = &raw const *handle as usize;
    let allocation = Gc::into_raw(handle);
    let offset = value_address - allocation.as_ptr() as usize;
    // SAFETY: the pointer came from `into_raw` just above and has not been used since.
    drop(unsafe { Gc::from_raw(allocation) });
    offset
}

struct Report {
    failures: usize,
    count: usize,
}

impl Report {
    fn check(&mut self, name: &str, ok: bool) {
        self.count += 1;
        if !ok {
            self.failures += 1;
        }
        println!(
            "{} {:2}. {name}",
            if ok { "PASS" } else { "FAIL" },
            self.count
        );
    }
}

fn main() {
    let mut report = Report {
        failures: 0,
        count: 0,
    };

    report.check(
        "a handle held in an Rc and traced from one owner stays alive while the stack holds it",
        !target_freed_with_stack_handle(1, "one-owner"),
    );
    report.check(
        "the same handle traced from two owners is freed although the stack still holds it",
        target_freed_with_stack_handle(2, "two-owners"),
    );

    let align8 = offset_of_value(Aligned8(0));
    let align16 = offset_of_value(Aligned16(0));
    println!(
        "     the value sits {align8} bytes into its allocation (alignment 8) and {align16} bytes (alignment 16)"
    );
    report.check(
        "the value sits 16 bytes in, after an 8-byte header and the table pointer, for alignments up to 16",
        align8 == 16 && align16 == 16,
    );

    println!("\n{} checks, {} failed.", report.count, report.failures);
    std::process::exit(i32::from(report.failures != 0));
}
