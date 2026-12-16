// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wrappers: the object of the engine that script sees for a DOM object, one for each world.
//!
//! A wrapper is a `JsObject` whose Rust data is a [`WrapperData`]: a handle to the DOM object
//! (read as a handle to its [`ReflectorBase`], so that one type serves every interface), the
//! realm it was made in, and the number of its world. The DOM object holds its wrappers in its
//! [`Reflector`](super::Reflector). The two hold each other, which is harmless to a tracing
//! collector (probe check 16): the DOM object lives as long as any world's wrapper is reachable,
//! and every wrapper lives as long as the DOM object does, so a property that a script put on a
//! wrapper is there the next time the script looks the node up (probe check 7).
//!
//! `wrap` finds the world in the current realm's host data, returns the wrapper that the object
//! has in that world if it has one, and otherwise makes it with the prototype that the world
//! has for the object's prototype id. A wrapper made for one world is never handed to another.
//!
//! `wrap_with_proto` and `reflect_dom_object_with_proto` make the wrapper with a prototype that
//! the caller gives: the `prototype` of the `new.target` of a constructor, so that an object that
//! script made with `new A()` for a `class A extends Foo {}` has `A.prototype` and not
//! `Foo.prototype` (decision D4 of milestone 2, milestone 3 issue 11). `None` is `wrap`.
//!
//! # The realm of a wrapper
//!
//! The stand-in cannot say which realm an object of Boa belongs to (`stand-in-slice-1.md`, row 7)
//! and records the realm where it made or first met the object. A wrapper is made here and
//! recorded here, with the current realm, which is its world's; so `AutoRealm::new` on a
//! pointer to a wrapper enters the realm of the wrapper's world, wherever the pointer was
//! asked for. The data of the wrapper holds the realm too ([`wrapper_realm`]), and the test of
//! the second and third world compares the two.

use std::ptr::NonNull;
use std::rc::Rc;

use boa_engine::Context;
use boa_engine::object::JsObject;
use boa_engine::realm::Realm;
use boa_engine::value::JsValue;
use boa_gc::{Finalize, Trace};

use super::handle::{Dom, DomRoot};
use super::live;
use super::reflector::{DomObject, HasPrototype, PAGE_WORLD, PrototypeInitializer, ReflectorBase};
use super::world::{ContextAccess, WorldData, downcast_base, world_number};
use crate::boa::context::JSContext;
use crate::boa::gc::HandleObject;
use crate::boa::jsapi::JSObject;
use crate::boa::object::{object_from_raw, object_to_raw};
use crate::boa::realm::AutoRealm;

/// The data of a wrapper.
#[derive(Trace, Finalize, boa_engine::JsData)]
pub(super) struct WrapperData {
    /// The DOM object, as the start of every DOM object.
    base: Dom<ReflectorBase>,
    /// The realm the wrapper was made in.
    realm: Realm,
    #[unsafe_ignore_trace]
    world: u32,
    /// Counts the wrapper while it is alive.
    _counted: CountedWrapper,
}

/// Counts a wrapper from the time it is made until it is dropped. It is a field of its own,
/// because a struct that derives `Trace` cannot have a `Drop` (the derive writes one).
struct CountedWrapper;

impl CountedWrapper {
    fn new() -> CountedWrapper {
        live::wrapper_made();
        CountedWrapper
    }
}

impl Finalize for CountedWrapper {}

// SAFETY: it holds nothing.
unsafe impl Trace for CountedWrapper {
    boa_gc::empty_trace!();
}

impl Drop for CountedWrapper {
    fn drop(&mut self) {
        live::wrapper_freed();
    }
}

impl WrapperData {
    fn new(base: Dom<ReflectorBase>, realm: Realm, world: u32) -> WrapperData {
        WrapperData {
            base,
            realm,
            world,
            _counted: CountedWrapper::new(),
        }
    }
}

/// The pointer to the wrapper that `dom` has in the world of the current realm, made if it has
/// none. `given` is the prototype of the wrapper if it is made: the `prototype` of the `new.target` of a
/// constructor (`class A extends Foo {}` makes `A.prototype`, which has `Foo.prototype` in its chain); `None` is
/// the world's prototype for the interface. A wrapper that exists is returned as it is.
fn wrapper_in<T: DomObject>(
    ctx: &mut Context,
    dom: &T,
    given: Option<&JsObject>,
) -> NonNull<JSObject> {
    let base: &ReflectorBase = dom.reflector().base();
    let (number, prototype) = {
        let host = ctx.realm().host_defined();
        let world = host.get::<WorldData>().expect(
            "the current realm is not a world: `install_world` makes a realm one, before an object is wrapped in it",
        );
        (world.number, world.prototype(base.proto_id()))
    };
    if let Some(existing) = NonNull::new(base.wrapper(number)) {
        return existing;
    }
    let prototype = match given {
        Some(given) => given.clone(),
        None => prototype.unwrap_or_else(|| {
            panic!(
                "world {number} has no prototype for the interface {}: `set_world_prototype` first",
                base.proto_id()
            )
        }),
    };

    let handle = Dom::from_ref(dom);
    // SAFETY: a DOM object starts with its `Reflector`, which starts with a `ReflectorBase`
    // (`DomObject`), both aligned to 8, and the allocation is traced as what it was made as.
    let base_handle = unsafe { Dom::cast_unchecked::<ReflectorBase>(handle) };
    let realm = ctx.realm().clone();
    let object = JsObject::from_proto_and_data(
        prototype,
        WrapperData::new(base_handle, realm.clone(), number),
    );
    // The object's own address is the pointer; its data records the world's realm (`object.rs`).
    let pointer = object_to_raw(&object);
    base.set_wrapper(number, pointer);
    NonNull::new(pointer).expect("an object's address is not null")
}

/// The wrapper of `dom` for the world of the current realm, as the pointer that the rest of the
/// stand-in uses. It is made if it does not exist, with the prototype that the world has for the
/// object's prototype id.
///
/// The pointer keeps nothing alive; the DOM object does, through its reflector. Asking again,
/// in the same world, gives the same pointer, for as long as the DOM object lives.
///
/// # Panics
/// If the current realm is not a world (`install_world`), or the world has no prototype for the
/// object's prototype id (`set_world_prototype`).
pub fn wrap<T: DomObject>(dom: &T, cx: &mut impl ContextAccess) -> *mut JSObject {
    wrapper_in(cx.boa_context(), dom, None).as_ptr()
}

/// The same as [`wrap`], as Boa's own object, for code that is written for Boa.
pub fn wrap_object<T: DomObject>(dom: &T, cx: &mut impl ContextAccess) -> JsObject {
    wrap_object_with_proto(dom, None, cx)
}

/// [`wrap`] with the prototype of the wrapper given: what a constructor passes when script made the object with
/// `new` on a class that extends the interface (`new.target.prototype`), and `None` for the world's prototype of
/// the interface, as `wrap` has it. If the object has a wrapper in this world already, that wrapper is returned and
/// `proto` is not read: the prototype of a wrapper is decided when it is made.
pub fn wrap_with_proto<T: DomObject>(
    dom: &T,
    proto: Option<&JsObject>,
    cx: &mut impl ContextAccess,
) -> *mut JSObject {
    wrapper_in(cx.boa_context(), dom, proto).as_ptr()
}

/// The same as [`wrap_with_proto`], as Boa's own object.
pub fn wrap_object_with_proto<T: DomObject>(
    dom: &T,
    proto: Option<&JsObject>,
    cx: &mut impl ContextAccess,
) -> JsObject {
    let pointer = wrapper_in(cx.boa_context(), dom, proto);
    // SAFETY: the DOM object holds the wrapper in its reflector, and the caller holds the DOM
    // object (it has a reference to it).
    unsafe { object_from_raw(pointer) }
}

/// The DOM object that a wrapper stands for, as a `T`, if the object is a wrapper and its
/// prototype id says it is a `T` or derived from one.
///
/// `T` can be an ancestor of the object's own interface: a `Node` method that is called on the
/// wrapper of an `Element` gets the element as a `Node`.
pub fn unwrap_dom<T: DomObject>(object: &JsObject) -> Option<DomRoot<T>> {
    let base = object.downcast_ref::<WrapperData>()?.base.clone();
    downcast_base(base)
}

/// The same as [`unwrap_dom`], for a value that script passed.
pub fn unwrap_dom_value<T: DomObject>(value: &JsValue) -> Option<DomRoot<T>> {
    let object = value.as_object()?;
    unwrap_dom(&object)
}

/// The number of the world that `object` was made a wrapper in, if it is a wrapper.
pub fn wrapper_world(object: &JsObject) -> Option<u32> {
    Some(object.downcast_ref::<WrapperData>()?.world)
}

/// The realm that `object` was made a wrapper in, if it is a wrapper.
pub fn wrapper_realm(object: &JsObject) -> Option<Realm> {
    Some(object.downcast_ref::<WrapperData>()?.realm.clone())
}

/// A DOM object that has been put into the collector and may not have a wrapper yet. Servo's
/// `MaybeUnreflectedDom`.
///
/// # A pointer to the box is no longer valid
///
/// `from_box` and `from_rc` **move** the value into the collector, as `Dom::new` does. In Servo
/// they keep the box (`Box::leak`) or the `Rc` (`Rc::into_raw`), so a pointer taken to the value
/// before the call is the pointer to the object afterwards. Here the value is copied to a new
/// place, and a pointer taken before the call points at memory that is freed, or reused. Take
/// the pointer after, with [`MaybeUnreflectedDom::as_ptr`] or from the handle that `reflect_in`
/// returns. The pull request lists the places in `script` that take one first.
pub struct MaybeUnreflectedDom<T: DomObject> {
    dom: Dom<T>,
}

impl<T> MaybeUnreflectedDom<T>
where
    T: DomObject + PrototypeInitializer + HasPrototype,
{
    /// Moves the value into the collector, with its prototype id set. Servo's `from_box`.
    // The signature is Servo's: generated code passes a `Box`, and moving out of it is the point.
    #[expect(clippy::boxed_local)]
    pub fn from_box(mut value: Box<T>) -> Self {
        value.set_proto_id(T::PROTOTYPE_ID);
        MaybeUnreflectedDom {
            dom: Dom::new(*value),
        }
    }

    /// Moves the value out of its `Rc` into the collector, with its prototype id set. Servo's
    /// `from_rc`.
    ///
    /// # Panics
    /// If the `Rc` is not the only owner, and no `Weak` of it exists: Servo's `Rc::get_mut`
    /// fails in the same two cases, "Could not set reflector".
    pub fn from_rc(mut value: Rc<T>) -> Self {
        Rc::get_mut(&mut value)
            .expect("Could not set reflector")
            .set_proto_id(T::PROTOTYPE_ID);
        let Ok(value) = Rc::try_unwrap(value) else {
            panic!("Could not set reflector");
        };
        MaybeUnreflectedDom {
            dom: Dom::new(value),
        }
    }
}

impl<T: DomObject> MaybeUnreflectedDom<T> {
    /// The address of the object in the collector. It does not move.
    pub fn as_ptr(&self) -> *const T {
        self.dom.as_ptr()
    }

    /// Makes the page world's wrapper in the current realm, which must be the page world's, and
    /// counts the associated memory. Returns the object as a root.
    ///
    /// This is where Servo's `reflect_with` calls `init_reflector`.
    ///
    /// # Panics
    /// If the current realm is not the page world, or the object has a wrapper in it.
    pub fn reflect_in_realm(self, cx: &mut impl ContextAccess) -> DomRoot<T> {
        self.reflect_in_realm_with_proto(cx, None)
    }

    /// [`MaybeUnreflectedDom::reflect_in_realm`] with the prototype of the wrapper given
    /// (`new.target.prototype` of a constructor); `None` is the world's prototype of the interface.
    pub fn reflect_in_realm_with_proto(
        self,
        cx: &mut impl ContextAccess,
        proto: Option<&JsObject>,
    ) -> DomRoot<T> {
        let ctx = cx.boa_context();
        assert_eq!(
            world_number(ctx),
            Some(PAGE_WORLD),
            "the current realm is not the page world"
        );
        assert!(
            self.dom.reflector().base().wrapper(PAGE_WORLD).is_null(),
            "the object is reflected already"
        );
        wrapper_in(ctx, &*self.dom, proto);
        self.dom.reflector().count_memory(&*self.dom);
        self.dom.into()
    }

    /// Enters the realm of `global`, which must be the page world's global, and reflects the
    /// object there (see [`MaybeUnreflectedDom::reflect_in_realm`]).
    pub fn reflect_in(self, cx: &mut JSContext, global: HandleObject<'_>) -> DomRoot<T> {
        self.reflect_in_with_proto(cx, global, None)
    }

    /// [`MaybeUnreflectedDom::reflect_in`] with the prototype of the wrapper given: Servo's
    /// `reflect_with_proto`, the object of `new.target.prototype` that `get_desired_proto` found, or `None` for
    /// the world's prototype of the interface.
    pub fn reflect_in_with_proto(
        self,
        cx: &mut JSContext,
        global: HandleObject<'_>,
        proto: Option<HandleObject<'_>>,
    ) -> DomRoot<T> {
        let target = NonNull::new(global.get()).expect("the global is not null");
        let proto = proto.map(|proto| {
            let pointer = NonNull::new(proto.get()).expect("the prototype is not null");
            // SAFETY: the handle holds an object that something keeps alive.
            unsafe { object_from_raw(pointer) }
        });
        let mut realm = AutoRealm::new(cx, target);
        self.reflect_in_realm_with_proto(&mut realm, proto.as_ref())
    }

    /// The object as a root, with no wrapper. For an object that is wrapped in a world later,
    /// or made in a world that is not the page's.
    pub fn into_root(self) -> DomRoot<T> {
        self.dom.into()
    }
}

/// Reflects a new DOM object in the page world of `global`. Servo's `reflect_dom_object`, with the
/// global's handle in the place of the `GlobalScope`.
pub fn reflect_dom_object<T>(
    cx: &mut JSContext,
    obj: Box<T>,
    global: HandleObject<'_>,
) -> DomRoot<T>
where
    T: DomObject + PrototypeInitializer + HasPrototype,
{
    MaybeUnreflectedDom::from_box(obj).reflect_in(cx, global)
}

/// [`reflect_dom_object`] with the prototype of the wrapper given: Servo's `reflect_dom_object_with_proto`, which
/// a constructor calls with the `prototype` of its `new.target` so that `class A extends Foo {}` gives an object
/// whose prototype is `A.prototype`. `None` is the world's prototype of the interface.
pub fn reflect_dom_object_with_proto<T>(
    cx: &mut JSContext,
    obj: Box<T>,
    global: HandleObject<'_>,
    proto: Option<HandleObject<'_>>,
) -> DomRoot<T>
where
    T: DomObject + PrototypeInitializer + HasPrototype,
{
    MaybeUnreflectedDom::from_box(obj).reflect_in_with_proto(cx, global, proto)
}
