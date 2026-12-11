// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The two promises that a DOM struct makes: that it lives in the collector, and that it starts
//! with its parent.
//!
//! Both are `unsafe` traits, because the handles of this module turn them into pointer casts and
//! into arithmetic on addresses. Nobody is meant to write the impls by hand outside tests.
//! `#[dom_struct]` writes `DomStruct` (issue 10 of `docs/design/boa-swap/milestone-2.md`; see
//! `macros.rs`), from a struct that it has made `#[repr(C)]` itself and whose first field it can
//! see. It does not write `Inherits`, which needs the descendants of an interface: the binding
//! generator writes it for every pair of an interface and one of its ancestors, as it writes
//! `DerivedFrom` on SpiderMonkey.

use boa_gc::Trace;

/// A struct whose values live in Boa's collector as DOM objects, behind [`Dom`] and [`DomRoot`].
///
/// [`Dom`]: super::Dom
/// [`DomRoot`]: super::DomRoot
///
/// # Safety
///
/// An implementation promises three things.
///
/// - **The struct is `#[repr(C)]`.** Its first field is then at offset 0, which is what lets a
///   handle to a derived struct be read as a handle to its parent ([`Inherits`]).
/// - **Its alignment is at most 16.** [`Dom::new`](super::Dom::new) refuses anything else at
///   compile time, so this cannot be broken unnoticed; it is listed because the other two
///   promises lean on it. Up to 16, a value sits at the same place in its allocation whatever
///   its alignment, and that is the only thing that lets a handle be found again from a
///   reference to a parent, which may be less aligned than the whole.
/// - **A shared reference to a value is only handed out for a value that is in the collector.**
///   A value is built, given to [`Dom::new`](super::Dom::new) at once, and reached through
///   handles from then on; the code that builds it does not pass `&Self` to anything that could
///   call [`Dom::from_ref`](super::Dom::from_ref) on it. This is Servo's rule for DOM structs
///   (`new_inherited` returns a value that goes straight into a box), and it is what makes
///   `from_ref` a safe function here as it is there. On SpiderMonkey a handle made from a value
///   on the stack dangles when the scope ends. Here it is wrong at once: `from_ref` counts the
///   new handle in the header of the allocation, sixteen bytes before the value, and a value on
///   the stack has no header.
pub unsafe trait DomStruct: Trace + Sized + 'static {}

/// Says that a DOM struct starts with a `P`: the parent it is derived from, or an ancestor
/// further up.
///
/// `Element: Inherits<Node>` allows [`Dom::upcast`](super::Dom::upcast) from `Dom<Element>` to
/// `Dom<Node>`, always, and [`Dom::downcast`](super::Dom::downcast) from `Dom<Node>` to
/// `Dom<Element>` when [`is_instance`](Inherits::is_instance) says that the object is one.
///
/// The relation is not worked out along a chain: an impl is needed for every ancestor that a
/// handle is cast to (for an element, one for its node and one for its event target). That is
/// the shape of Servo's `DerivedFrom`, whose impls the binding generator writes for every pair,
/// so the calls of `DomRoot::upcast::<Node>(..)` keep their one type argument.
///
/// # Safety
///
/// An implementation promises two things.
///
/// - **A `Self` starts with a `P`.** `Self` is `#[repr(C)]` and its first field is a `P`, or is
///   a struct that itself is `Inherits<P>`. A pointer to a `Self` is then a pointer to a `P`.
/// - **[`is_instance`](Inherits::is_instance) never says yes wrongly.** If it returns `true`
///   for a `parent`, the object that `parent` is the start of is a `Self`, or a struct that
///   starts with a `Self`. A wrong `false` only makes a downcast fail; a wrong `true` lets a
///   handle read past the end of a smaller object.
pub unsafe trait Inherits<P: DomStruct>: DomStruct {
    /// Whether the object that `parent` is the start of is a `Self`, or is derived from `Self`.
    ///
    /// The object has to say so itself, since nothing else knows: the allocation remembers how
    /// to trace and free the type it was made as, not what that type is derived from. Servo's
    /// objects carry the number of their prototype in the `Reflector` they all start with, and
    /// `Castable::is` compares it with the range of numbers that `Self` and its descendants
    /// have; an impl written by `#[dom_struct]` does the same.
    fn is_instance(parent: &P) -> bool;
}
