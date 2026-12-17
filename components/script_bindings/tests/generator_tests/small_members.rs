// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The small members on Boa (issue 13 of `docs/design/boa-swap/milestone-3.md`, step a): `[PutForwards]`,
//! `[Replaceable]`, `[LegacyLenientSetter]`, `[LegacyLenientThis]`, stringifiers, the default `toJSON`,
//! `[Unscopable]`, `[LegacyWindowAlias]`, `[LegacyNoInterfaceObject]`, and static attributes and operations.
//!
//! The interfaces are the ones of the generator's small set that have them (`codegen/tests/webidls/`):
//! `TestAttributeExtras` (with `TestForward`, the object that its `target` forwards to), `TestMemberExtras`,
//! `TestJson` and `TestJsonChild`, `TestLegacyAlias`, `TestNoInterfaceObject` and `URL`. As in
//! `unforgeable.rs` and `interface_objects.rs`, the generated glue is written by hand **in the text that the
//! generator writes**, which the goldens under `codegen/tests/golden/boa/` record and the build of the 589 files
//! compiles, less the `<D>` and less what the glue asks of the embedder that this build has no use for: the
//! global of a static member (`D::GlobalScope::from_current_realm`) is a `Window` that the test keeps, and the
//! check of the exposure of an attribute that `toJSON` collects (`json_attribute_exposed::<D, _>`) is the same
//! function with the answer for a secure context given. What the tests run is the library's own: the setters
//! of `js::dom::interface` (`forward_put`, `replace_property`), `json_object`, `define_unscopables` and
//! `define_legacy_window_aliases`, and the entry points `generic_*` of `script_bindings::utils`.
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(
    non_snake_case,
    unused_variables,
    clippy::let_unit_value,
    clippy::needless_return
)]

use std::cell::RefCell;
use std::ptr;

use js::context::JSContext;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::dom::interface::{Attributes, Context, Function, JsResult, JsValue, Member, PrototypeBase};
use js::dom::{DomObject, HasPrototype, PrototypeInitializer, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::JSObject;
use js::jsval::{ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::{HandleObject, MutableHandleValue};
use script_bindings::codegen::Globals::Globals;
use script_bindings::codegen::PrototypeList;
use script_bindings::conversions::StringificationBehavior;
use script_bindings::domstring::DOMString;
use script_bindings::guard::Condition;
use script_bindings::inheritance::Castable;
use script_bindings::interface::{
    InterfaceInit, ProtoOrIfaceIndex, create_interface, define_dom_interface,
    define_legacy_window_aliases, define_unscopables, get_per_interface_object_handle,
    is_exposed_in,
};
use script_bindings::root::{DomRoot, MaybeUnreflectedDom};
use script_bindings::str::USVString;
use script_bindings::utils::{
    generic_getter, generic_lenient_getter, generic_lenient_setter, generic_method, generic_setter,
    generic_static_getter, generic_static_method, generic_static_setter,
    json_attribute_exposed_with,
};

use crate::dom::types::{
    TestAttributeExtras, TestForward, TestJson, TestJsonChild, TestLegacyAlias, TestMemberExtras,
    TestNoInterfaceObject, URL, Window,
};
use crate::harness::Page;
use crate::with_page;

// --- What the glue calls on the embedder, as a test double -----------------------------------------

thread_local! {
    /// What `TestForward::SetValue` was given last, and what `Value` answers.
    static FORWARDED: RefCell<String> = const { RefCell::new(String::new()) };
    /// The `value` of the `TestMemberExtras` (its stringification), and whether `Clear` was called.
    static VALUE: RefCell<String> = const { RefCell::new(String::new()) };
    static CLEARED: RefCell<bool> = const { RefCell::new(false) };
    /// What the setter of `lax` was given last.
    static LAX: RefCell<String> = const { RefCell::new(String::new()) };
    /// Whether `TestAttributeExtras::GetMaybe` answers the target (true) or null (false).
    static MAYBE: RefCell<bool> = const { RefCell::new(false) };
    /// The `URL.lastError` of the page.
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
    /// The object that `TestAttributeExtras::Target` answers with: a root with a wrapper, put away at the end
    /// of the test.
    static TARGET: RefCell<Option<DomRoot<TestForward>>> = const { RefCell::new(None) };
    /// The `Window` that a static member is given: the generated glue finds it from the current realm.
    static WINDOW: RefCell<Option<DomRoot<Window>>> = const { RefCell::new(None) };
}

impl TestForward {
    fn Value(&self) -> DOMString {
        FORWARDED.with(|value| DOMString::from(value.borrow().clone()))
    }

    fn SetValue(&self, value: DOMString) {
        FORWARDED.with(|forwarded| *forwarded.borrow_mut() = value.to_string());
    }
}

impl TestAttributeExtras {
    fn Target(&self) -> DomRoot<TestForward> {
        TARGET.with(|target| target.borrow().clone().expect("a target"))
    }

    fn Length(&self) -> i32 {
        3
    }

    fn GetMaybe(&self) -> Option<DomRoot<TestForward>> {
        MAYBE
            .with(|maybe| *maybe.borrow())
            .then(|| TARGET.with(|target| target.borrow().clone().expect("a target")))
    }

    fn Lenient(&self) -> DOMString {
        DOMString::from("kept")
    }

    fn Lax(&self) -> DOMString {
        LAX.with(|lax| DOMString::from(lax.borrow().clone()))
    }

    fn SetLax(&self, value: DOMString) {
        LAX.with(|lax| *lax.borrow_mut() = value.to_string());
    }
}

impl TestMemberExtras {
    fn Value(&self) -> DOMString {
        VALUE.with(|value| DOMString::from(value.borrow().clone()))
    }

    fn SetValue(&self, value: DOMString) {
        VALUE.with(|slot| *slot.borrow_mut() = value.to_string());
    }

    fn Size(&self) -> i32 {
        5
    }

    fn Clear(&self) {
        CLEARED.with(|cleared| *cleared.borrow_mut() = true);
    }
}

impl TestJson {
    fn Kind(&self) -> DOMString {
        DOMString::from("json")
    }

    fn Id(&self) -> i32 {
        11
    }
}

impl TestJsonChild {
    fn Flag(&self) -> bool {
        true
    }
}

impl TestLegacyAlias {
    fn Name(&self) -> DOMString {
        DOMString::from("alias")
    }
}

impl TestNoInterfaceObject {
    fn Name(&self) -> DOMString {
        DOMString::from("hidden")
    }
}

impl URL {
    fn CanParse(_global: &Window, url: USVString) -> bool {
        url.0.starts_with("http")
    }

    fn Scheme(_global: &Window) -> DOMString {
        DOMString::from("https")
    }

    fn LastError(_global: &Window) -> DOMString {
        LAST_ERROR.with(|error| DOMString::from(error.borrow().clone()))
    }

    fn SetLastError(_global: &Window, value: DOMString) {
        LAST_ERROR.with(|error| *error.borrow_mut() = value.to_string());
    }
}

/// What a `FromJSValConvertible::from_jsval` of a `DOMString` argument is in the generated glue: the match of
/// each argument conversion, which the tests below write once.
macro_rules! domstring_argument {
    ($cx:ident, $args:ident) => {
        match FromJSValConvertible::from_jsval($cx, $args.get(0), StringificationBehavior::Default)
        {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error($cx, error.as_ref());
                return false;
            },
            _ => {
                return false;
            },
        }
    };
}

/// A new struct of the test build, in the collector and as a root, with no wrapper.
fn made<T>(value: T) -> DomRoot<T>
where
    T: DomObject + PrototypeInitializer + HasPrototype,
{
    MaybeUnreflectedDom::from_box(Box::new(value)).into_root()
}

// --- The glue of `TestForward`, the object that `TestAttributeExtras.target` forwards to ----------------

mod test_forward {
    use super::*;

    fn get_value(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestForward>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Value();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_value(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_setter::<TestForward>(this, args, context, |cx, this, args| {
            let arg0: DOMString = domstring_argument!(cx, args);
            let result: () = this.SetValue(arg0);

            true
        })
    }

    const MEMBERS: &[Member] = &[Member {
        name: "value",
        length: 0,
        function: Function::Accessor {
            getter: get_value,
            setter: Some(set_value),
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestForward),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestForward",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::TestForward,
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
    }
}

// --- The glue of `TestAttributeExtras` (`child`, which forwards to a `Node`, is in the golden only) -------

mod test_attribute_extras {
    use super::*;

    fn get_target(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestAttributeExtras>(this, args, context, |cx, this, rval| {
            let result: DomRoot<TestForward> = this.Target();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_target(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_setter::<TestAttributeExtras>(this, args, context, |cx, this, args| {
            js::dom::interface::forward_put(cx, this, "target", "value", args.get(0))
        })
    }

    fn get_maybe(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestAttributeExtras>(this, args, context, |cx, this, rval| {
            let result: Option<DomRoot<TestForward>> = this.GetMaybe();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_maybe(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_setter::<TestAttributeExtras>(this, args, context, |cx, this, args| {
            js::dom::interface::forward_put(cx, this, "maybe", "value", args.get(0))
        })
    }

    fn get_length(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestAttributeExtras>(this, args, context, |cx, this, rval| {
            let result: i32 = this.Length();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_length(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_setter::<TestAttributeExtras>(this, args, context, |cx, this, args| {
            js::dom::interface::replace_property(cx, this, "length", args.get(0))
        })
    }

    fn get_lenient(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestAttributeExtras>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Lenient();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_lenient(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_setter::<TestAttributeExtras>(this, args, context, |cx, this, args| true)
    }

    fn get_lax(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_lenient_getter::<TestAttributeExtras>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Lax();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_lax(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_lenient_setter::<TestAttributeExtras>(this, args, context, |cx, this, args| {
            let arg0: DOMString = domstring_argument!(cx, args);
            let result: () = this.SetLax(arg0);

            true
        })
    }

    const MEMBERS: &[Member] = &[
        Member {
            name: "target",
            length: 0,
            function: Function::Accessor {
                getter: get_target,
                setter: Some(set_target),
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "maybe",
            length: 0,
            function: Function::Accessor {
                getter: get_maybe,
                setter: Some(set_maybe),
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "length",
            length: 0,
            function: Function::Accessor {
                getter: get_length,
                setter: Some(set_length),
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "lenient",
            length: 0,
            function: Function::Accessor {
                getter: get_lenient,
                setter: Some(set_lenient),
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "lax",
            length: 0,
            function: Function::Accessor {
                getter: get_lax,
                setter: Some(set_lax),
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
    ];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestAttributeExtras),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestAttributeExtras",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::TestAttributeExtras,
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
    }
}

// --- The glue of `TestMemberExtras`: a stringifier, the default `toJSON`, an unscopable operation -----------

mod test_member_extras {
    use super::*;

    fn __stringifier(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_method::<TestMemberExtras>(this, args, context, 0, |cx, this, args, rval| {
            let argc = args.argc();
            let result: DOMString = this.Value();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn toJSON(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_method::<TestMemberExtras>(this, args, context, 0, |cx, this, args, mut rval| {
            rooted!(&in(cx) let result = js::dom::interface::json_object(cx));
            if !CollectJSONAttributes(cx, this, result.handle()) {
                return false;
            }
            rval.set(ObjectValue(*result));
            true
        })
    }

    fn clear(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_method::<TestMemberExtras>(this, args, context, 0, |cx, this, args, rval| {
            let argc = args.argc();
            let result: () = this.Clear();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn get_value(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestMemberExtras>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Value();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_value(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_setter::<TestMemberExtras>(this, args, context, |cx, this, args| {
            let arg0: DOMString = domstring_argument!(cx, args);
            let result: () = this.SetValue(arg0);

            true
        })
    }

    fn get_size(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestMemberExtras>(this, args, context, |cx, this, rval| {
            let result: i32 = this.Size();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    /// The attributes of the interface that `toJSON` collects, in the order of its members.
    pub fn CollectJSONAttributes(
        cx: &mut JSContext,
        this: &TestMemberExtras,
        result: HandleObject,
    ) -> bool {
        if json_attribute_exposed_with(cx, this, &[Condition::Exposed(Globals::WINDOW)], |_| true) {
            rooted!(&in(cx) let mut temp = UndefinedValue());
            let ok = (|cx: &mut JSContext, rval: MutableHandleValue| -> bool {
                let result: DOMString = this.Value();

                (result).to_jsval(cx, rval);
                return true;
            })(cx, temp.handle_mut());
            if !ok {
                return false;
            }
            if !js::dom::interface::define_json_attribute(cx, result, "value", temp.handle()) {
                return false;
            }
        }
        if json_attribute_exposed_with(cx, this, &[Condition::Exposed(Globals::WINDOW)], |_| true) {
            rooted!(&in(cx) let mut temp = UndefinedValue());
            let ok = (|cx: &mut JSContext, rval: MutableHandleValue| -> bool {
                let result: i32 = this.Size();

                (result).to_jsval(cx, rval);
                return true;
            })(cx, temp.handle_mut());
            if !ok {
                return false;
            }
            if !js::dom::interface::define_json_attribute(cx, result, "size", temp.handle()) {
                return false;
            }
        }
        true
    }

    /// The operations, the stringifier last (`MethodDefiner` appends `toString`), then the attributes.
    const MEMBERS: &[Member] = &[
        Member {
            name: "toJSON",
            length: 0,
            function: Function::Method(toJSON),
            attributes: Attributes::OPERATION,
            condition: None,
        },
        Member {
            name: "clear",
            length: 0,
            function: Function::Method(clear),
            attributes: Attributes::OPERATION,
            condition: None,
        },
        Member {
            name: "toString",
            length: 0,
            function: Function::Method(__stringifier),
            attributes: Attributes::OPERATION,
            condition: None,
        },
        Member {
            name: "value",
            length: 0,
            function: Function::Accessor {
                getter: get_value,
                setter: Some(set_value),
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "size",
            length: 0,
            function: Function::Accessor {
                getter: get_size,
                setter: None,
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
    ];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestMemberExtras),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestMemberExtras",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::TestMemberExtras,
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
        define_unscopables(cx, &objects, &["size", "clear"]);
    }
}

// --- The glue of `TestJson` and of `TestJsonChild`, which has the default `toJSON` below its parent's ---------

mod test_json {
    use super::*;

    fn toJSON(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_method::<TestJson>(this, args, context, 0, |cx, this, args, mut rval| {
            rooted!(&in(cx) let result = js::dom::interface::json_object(cx));
            if !CollectJSONAttributes(cx, this, result.handle()) {
                return false;
            }
            rval.set(ObjectValue(*result));
            true
        })
    }

    fn get_kind(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestJson>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Kind();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn get_id(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestJson>(this, args, context, |cx, this, rval| {
            let result: i32 = this.Id();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    pub fn CollectJSONAttributes(
        cx: &mut JSContext,
        this: &TestJson,
        result: HandleObject,
    ) -> bool {
        if json_attribute_exposed_with(cx, this, &[Condition::Exposed(Globals::WINDOW)], |_| true) {
            rooted!(&in(cx) let mut temp = UndefinedValue());
            let ok = (|cx: &mut JSContext, rval: MutableHandleValue| -> bool {
                let result: DOMString = this.Kind();

                (result).to_jsval(cx, rval);
                return true;
            })(cx, temp.handle_mut());
            if !ok {
                return false;
            }
            if !js::dom::interface::define_json_attribute(cx, result, "kind", temp.handle()) {
                return false;
            }
        }
        if json_attribute_exposed_with(cx, this, &[Condition::Exposed(Globals::WINDOW)], |_| true) {
            rooted!(&in(cx) let mut temp = UndefinedValue());
            let ok = (|cx: &mut JSContext, rval: MutableHandleValue| -> bool {
                let result: i32 = this.Id();

                (result).to_jsval(cx, rval);
                return true;
            })(cx, temp.handle_mut());
            if !ok {
                return false;
            }
            if !js::dom::interface::define_json_attribute(cx, result, "id", temp.handle()) {
                return false;
            }
        }
        true
    }

    const MEMBERS: &[Member] = &[
        Member {
            name: "toJSON",
            length: 0,
            function: Function::Method(toJSON),
            attributes: Attributes::OPERATION,
            condition: None,
        },
        Member {
            name: "kind",
            length: 0,
            function: Function::Accessor {
                getter: get_kind,
                setter: None,
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "id",
            length: 0,
            function: Function::Accessor {
                getter: get_id,
                setter: None,
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
    ];

    pub fn GetProtoObject(
        cx: &mut JSContext,
        global: HandleObject,
        rval: js::rust::MutableHandleObject,
    ) {
        get_per_interface_object_handle(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestJson),
            CreateInterfaceObjects,
            rval,
        )
    }

    pub fn GetConstructorObject(
        cx: &mut JSContext,
        global: HandleObject,
        rval: js::rust::MutableHandleObject,
    ) {
        get_per_interface_object_handle(
            cx,
            global,
            ProtoOrIfaceIndex::Constructor(PrototypeList::Constructor::TestJson),
            CreateInterfaceObjects,
            rval,
        )
    }

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestJson),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestJson",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::TestJson,
                constructor_id: Some(PrototypeList::Constructor::TestJson),
                has_interface_object: true,
                length: 0,
                constructor: None,
                factory_functions: &[],
                members: MEMBERS,
                static_members: &[],
                constants: &[],
            },
        );
    }
}

mod test_json_child {
    use super::*;

    fn toJSON(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_method::<TestJsonChild>(this, args, context, 0, |cx, this, args, mut rval| {
            rooted!(&in(cx) let result = js::dom::interface::json_object(cx));
            // The ancestor's attributes first, then the interface's own: `CGCollectJSONAttributesMethod`.
            if !super::test_json::CollectJSONAttributes(
                cx,
                this.upcast::<TestJson>(),
                result.handle(),
            ) {
                return false;
            }
            if !CollectJSONAttributes(cx, this, result.handle()) {
                return false;
            }
            rval.set(ObjectValue(*result));
            true
        })
    }

    fn get_flag(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestJsonChild>(this, args, context, |cx, this, rval| {
            let result: bool = this.Flag();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    pub fn CollectJSONAttributes(
        cx: &mut JSContext,
        this: &TestJsonChild,
        result: HandleObject,
    ) -> bool {
        if json_attribute_exposed_with(cx, this, &[Condition::Exposed(Globals::WINDOW)], |_| true) {
            rooted!(&in(cx) let mut temp = UndefinedValue());
            let ok = (|cx: &mut JSContext, rval: MutableHandleValue| -> bool {
                let result: bool = this.Flag();

                (result).to_jsval(cx, rval);
                return true;
            })(cx, temp.handle_mut());
            if !ok {
                return false;
            }
            if !js::dom::interface::define_json_attribute(cx, result, "flag", temp.handle()) {
                return false;
            }
        }
        true
    }

    const MEMBERS: &[Member] = &[
        Member {
            name: "toJSON",
            length: 0,
            function: Function::Method(toJSON),
            attributes: Attributes::OPERATION,
            condition: None,
        },
        Member {
            name: "flag",
            length: 0,
            function: Function::Accessor {
                getter: get_flag,
                setter: None,
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
    ];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestJsonChild),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        rooted!(&in(cx) let mut parent_prototype = ptr::null_mut::<JSObject>());
        super::test_json::GetProtoObject(cx, global, parent_prototype.handle_mut());
        rooted!(&in(cx) let mut parent_interface = ptr::null_mut::<JSObject>());
        super::test_json::GetConstructorObject(cx, global, parent_interface.handle_mut());
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestJsonChild",
                base: PrototypeBase::Object,
                parent_prototype: Some(parent_prototype.handle()),
                parent_interface: Some(parent_interface.handle()),
                prototype_id: PrototypeList::ID::TestJsonChild,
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
    }
}

// --- The glue of `TestLegacyAlias`: `[LegacyWindowAlias=TestAlias]` ---------------------------------------

mod test_legacy_alias {
    use super::*;

    fn get_name(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestLegacyAlias>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Name();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    const MEMBERS: &[Member] = &[Member {
        name: "name",
        length: 0,
        function: Function::Accessor {
            getter: get_name,
            setter: None,
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::TestLegacyAlias),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestLegacyAlias",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::TestLegacyAlias,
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
        if is_exposed_in(cx, global, Globals::WINDOW) {
            define_legacy_window_aliases(cx, global, &objects, &["TestAlias"]);
        }
    }
}

// --- The glue of `TestNoInterfaceObject`: `[LegacyNoInterfaceObject]` -----------------------------------

mod test_no_interface_object {
    use super::*;

    fn get_name(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_getter::<TestNoInterfaceObject>(this, args, context, |cx, this, rval| {
            let result: DOMString = this.Name();

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    const MEMBERS: &[Member] = &[Member {
        name: "name",
        length: 0,
        function: Function::Accessor {
            getter: get_name,
            setter: None,
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }];

    /// The interface has no `DefineDOMInterface`: nothing is put on the global, and the objects are made by
    /// `CreateInterfaceObjects`, which the first wrapper of an object that has the interface needs.
    pub fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "TestNoInterfaceObject",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::TestNoInterfaceObject,
                constructor_id: None,
                has_interface_object: false,
                length: 0,
                constructor: None,
                factory_functions: &[],
                members: MEMBERS,
                static_members: &[],
                constants: &[],
            },
        );
    }
}

// --- The glue of `URL`: static operations and attributes ------------------------------------------------

mod url {
    use super::*;

    /// `D::GlobalScope::from_current_realm(..)`, downcast to the `Window` that the interface is exposed on.
    fn the_window() -> DomRoot<Window> {
        WINDOW.with(|window| window.borrow().clone().expect("a window"))
    }

    fn canParse(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_static_method(this, args, context, 1, |cx, args, rval| {
            let root = the_window();
            let global: &Window = &root;
            let argc = args.argc();
            if argc < 1 {
                throw_type_error(cx, c"Not enough arguments to \"URL.canParse\".");
                return false;
            }
            let arg0: USVString = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            };
            let result: bool = <URL>::CanParse(global, arg0);

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn get_scheme(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_static_getter(this, args, context, |cx, rval| {
            let root = the_window();
            let global: &Window = &root;
            let result: DOMString = <URL>::Scheme(global);

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn get_lastError(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_static_getter(this, args, context, |cx, rval| {
            let root = the_window();
            let global: &Window = &root;
            let result: DOMString = <URL>::LastError(global);

            (result).to_jsval(cx, rval);
            return true;
        })
    }

    fn set_lastError(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_static_setter(this, args, context, |cx, args| {
            let root = the_window();
            let global: &Window = &root;
            if args.argc() == 0 {
                throw_type_error(cx, c"Not enough arguments to lastError setter.");
                return false;
            }
            let argc = args.argc();
            let arg0: DOMString = domstring_argument!(cx, args);
            let result: () = <URL>::SetLastError(global, arg0);

            true
        })
    }

    /// The operations, then the attributes, as `static_members` writes them.
    const STATIC_MEMBERS: &[Member] = &[
        Member {
            name: "canParse",
            length: 1,
            function: Function::Method(canParse),
            attributes: Attributes::OPERATION,
            condition: None,
        },
        Member {
            name: "scheme",
            length: 0,
            function: Function::Accessor {
                getter: get_scheme,
                setter: None,
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
        Member {
            name: "lastError",
            length: 0,
            function: Function::Accessor {
                getter: get_lastError,
                setter: Some(set_lastError),
            },
            attributes: Attributes::ATTRIBUTE,
            condition: None,
        },
    ];

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::URL),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    /// The constructor and `href` of the interface are left out: nothing here makes a `URL`.
    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        let objects = create_interface(
            cx,
            global,
            InterfaceInit {
                name: "URL",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::URL,
                constructor_id: None,
                has_interface_object: true,
                length: 1,
                constructor: None,
                factory_functions: &[],
                members: &[],
                static_members: STATIC_MEMBERS,
                constants: &[],
            },
        );
    }
}

// --- The page ------------------------------------------------------------------------------------

/// Defines the interfaces in the page's world and makes the objects that the tests use, as properties of the
/// global: `target` (a `TestForward`), `extras` and `other` (two `TestAttributeExtras`), `members` (a
/// `TestMemberExtras`), `json` (a `TestJson`), `child` (a `TestJsonChild`) and `alias` (a `TestLegacyAlias`).
fn page_with_the_interfaces(page: &mut Page<'_>) {
    let global = page.global_handle();
    page.in_the_realm(|realm| {
        test_forward::DefineDOMInterface(realm, global);
        test_attribute_extras::DefineDOMInterface(realm, global);
        test_member_extras::DefineDOMInterface(realm, global);
        test_json_child::DefineDOMInterface(realm, global);
        test_json::DefineDOMInterface(realm, global);
        test_legacy_alias::DefineDOMInterface(realm, global);
        url::DefineDOMInterface(realm, global);
    });
    let (roots, objects) = page.in_the_realm(|realm| {
        let target = made(TestForward::for_a_test());
        let extras = made(TestAttributeExtras::for_a_test());
        let other = made(TestAttributeExtras::for_a_test());
        let members = made(TestMemberExtras::for_a_test());
        let json = made(TestJson::for_a_test());
        let child = made(TestJsonChild::for_a_test());
        let alias = made(TestLegacyAlias::for_a_test());
        let window = made(Window::for_a_test());
        let mut wrappers: Vec<(&str, *mut JSObject)> = Vec::new();
        macro_rules! wrapper {
            ($name:expr, $object:expr) => {{
                let wrapper = wrap_object(&*$object, realm);
                wrappers.push(($name, object_to_pointer(realm, &wrapper)));
            }};
        }
        wrapper!("target", target);
        wrapper!("extras", extras);
        wrapper!("other", other);
        wrapper!("members", members);
        wrapper!("json", json);
        wrapper!("child", child);
        wrapper!("alias", alias);
        TARGET.with(|slot| *slot.borrow_mut() = Some(target.clone()));
        WINDOW.with(|slot| *slot.borrow_mut() = Some(window.clone()));
        (
            (target, extras, other, members, json, child, alias, window),
            wrappers,
        )
    });
    for (name, object) in objects {
        page.define_object(name, object);
    }
    drop(roots);
}

fn with_the_interfaces(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        FORWARDED.with(|value| value.borrow_mut().clear());
        VALUE.with(|value| *value.borrow_mut() = String::from("stringified"));
        CLEARED.with(|cleared| *cleared.borrow_mut() = false);
        LAX.with(|value| *value.borrow_mut() = String::from("lax"));
        MAYBE.with(|value| *value.borrow_mut() = false);
        LAST_ERROR.with(|value| value.borrow_mut().clear());
        page_with_the_interfaces(page);
        test(page);
        // The roots that the doubles keep go before the thread ends, which checks that no DOM object is alive.
        TARGET.with(|slot| *slot.borrow_mut() = None);
        WINDOW.with(|slot| *slot.borrow_mut() = None);
    });
}

// --- The tests -----------------------------------------------------------------------------------

#[test]
fn a_forwarding_setter_writes_through_to_the_attribute_of_the_object_it_names() {
    with_the_interfaces(|page| {
        // The setter is on the prototype object, where the accessor is: a read only attribute has one because it
        // forwards.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'target');
            return typeof d.get === 'function' && typeof d.set === 'function' && d.set.name === 'set target' &&
                d.enumerable === true && d.configurable === true;",
        );
        // `extras.target = 'written'` is `extras.target.value = 'written'`.
        page.check(
            "extras.target = 'written';
            return extras.target.value === 'written' && target.value === 'written' &&
                extras.target === target;",
        );
        // The write is the object's own, with its conversion: a number is a string there.
        page.check("extras.target = 12; return target.value === '12';");
        // And what the object does when it is given a value that cannot be converted (a symbol) is what the
        // assignment does.
        assert!(page.throws("TypeError", "extras.target = Symbol('s');"));
        // Strict code gets the same.
        page.check(
            "(function () { 'use strict'; extras.target = 'strict'; })();
            return target.value === 'strict';",
        );
        // The wrapper itself gains no property for it: the object is the one that is written.
        page.check("return !Object.hasOwn(extras, 'target');");
    });
}

#[test]
fn a_forwarding_setter_throws_a_type_error_if_the_attribute_does_not_hold_an_object() {
    with_the_interfaces(|page| {
        // `maybe` is nullable and holds null: there is no object to forward to, so the assignment is a
        // `TypeError` (WebIDL: "if Q is not an Object, then throw a TypeError") and writes nothing.
        page.check("return extras.maybe === null;");
        page.check(
            "try { extras.maybe = 'lost'; return false; }
            catch (e) { return e instanceof TypeError && e.message === 'Value.maybe is not an object.'; }",
        );
        page.check(
            "try { (function () { 'use strict'; extras.maybe = 'lost'; })(); return false; }
            catch (e) { return e instanceof TypeError; }",
        );
        assert_eq!(FORWARDED.with(|value| value.borrow().clone()), "");
        page.check("return target.value === '' && extras.maybe === null;");
        // The same attribute holding the object forwards, so it is the null that was refused.
        MAYBE.with(|maybe| *maybe.borrow_mut() = true);
        page.check(
            "extras.maybe = 'now'; return extras.maybe === target && target.value === 'now';",
        );
        assert_eq!(FORWARDED.with(|value| value.borrow().clone()), "now");
    });
}

#[test]
fn a_replaceable_attribute_is_replaced_by_script_on_the_wrapper_alone() {
    with_the_interfaces(|page| {
        // It reads through the getter of the prototype object until it is replaced.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'length');
            return typeof d.get === 'function' && typeof d.set === 'function' && extras.length === 3 &&
                !Object.hasOwn(extras, 'length');",
        );
        // Assigning defines a data property of the wrapper with the value: writable, enumerable, configurable.
        page.check(
            "extras.length = 'nine';
            const d = Object.getOwnPropertyDescriptor(extras, 'length');
            return d.value === 'nine' && d.writable === true && d.enumerable === true &&
                d.configurable === true && extras.length === 'nine';",
        );
        // A second assignment is an ordinary one, and the other wrapper is as it was.
        page.check("extras.length = 10; return extras.length === 10 && other.length === 3;");
        // Deleting what script put there brings the attribute of the prototype back.
        page.check("return delete extras.length && extras.length === 3 && !Object.hasOwn(extras, 'length');");
        // In strict code too.
        page.check(
            "(function () { 'use strict'; other.length = 'strict'; })();
            return other.length === 'strict' && Object.hasOwn(other, 'length');",
        );
    });
}

#[test]
fn a_lenient_setter_does_nothing_and_does_not_throw() {
    with_the_interfaces(|page| {
        // The attribute is read only, and still has a setter, which ignores the value even in strict code.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'lenient');
            return typeof d.get === 'function' && typeof d.set === 'function';",
        );
        page.check(
            "(function () { 'use strict'; extras.lenient = 'ignored'; })();
            extras.lenient = 'ignored';
            return extras.lenient === 'kept' && !Object.hasOwn(extras, 'lenient');",
        );
        // A read only attribute that is not lenient has no setter to ignore anything, and its getter throws for
        // another `this`.
        assert!(page.throws(
            "TypeError",
            "'use strict'; Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'lenient').get.call({});"
        ));
    });
}

#[test]
fn a_lenient_this_gives_undefined_for_what_is_not_the_interface() {
    with_the_interfaces(|page| {
        // The getter and the setter of `lax` take any object for `this`, and `null` and `undefined` (which
        // SpiderMonkey's glue replaces by the global): they answer undefined and do nothing...
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'lax');
            return d.get.call({}) === undefined && d.get.call(undefined) === undefined &&
                d.set.call({}, 'x') === undefined && d.set.call(null, 'x') === undefined;",
        );
        assert_eq!(LAX.with(|value| value.borrow().clone()), "lax");
        // ... but a primitive is a `TypeError` still, as it is for SpiderMonkey's `generic_call`.
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'lax').get.call(5);"
        ));
        // ... and on the interface's own object they work.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'lax');
            d.set.call(extras, 'changed');
            return d.get.call(extras) === 'changed' && extras.lax === 'changed';",
        );
        // Its neighbours are not lenient: `length` and `lenient` throw for another `this`.
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'length').get.call({});"
        ));
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(TestAttributeExtras.prototype, 'target').get.call({});"
        ));
    });
}

#[test]
fn a_stringifier_is_to_string_of_the_prototype_after_the_operations() {
    with_the_interfaces(|page| {
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestMemberExtras.prototype, 'toString');
            return typeof d.value === 'function' && d.value.name === 'toString' && d.value.length === 0 &&
                d.writable === true && d.enumerable === true && d.configurable === true;",
        );
        // It answers what the attribute that the stringifier is on answers, for the conversion to a string too.
        page.check(
            "return members.toString() === 'stringified' && String(members) === 'stringified' &&
                `${members}` === 'stringified' && members + '' === 'stringified';",
        );
        page.check("members.value = 'new'; return String(members) === 'new';");
        // `toString` is after the operations and before the attributes, as `MethodDefiner` appends it.
        page.check(
            "const names = Object.getOwnPropertyNames(TestMemberExtras.prototype);
            return names.indexOf('toString') > names.indexOf('clear') &&
                names.indexOf('toString') < names.indexOf('value');",
        );
        assert!(page.throws("TypeError", "TestMemberExtras.prototype.toString.call({});"));
    });
}

#[test]
fn the_default_to_json_collects_the_attributes_in_the_order_of_the_interface() {
    with_the_interfaces(|page| {
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestMemberExtras.prototype, 'toJSON');
            return typeof d.value === 'function' && d.value.length === 0 && d.enumerable === true;",
        );
        // An ordinary object that has each attribute, in order, as a writable, enumerable, configurable data
        // property: what `CGCollectJSONAttributesMethod` makes with `JS_DefineProperty(.., JSPROP_ENUMERATE)`.
        page.check(
            "const json = members.toJSON();
            const d = Object.getOwnPropertyDescriptor(json, 'size');
            return Object.getPrototypeOf(json) === Object.prototype &&
                Object.keys(json).join() === 'value,size' && json.value === 'stringified' && json.size === 5 &&
                d.writable === true && d.enumerable === true && d.configurable === true;",
        );
        page.check("return JSON.stringify(members) === '{\"value\":\"stringified\",\"size\":5}';");
        // Each call is a new object.
        page.check("return members.toJSON() !== members.toJSON();");
        assert!(page.throws("TypeError", "TestMemberExtras.prototype.toJSON.call({});"));
    });
}

#[test]
fn the_default_to_json_of_a_descendant_has_its_ancestors_attributes_first() {
    with_the_interfaces(|page| {
        // `kind` and `id` are the parent's, `flag` the child's: the oldest ancestor's attributes come first.
        page.check(
            "return Object.keys(child.toJSON()).join() === 'kind,id,flag' &&
                Object.keys(json.toJSON()).join() === 'kind,id';",
        );
        page.check(
            "return JSON.stringify(child) === '{\"kind\":\"json\",\"id\":11,\"flag\":true}';",
        );
        // The child's `toJSON` is its own: it is not the parent's function.
        page.check(
            "return Object.hasOwn(TestJsonChild.prototype, 'toJSON') &&
                TestJsonChild.prototype.toJSON !== TestJson.prototype.toJSON;",
        );
    });
}

#[test]
fn symbol_unscopables_has_the_names() {
    with_the_interfaces(|page| {
        // The property is not writable and not enumerable, but configurable, on the prototype object only.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(TestMemberExtras.prototype, Symbol.unscopables);
            return d.writable === false && d.enumerable === false && d.configurable === true &&
                Object.getPrototypeOf(d.value) === null;",
        );
        // The object has exactly the names of the `[Unscopable]` members, an attribute (`size`) and an operation
        // (`clear`), in the order of the members, each `true`, as data properties that script can write,
        // enumerate and configure.
        page.check(
            "const u = TestMemberExtras.prototype[Symbol.unscopables];
            const d = Object.getOwnPropertyDescriptor(u, 'clear');
            return Object.getOwnPropertyNames(u).join() === 'size,clear' && u.clear === true && u.size === true &&
                d.writable === true && d.enumerable === true && d.configurable === true;",
        );
        // An interface that has none has no such property, and an ordinary member is not in the object.
        page.check(
            "return !Object.hasOwn(TestAttributeExtras.prototype, Symbol.unscopables) &&
                !('value' in TestMemberExtras.prototype[Symbol.unscopables]);",
        );
        // What the name is for: `with` does not see the members, the attribute and the operation, and sees the
        // others.
        page.check(
            "let seen;
            with (members) { seen = [typeof clear, typeof size, typeof value]; }
            return seen.join() === 'undefined,undefined,string';",
        );
        assert!(!CLEARED.with(|cleared| *cleared.borrow()));
    });
}

#[test]
fn the_alias_is_on_the_global_and_is_the_interface_object() {
    with_the_interfaces(|page| {
        // A property of the global that is the interface object itself: writable and configurable, not
        // enumerable, like the interface's own property.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(globalThis, 'TestAlias');
            const own = Object.getOwnPropertyDescriptor(globalThis, 'TestLegacyAlias');
            return d.value === TestLegacyAlias && d.writable === true && d.enumerable === false &&
                d.configurable === true && own.enumerable === false &&
                TestAlias.prototype === TestLegacyAlias.prototype;",
        );
        // The interface keeps its own name, and instances are instances of both.
        page.check(
            "return TestAlias.name === 'TestLegacyAlias' && alias instanceof TestAlias &&
                alias instanceof TestLegacyAlias && alias.constructor === TestLegacyAlias;",
        );
    });
}

#[test]
fn the_alias_is_not_on_a_global_that_is_not_a_window() {
    with_the_interfaces(|page| {
        // A realm that is exposed as another global (a worker, say) has neither the interface nor its alias.
        page.in_another_world(1, u32::from(Globals::TEST_WORKER_GLOBAL_SCOPE.bits()), |worker| {
            let global = worker.global_handle();
            worker.in_the_realm(|realm| test_legacy_alias::DefineDOMInterface(realm, global));
            worker.check("return typeof TestLegacyAlias === 'undefined' && typeof TestAlias === 'undefined';");
        });
        // The page's own is as it was.
        page.check("return typeof TestAlias === 'function';");
    });
}

#[test]
fn an_interface_without_an_interface_object_has_its_prototype_and_no_name_on_the_global() {
    with_the_interfaces(|page| {
        let global = page.global_handle();
        // The object is wrapped with the prototype that the generated function makes.
        let hidden = page.in_the_realm(|realm| {
            test_no_interface_object::CreateInterfaceObjects(realm, global);
            let object = made(TestNoInterfaceObject::for_a_test());
            let wrapper = wrap_object(&*object, realm);
            let pointer = object_to_pointer(realm, &wrapper);
            (object, pointer)
        });
        page.define_object("hidden", hidden.1);
        drop(hidden.0);
        page.check("return typeof TestNoInterfaceObject === 'undefined' && !('TestNoInterfaceObject' in globalThis);");
        // The prototype exists, has the member, and has no `constructor`, as there is nothing for it to point at.
        page.check(
            "const proto = Object.getPrototypeOf(hidden);
            return proto !== Object.prototype && Object.hasOwn(proto, 'name') &&
                !Object.hasOwn(proto, 'constructor') && hidden.name === 'hidden';",
        );
    });
}

#[test]
fn static_operations_and_attributes_are_properties_of_the_interface_object() {
    with_the_interfaces(|page| {
        // Own properties of the interface object, and not of its prototype object or of an instance.
        page.check(
            "return Object.hasOwn(URL, 'canParse') && Object.hasOwn(URL, 'scheme') && Object.hasOwn(URL, 'lastError') &&
                !Object.hasOwn(URL.prototype, 'canParse') && !Object.hasOwn(URL.prototype, 'scheme') &&
                !('canParse' in URL.prototype);",
        );
        // The operation is writable, enumerable and configurable, with the length of its arguments.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(URL, 'canParse');
            return typeof d.value === 'function' && d.value.name === 'canParse' && d.value.length === 1 &&
                d.writable === true && d.enumerable === true && d.configurable === true;",
        );
        page.check("return URL.canParse('https://example.org/') === true && URL.canParse('nope') === false;");
        // It needs its argument, as every operation does, and it does not need a `this`.
        assert!(page.throws("TypeError", "URL.canParse();"));
        page.check("const can = URL.canParse; return can('http://x') === true;");
        // The read only attribute has a getter, which does not need a `this` either, and no setter.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(URL, 'scheme');
            const get = d.get;
            return typeof d.get === 'function' && d.set === undefined && d.enumerable === true &&
                d.configurable === true && URL.scheme === 'https' && get() === 'https';",
        );
        // The read write one has both: the setter writes through to the embedder.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(URL, 'lastError');
            URL.lastError = 'boom';
            return typeof d.get === 'function' && typeof d.set === 'function' && URL.lastError === 'boom';",
        );
        assert_eq!(LAST_ERROR.with(|error| error.borrow().clone()), "boom");
    });
}
