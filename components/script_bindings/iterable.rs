/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Implementation of `iterable<...>` and `iterable<..., ...>` WebIDL declarations.
//!
//! The file is the same for both engines. What differs on Boa (issue 21 of `docs/design/boa-swap/milestone-3.md`)
//! is how an iterator is told from other objects: SpiderMonkey's by its class (`IteratorDerives`, which the generator
//! writes for each iterable interface), Boa's by the prototype id of the iterator's own interface (`HeadersIterator`
//! for `Headers`), which `PrototypeList::iterator_id` says and the wrapper has. See
//! `docs/design/boa-swap/script-bindings-iterable.md`.

use std::cell::Cell;
use std::marker::PhantomData;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::ToJSValConvertible;
use js::jsapi::Heap;
use js::jsval::UndefinedValue;
use js::realm::CurrentRealm;
use js::rust::{HandleObject, HandleValue, MutableHandleObject};

use crate::codegen::GenericBindings::IterableIteratorBinding::{
    IterableKeyAndValueResult, IterableKeyOrValueResult,
};
use crate::codegen::PrototypeList;
#[cfg(feature = "spidermonkey")]
use crate::conversions::IDLInterface;
use crate::error::Fallible;
use crate::interfaces::{DomHelpers, GlobalScopeHelpers};
use crate::js::JS_NewObject;
use crate::reflector::{
    DomGlobalGeneric, DomObjectIteratorWrap, DomObjectWrap, HasPrototype, PrototypeInitializer,
    Reflector,
};
use crate::root::{Dom, DomRoot, Root};
use crate::trace::NoTrace;
use crate::utils::DOMClass;
use crate::{DomTypes, JSTraceable};

/// The values that an iterator will iterate over.
#[derive(JSTraceable, MallocSizeOf)]
pub(crate) enum IteratorType {
    /// The keys of the iterable object.
    Keys,
    /// The values of the iterable object.
    Values,
    /// The keys and values of the iterable object combined.
    Entries,
}

/// A DOM object that can be iterated over using a pair value iterator.
pub trait Iterable {
    /// The type of the key of the iterator pair.
    type Key: ToJSValConvertible;
    /// The type of the value of the iterator pair.
    type Value: ToJSValConvertible;

    /// Return the number of entries that can be iterated over.
    fn get_iterable_length(&self, cx: &mut JSContext) -> u32;
    /// Return the value at the provided index.
    fn get_value_at_index(&self, cx: &mut JSContext, index: u32) -> Self::Value;
    /// Return the key at the provided index.
    fn get_key_at_index(&self, cx: &mut JSContext, index: u32) -> Self::Key;
}

/// A version of the [IDLInterface] trait that is specific to types that have
/// iterators defined for them. This allows the `script` crate to define the
/// derives check for the concrete interface type, while the [IteratableIterator]
/// type defined in this module can be parameterized over an unknown generic.
pub trait IteratorDerives {
    fn derives(class: &'static DOMClass) -> bool;
}

/// An iterator over the iterable entries of a given DOM interface.
#[dom_struct(no_has_parent)]
pub struct IterableIterator<
    D: DomTypes,
    T: DomObjectIteratorWrap<D> + JSTraceable + Iterable + DomGlobalGeneric<D>,
> {
    reflector: Reflector,
    iterable: Dom<T>,
    type_: IteratorType,
    index: Cell<u32>,
    _marker: NoTrace<PhantomData<D>>,
}

#[cfg(feature = "spidermonkey")]
impl<D, T> HasPrototype for IterableIterator<D, T>
where
    D: DomTypes,
    T: DomObjectIteratorWrap<D> + JSTraceable + Iterable + DomGlobalGeneric<D> + HasPrototype,
{
    const PROTOTYPE_ID: PrototypeList::ID = T::PROTOTYPE_ID;
}

/// On Boa the prototype id of an iterator is the one of its own interface (`HeadersIterator` for `Headers`), which
/// `PrototypeList::iterator_id` says: the world has a prototype object for each id, and the wrapper of an iterator
/// is made with the prototype object of this one (whose prototype is `%IteratorPrototype%`).
#[cfg(not(feature = "spidermonkey"))]
impl<D, T> HasPrototype for IterableIterator<D, T>
where
    D: DomTypes,
    T: DomObjectIteratorWrap<D> + JSTraceable + Iterable + DomGlobalGeneric<D> + HasPrototype,
{
    const PROTOTYPE_ID: PrototypeList::ID = PrototypeList::iterator_id(T::PROTOTYPE_ID);
}

impl<D, T> PrototypeInitializer for IterableIterator<D, T>
where
    D: DomTypes,
    T: DomObjectIteratorWrap<D>
        + JSTraceable
        + Iterable
        + DomGlobalGeneric<D>
        + PrototypeInitializer,
{
    fn set_proto_id(&mut self, id: PrototypeList::ID) {
        self.reflector.set_proto_id(id);
    }
}

// What `js::dom` asks of an object that has a wrapper: `js::dom::DomObject` with `derives`, `HasPrototype` and
// `PrototypeInitializer`, with ids as `u16`. The generator writes them for each interface that has a struct of its
// own (`CGBoaIdentity`); an iterator has none, it is one generic struct for every iterable interface, and it is
// told by its prototype id, which is the id of its own interface. Nothing derives from it.
#[cfg(not(feature = "spidermonkey"))]
mod identity {
    use super::*;

    // SAFETY: `#[dom_struct]` makes `IterableIterator` `#[repr(C)]` with the reflector first, and `derives` says yes
    // to the id of the iterator's own interface only, which no other struct has (the iterators of another iterable
    // interface have the id of theirs).
    #[allow(unsafe_code)]
    unsafe impl<D, T> js::dom::DomObject for IterableIterator<D, T>
    where
        D: DomTypes,
        T: DomObjectIteratorWrap<D> + JSTraceable + Iterable + DomGlobalGeneric<D> + HasPrototype,
    {
        type ReflectorType = <Self as crate::reflector::DomObject>::ReflectorType;

        #[inline]
        fn reflector(&self) -> &js::dom::Reflector<Self::ReflectorType> {
            <Self as crate::reflector::DomObject>::reflector(self)
        }

        #[inline]
        fn derives(proto_id: u16) -> bool {
            proto_id == <Self as HasPrototype>::PROTOTYPE_ID as u16
        }
    }

    impl<D, T> js::dom::HasPrototype for IterableIterator<D, T>
    where
        D: DomTypes,
        T: DomObjectIteratorWrap<D> + JSTraceable + Iterable + DomGlobalGeneric<D> + HasPrototype,
    {
        const PROTOTYPE_ID: u16 = <Self as HasPrototype>::PROTOTYPE_ID as u16;
    }

    impl<D, T> js::dom::PrototypeInitializer for IterableIterator<D, T>
    where
        D: DomTypes,
        T: DomObjectIteratorWrap<D>
            + JSTraceable
            + Iterable
            + DomGlobalGeneric<D>
            + PrototypeInitializer,
    {
        #[inline]
        fn set_proto_id(&mut self, id: u16) {
            <Self as PrototypeInitializer>::set_proto_id(self, PrototypeList::proto_id_to_id(id));
        }
    }
}

#[cfg(feature = "spidermonkey")]
impl<
    D: DomTypes,
    T: DomObjectIteratorWrap<D>
        + JSTraceable
        + Iterable
        + DomGlobalGeneric<D>
        + IDLInterface
        + IteratorDerives,
> IDLInterface for IterableIterator<D, T>
{
    fn derives(class: &'static DOMClass) -> bool {
        <T as IteratorDerives>::derives(class)
    }

    const PROTO_ID: crate::codegen::PrototypeList::ID = crate::codegen::PrototypeList::ID::Last;
}

impl<D: DomTypes, T: DomObjectIteratorWrap<D> + JSTraceable + Iterable + DomGlobalGeneric<D>>
    IterableIterator<D, T>
{
    /// Create a new iterator instance for the provided iterable DOM interface.
    pub(crate) fn new(
        realm: &mut CurrentRealm,
        iterable: &T,
        type_: IteratorType,
    ) -> DomRoot<Self> {
        let iterator = Box::new(IterableIterator {
            reflector: Reflector::new(),
            type_,
            iterable: Dom::from_ref(iterable),
            index: Cell::new(0),
            _marker: NoTrace(PhantomData),
        });
        let global = D::GlobalScope::from_current_realm(realm);
        <D as DomHelpers<D>>::reflect_dom_object(realm, iterator, &*global)
    }

    /// Return the next value from the iterable object.
    #[expect(non_snake_case)]
    pub fn Next(&self, cx: &mut JSContext, return_value: MutableHandleObject) -> Fallible<()> {
        let index = self.index.get();
        rooted!(&in(cx) let mut value = UndefinedValue());
        let result = if index >= self.iterable.get_iterable_length(cx) {
            dict_return(cx, return_value, true, value.handle())
        } else {
            match self.type_ {
                IteratorType::Keys => {
                    self.iterable
                        .get_key_at_index(cx, index)
                        .to_jsval(cx, value.handle_mut());
                    dict_return(cx, return_value, false, value.handle())
                },
                IteratorType::Values => {
                    self.iterable
                        .get_value_at_index(cx, index)
                        .to_jsval(cx, value.handle_mut());
                    dict_return(cx, return_value, false, value.handle())
                },
                IteratorType::Entries => {
                    rooted!(&in(cx) let mut key = UndefinedValue());
                    self.iterable
                        .get_key_at_index(cx, index)
                        .to_jsval(cx, key.handle_mut());
                    self.iterable
                        .get_value_at_index(cx, index)
                        .to_jsval(cx, value.handle_mut());
                    key_and_value_return(cx, return_value, key.handle(), value.handle())
                },
            }
        };
        self.index.set(index + 1);
        result
    }
}

impl<D: DomTypes, T: DomObjectIteratorWrap<D> + JSTraceable + Iterable + DomGlobalGeneric<D>>
    DomObjectWrap<D> for IterableIterator<D, T>
{
    const WRAP: unsafe fn(
        &mut JSContext,
        &D::GlobalScope,
        Option<HandleObject>,
        Box<Self>,
    ) -> Root<Dom<Self>> = T::ITER_WRAP;
}

fn dict_return(
    cx: &mut JSContext,
    mut result: MutableHandleObject,
    done: bool,
    value: HandleValue,
) -> Fallible<()> {
    let mut dict = IterableKeyOrValueResult::empty();
    dict.done = done;
    dict.value.set(value.get());

    result.set(JS_NewObject(cx, None));
    dict.to_jsobject(cx, result);
    Ok(())
}

fn key_and_value_return(
    cx: &mut JSContext,
    mut result: MutableHandleObject,
    key: HandleValue,
    value: HandleValue,
) -> Fallible<()> {
    let mut dict = IterableKeyAndValueResult::empty();
    dict.done = false;
    dict.value = Some(
        vec![key, value]
            .into_iter()
            .map(|handle| Heap::boxed(handle.get()))
            .collect(),
    );

    result.set(JS_NewObject(cx, None));
    dict.to_jsobject(cx, result);
    Ok(())
}
