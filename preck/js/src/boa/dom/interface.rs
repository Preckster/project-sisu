// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The prototype object of an interface, made from a table of members, and the frame that a generated native
//! function runs in (milestone 3, issue 9 of `docs/design/boa-swap/milestone-3.md`, decision D5).
//!
//! # The table
//!
//! The binding generator writes, for each interface, a table of [`Member`]s in the order of SpiderMonkey's
//! `JSFunctionSpec` and `JSPropertySpec` arrays (the methods, then the attributes): a name, a length, the
//! function pointer or pointers, the attributes of the property, and a condition. [`define_members`] puts them
//! on an object of a realm and [`prototype_object`] makes the prototype object from them, with
//! `FunctionObjectBuilder` for each function and a property descriptor for each member. Nothing here knows of
//! `Globals`, of preferences or of the secure context: a member's condition is a function pointer that is given
//! the context and says whether the member is defined in this realm, and the generator decides what it checks
//! (issue 10).
//!
//! What a member is, by WebIDL: an operation is a method (writable, enumerable, configurable) whose `name` is
//! the operation's and whose `length` is the number of its required arguments; an attribute is an accessor
//! (enumerable, configurable) whose getter is named `get x` and has length 0 and whose setter, if the attribute
//! is not readonly, is named `set x` and has length 1.
//!
//! # The frame
//!
//! A generated native function is a `NativeFunctionPointer`, `fn(&JsValue, &[JsValue], &mut Context) ->
//! JsResult<JsValue>`, which has no `JSContext`. [`native_call`] is the step from it to code that takes
//! `&mut JSContext`: it makes the `JSContext` (`js::context::in_native_function`, issue 3), runs the body
//! under `js::panic::wrap_panic`, and turns an exception that the body left pending into the error that the
//! function returns. **What a Rust panic does at this boundary:** the panic does not unwind into Boa. It is
//! caught, its payload is kept on the thread (`js::panic`, as `mozjs`'s glue keeps it), and the native function
//! returns Boa's `PanicError`, which is an engine error that script cannot catch: no `catch` and no `finally`
//! runs, the script stops, and the panic is resumed (`js::panic::maybe_resume_unwind`) on the Rust side of the
//! call, where `evaluate_script` does it. This is what SpiderMonkey's glue does (it returns `false` with no
//! exception pending). The rest of the code that runs after a panic is the caller's: a thread that panicked in
//! script is not in a state to run more script.

use boa_engine::JsString;
use boa_engine::error::PanicError;
use boa_engine::native_function::{NativeFunction, NativeFunctionPointer};
use boa_engine::object::{FunctionObjectBuilder, JsObject};
use boa_engine::property::{PropertyDescriptor, PropertyKey};
use boa_engine::realm::Realm;
pub use boa_engine::{Context, JsResult, JsValue};

use super::world::ContextAccess;
use crate::boa::context::{JSContext, in_native_function};
use crate::boa::gc::{Handle, HandleValue, Heap};
use crate::boa::jsval::{JSVal, UndefinedValue};
use crate::boa::panic::{panic_is_pending, pending_panic_message, wrap_panic};
use crate::boa::value::{from_jsval, to_jsval};

/// A native function of Boa: what the generator writes for each getter, setter and operation.
pub type NativeFn = NativeFunctionPointer;

/// A member's condition: a function pointer that is given the realm's context and says whether the member is
/// defined there.
pub type Condition = fn(&mut Context) -> bool;

/// The attributes of the property that a member makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attributes {
    /// Whether the property is in `for…in` and `Object.keys`.
    pub enumerable: bool,
    /// Whether the property can be deleted or redefined.
    pub configurable: bool,
    /// Whether a data property can be assigned to. An accessor ignores it.
    pub writable: bool,
}

impl Attributes {
    /// An operation of an interface: `{ writable: true, enumerable: true, configurable: true }`.
    pub const OPERATION: Attributes = Attributes {
        enumerable: true,
        configurable: true,
        writable: true,
    };

    /// An attribute of an interface: `{ enumerable: true, configurable: true }`.
    pub const ATTRIBUTE: Attributes = Attributes {
        enumerable: true,
        configurable: true,
        writable: false,
    };
}

/// What a member is made of.
#[derive(Clone, Copy)]
pub enum Function {
    /// An operation: a function property.
    Method(NativeFn),
    /// An attribute: an accessor property. A readonly attribute has no setter.
    Accessor {
        /// The getter, named `get <name>`, of length 0.
        getter: NativeFn,
        /// The setter, named `set <name>`, of length 1.
        setter: Option<NativeFn>,
    },
}

/// One row of an interface's table: a property of its prototype object (or of its interface object, for a
/// static member).
#[derive(Clone, Copy)]
pub struct Member {
    /// The name of the property, which is the name of the operation or attribute.
    pub name: &'static str,
    /// The `length` of an operation's function: the number of required arguments. Not used by an accessor.
    pub length: u32,
    /// The function or functions.
    pub function: Function,
    /// The attributes of the property.
    pub attributes: Attributes,
    /// Whether the member is defined in a realm: `None` for always.
    pub condition: Option<Condition>,
}

fn function_object(realm: &Realm, name: JsString, length: usize, function: NativeFn) -> JsObject {
    FunctionObjectBuilder::new(realm, NativeFunction::from_fn_ptr(function))
        .name(name)
        .length(length)
        .build()
        .into()
}

/// Defines `members` on `object`, in the order of the table, skipping each whose condition says no.
///
/// # Panics
/// If `object` is not an ordinary object that can have these properties defined (a frozen object, say).
pub fn define_members(cx: &mut impl ContextAccess, object: &JsObject, members: &[Member]) {
    let context = cx.boa_context();
    let realm = context.realm().clone();
    for member in members {
        if member
            .condition
            .is_some_and(|condition| !condition(context))
        {
            continue;
        }
        let key = PropertyKey::from(JsString::from(member.name));
        let attributes = member.attributes;
        let descriptor = match member.function {
            Function::Method(function) => PropertyDescriptor::builder()
                .value(function_object(
                    &realm,
                    JsString::from(member.name),
                    member.length as usize,
                    function,
                ))
                .writable(attributes.writable)
                .enumerable(attributes.enumerable)
                .configurable(attributes.configurable)
                .build(),
            Function::Accessor { getter, setter } => {
                let getter = function_object(
                    &realm,
                    JsString::from(format!("get {}", member.name)),
                    0,
                    getter,
                );
                let setter = setter.map(|setter| {
                    function_object(
                        &realm,
                        JsString::from(format!("set {}", member.name)),
                        1,
                        setter,
                    )
                });
                PropertyDescriptor::builder()
                    .get(getter)
                    .maybe_set(setter)
                    .enumerable(attributes.enumerable)
                    .configurable(attributes.configurable)
                    .build()
            },
        };
        object
            .define_property_or_throw(key, descriptor, context)
            .expect("a member is defined on an ordinary object");
    }
}

/// The prototype object of an interface in the current realm: an ordinary object whose prototype is `parent`
/// (`Object.prototype` if there is none) and which has `members`.
pub fn prototype_object(
    cx: &mut impl ContextAccess,
    parent: Option<&JsObject>,
    members: &[Member],
) -> JsObject {
    let object = JsObject::with_object_proto(cx.boa_context().intrinsics());
    if let Some(parent) = parent {
        assert!(
            object.set_prototype(Some(parent.clone())),
            "a new object can have its prototype set"
        );
    }
    define_members(cx, &object, members);
    object
}

/// Runs `body` as the body of a generated native function: with a `JSContext`, under `wrap_panic`, and with the
/// exception that it leaves pending thrown to script when it returns. See the module's documentation for what a
/// panic does.
///
/// # Errors
/// The exception that `body` left pending, or `PanicError` if it panicked.
pub fn native_call<R>(
    context: &mut Context,
    body: impl FnOnce(&mut JSContext) -> R,
) -> JsResult<R> {
    let mut body = Some(body);
    let mut out = None;
    let thrown = in_native_function(context, |cx| {
        wrap_panic(&mut || {
            if let Some(body) = body.take() {
                out = Some(body(cx));
            }
        });
    });
    match (thrown, out) {
        (Ok(()), Some(value)) => Ok(value),
        // The body panicked: the payload is on the thread for the caller of the script to resume, and script
        // stops with an error that it cannot catch.
        (_, None) => {
            debug_assert!(
                panic_is_pending(),
                "the body of a native function ended without a value or a panic"
            );
            let message = pending_panic_message().unwrap_or_else(|| "a Rust panic".to_owned());
            Err(PanicError::new(format!(
                "a Rust panic in a native function of the DOM: {message}"
            ))
            .into())
        },
        (Err(error), Some(_)) => Err(error),
    }
}

/// The arguments of a call, as values that something roots: what the converters of the arguments are given
/// handles to. SpiderMonkey's `args.get(i)` is [`Arguments::get`].
pub struct Arguments {
    slots: Vec<Heap<JSVal>>,
    undefined: Heap<JSVal>,
    argc: usize,
}

impl Arguments {
    /// The first `used` of `args` (or all of them, if there are fewer) as rooted values. A symbol or a big
    /// integer, which the stand-in has no value for, is a `TypeError` that is left pending, and the result is
    /// `None`.
    #[must_use]
    pub fn new(cx: &mut JSContext, args: &[JsValue], used: usize) -> Option<Arguments> {
        let undefined = Heap::default();
        undefined.set(UndefinedValue());
        let mut slots = Vec::with_capacity(used.min(args.len()));
        for value in args.iter().take(used) {
            let slot = Heap::default();
            // The value is rooted by the slot before anything else can allocate.
            slot.set(to_jsval(cx, value)?);
            slots.push(slot);
        }
        Some(Arguments {
            slots,
            undefined,
            argc: args.len(),
        })
    }

    /// How many arguments the call had.
    #[must_use]
    pub fn argc(&self) -> usize {
        self.argc
    }

    /// The argument at `index`, or `undefined` if the call had fewer (or if it was not asked for in `new`).
    #[must_use]
    pub fn get(&self, index: usize) -> HandleValue<'_> {
        let slot = self.slots.get(index).unwrap_or(&self.undefined);
        // SAFETY: the slot is alive as long as `self`, and is not moved while the handle is in use (the
        // vector is not changed after `new`).
        unsafe { slot.handle() }
    }
}

/// The value of Boa for a rooted `JSVal`: what a generated native function returns.
#[must_use]
pub fn value_of(value: Handle<'_, JSVal>) -> JsValue {
    // SAFETY: a handle holds a live value.
    unsafe { from_jsval(value.get()) }
}
