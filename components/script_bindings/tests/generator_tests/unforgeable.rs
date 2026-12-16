// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `[LegacyUnforgeable]` members on Boa (issue 16 of `docs/design/boa-swap/milestone-3.md`): properties that
//! script cannot delete, redefine or replace on a wrapper.
//!
//! The interfaces are `Event` (`[LegacyUnforgeable] readonly attribute boolean isTrusted`), `UIEvent`, which
//! derives from it (the parser repeats `isTrusted` in it, so the wrapper of a `UIEvent` has its own), and
//! `TestUnforgeable`, which has an attribute that is read only, one that is not, an operation, a member that a
//! preference hides, and one member that is not unforgeable, for contrast (`codegen/tests/webidls/`). As in
//! `interface_objects.rs` and `constructors.rs` the generated glue is written by hand **in the text that the
//! generator writes** (`CGBoaMembers`, `CGBoaCreateInterfaceObjects`, which the goldens under
//! `codegen/tests/golden/boa/` record and the build of the 589 files compiles), less the `<D>`: the entry points
//! go through `generic_getter`, `generic_setter` and `generic_method` of the library, the table of unforgeable
//! members is `UNFORGEABLE_MEMBERS`, and `CreateInterfaceObjects` ends with `create_unforgeable_holder`. What
//! these tests run is the library's own: the holder that `js::dom::interface::create_unforgeable_holder` makes
//! for the world, and `js::dom::wrap`, which copies its properties to each new wrapper.
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(non_snake_case, unused_variables, clippy::let_unit_value)]

use std::cell::RefCell;
use std::ptr;

use js::context::JSContext;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::dom::interface::{
    Attributes, Context, Function, JsObject, JsResult, JsValue, Member, PrototypeBase,
};
use js::dom::testing::collect;
use js::dom::{
    DomObject, DomRoot, HasPrototype, PrototypeInitializer, reflect_dom_object_with_proto,
    world_unforgeable_holder, wrap_object,
};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::JSObject;
use js::rooted;
use js::rust::{HandleObject, MutableHandleObject};
use script_bindings::codegen::Globals::Globals;
use script_bindings::codegen::PrototypeList;
use script_bindings::constructor::call_default_constructor;
use script_bindings::domstring::DOMString;
use script_bindings::guard::{Condition, Guard};
use script_bindings::interface::{
    InterfaceInit, ProtoOrIfaceIndex, create_interface, create_unforgeable_holder,
    define_dom_interface, get_per_interface_object_handle, is_exposed_in,
};
use script_bindings::root::MaybeUnreflectedDom;
use script_bindings::utils::{generic_constructor, generic_getter, generic_method, generic_setter};

use crate::dom::types::{Event, TestUnforgeable, UIEvent};
use crate::harness::Page;
use crate::interface_objects::{Preference, TESTBINDING};
use crate::with_page;

// --- What the glue calls on the embedder, as a test double -----------------------------------------

impl Event {
    /// `EventMethods::Type`.
    fn Type(&self) -> DOMString {
        DOMString::from("test")
    }

    /// `EventMethods::IsTrusted`.
    fn IsTrusted(&self) -> bool {
        true
    }
}

impl UIEvent {
    /// `UIEventMethods::IsTrusted`: the repeated member, which the trait of the derived interface has.
    fn IsTrusted(&self) -> bool {
        true
    }

    /// `UIEventMethods::Detail`.
    fn Detail(&self) -> i32 {
        5
    }
}

thread_local! {
    static LABEL: RefCell<String> = const { RefCell::new(String::new()) };
}

impl TestUnforgeable {
    fn Id(&self) -> i32 {
        7
    }

    fn Label(&self) -> DOMString {
        LABEL.with(|label| DOMString::from(label.borrow().clone()))
    }

    fn SetLabel(&self, value: DOMString) {
        LABEL.with(|label| *label.borrow_mut() = value.to_string());
    }

    fn Describe(&self, prefix: DOMString) -> DOMString {
        DOMString::from(format!("{prefix}unforgeable"))
    }

    fn Hidden(&self) -> bool {
        true
    }

    fn Ordinary(&self) -> i32 {
        3
    }
}

/// The `Constructor` of an interface: makes the object with the prototype that the glue found.
fn make<T: DomObject + PrototypeInitializer + HasPrototype>(
    cx: &mut JSContext,
    object: T,
    proto: Option<HandleObject>,
) -> DomRoot<T> {
    use js::dom::ContextAccess;
    let global = cx.boa_context().global_object();
    let pointer = object_to_pointer(cx, &global);
    rooted!(&in(cx) let global = pointer);
    reflect_dom_object_with_proto(cx, Box::new(object), global.handle(), proto)
}

// --- The glue of `Event` -------------------------------------------------------------------------

mod event {
    use super::*;

    fn get_type(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<Event>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Type();

            (result).to_jsval(cx, rval);
            true
        })
    }

    fn get_isTrusted(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<Event>(this, args, context, |cx, this, rval| {
            let result: bool = this.IsTrusted();

            (result).to_jsval(cx, rval);
            true
        })
    }

    fn _constructor(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_constructor(
            this,
            args,
            context,
            "Event",
            0,
            |cx, new_target, _args, rval| {
                call_default_constructor::<()>(
                    cx,
                    new_target,
                    &(),
                    PrototypeList::ID::Event,
                    CreateInterfaceObjects,
                    |cx: &mut JSContext, _global: &(), desired_proto: HandleObject| {
                        let result: DomRoot<Event> =
                            make(cx, Event::for_a_test(), Some(desired_proto));

                        (result).to_jsval(cx, rval);
                        true
                    },
                )
            },
        )
    }

    /// `BindingTables::<D>::MEMBERS`.
    const MEMBERS: &[Member] = &[Member {
        name: "type",
        length: 0,
        function: Function::Accessor {
            getter: get_type,
            setter: None,
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }];

    /// `BindingTables::<D>::UNFORGEABLE_MEMBERS`.
    pub(super) const UNFORGEABLE_MEMBERS: &[Member] = &[Member {
        name: "isTrusted",
        length: 0,
        function: Function::Accessor {
            getter: get_isTrusted,
            setter: None,
        },
        attributes: Attributes::UNFORGEABLE_ATTRIBUTE,
        condition: None,
    }];

    pub fn GetProtoObject(cx: &mut JSContext, global: HandleObject, rval: MutableHandleObject) {
        get_per_interface_object_handle(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::Event),
            CreateInterfaceObjects,
            rval,
        )
    }

    pub fn GetConstructorObject(
        cx: &mut JSContext,
        global: HandleObject,
        rval: MutableHandleObject,
    ) {
        get_per_interface_object_handle(
            cx,
            global,
            ProtoOrIfaceIndex::Constructor(PrototypeList::Constructor::Event),
            CreateInterfaceObjects,
            rval,
        )
    }

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::Event),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        create_interface(
            cx,
            global,
            InterfaceInit {
                name: "Event",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::Event,
                constructor_id: Some(PrototypeList::Constructor::Event),
                has_interface_object: true,
                length: 1,
                constructor: Some(_constructor),
                factory_functions: &[],
                members: MEMBERS,
                static_members: &[],
                constants: &[],
            },
        );
        create_unforgeable_holder(cx, global, PrototypeList::ID::Event, UNFORGEABLE_MEMBERS);
    }
}

// --- The glue of `UIEvent`, which derives from `Event` -----------------------------------------------

mod ui_event {
    use super::*;

    fn get_detail(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<UIEvent>(this, args, context, |cx, this, rval| {
            let result: i32 = this.Detail();

            (result).to_jsval(cx, rval);
            true
        })
    }

    /// The getter of the repeated member is the descendant's own: it unwraps `this` as a `UIEvent`.
    fn get_isTrusted(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<UIEvent>(this, args, context, |cx, this, rval| {
            let result: bool = this.IsTrusted();

            (result).to_jsval(cx, rval);
            true
        })
    }

    const MEMBERS: &[Member] = &[Member {
        name: "detail",
        length: 0,
        function: Function::Accessor {
            getter: get_detail,
            setter: None,
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }];

    pub(super) const UNFORGEABLE_MEMBERS: &[Member] = &[Member {
        name: "isTrusted",
        length: 0,
        function: Function::Accessor {
            getter: get_isTrusted,
            setter: None,
        },
        attributes: Attributes::UNFORGEABLE_ATTRIBUTE,
        condition: None,
    }];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::UIEvent),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        rooted!(&in(cx) let mut parent_prototype = ptr::null_mut::<JSObject>());
        super::event::GetProtoObject(cx, global, parent_prototype.handle_mut());
        rooted!(&in(cx) let mut parent_interface = ptr::null_mut::<JSObject>());
        super::event::GetConstructorObject(cx, global, parent_interface.handle_mut());
        create_interface(
            cx,
            global,
            InterfaceInit {
                name: "UIEvent",
                base: PrototypeBase::Object,
                parent_prototype: Some(parent_prototype.handle()),
                parent_interface: Some(parent_interface.handle()),
                prototype_id: PrototypeList::ID::UIEvent,
                constructor_id: None,
                has_interface_object: true,
                length: 0,
                constructor: None,
                factory_functions: &[],
                members: MEMBERS,
                static_members: &[],
                constants: &[],
            },
        );
        create_unforgeable_holder(cx, global, PrototypeList::ID::UIEvent, UNFORGEABLE_MEMBERS);
    }
}

// --- The glue of `TestUnforgeable` -----------------------------------------------------------------

mod test_unforgeable {
    use super::*;

    fn get_ordinary(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestUnforgeable>(this, args, context, |cx, this, rval| {
            let result: i32 = this.Ordinary();

            (result).to_jsval(cx, rval);
            true
        })
    }

    fn get_id(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestUnforgeable>(this, args, context, |cx, this, rval| {
            let result: i32 = this.Id();

            (result).to_jsval(cx, rval);
            true
        })
    }

    fn get_label(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestUnforgeable>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Label();

            (result).to_jsval(cx, rval);
            true
        })
    }

    fn set_label(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_setter::<TestUnforgeable>(this, args, context, |cx, this, args| {
            let arg0: DOMString = match FromJSValConvertible::from_jsval(
                cx,
                args.get(0),
                script_bindings::conversions::StringificationBehavior::Default,
            ) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => return false,
            };
            let result: () = this.SetLabel(arg0);

            true
        })
    }

    fn get_hidden(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestUnforgeable>(this, args, context, |cx, this, rval| {
            let result: bool = this.Hidden();

            (result).to_jsval(cx, rval);
            true
        })
    }

    fn describe(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_method::<TestUnforgeable>(this, args, context, 1, |cx, this, args, rval| {
            let argc = args.argc();
            let arg0: DOMString = if args.get(0).is_undefined() {
                DOMString::from_static("")
            } else {
                match FromJSValConvertible::from_jsval(
                    cx,
                    args.get(0),
                    script_bindings::conversions::StringificationBehavior::Default,
                ) {
                    Ok(ConversionResult::Success(value)) => value,
                    Ok(ConversionResult::Failure(error)) => {
                        throw_type_error(cx, error.as_ref());
                        return false;
                    },
                    _ => return false,
                }
            };
            let result: DOMString = this.Describe(arg0);

            (result).to_jsval(cx, rval);
            true
        })
    }

    /// What `BindingTables::<D>::CONDITIONS_0` is, and `condition_0`, as `BoaConditions` writes them.
    const CONDITIONS_0: &[Condition] = &[
        Condition::Pref("dom_testbinding_enabled"),
        Condition::Exposed(Globals::WINDOW),
    ];

    fn condition_0(cx: &mut JSContext, obj: HandleObject, global: HandleObject) -> bool {
        Guard::new(CONDITIONS_0, ())
            .expose_with(cx, obj, global, |_| true)
            .is_some()
    }

    const MEMBERS: &[Member] = &[Member {
        name: "ordinary",
        length: 0,
        function: Function::Accessor {
            getter: get_ordinary,
            setter: None,
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }];

    /// The attributes, then the operations, as `CGBoaMembers` writes them.
    pub(super) const UNFORGEABLE_MEMBERS: &[Member] = &[
        Member {
            name: "id",
            length: 0,
            function: Function::Accessor {
                getter: get_id,
                setter: None,
            },
            attributes: Attributes::UNFORGEABLE_ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "label",
            length: 0,
            function: Function::Accessor {
                getter: get_label,
                setter: Some(set_label),
            },
            attributes: Attributes::UNFORGEABLE_ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "hidden",
            length: 0,
            function: Function::Accessor {
                getter: get_hidden,
                setter: None,
            },
            attributes: Attributes::UNFORGEABLE_ATTRIBUTE,
            condition: Some(condition_0),
        },
        Member {
            name: "describe",
            length: 0,
            function: Function::Method(describe),
            attributes: Attributes::UNFORGEABLE_OPERATION,
            condition: None,
        },
    ];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestUnforgeable),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestUnforgeable",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::TestUnforgeable,
                constructor_id: None,
                has_interface_object: true,
                length: 0,
                constructor: None,
                factory_functions: &[],
                members: MEMBERS,
                static_members: &[],
                constants: &[],
            },
        );
        create_unforgeable_holder(
            cx,
            global,
            PrototypeList::ID::TestUnforgeable,
            UNFORGEABLE_MEMBERS,
        );
    }
}

// --- The page ------------------------------------------------------------------------------------

/// Defines the three interfaces in the page's world and makes the wrappers that the tests use, as properties of
/// the global: `event` and `other` (two `Event`s), `ui` (a `UIEvent`) and `thing` and `second` (two
/// `TestUnforgeable`s).
fn page_with_the_interfaces(page: &mut Page<'_>) {
    let global = page.global_handle();
    page.in_the_realm(|realm| {
        event::DefineDOMInterface(realm, global);
        ui_event::DefineDOMInterface(realm, global);
        test_unforgeable::DefineDOMInterface(realm, global);
    });
    let (roots, objects) = page.in_the_realm(|realm| {
        let event = made(Event::for_a_test());
        let other = made(Event::for_a_test());
        let ui = made(UIEvent::for_a_test());
        let thing = made(TestUnforgeable::for_a_test());
        let second = made(TestUnforgeable::for_a_test());
        let objects: Vec<(&str, *mut JSObject)> = vec![
            ("event", {
                let wrapper = wrap_object(&*event, realm);
                object_to_pointer(realm, &wrapper)
            }),
            ("other", {
                let wrapper = wrap_object(&*other, realm);
                object_to_pointer(realm, &wrapper)
            }),
            ("ui", {
                let wrapper = wrap_object(&*ui, realm);
                object_to_pointer(realm, &wrapper)
            }),
            ("thing", {
                let wrapper = wrap_object(&*thing, realm);
                object_to_pointer(realm, &wrapper)
            }),
            ("second", {
                let wrapper = wrap_object(&*second, realm);
                object_to_pointer(realm, &wrapper)
            }),
        ];
        ((event, other, ui, thing, second), objects)
    });
    for (name, object) in objects {
        page.define_object(name, object);
    }
    drop(roots);
}

/// A new struct of the test build, in the collector and as a root, with no wrapper.
fn made<T>(value: T) -> DomRoot<T>
where
    T: DomObject + PrototypeInitializer + HasPrototype,
{
    MaybeUnreflectedDom::from_box(Box::new(value)).into_root()
}

fn with_the_interfaces(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    // `TestUnforgeable` has a member that a preference hides, and the holder is made with the interface's
    // objects: a test that does not mean to see it holds the lock of the preference and has it off.
    let _lock = TESTBINDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let preference = Preference(|preferences, value| preferences.dom_testbinding_enabled = value);
    preference.set(false);
    with_the_interfaces_and_the_lock_held(test);
}

/// [`with_the_interfaces`] for a test that has taken the lock itself, to set the preference.
fn with_the_interfaces_and_the_lock_held(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        page_with_the_interfaces(page);
        test(page);
    });
}

// --- The tests -----------------------------------------------------------------------------------

#[test]
fn the_member_is_an_own_property_of_the_wrapper_that_is_not_configurable() {
    with_the_interfaces(|page| {
        // An accessor, enumerable and not configurable, with the getter that a member has (`get isTrusted`, of
        // length 0) and no setter for a read only attribute.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(event, 'isTrusted');
            return d !== undefined && d.enumerable === true && d.configurable === false &&
                typeof d.get === 'function' && d.get.name === 'get isTrusted' && d.get.length === 0 &&
                d.set === undefined && !('value' in d);",
        );
        // Own, and the only one: the other member of the interface stays on the prototype object.
        page.check(
            "return Object.getOwnPropertyNames(event).join() === 'isTrusted' &&
                Object.keys(event).join() === 'isTrusted' &&
                Object.hasOwn(Event.prototype, 'type') && !Object.hasOwn(Event.prototype, 'isTrusted') &&
                !('isTrusted' in Event.prototype);",
        );
        // It reads through the getter.
        page.check("return event.isTrusted === true && event.type === 'test';");
    });
}

#[test]
fn script_cannot_delete_replace_or_redefine_it() {
    with_the_interfaces(|page| {
        // `delete` is refused in strict code with a `TypeError`, and answers false in sloppy code.
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; delete event.isTrusted; })();"
        ));
        page.check(
            "return (delete event.isTrusted) === false && Object.hasOwn(event, 'isTrusted');",
        );
        // `defineProperty` throws for each change: another getter, a value, `configurable`, `enumerable`.
        for change in [
            "{ get() { return false; }, enumerable: true, configurable: false }",
            "{ value: false }",
            "{ configurable: true }",
            "{ enumerable: false }",
            "{ set(value) {} }",
        ] {
            assert!(
                page.throws(
                    "TypeError",
                    &format!("Object.defineProperty(event, 'isTrusted', {change});")
                ),
                "{change}"
            );
        }
        // The same getter with the same attributes is no change, as for any non-configurable property.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(event, 'isTrusted');
            Object.defineProperty(event, 'isTrusted', { get: d.get, enumerable: true, configurable: false });
            return event.isTrusted === true;",
        );
        // Assignment has no setter to call: ignored in sloppy code, a `TypeError` in strict code.
        page.check("event.isTrusted = false; return event.isTrusted === true;");
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; event.isTrusted = false; })();"
        ));
        // Nor can the prototype chain shadow it: a property on the prototype object does not matter, the own one
        // is found first.
        page.check(
            "Object.defineProperty(Event.prototype, 'isTrusted', { value: 'shadow', configurable: true });
            return event.isTrusted === true;",
        );
        // And what script puts on a wrapper stays on that wrapper alone.
        page.check(
            "event.expando = 1; return event.expando === 1 && other.expando === undefined &&
                Object.getOwnPropertyNames(event).join() === 'isTrusted,expando';",
        );
    });
}

#[test]
fn a_wrapper_of_a_descendant_has_it_too_with_a_getter_of_its_own() {
    with_the_interfaces(|page| {
        page.check(
            "const d = Object.getOwnPropertyDescriptor(ui, 'isTrusted');
            return d.enumerable && !d.configurable && d.get.name === 'get isTrusted' && d.set === undefined &&
                ui.isTrusted === true && Object.getOwnPropertyNames(ui).join() === 'isTrusted' &&
                ui.detail === 5 && !Object.hasOwn(UIEvent.prototype, 'isTrusted');",
        );
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; delete ui.isTrusted; })();"
        ));
        assert!(page.throws(
            "TypeError",
            "Object.defineProperty(ui, 'isTrusted', { value: 1 });"
        ));
        // The functions are the descendant's: they are not the ancestor's, and each unwraps `this` as its own
        // interface (a `UIEvent` is an `Event`, an `Event` is not a `UIEvent`).
        page.check(
            "const own = Object.getOwnPropertyDescriptor(ui, 'isTrusted').get;
            const parents = Object.getOwnPropertyDescriptor(event, 'isTrusted').get;
            return own !== parents && own.call(ui) === true && parents.call(ui) === true &&
                parents.call(event) === true;",
        );
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(ui, 'isTrusted').get.call(event);"
        ));
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(event, 'isTrusted').get.call({});"
        ));
    });
}

#[test]
fn the_wrappers_of_an_interface_share_the_functions_of_the_holder() {
    with_the_interfaces(|page| {
        // One getter object for all the wrappers of the interface in the realm, as the holder has it.
        page.check(
            "const a = Object.getOwnPropertyDescriptor(event, 'isTrusted').get;
            const b = Object.getOwnPropertyDescriptor(other, 'isTrusted').get;
            return a === b && typeof a === 'function';",
        );
        // The properties are the wrappers' own, though: a change that is allowed (a property added) does not
        // reach the other wrapper.
        page.check("event.extra = 1; return !Object.hasOwn(other, 'extra');");
        // A realm has one holder for an interface, and it is the world's.
        let holders = page.in_the_realm(|realm| {
            (
                world_unforgeable_holder(realm, PrototypeList::ID::Event as u16),
                world_unforgeable_holder(realm, PrototypeList::ID::UIEvent as u16),
                world_unforgeable_holder(realm, PrototypeList::ID::TestUnforgeable as u16),
                world_unforgeable_holder(realm, PrototypeList::ID::Node as u16),
            )
        });
        let (event, ui, thing, node) = holders;
        let (event, ui, thing) = (
            event.expect("Event has a holder"),
            ui.expect("UIEvent has a holder"),
            thing.expect("TestUnforgeable has a holder"),
        );
        assert!(!JsObject::equals(&event, &ui) && !JsObject::equals(&event, &thing));
        // An interface that has none has no holder.
        assert!(node.is_none());
    });
}

#[test]
fn a_class_that_extends_the_interface_has_the_members_of_the_interface() {
    with_the_interfaces(|page| {
        page.check(
            "class Sub extends Event {}
            const sub = new Sub();
            const d = Object.getOwnPropertyDescriptor(sub, 'isTrusted');
            return Object.getPrototypeOf(sub) === Sub.prototype && sub instanceof Event &&
                d.enumerable && !d.configurable && sub.isTrusted === true &&
                d.get === Object.getOwnPropertyDescriptor(event, 'isTrusted').get;",
        );
        assert!(page.throws(
            "TypeError",
            "class Sub extends Event {} const sub = new Sub(); \
             (function () { 'use strict'; delete sub.isTrusted; })();"
        ));
        // And `new Event()` does.
        page.check(
            "return !Object.getOwnPropertyDescriptor(new Event(), 'isTrusted').configurable;",
        );
    });
}

#[test]
fn an_attribute_that_is_not_read_only_has_its_setter_and_an_operation_is_not_writable() {
    with_the_interfaces(|page| {
        // The order is the table's: the attributes, then the operations; `hidden` waits for its preference and
        // `ordinary` is on the prototype object.
        page.check(
            "return Object.getOwnPropertyNames(thing).join() === 'id,label,describe' &&
                Object.hasOwn(TestUnforgeable.prototype, 'ordinary') &&
                !Object.hasOwn(thing, 'ordinary') && thing.ordinary === 3;",
        );
        page.check(
            "const d = Object.getOwnPropertyDescriptor(thing, 'label');
            if (!(d.enumerable && !d.configurable && d.get.name === 'get label' && d.set.name === 'set label' &&
                d.set.length === 1)) return false;
            thing.label = 'written';
            return thing.label === 'written' && thing.id === 7;",
        );
        // An operation: enumerable, not writable, not configurable; it works.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(thing, 'describe');
            return d.enumerable === true && d.writable === false && d.configurable === false &&
                d.value.name === 'describe' && d.value.length === 0 && thing.describe('very ') === 'very unforgeable' &&
                thing.describe() === 'unforgeable';",
        );
        page.check("thing.describe = 5; return typeof thing.describe === 'function';");
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; thing.describe = 5; })();"
        ));
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; delete thing.describe; })();"
        ));
        assert!(page.throws(
            "TypeError",
            "Object.defineProperty(thing, 'describe', { value: () => 1 });"
        ));
        // The method is the interface's, and checks its `this`.
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(thing, 'describe').value.call({});"
        ));
        // Both wrappers of the interface have the same function objects.
        page.check(
            "return Object.getOwnPropertyDescriptor(thing, 'describe').value ===
                Object.getOwnPropertyDescriptor(second, 'describe').value;",
        );
    });
}

#[test]
fn a_member_that_a_preference_hides_is_in_the_holders_of_the_realms_made_while_it_is_on() {
    let _lock = TESTBINDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let preference = Preference(|preferences, value| preferences.dom_testbinding_enabled = value);
    preference.set(false);
    with_the_interfaces_and_the_lock_held(move |page| {
        // Off: the holder of the page's realm, which was made while it was off, has no `hidden`, and no wrapper
        // has it.
        page.check("return !Object.hasOwn(thing, 'hidden');");
        // On: a realm made afterwards has it in its holder, as a property of every wrapper, not configurable.
        preference.set(true);
        page.in_another_world(1, u32::from(Globals::WINDOW.bits()), |world| {
            let global = world.global_handle();
            world.in_the_realm(|realm| test_unforgeable::DefineDOMInterface(realm, global));
            let (root, wrapper) = world.in_the_realm(|realm| {
                let root = made(TestUnforgeable::for_a_test());
                let wrapper = wrap_object(&*root, realm);
                let pointer = object_to_pointer(realm, &wrapper);
                (root, pointer)
            });
            world.define_object("thing", wrapper);
            world.check(
                "const d = Object.getOwnPropertyDescriptor(thing, 'hidden');
                return Object.getOwnPropertyNames(thing).join() === 'id,label,hidden,describe' &&
                    d.enumerable && !d.configurable && thing.hidden === true;",
            );
            assert!(world.throws(
                "TypeError",
                "Object.defineProperty(thing, 'hidden', { value: 1 });"
            ));
            drop(root);
        });
        preference.set(false);
        // The page's own wrappers are as they were.
        page.check("return !Object.hasOwn(thing, 'hidden');");
    });
}

#[test]
fn each_world_has_a_holder_of_its_own() {
    with_the_interfaces(|page| {
        let first = page
            .in_the_realm(|realm| world_unforgeable_holder(realm, PrototypeList::ID::Event as u16))
            .expect("the page's world has a holder for Event");
        page.in_another_world(1, u32::from(Globals::WINDOW.bits()), |world| {
            // Before anything is defined in it, the second world has no holder.
            assert!(
                world
                    .in_the_realm(|realm| {
                        world_unforgeable_holder(realm, PrototypeList::ID::Event as u16)
                    })
                    .is_none()
            );
            let global = world.global_handle();
            world.in_the_realm(|realm| event::DefineDOMInterface(realm, global));
            let second = world
                .in_the_realm(|realm| {
                    world_unforgeable_holder(realm, PrototypeList::ID::Event as u16)
                })
                .expect("the second world has a holder for Event");
            // Its own object, with its own functions.
            assert!(!JsObject::equals(&first, &second));
            let (root, wrapper) = world.in_the_realm(|realm| {
                let root = made(Event::for_a_test());
                let wrapper = wrap_object(&*root, realm);
                let pointer = object_to_pointer(realm, &wrapper);
                (root, pointer)
            });
            world.define_object("event", wrapper);
            world.check(
                "const d = Object.getOwnPropertyDescriptor(event, 'isTrusted');
                return d.enumerable && !d.configurable && event.isTrusted === true;",
            );
            drop(root);
        });
    });
}

#[test]
fn the_properties_and_the_holder_survive_a_collection() {
    with_the_interfaces(|page| {
        collect();
        page.check(
            "return event.isTrusted === true && ui.isTrusted === true && thing.id === 7 &&
                Object.getOwnPropertyDescriptor(event, 'isTrusted').get ===
                Object.getOwnPropertyDescriptor(other, 'isTrusted').get;",
        );
        // A wrapper made after the collection has them as well: the holder is still the world's.
        let (root, wrapper) = page.in_the_realm(|realm| {
            let root = made(Event::for_a_test());
            let wrapper = wrap_object(&*root, realm);
            let pointer = object_to_pointer(realm, &wrapper);
            (root, pointer)
        });
        page.define_object("late", wrapper);
        collect();
        page.check(
            "return Object.getOwnPropertyNames(late).join() === 'isTrusted' && late.isTrusted === true &&
                Object.getOwnPropertyDescriptor(late, 'isTrusted').get ===
                Object.getOwnPropertyDescriptor(event, 'isTrusted').get;",
        );
        drop(root);
    });
}
