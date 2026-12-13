// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trial's checks as unit tests (issue 16 of `docs/design/boa-swap/milestone-2.md`; the
//! table of which of the probe's 16 checks each one repeats is in
//! `docs/design/boa-swap/trial-checks.md`).
//!
//! This crate is a model of the DOM written with the real macros (`#[dom_struct]` and
//! `#[derive(JSTraceable)]`, from `components/dom_struct` and `components/jstraceable_derive`)
//! on the real `js::dom::Reflector`, with worlds, wrappers, listeners that script registers,
//! promise jobs and proxies, all in a Boa context. [`model`] has the four structs (an event
//! target, a node, an element and a document); [`page`] has what a page is made of around them:
//! the natives that script calls, a job executor and host hooks of ours, and the worlds. The
//! tests are `tests/trial.rs`, one for each area of the trial.
//!
//! It is not `preck-dom-check`, which has the same macros on a miniature reflector of its own so
//! that the one source builds with either engine. Here nothing is miniature, and everything is
//! Boa's: the crate is empty without the feature `boa`.
//!
//! The macros write names that only the scripting crates have, at the places where the output
//! looks for them, and this crate has them in miniature, as `preck-dom-check` does:
//!
//! - at the root of the crate that uses the macro, `crate::JSTraceable`, `crate::DomObject`,
//!   `crate::MutDomObject`, `crate::HasParent` and `crate::Reflector`;
//! - `script_bindings::reflector::{HasPrototype, PrototypeInitializer}` and
//!   `script_bindings::codegen::PrototypeList::ID`;
//! - `malloc_size_of::{MallocSizeOf, MallocSizeOfOps}`.
//!
//! The `Reflector` here is a thin struct around `js::dom::Reflector`, as it was when the trial was
//! written: the macros call `init_reflector::<Actual>(..)` with a type argument, as Servo's
//! reflector has it, and `js::dom::Reflector::init_reflector` had none. It has since milestone 3's
//! issue 6 (`script_bindings` uses `js::dom::Reflector` as it is, and `script_bindings::bridge!`
//! writes what `model.rs`'s `bridge!` does), and this crate keeps its own, which its tests were
//! written against.
//!
//! The structs also need a bridge to the traits of `js::dom` (`DomObject`, `HasPrototype`,
//! `PrototypeInitializer`), which `model.rs` writes with one macro; there, too, is what the
//! binding generator writes in the real tree (`Inherits`).

#![cfg(all(feature = "boa", target_pointer_width = "64"))]
#![deny(unsafe_code)]

// As in `script` and `script_bindings`.
#[macro_use]
extern crate jstraceable_derive;

use js::conversions::ToJSValConvertible;
use js::dom::AssociatedMemorySize;
use js::jsapi::JSObject;
use js::jsval::ObjectValue;

pub mod model;
pub mod page;

pub use js::gc::Traceable as JSTraceable;

/// The names that `#[derive(MallocSizeOf)]` writes into its output, with nothing behind them.
pub mod malloc_size_of {
    /// Servo's `MallocSizeOfOps`, without the functions that measure.
    pub struct MallocSizeOfOps;

    /// Servo's `MallocSizeOf`.
    pub trait MallocSizeOf {
        /// The size of what `self` owns on the heap.
        fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize;
    }
}

/// The paths of `script_bindings` that `#[dom_struct]` writes.
#[allow(non_snake_case)]
pub mod script_bindings {
    /// `script_bindings::reflector`.
    pub mod reflector {
        use super::codegen::PrototypeList;

        /// The prototype id of a DOM struct.
        pub trait HasPrototype {
            /// The id, a variant of `PrototypeList::ID` named as the struct.
            const PROTOTYPE_ID: PrototypeList::ID;
        }

        /// What sets the id of a DOM struct that has not been reflected yet.
        pub trait PrototypeInitializer {
            /// Sets the id, in the reflector at the start of the struct.
            fn set_proto_id(&mut self, id: PrototypeList::ID);
        }
    }

    /// `script_bindings::codegen`.
    pub mod codegen {
        /// `PrototypeList`, which the binding generator writes.
        pub mod PrototypeList {
            /// One id for each interface of the model.
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            #[repr(u16)]
            pub enum ID {
                /// `EventTarget`.
                EventTarget,
                /// `Node`.
                Node,
                /// `Element`.
                Element,
                /// `Document`.
                Document,
            }

            impl ID {
                /// The id with this number, which `js::dom` keeps in the reflector as a `u16`.
                ///
                /// # Panics
                /// If no interface of the model has the number.
                #[must_use]
                pub fn from_u16(number: u16) -> ID {
                    [ID::EventTarget, ID::Node, ID::Element, ID::Document]
                        .into_iter()
                        .find(|id| *id as u16 == number)
                        .unwrap_or_else(|| {
                            panic!("{number} is not the id of an interface of the model")
                        })
                }
            }
        }
    }
}

/// The wrapper of a DOM object, as far as the model needs it: something that becomes a `JSVal`.
pub struct Wrapper(*mut JSObject);

impl ToJSValConvertible for Wrapper {
    fn to_jsval(&self, _cx: &mut js::context::JSContext, mut rval: js::rust::MutableHandleValue) {
        rval.set(ObjectValue(self.0));
    }
}

/// Servo's `Reflector`, which here is `js::dom::Reflector` with the one method that the macros
/// call and that it does not have in this shape (`init_reflector::<Actual>`). See the
/// module's documentation.
#[repr(C)]
pub struct Reflector<T: AssociatedMemorySize = ()> {
    inner: js::dom::Reflector<T>,
}

impl<T: AssociatedMemorySize> Default for Reflector<T> {
    fn default() -> Self {
        Reflector {
            inner: js::dom::Reflector::new(),
        }
    }
}

impl<T: AssociatedMemorySize> Reflector<T> {
    /// The wrapper in the page world, null until the object is reflected.
    pub fn get_jsobject(&self) -> Wrapper {
        Wrapper(self.inner.rootable().get())
    }

    /// The reflector of `js::dom`, which the functions of that module take.
    pub fn inner(&self) -> &js::dom::Reflector<T> {
        &self.inner
    }
}

impl<T: AssociatedMemorySize> PartialEq for Reflector<T> {
    fn eq(&self, other: &Reflector<T>) -> bool {
        self.inner == other.inner
    }
}

impl<T: AssociatedMemorySize> script_bindings::reflector::PrototypeInitializer for Reflector<T> {
    fn set_proto_id(&mut self, id: script_bindings::codegen::PrototypeList::ID) {
        js::dom::PrototypeInitializer::set_proto_id(&mut self.inner, id as u16);
    }
}

impl<T: AssociatedMemorySize> malloc_size_of::MallocSizeOf for Reflector<T> {
    fn size_of(&self, _: &mut malloc_size_of::MallocSizeOfOps) -> usize {
        0
    }
}

// SAFETY: the one thing that this reflector holds for the collector is the reflector of
// `js::dom`, which reports its wrappers.
#[expect(unsafe_code)]
unsafe impl<T: AssociatedMemorySize> JSTraceable for Reflector<T> {
    js::custom_trace!(this, mark, {
        mark(&this.inner);
    });
}

js::impl_finalize!([<T: AssociatedMemorySize>] [] Reflector<T>);

/// Servo's `DomObject`: the way to the reflector at the start of a struct.
pub trait DomObject: JSTraceable + 'static {
    /// The kind of associated memory.
    type ReflectorType: AssociatedMemorySize;
    /// The reflector.
    fn reflector(&self) -> &Reflector<Self::ReflectorType>;
}

impl<T: AssociatedMemorySize> DomObject for Reflector<T> {
    type ReflectorType = T;

    fn reflector(&self) -> &Reflector<T> {
        self
    }
}

/// Servo's `MutDomObject`.
pub trait MutDomObject: DomObject {
    /// Sets the page world's wrapper.
    ///
    /// # Safety
    /// `obj` must be a live object, and there must be no wrapper in the page world yet.
    #[expect(unsafe_code)]
    unsafe fn init_reflector<D>(&self, obj: *mut JSObject);
    /// As above, for an object that has no associated memory.
    ///
    /// # Safety
    /// As above.
    #[expect(unsafe_code)]
    unsafe fn init_reflector_without_associated_memory(&self, obj: *mut JSObject);
}

impl<T: AssociatedMemorySize> MutDomObject for Reflector<T> {
    #[expect(unsafe_code)]
    unsafe fn init_reflector<D>(&self, obj: *mut JSObject) {
        // SAFETY: as for the caller.
        unsafe { self.inner.init_reflector::<D>(obj) };
    }

    #[expect(unsafe_code)]
    unsafe fn init_reflector_without_associated_memory(&self, obj: *mut JSObject) {
        // SAFETY: as for the caller.
        unsafe { self.inner.init_reflector_without_associated_memory(obj) };
    }
}

/// Servo's `HasParent`, which `#[dom_struct]` writes for every struct that has one.
pub trait HasParent {
    /// The type of the first field.
    type Parent;
    /// The first field.
    fn as_parent(&self) -> &Self::Parent;
}
