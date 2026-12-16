// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Constructors on Boa (issue 11 of `docs/design/boa-swap/milestone-3.md`): `new X()`, `new.target`, subclassing,
//! `[LegacyFactoryFunction]` and `[HTMLConstructor]`.
//!
//! The chain is `EventTarget` (which has `constructor()` and the legacy factory function
//! `MakeEventTarget(DOMString label, optional DOMString note)`, as `codegen/tests/webidls/EventTarget.webidl`
//! says), `Node` and `Element`,
//! which stands in for an interface with `[HTMLConstructor]`. As in `interface_objects.rs`, the generated glue is
//! written by hand **in the text that the generator writes** (`CGBoaConstructor`, which the goldens under
//! `codegen/tests/golden/boa/` record and the build of the 589 files compiles), less the `<D>`: the entry points
//! go through `generic_constructor` and `call_default_constructor` of the library, and what the glue calls on the
//! embedder (`Constructor`, `throw_dom_exception`, `call_html_constructor`) is written as plain functions here,
//! because the test build has no `DomTypes` on Boa before issue 21.
//!
//! The custom element registry is a test double: a list of the constructors that a test has defined, which is what
//! `call_html_constructor` of `script` asks the registry of the global. The real one is milestone 4's.
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(non_snake_case)]

use std::cell::RefCell;
use std::ffi::CString;
use std::ptr;

use js::context::JSContext;
use js::conversions::ToJSValConvertible;
use js::dom::interface::{Context, FactoryFunction, JsResult, JsValue, PrototypeBase};
use js::dom::{
    ContextAccess, DomObject, DomRoot, HasPrototype, PrototypeInitializer,
    reflect_dom_object_with_proto, unwrap_dom, wrap_object,
};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::JSObject;
use js::rooted;
use js::rust::{HandleObject, MutableHandleObject, MutableHandleValue};
use script_bindings::codegen::Globals::Globals;
use script_bindings::codegen::PrototypeList;
use script_bindings::constructor::call_default_constructor;
use script_bindings::domstring::DOMString;
use script_bindings::error::{Error, Fallible};
use script_bindings::interface::{
    InterfaceInit, ProtoOrIfaceIndex, create_interface, define_dom_interface,
    get_per_interface_object_handle, is_exposed_in,
};
use script_bindings::utils::generic_constructor;

use crate::dom::types::{Element, EventTarget};
use crate::harness::Page;
use crate::with_page;

// --- What the glue calls on the embedder, as a test double -----------------------------------------

/// The `Constructor` of an interface: makes the object with the prototype that the glue found.
fn make<T: DomObject + PrototypeInitializer + HasPrototype>(
    cx: &mut JSContext,
    object: T,
    proto: Option<HandleObject>,
) -> DomRoot<T> {
    let global = cx.boa_context().global_object();
    let pointer = object_to_pointer(cx, &global);
    rooted!(&in(cx) let global = pointer);
    reflect_dom_object_with_proto(cx, Box::new(object), global.handle(), proto)
}

/// `DomHelpers::throw_dom_exception`, for the one kind of error that the tests use: a `TypeError`.
fn throw_dom_exception(cx: &mut JSContext, error: Error) {
    match error {
        Error::Type(message) => throw_type_error(cx, &message),
        other => panic!("the test double has no exception for {other:?}"),
    }
}

thread_local! {
    /// The custom element registry of the test double: the constructors that `define` has been given, as
    /// addresses (a test keeps each as a property of the global while it is in the list).
    static REGISTRY: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// Puts the constructor `code` evaluates to in the registry.
fn define(page: &mut Page<'_>, code: &str) {
    let constructor = page.eval_object(code);
    REGISTRY.with(|registry| registry.borrow_mut().push(constructor as usize));
}

/// Empties the registry when a test ends, so that the next test on this thread starts without one.
struct Registry;

impl Drop for Registry {
    fn drop(&mut self) {
        REGISTRY.with(|registry| registry.borrow_mut().clear());
    }
}

/// `DomHelpers::call_html_constructor` (<https://html.spec.whatwg.org/multipage/#html-element-constructors>), as far as the
/// test double goes: a `new.target` that is not in the registry (the interface's own constructor is never in it)
/// is a `TypeError`; one that is gives a new element whose prototype is `new.target.prototype`.
fn call_html_constructor(
    cx: &mut JSContext,
    new_target: &JsValue,
    proto_id: PrototypeList::ID,
    creator: fn(&mut JSContext, HandleObject),
    rval: MutableHandleValue,
) -> bool {
    let target = new_target.as_object().expect("new.target is an object");
    let address = object_to_pointer(cx, &target) as usize;
    if !REGISTRY.with(|registry| registry.borrow().contains(&address)) {
        throw_type_error(cx, c"Illegal constructor.");
        return false;
    }
    call_default_constructor::<()>(
        cx,
        new_target,
        &(),
        proto_id,
        creator,
        |cx, _global, desired_proto| {
            let result = make(cx, Element::for_a_test(), Some(desired_proto));
            (result).to_jsval(cx, rval);
            true
        },
    )
}

// --- The glue of `EventTarget`, `Node` and `Element` -------------------------------------------

mod event_target {
    use super::*;

    pub fn GetProtoObject(cx: &mut JSContext, global: HandleObject, rval: MutableHandleObject) {
        get_per_interface_object_handle(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::EventTarget),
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
            ProtoOrIfaceIndex::Constructor(PrototypeList::Constructor::EventTarget),
            CreateInterfaceObjects,
            rval,
        )
    }

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::EventTarget),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    /// `EventTargetMethods::Constructor`: what the interface's own code does.
    fn Constructor(cx: &mut JSContext, proto: Option<HandleObject>) -> DomRoot<EventTarget> {
        make(cx, EventTarget::for_a_test(), proto)
    }

    /// `EventTargetMethods::MakeEventTarget`: a fallible constructor with an optional argument, which refuses the
    /// label `"refused"` and the note `"refuse"`.
    fn MakeEventTarget(
        cx: &mut JSContext,
        proto: Option<HandleObject>,
        label: DOMString,
        note: Option<DOMString>,
    ) -> Fallible<DomRoot<EventTarget>> {
        if label.str() == "refused" {
            return Err(Error::Type(
                CString::new("the label was refused").expect("no nul"),
            ));
        }
        if note.is_some_and(|note| note.str() == "refuse") {
            return Err(Error::Type(
                CString::new("the note was refused").expect("no nul"),
            ));
        }
        Ok(make(cx, EventTarget::for_a_test(), proto))
    }

    fn _constructor(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_constructor(
            this,
            args,
            context,
            "EventTarget",
            0,
            |cx, new_target, _args, rval| {
                call_default_constructor::<()>(
                    cx,
                    new_target,
                    &(),
                    PrototypeList::ID::EventTarget,
                    CreateInterfaceObjects,
                    |cx: &mut JSContext, _global: &(), desired_proto: HandleObject| {
                        let result: DomRoot<EventTarget> = Constructor(cx, Some(desired_proto));

                        (result).to_jsval(cx, rval);
                        true
                    },
                )
            },
        )
    }

    fn _constructor_MakeEventTarget(
        this: &JsValue,
        args: &[JsValue],
        context: &mut Context,
    ) -> JsResult<JsValue> {
        generic_constructor(
            this,
            args,
            context,
            "MakeEventTarget",
            2,
            |cx, new_target, args, rval| {
                call_default_constructor::<()>(
                    cx,
                    new_target,
                    &(),
                    PrototypeList::ID::EventTarget,
                    CreateInterfaceObjects,
                    |cx: &mut JSContext, _global: &(), desired_proto: HandleObject| {
                        let argc = args.argc();
                        if argc < 1 {
                            throw_type_error(
                                cx,
                                c"Not enough arguments to \"EventTarget.MakeEventTarget\".",
                            );
                            return false;
                        }
                        let arg0: DOMString =
                            match js::conversions::FromJSValConvertible::from_jsval(
                                cx,
                                args.get(0),
                                script_bindings::conversions::StringificationBehavior::Default,
                            ) {
                                Ok(js::conversions::ConversionResult::Success(value)) => value,
                                Ok(js::conversions::ConversionResult::Failure(error)) => {
                                    throw_type_error(cx, error.as_ref());
                                    return false;
                                },
                                _ => return false,
                            };
                        let arg1: Option<DOMString> = if args.get(1).is_undefined() {
                            None
                        } else {
                            Some(
                                match js::conversions::FromJSValConvertible::from_jsval(
                                    cx,
                                    args.get(1),
                                    script_bindings::conversions::StringificationBehavior::Default,
                                ) {
                                    Ok(js::conversions::ConversionResult::Success(value)) => value,
                                    Ok(js::conversions::ConversionResult::Failure(error)) => {
                                        throw_type_error(cx, error.as_ref());
                                        return false;
                                    },
                                    _ => return false,
                                },
                            )
                        };
                        let result = MakeEventTarget(cx, Some(desired_proto), arg0, arg1);
                        let result = match result {
                            Ok(result) => result,
                            Err(e) => {
                                throw_dom_exception(cx, e);
                                return false;
                            },
                        };

                        (result).to_jsval(cx, rval);
                        true
                    },
                )
            },
        )
    }

    const FACTORY_FUNCTIONS: &[FactoryFunction] = &[FactoryFunction {
        name: "MakeEventTarget",
        length: 1,
        function: _constructor_MakeEventTarget,
    }];

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        create_interface(
            cx,
            global,
            InterfaceInit {
                name: "EventTarget",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::EventTarget,
                constructor_id: Some(PrototypeList::Constructor::EventTarget),
                has_interface_object: true,
                length: 0,
                constructor: Some(_constructor),
                factory_functions: FACTORY_FUNCTIONS,
                members: &[],
                static_members: &[],
                constants: &[],
            },
        );
    }
}

mod node {
    use super::*;

    pub fn GetProtoObject(cx: &mut JSContext, global: HandleObject, rval: MutableHandleObject) {
        get_per_interface_object_handle(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::Node),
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
            ProtoOrIfaceIndex::Constructor(PrototypeList::Constructor::Node),
            CreateInterfaceObjects,
            rval,
        )
    }

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::Node),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        rooted!(&in(cx) let mut parent_prototype = ptr::null_mut::<JSObject>());
        super::event_target::GetProtoObject(cx, global, parent_prototype.handle_mut());
        rooted!(&in(cx) let mut parent_interface = ptr::null_mut::<JSObject>());
        super::event_target::GetConstructorObject(cx, global, parent_interface.handle_mut());
        create_interface(
            cx,
            global,
            InterfaceInit {
                name: "Node",
                base: PrototypeBase::Object,
                parent_prototype: Some(parent_prototype.handle()),
                parent_interface: Some(parent_interface.handle()),
                prototype_id: PrototypeList::ID::Node,
                constructor_id: Some(PrototypeList::Constructor::Node),
                has_interface_object: true,
                length: 0,
                constructor: None,
                factory_functions: &[],
                members: &[],
                static_members: &[],
                constants: &[],
            },
        );
    }
}

/// `Element` stands in for an interface with `[HTMLConstructor]`: its entry point is the one that the generator
/// writes for it, which hands `new.target` to `call_html_constructor`.
mod element {
    use super::*;

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::Element),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW)
    }

    fn _constructor(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
        generic_constructor(
            this,
            args,
            context,
            "Element",
            0,
            |cx, new_target, _args, rval| {
                call_html_constructor(
                    cx,
                    new_target,
                    PrototypeList::ID::Element,
                    CreateInterfaceObjects,
                    rval,
                )
            },
        )
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        rooted!(&in(cx) let mut parent_prototype = ptr::null_mut::<JSObject>());
        super::node::GetProtoObject(cx, global, parent_prototype.handle_mut());
        rooted!(&in(cx) let mut parent_interface = ptr::null_mut::<JSObject>());
        super::node::GetConstructorObject(cx, global, parent_interface.handle_mut());
        create_interface(
            cx,
            global,
            InterfaceInit {
                name: "Element",
                base: PrototypeBase::Object,
                parent_prototype: Some(parent_prototype.handle()),
                parent_interface: Some(parent_interface.handle()),
                prototype_id: PrototypeList::ID::Element,
                constructor_id: None,
                has_interface_object: true,
                length: 0,
                constructor: Some(_constructor),
                factory_functions: &[],
                members: &[],
                static_members: &[],
                constants: &[],
            },
        );
    }
}

// --- The tests -------------------------------------------------------------------------------

/// A page whose realm has the three interfaces, defined child first as the map of names may give them.
fn with_the_chain(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        let _registry = Registry;
        let global = page.global_handle();
        page.in_the_realm(|realm| {
            element::DefineDOMInterface(realm, global);
            node::DefineDOMInterface(realm, global);
            event_target::DefineDOMInterface(realm, global);
        });
        test(page);
    });
}

#[test]
fn new_makes_an_object_with_the_prototype_of_the_interface() {
    with_the_chain(|page| {
        page.check(
            "const target = new EventTarget();
            return Object.getPrototypeOf(target) === EventTarget.prototype &&
                target instanceof EventTarget && target.constructor === EventTarget &&
                typeof target === 'object' && Object.getPrototypeOf(EventTarget.prototype) === Object.prototype;",
        );
        // Each `new` is an object of its own.
        page.check("return new EventTarget() !== new EventTarget();");
    });
}

#[test]
fn a_call_without_new_throws_a_type_error() {
    with_the_chain(|page| {
        assert!(page.throws("TypeError", "EventTarget();"));
        assert!(page.throws("TypeError", "EventTarget.call({});"));
        assert!(page.throws("TypeError", "EventTarget.apply(undefined, []);"));
        assert!(page.throws("TypeError", "MakeEventTarget('label');"));
        assert!(page.throws("TypeError", "Element();"));
        page.check(
            "try { EventTarget(); } catch (error) {
                return error.message === \"EventTarget constructor: 'new' is required\";
            }
            return false;",
        );
        page.check(
            "try { MakeEventTarget('x'); } catch (error) {
                return error.message === \"MakeEventTarget constructor: 'new' is required\";
            }
            return false;",
        );
        // An interface without a constructor throws as before (issue 10).
        assert!(page.throws("TypeError", "new Node();"));
    });
}

#[test]
fn a_class_that_extends_the_interface_makes_objects_with_its_own_prototype() {
    with_the_chain(|page| {
        page.check(
            "class A extends EventTarget {}
            const a = new A();
            return Object.getPrototypeOf(a) === A.prototype && a instanceof A && a instanceof EventTarget &&
                Object.getPrototypeOf(A.prototype) === EventTarget.prototype && a.constructor === A;",
        );
        // Two levels, a constructor of its own that calls `super()`, and a method of the subclass.
        page.check(
            "class A extends EventTarget { hello() { return 'a'; } }
            class B extends A {
                constructor(extra) { super(); this.extra = extra; }
                hello() { return super.hello() + 'b'; }
            }
            const b = new B(7);
            return Object.getPrototypeOf(b) === B.prototype && b instanceof A && b instanceof EventTarget &&
                b.extra === 7 && b.hello() === 'ab';",
        );
        // A subclass of the interface that has a parent: `Node`'s constructor throws, so the subclass does.
        assert!(page.throws("TypeError", "class N extends Node {}; new N();"));
    });
}

#[test]
fn new_target_decides_the_prototype_and_falls_back_on_the_interfaces_when_it_has_none() {
    with_the_chain(|page| {
        // `Reflect.construct` with a `new.target` of its own.
        page.check(
            "function F() {}
            const proto = { marker: 1 };
            F.prototype = proto;
            const made = Reflect.construct(EventTarget, [], F);
            return Object.getPrototypeOf(made) === proto && !(made instanceof EventTarget) && made.marker === 1;",
        );
        // A `prototype` that is not an object: the world's prototype of the interface.
        page.check(
            "function F() {}
            F.prototype = 5;
            const made = Reflect.construct(EventTarget, [], F);
            return Object.getPrototypeOf(made) === EventTarget.prototype && made instanceof EventTarget;",
        );
        // `new.target.prototype` is read when `new` runs, not when the class was made.
        page.check(
            "class A extends EventTarget {}
            const first = new A();
            const replaced = { marker: 2 };
            function F() {}
            F.prototype = replaced;
            const second = Reflect.construct(A, [], F);
            return Object.getPrototypeOf(first) === A.prototype && Object.getPrototypeOf(second) === replaced &&
                second.marker === 2 && first !== second;",
        );
    });
}

#[test]
fn an_exception_that_reading_the_prototype_throws_reaches_the_script_and_makes_no_object() {
    with_the_chain(|page| {
        assert!(page.throws(
            "RangeError",
            "const target = new Proxy(function () {}, {
                get(object, key) {
                    if (key === 'prototype') throw new RangeError('no prototype today');
                    return object[key];
                },
            });
            Reflect.construct(EventTarget, [], target);",
        ));
        // And the object is not made: the page ends with nothing of this interface alive (the harness checks).
    });
}

#[test]
fn the_object_of_a_subclass_has_one_wrapper_that_survives_a_collection() {
    with_the_chain(|page| {
        page.check("globalThis.A = class A extends EventTarget {}; globalThis.kept = new A(); return true;");
        let before = page.eval_object("kept");
        js::dom::testing::collect();
        let after = page.eval_object("kept");
        assert_eq!(before, after);
        // The DOM object that the wrapper stands for gives the same wrapper again, with `A.prototype`.
        let found = page.in_the_realm(|realm| {
            // SAFETY: the page keeps the wrapper alive (it is the property `kept` of the global).
            let object = unsafe {
                js::interop::pointer_to_object(
                    std::ptr::NonNull::new(before).expect("the wrapper is not null"),
                )
            };
            let target = unwrap_dom::<EventTarget>(&object).expect("an event target");
            let wrapper = wrap_object(&*target, realm);
            object_to_pointer(realm, &wrapper)
        });
        assert_eq!(found, before);
        js::dom::testing::collect();
        page.check(
            "return Object.getPrototypeOf(kept) === A.prototype && kept instanceof EventTarget;",
        );
        page.check("delete globalThis.kept; delete globalThis.A; return true;");
        js::dom::testing::collect();
    });
}

#[test]
fn a_legacy_factory_function_is_a_constructor_on_the_global_for_the_interface() {
    with_the_chain(|page| {
        page.check(
            "const made = new MakeEventTarget('label');
            return Object.getPrototypeOf(made) === EventTarget.prototype && made instanceof EventTarget &&
                made.constructor === EventTarget;",
        );
        // What the function itself has: the name, the length, the prototype that is the interface's, and the
        // attributes of the property on the global (writable, configurable, not enumerable).
        page.check(
            "const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'MakeEventTarget');
            const prototype = Object.getOwnPropertyDescriptor(MakeEventTarget, 'prototype');
            return typeof MakeEventTarget === 'function' && MakeEventTarget.name === 'MakeEventTarget' &&
                MakeEventTarget.length === 1 && MakeEventTarget.prototype === EventTarget.prototype &&
                descriptor.writable && descriptor.configurable && !descriptor.enumerable &&
                !prototype.writable && !prototype.configurable && !prototype.enumerable;",
        );
        // A subclass of the factory function has its own prototype too.
        page.check(
            "class M extends MakeEventTarget {}
            const made = new M('x');
            return Object.getPrototypeOf(made) === M.prototype && made instanceof EventTarget;",
        );
        // Too few arguments.
        assert!(page.throws("TypeError", "new MakeEventTarget();"));
        // The optional argument: left out, `undefined` and given reach the constructor in the same way, and an
        // error that the constructor makes from it is thrown. (An extra argument is ignored.)
        page.check(
            "return new MakeEventTarget('x') instanceof EventTarget &&
                new MakeEventTarget('x', undefined) instanceof EventTarget &&
                new MakeEventTarget('x', 'note') instanceof EventTarget &&
                new MakeEventTarget('x', 'note', 3) instanceof EventTarget;",
        );
        assert!(page.throws("TypeError", "new MakeEventTarget('x', 'refuse');"));
        assert!(page.throws("TypeError", "new MakeEventTarget('refused');"));
    });
}

#[test]
fn a_constructor_that_fails_throws_the_error_and_makes_no_object() {
    with_the_chain(|page| {
        page.check(
            "try { new MakeEventTarget('refused'); } catch (error) {
                return error instanceof TypeError && error.message === 'the label was refused';
            }
            return false;",
        );
        // The next `new` works: the failure left nothing pending.
        page.check("return new MakeEventTarget('fine') instanceof EventTarget;");
    });
}

#[test]
fn an_html_constructor_asks_the_registry_for_new_target() {
    with_the_chain(|page| {
        // The interface's own constructor and a class that is not defined are `TypeError`s.
        assert!(page.throws("TypeError", "new Element();"));
        assert!(page.throws(
            "TypeError",
            "class Undefined extends Element {}; new Undefined();"
        ));
        // One that the registry has gives an element with the class's prototype.
        page.check("globalThis.MyElement = class MyElement extends Element {}; return true;");
        define(page, "MyElement");
        page.check(
            "const made = new MyElement();
            return Object.getPrototypeOf(made) === MyElement.prototype && made instanceof Element &&
                made instanceof Node && made instanceof EventTarget && made.constructor === MyElement;",
        );
        // And a subclass of that class is not defined until it is.
        assert!(page.throws(
            "TypeError",
            "class Further extends MyElement {}; new Further();"
        ));
        page.check("delete globalThis.MyElement; return true;");
        js::dom::testing::collect();
    });
}
