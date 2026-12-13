// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `reflector.rs` on Boa: the part that is about what a DOM object keeps of its wrappers (milestone 3,
//! issue 6 of `docs/design/boa-swap/milestone-3.md`). The rest of the file (`DomObjectWrap`,
//! `reflect_dom_object` and the like) is the one that SpiderMonkey has; this is what `reflector.rs` includes
//! in its place under `--features boa`.
//!
//! The crate's `Reflector<T>` is `js::dom::Reflector<T>`, the same type. What `#[dom_struct]` writes calls
//! `init_reflector::<Actual>(obj)` with a type argument, as Servo's does; `js::dom::Reflector` has it since
//! this issue, which closes the gap that the trial found (`docs/design/boa-swap/trial-checks.md`, "What the
//! crate needed that was not there") once, instead of with a wrapper type in each crate.
//!
//! The traits of this crate (`DomObject`, `MutDomObject`, `HasPrototype`, `PrototypeInitializer`) stay what
//! `#[dom_struct]` writes. `js::dom` has `unsafe` traits of its own for the same things (`DomObject` with
//! `derives`, `HasPrototype` and `PrototypeInitializer` with `u16` ids), which cannot be implemented for
//! every type that has the safe ones: the orphan rules, and `derives` needs the range of descendants, which
//! only the binding generator knows. [`bridge!`] writes the second set of a struct from the first; the
//! binding generator writes the same text for every concrete interface (issue 8).
//!
//! | `reflector.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `Reflector<T>` | `js::dom::Reflector`, re-exported. `get_jsobject`, `proto_id`, `rootable`, `new`, `rust_size`, `drop_memory`, `update_memory_size`, `PartialEq`: the same names and the same meaning, except `rust_size` and `drop_memory`, which count only the associated memory (the allocation is the collector's: see `dom-wrappers.md`, section 1) |
//! | `AssociatedMemory`, `AssociatedMemorySize` | `js::dom`'s, re-exported |
//! | `HasPrototype`, `PrototypeInitializer` | The traits of the crate, here, with `PrototypeList::ID`; `PrototypeInitializer for Reflector` forwards to `js::dom::PrototypeInitializer` with the id as a `u16` |
//! | `DomObject` | The trait of the crate, here, with `js::dom::DomStruct` as a supertrait: what `Dom<T>` and the cells ask of a `T` |
//! | `MutDomObject` | The trait of the crate, here; `init_reflector::<D>` and `init_reflector_without_associated_memory` of `js::dom::Reflector` stand behind it |
//! | `set_jsobject` (private) | `ReflectorBase::set_wrapper` (private to `js::dom`) |
//!
//! Not matched: Servo's `Reflector` is `#[derive(MallocSizeOf)]`; here `servo-malloc-size-of` has the impl
//! (feature `boa`), and it measures nothing, as the wrappers are objects of the engine.

pub use js::dom as js_dom;
pub use js::dom::{AssociatedMemory, AssociatedMemorySize, Reflector};

use crate::codegen::PrototypeList;

/// The prototype id of an interface: the variant of the generated enum that has its name.
pub trait HasPrototype {
    /// The id.
    const PROTOTYPE_ID: PrototypeList::ID;
}

/// What sets the prototype id of a DOM object that is not reflected yet.
pub trait PrototypeInitializer {
    /// Sets the id.
    fn set_proto_id(&mut self, id: PrototypeList::ID);
}

impl<T: AssociatedMemorySize> PrototypeInitializer for Reflector<T> {
    #[inline]
    fn set_proto_id(&mut self, id: PrototypeList::ID) {
        js_dom::PrototypeInitializer::set_proto_id(self, id as u16);
    }
}

/// A trait to provide access to the `Reflector` for a DOM object.
///
/// `js::dom::DomStruct` is a supertrait on Boa: it is what `Dom<T>`, `DomRoot<T>` and the cells ask of a
/// `T`, so that a bound that says `DomObject` is enough where they are named. `#[dom_struct]` writes it
/// (`js::dom_struct_impl!`), with the assertions about the layout.
pub trait DomObject: js::gc::Traceable + js_dom::DomStruct + 'static {
    /// The kind of associated memory.
    type ReflectorType: AssociatedMemorySize;
    /// Returns the receiver's reflector.
    fn reflector(&self) -> &Reflector<Self::ReflectorType>;
}

impl<T: AssociatedMemorySize> DomObject for Reflector<T> {
    type ReflectorType = T;

    fn reflector(&self) -> &Reflector<T> {
        self
    }
}

/// A trait to initialize the `Reflector` for a DOM object.
pub trait MutDomObject: DomObject {
    /// Initializes the Reflector
    ///
    /// # Safety
    ///
    /// The provided [`JSObject`](js::jsapi::JSObject) pointer must point to a valid
    /// [`JSObject`](js::jsapi::JSObject).
    unsafe fn init_reflector<D>(&self, obj: *mut js::jsapi::JSObject);

    /// Initializes the Reflector without recording any associated memory usage.
    ///
    /// # Safety
    ///
    /// The provided [`JSObject`](js::jsapi::JSObject) pointer must point to a valid
    /// [`JSObject`](js::jsapi::JSObject).
    unsafe fn init_reflector_without_associated_memory(&self, obj: *mut js::jsapi::JSObject);
}

impl<T: AssociatedMemorySize> MutDomObject for Reflector<T> {
    unsafe fn init_reflector<D>(&self, obj: *mut js::jsapi::JSObject) {
        // The method of `js::dom::Reflector` itself, which has the type argument as Servo's has it.
        unsafe { Reflector::init_reflector::<D>(self, obj) }
    }

    unsafe fn init_reflector_without_associated_memory(&self, obj: *mut js::jsapi::JSObject) {
        unsafe { Reflector::init_reflector_without_associated_memory(self, obj) }
    }
}

/// Writes what `js::dom` needs of a DOM struct, from what `#[dom_struct]` wrote: `js::dom::DomObject`,
/// `js::dom::HasPrototype` and `js::dom::PrototypeInitializer`, over this crate's `DomObject`, `HasPrototype`
/// and `PrototypeInitializer`.
///
/// ```ignore
/// // SAFETY: `Node`, `Element` and `Document` are the structs that start with `EventTarget`, and so on.
/// script_bindings::bridge!(unsafe EventTarget: Node, Element, Document);
/// script_bindings::bridge!(unsafe Node: Element, Document);
/// script_bindings::bridge!(unsafe Element);
/// ```
///
/// The type is the struct. The ones that follow the colon are every struct that starts with it, at any depth:
/// `derives` says yes to the id of the struct and to theirs, and to no other. This is the text that the
/// binding generator writes for every concrete interface (issue 8 of
/// `docs/design/boa-swap/milestone-3.md`), with the ids of the descendants as a range; the macro is for
/// structs that are written by hand (the tests), and is the model of the generated text.
///
/// # Safety
///
/// The list after the colon must be exactly the structs that start with the type (the type itself is added),
/// at any depth, and the type must start with its reflector or with a parent that does (`#[dom_struct]`
/// asserts that). `js::dom::Dom::downcast` and `unwrap_dom` read an object as the type that `derives` says it
/// is, so an id that is listed for a struct that does not start with the type, or a sibling, makes them read an
/// object as a type it is not. This is why the call needs the `unsafe` keyword: `bridge!(unsafe Type: …)`. The
/// binding generator writes the list from the interface hierarchy; this macro is for what is written by hand.
///
/// The ids are the variants of the generated `PrototypeList::ID`, as `u16`, which is what `js::dom` keeps in
/// a reflector. A struct needs `#[dom_struct]` (or the same impls by hand) before this.
#[macro_export]
macro_rules! bridge {
    (unsafe $ty:ty $(: $($derived:ty),+ $(,)?)?) => {
        // SAFETY: `#[dom_struct]` made the struct `#[repr(C)]` with its reflector, or the parent that has
        // one, first, and asserted it; `derives` lists the ids of the struct and of the structs that
        // start with it, which the caller vouches for with the `unsafe` of the call (`# Safety` of the macro).
        #[allow(unsafe_code)]
        unsafe impl $crate::reflector::js_dom::DomObject for $ty {
            type ReflectorType = <$ty as $crate::reflector::DomObject>::ReflectorType;

            fn reflector(&self) -> &$crate::reflector::Reflector<Self::ReflectorType> {
                <$ty as $crate::reflector::DomObject>::reflector(self)
            }

            fn derives(proto_id: u16) -> bool {
                [
                    <$ty as $crate::reflector::HasPrototype>::PROTOTYPE_ID as u16
                    $($(, <$derived as $crate::reflector::HasPrototype>::PROTOTYPE_ID as u16)+)?
                ]
                .contains(&proto_id)
            }
        }

        impl $crate::reflector::js_dom::HasPrototype for $ty {
            const PROTOTYPE_ID: u16 =
                <$ty as $crate::reflector::HasPrototype>::PROTOTYPE_ID as u16;
        }

        impl $crate::reflector::js_dom::PrototypeInitializer for $ty {
            fn set_proto_id(&mut self, id: u16) {
                <$ty as $crate::reflector::PrototypeInitializer>::set_proto_id(
                    self,
                    $crate::codegen::PrototypeList::proto_id_to_id(id),
                );
            }
        }
    };
}
