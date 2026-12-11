// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `DomSlice::as_ref_slice`: a row of handles read as a row of plain references.
//!
//! On SpiderMonkey this costs nothing. A `Dom<T>` there is a pointer to the object, so
//! `[Dom<T>]` and `[&T]` are the same bytes and the slice is reinterpreted
//! (`script_bindings/root.rs`). Here a handle points to the allocation, sixteen bytes before the
//! object, so the references have to be written down somewhere: the counterpart returns them in
//! a vector of its own, which is one allocation for each call.
//!
//! The call itself reads as before, `handles.as_ref_slice()`, and what it returns can be used
//! where a `&[&T]` is wanted by borrowing it (`&handles.as_ref_slice()`), which is also right
//! on SpiderMonkey. What does not carry over is keeping the result of the call in a variable of
//! type `&[&T]`: here the vector has to be kept instead.

use std::ops::Deref;

use boa_gc::Trace;

use super::handle::{Dom, DomRoot};

/// The references that [`DomSlice::as_ref_slice`] has read out of a row of handles. It
/// dereferences to `[&T]`, and borrows the row it was made from, which keeps the objects alive.
pub struct RefSlice<'a, T> {
    references: Vec<&'a T>,
}

impl<'a, T> Deref for RefSlice<'a, T> {
    type Target = [&'a T];

    fn deref(&self) -> &[&'a T] {
        &self.references
    }
}

/// A row of handles to DOM objects, read as a row of references to the objects.
pub trait DomSlice<T> {
    /// The objects of the row, in order, as plain references.
    fn as_ref_slice(&self) -> RefSlice<'_, T>;
}

impl<T: Trace + 'static> DomSlice<T> for [Dom<T>] {
    fn as_ref_slice(&self) -> RefSlice<'_, T> {
        RefSlice {
            references: self.iter().map(|dom| &**dom).collect(),
        }
    }
}

impl<T: Trace + 'static> DomSlice<T> for [DomRoot<T>] {
    fn as_ref_slice(&self) -> RefSlice<'_, T> {
        RefSlice {
            references: self.iter().map(|root| &**root).collect(),
        }
    }
}
