// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A model of the DOM, written with the real macros, and built once with each engine.
//!
//! Issue 10 of `docs/design/boa-swap/milestone-2.md`: `#[derive(JSTraceable)]`, `#[no_trace]`,
//! `#[custom_trace]` and `#[dom_struct]` write the impls of whichever engine is on, from one
//! source. `components/jstraceable_derive` and `components/dom_struct` are the macros of Servo
//! with nothing but the text of their output changed; this crate runs them. It cannot be the
//! scripting crates, which build on Boa from milestone 3 on, so it has what the macros'
//! output names, in miniature, at the places where the output looks for it:
//!
//! - at the root of the crate that uses the macro, `crate::JSTraceable`, `crate::DomObject`,
//!   `crate::MutDomObject`, `crate::HasParent` and `crate::Reflector`;
//! - `script_bindings::reflector::{HasPrototype, PrototypeInitializer}` and
//!   `script_bindings::codegen::PrototypeList::ID`;
//! - `malloc_size_of::{MallocSizeOf, MallocSizeOfOps}`, which `#[derive(MallocSizeOf)]` names. The
//!   real crate is the whole of Servo's memory reporting (WebRender, Stylo, the network stack) and
//!   would have to be built with it.
//!
//! The `Reflector` here is the smallest that the macros need: the prototype id and a slot for the
//! wrapper. It is not the reflector of issue 9, which the files of `js::dom` have.
//!
//! A test crate that uses `#[dom_struct]` in a file of its own imports these names at its root:
//!
//! ```ignore
//! use preck_dom_check::{
//!     DomObject, HasParent, JSTraceable, MutDomObject, Reflector, malloc_size_of, script_bindings,
//! };
//! ```
//!
//! The model is in [`model`]. It is the same four structs under each engine, with fields that
//! hold a `Dom` added on Boa, because `Dom` is not there on SpiderMonkey.

#![deny(unsafe_code)]

// As in `script` and `script_bindings`.
#[macro_use]
extern crate jstraceable_derive;

use std::cell::Cell;

use js::conversions::ToJSValConvertible;
use js::jsapi::{Heap, JSObject};
use js::jsval::ObjectValue;

pub mod model;

pub use js::gc::Traceable as JSTraceable;

/// The names that `#[derive(MallocSizeOf)]` writes into its output, with nothing behind them.
pub mod malloc_size_of {
    use std::cell::Cell;

    /// Servo's `MallocSizeOfOps`, without the functions that measure.
    pub struct MallocSizeOfOps;

    /// Servo's `MallocSizeOf`.
    pub trait MallocSizeOf {
        /// The size of what `self` owns on the heap.
        fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize;
    }

    macro_rules! is_0 {
        ($($ty:ty),*) => { $(impl MallocSizeOf for $ty {
            fn size_of(&self, _: &mut MallocSizeOfOps) -> usize { 0 }
        })* };
    }

    is_0!(bool, u8, u16, u32, u64, usize, i32, &'static str);

    impl<T: MallocSizeOf + Copy> MallocSizeOf for Cell<T> {
        fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize {
            self.get().size_of(ops)
        }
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
                /// A struct of a test.
                Other,
            }
        }
    }
}

use script_bindings::codegen::PrototypeList;
use script_bindings::reflector::PrototypeInitializer;

/// The wrapper of a DOM object, as far as a model needs it: something that becomes a `JSVal`.
pub struct Wrapper(*mut JSObject);

impl ToJSValConvertible for Wrapper {
    fn to_jsval(&self, _cx: &mut js::context::JSContext, mut rval: js::rust::MutableHandleValue) {
        rval.set(ObjectValue(self.0));
    }
}

/// Servo's `Reflector`, with the prototype id and the slot for the wrapper, and nothing else.
pub struct Reflector<T = ()> {
    object: Heap<*mut JSObject>,
    size: T,
    proto_id: Cell<u16>,
}

impl<T: Default> Default for Reflector<T> {
    fn default() -> Self {
        Reflector {
            object: Heap::default(),
            size: T::default(),
            proto_id: Cell::new(u16::MAX),
        }
    }
}

impl<T> Reflector<T> {
    /// The wrapper, null until the object is reflected.
    pub fn get_jsobject(&self) -> Wrapper {
        Wrapper(self.object.get())
    }

    /// The prototype id that was set, as a number, or `u16::MAX`.
    pub fn proto_id(&self) -> u16 {
        self.proto_id.get()
    }

    /// The associated memory of the kind that `T` says.
    pub fn size(&self) -> &T {
        &self.size
    }
}

impl<T> PartialEq for Reflector<T> {
    fn eq(&self, other: &Reflector<T>) -> bool {
        self.object.get() == other.object.get()
    }
}

impl<T> PrototypeInitializer for Reflector<T> {
    fn set_proto_id(&mut self, id: PrototypeList::ID) {
        self.proto_id.set(id as u16);
    }
}

impl<T> malloc_size_of::MallocSizeOf for Reflector<T> {
    fn size_of(&self, _: &mut malloc_size_of::MallocSizeOfOps) -> usize {
        0
    }
}

// SAFETY: the one thing that a reflector holds for the collector is its wrapper.
#[expect(unsafe_code)]
unsafe impl<T> JSTraceable for Reflector<T> {
    js::custom_trace!(this, mark, {
        mark(&this.object);
    });
}

js::impl_finalize!([<T>] [] Reflector<T>);

/// Servo's `DomObject`: the way to the reflector at the start of a struct.
pub trait DomObject: JSTraceable + 'static {
    /// The kind of associated memory.
    type ReflectorType;
    /// The reflector.
    fn reflector(&self) -> &Reflector<Self::ReflectorType>;
}

impl DomObject for Reflector<()> {
    type ReflectorType = ();

    fn reflector(&self) -> &Reflector<()> {
        self
    }
}

/// Servo's `MutDomObject`.
pub trait MutDomObject: DomObject {
    /// Sets the wrapper.
    ///
    /// # Safety
    /// `obj` must be null or a live object.
    #[expect(unsafe_code)]
    unsafe fn init_reflector<D>(&self, obj: *mut JSObject);
    /// As above, with no associated memory.
    ///
    /// # Safety
    /// As above.
    #[expect(unsafe_code)]
    unsafe fn init_reflector_without_associated_memory(&self, obj: *mut JSObject);
}

impl MutDomObject for Reflector<()> {
    #[expect(unsafe_code)]
    unsafe fn init_reflector<D>(&self, obj: *mut JSObject) {
        self.object.set(obj);
    }

    #[expect(unsafe_code)]
    unsafe fn init_reflector_without_associated_memory(&self, obj: *mut JSObject) {
        self.object.set(obj);
    }
}

/// Servo's `HasParent`, which `#[dom_struct]` writes for every struct that has one.
pub trait HasParent {
    /// The type of the first field.
    type Parent;
    /// The first field.
    fn as_parent(&self) -> &Self::Parent;
}
