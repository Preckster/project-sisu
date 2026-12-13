// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::panic`: what a Rust panic does at the boundary between script and Rust.
//!
//! The names and the behaviour are `mozjs`'s (`mozjs::panic`): [`wrap_panic`] runs a function and, if it
//! panics, keeps the payload of the panic on the thread instead of letting it unwind; [`maybe_resume_unwind`]
//! unwinds with the payload if there is one, which is what the Rust code that called into script does when the
//! call returns (`evaluate_script` here, as `mozjs`'s does).
//!
//! What this is for, on each engine. On SpiderMonkey a panic must not unwind through C++, so the glue catches
//! it, the native function returns `false` with no exception pending (script stops, and no `catch` or
//! `finally` runs), and the panic goes on in Rust when the engine returns. On Boa nothing is C++, but the same
//! rule is kept because it is the one that the rest of the code (and its tests) is written for: a panic in a
//! member of a DOM object stops the script as an error that script cannot catch (Boa's `PanicError`, an
//! engine error), and the payload is resumed on the Rust side of the call. See
//! [`dom::interface::native_call`](super::dom::interface::native_call).

use std::any::Any;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

thread_local!(static PANIC_PAYLOAD: RefCell<Option<Box<dyn Any + Send>>> = const { RefCell::new(None) });

/// If there is a pending panic, resume unwinding.
pub fn maybe_resume_unwind() {
    if let Some(error) = PANIC_PAYLOAD.with(|result| result.borrow_mut().take()) {
        resume_unwind(error);
    }
}

/// Generic wrapper for JS engine callbacks panic-catching.
///
/// # Panics
/// If a panic is pending already (a second panic inside script, before the first was resumed).
#[inline(never)]
pub fn wrap_panic(function: &mut dyn FnMut()) {
    match catch_unwind(AssertUnwindSafe(function)) {
        Ok(()) => {},
        Err(payload) => {
            PANIC_PAYLOAD.with(|opt_payload| {
                let mut opt_payload = opt_payload.borrow_mut();
                assert!(opt_payload.is_none());
                *opt_payload = Some(payload);
            });
        },
    }
}

/// Whether a panic is pending on this thread: one that [`wrap_panic`] caught and nothing has resumed.
#[must_use]
pub fn panic_is_pending() -> bool {
    PANIC_PAYLOAD.with(|payload| payload.borrow().is_some())
}

/// The message of the pending panic, if its payload is a string (as `panic!("…")` and `panic!("{}", x)` make).
#[must_use]
pub fn pending_panic_message() -> Option<String> {
    PANIC_PAYLOAD.with(|payload| {
        let payload = payload.borrow();
        let payload = payload.as_ref()?;
        payload
            .downcast_ref::<&'static str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
    })
}
