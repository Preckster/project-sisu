// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Boa version of `dom/bindings/constructor.rs`: `[HTMLConstructor]`
//! (<https://html.spec.whatwg.org/multipage/#htmlconstructor>), which `DomHelpers::call_html_constructor` calls
//! (issue 9 of `docs/design/boa-swap/milestone-4.md`; decision D5 keeps a Boa version in this directory when it
//! is not short).
//!
//! The list of element interfaces by local name (`get_constructor_object_from_local_name`) is the one of
//! `dom/bindings/constructor.rs`, which both engines use.

#![cfg_attr(crown, allow(crown::jscontext_first_arg))]

use std::ptr;

use html5ever::interface::QualName;
use html5ever::{LocalName, ns};
use js::conversions::ToJSValConvertible;
use js::dom::interface::JsValue;
use js::interop::object_to_pointer;
use js::jsapi::JSObject;
use js::rust::wrappers2::{JS_SetPrototype, JS_WrapObject};
use js::rust::{HandleObject, MutableHandleValue};
use script_bindings::interface::{
    ProtoOrIfaceIndex, get_desired_proto, get_per_interface_object_handle,
};
use script_bindings::js::JS_GetProperty;
use script_bindings::reflector::DomObject;

use crate::dom::bindings::codegen::Bindings::HTMLElementBinding;
use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::dom::bindings::codegen::PrototypeList;
use crate::dom::bindings::constructor::get_constructor_object_from_local_name;
use crate::dom::bindings::conversions::DerivedFrom;
use crate::dom::bindings::error::{Error, throw_dom_exception};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::customelementregistry::{ConstructionStackEntry, CustomElementState};
use crate::dom::element::create::create_native_html_element;
use crate::dom::element::{Element, ElementCreator};
use crate::dom::globalscope::GlobalScope;
use crate::dom::html::htmlelement::HTMLElement;
use crate::dom::window::Window;

/// The `prototype` of `object`, which is the prototype object that an interface object of Boa has for the
/// interface; null if it has none, or if it is not an object.
///
/// Boa has no `callee` to compare with `new.target`: the native function is given `new.target` as its `this`
/// (`call_html_constructor`). An interface object's `prototype` is neither writable nor configurable, and no
/// two interface objects have the same one, so the interface object of an interface is the object whose `prototype`
/// is the interface's prototype object.
///
/// One thing differs from SpiderMonkey, which compares pointers: this reads `prototype` with a Get, so a proxy
/// that is `new.target` (`Reflect.construct(HTMLElement, [], new Proxy(F, handler))`) runs its `get` trap, one
/// more observable step than the specification has. A class's `prototype` is a data property, so a class does not.
fn prototype_property(cx: &mut js::context::JSContext, object: HandleObject) -> *mut JSObject {
    rooted!(&in(cx) let mut prototype = js::jsval::UndefinedValue());
    if !JS_GetProperty(cx, object, c"prototype", prototype.handle_mut()) ||
        !prototype.get().is_object()
    {
        // A getter that throws is not an interface object's `prototype`; the exception is not this function's.
        // SAFETY: a live context.
        unsafe { js::rust::wrappers2::JS_ClearPendingException(cx) };
        return ptr::null_mut();
    }
    prototype.get().to_object()
}

/// <https://html.spec.whatwg.org/multipage/#htmlconstructor>, on Boa: the algorithm that SpiderMonkey's
/// `html_constructor` has, with `new.target` as a value, the active function object found by its prototype
/// (`prototype_property`), no wrapper of another compartment to unwrap, and the result written to `rval`.
///
/// One thing differs from the specification: `Reflect.construct(HTMLElement, [], F)`, where `F.prototype` is
/// `HTMLElement.prototype`, is refused as `new HTMLElement()` is (step 2), because `F` has the interface's
/// prototype object.
fn html_constructor(
    cx: &mut js::context::JSContext,
    global: &GlobalScope,
    new_target: &JsValue,
    check_type: fn(&Element) -> bool,
    proto_id: PrototypeList::ID,
    creator: fn(&mut js::context::JSContext, HandleObject),
    rval: MutableHandleValue,
) -> Result<(), ()> {
    let window = global.downcast::<Window>().unwrap();
    let document = window.Document();

    // Step 1. Let registry be current global object's custom element registry.
    let registry = window.CustomElements(cx);

    // `generic_constructor` has checked that the function was called with `new`, so `new.target` is an object.
    let Some(new_target_object) = new_target.as_object() else {
        throw_dom_exception(cx, global, Error::Type(c"new.target is null".to_owned()));
        return Err(());
    };
    rooted!(&in(cx) let new_target_pointer = object_to_pointer(cx, &new_target_object));

    // The prototype object of this interface, which says which interface object is the active function object.
    rooted!(&in(cx) let mut interface_prototype = ptr::null_mut::<JSObject>());
    get_per_interface_object_handle(
        cx,
        global.reflector().get_jsobject(),
        ProtoOrIfaceIndex::ID(proto_id),
        creator,
        interface_prototype.handle_mut(),
    );

    // Step 2 https://html.spec.whatwg.org/multipage/#htmlconstructor
    // The custom element definition cannot use an element interface as its constructor
    if prototype_property(cx, new_target_pointer.handle()) == interface_prototype.get() {
        throw_dom_exception(cx, global, Error::Type(c"Illegal constructor.".to_owned()));
        return Err(());
    }

    // Step 3. Let definition be the item in registry's custom element definition set with constructor
    // equal to NewTarget. If there is no such item, then throw a TypeError.
    let definition = match registry.lookup_definition_by_constructor(new_target_pointer.handle()) {
        Some(definition) => definition,
        None => {
            throw_dom_exception(
                cx,
                global,
                Error::Type(c"No custom element definition found for new.target".to_owned()),
            );
            return Err(());
        },
    };

    // Step 4. Let isValue be null.
    let mut is_value = None;

    {
        let global_object = global.reflector().get_jsobject();
        rooted!(&in(cx) let mut constructor = ptr::null_mut::<JSObject>());

        // Step 5. If definition's local name is equal to definition's name
        // (i.e., definition is for an autonomous custom element):
        if definition.is_autonomous() {
            // Since this element is autonomous, its active function object must be the HTMLElement
            // Retrieve the constructor object for HTMLElement
            HTMLElementBinding::GetConstructorObject(cx, global_object, constructor.handle_mut());
        }
        // Step 6. Otherwise (i.e., if definition is for a customized built-in element):
        else {
            get_constructor_object_from_local_name(
                definition.local_name.clone(),
                cx,
                global_object,
                constructor.handle_mut(),
            );

            // Step 6.3 Set isValue to definition's name.
            is_value = Some(definition.name.clone());
        }
        // The active function object must be the same as the element interface's constructor object.
        if constructor.is_null() ||
            prototype_property(cx, constructor.handle()) != interface_prototype.get()
        {
            throw_dom_exception(
                cx,
                global,
                Error::Type(c"Custom element does not extend the proper interface".to_owned()),
            );
            return Err(());
        }
    }

    // Step 6
    rooted!(&in(cx) let mut prototype = ptr::null_mut::<JSObject>());
    get_desired_proto(cx, new_target, proto_id, creator, prototype.handle_mut())?;

    let construction_stack_borrow = definition.construction_stack.borrow();
    let result = match construction_stack_borrow.last().as_ref() {
        // Step 7. If definition's construction stack is empty:
        None => {
            drop(construction_stack_borrow);

            // Step 7.1
            let name = QualName::new(None, ns!(html), definition.local_name.clone());
            // Any prototype used to create these elements will be overwritten before returning
            // from this function, so we don't bother overwriting the defaults here.
            let element = if definition.is_autonomous() {
                DomRoot::upcast(HTMLElement::new(cx, name.local, None, &document, None))
            } else {
                create_native_html_element(
                    cx,
                    name,
                    None,
                    &document,
                    ElementCreator::ScriptCreated,
                    None,
                )
            };

            // Step 7.2-7.5 are performed in the generated caller code.

            // Step 7.6 Set element's custom element state to "custom".
            element.set_custom_element_state(CustomElementState::Custom, cx.no_gc());

            // Step 7.7 Set element's custom element definition to definition.
            element.set_custom_element_definition(definition, cx.no_gc());

            // Step 7.8 Set element's is value to isValue.
            if let Some(is_value) = is_value {
                element.set_is(is_value, cx.no_gc());
            }

            if !check_type(&element) {
                throw_dom_exception(
                    cx,
                    global,
                    Error::InvalidState(Some(EXPECTED_INTERFACE.to_owned())),
                );
                return Err(());
            } else {
                // Step 7.9 Return element.
                element
            }
        },
        // Step 9
        Some(ConstructionStackEntry::Element(element)) => {
            // Step 11 is performed in the generated caller code.

            // Step 13
            if !check_type(element) {
                throw_dom_exception(
                    cx,
                    global,
                    Error::InvalidState(Some(EXPECTED_INTERFACE.to_owned())),
                );
                return Err(());
            }

            let element = element.as_rooted();
            drop(construction_stack_borrow);

            // Step 15. Replace the last entry in definition's construction stack with an already
            // constructed marker.
            {
                let mut construction_stack =
                    definition.construction_stack.safe_borrow_mut(cx.no_gc());
                construction_stack.pop();
                construction_stack.push(ConstructionStackEntry::AlreadyConstructedMarker);
            }
            element
        },
        // Step 10
        Some(ConstructionStackEntry::AlreadyConstructedMarker) => {
            let s = c"Top of construction stack marked AlreadyConstructed due to \
                     a custom element constructor constructing itself after super()"
                .to_owned();
            throw_dom_exception(cx, global, Error::Type(s));
            return Err(());
        },
    };

    rooted!(&in(cx) let mut element = result.reflector().get_jsobject().get());
    unsafe {
        if !JS_WrapObject(cx, element.handle_mut()) {
            return Err(());
        }

        if !JS_SetPrototype(cx, element.handle(), prototype.handle()) {
            return Err(());
        }
    }
    result.to_jsval(cx, rval);
    Ok(())
}

/// `DomHelpers::call_html_constructor` on Boa (the signature that `script_bindings` has for it): the same as
/// SpiderMonkey's, with `new.target`, the interface's `CreateInterfaceObjects` and the result as values.
pub(crate) fn call_html_constructor<T: DerivedFrom<Element> + DomObject>(
    cx: &mut js::context::JSContext,
    new_target: &JsValue,
    global: &GlobalScope,
    proto_id: PrototypeList::ID,
    creator: fn(&mut js::context::JSContext, HandleObject),
    rval: MutableHandleValue,
) -> bool {
    fn element_derives_interface<T: DerivedFrom<Element>>(element: &Element) -> bool {
        element.is::<T>()
    }

    html_constructor(
        cx,
        global,
        new_target,
        element_derives_interface::<T>,
        proto_id,
        creator,
        rval,
    )
    .is_ok()
}

/// The message of the `InvalidStateError` the Boa HTML constructor throws for an element of the wrong interface.
const EXPECTED_INTERFACE: &str = "The constructed element is not of the expected interface";
