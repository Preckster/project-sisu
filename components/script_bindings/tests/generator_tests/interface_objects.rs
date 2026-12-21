// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Interface objects and prototype objects on Boa (issue 10 of `docs/design/boa-swap/milestone-3.md`, decisions
//! D5 and D7): what makes an interface visible in a realm.
//!
//! The chain is `EventTarget`, `Node` (which has constants and a member under a preference) and `Element`, the DOM
//! structs of the test build (`structs.rs`). The generated glue of an interface is generic over `D: DomTypes`,
//! which the test build does not have on Boa before issue 21, so the glue of these interfaces is written here by
//! hand, **in the text that the generator writes** (`CGBoaCreateInterfaceObjects`, `CGBoaConstructorEnabled` and
//! SpiderMonkey's `GetProtoObject`, `GetConstructorObject` and `DefineDOMInterface`, which the goldens under
//! `codegen/tests/golden/boa/` record and the build of the 589 files compiles), less the `<D>`. Everything that
//! the glue calls is the library's own and is what these tests run: `script_bindings::interface` (the world's
//! tables, the definition, the exposure), `js::dom::interface::create_interface` (the objects) and
//! `script_bindings::guard` (the conditions).
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(non_snake_case)]

use std::ptr;
use std::sync::Mutex;

use js::context::JSContext;
use js::dom::interface::{
    Attributes, Constant, ConstantGroup, ConstantValue, Context, Function, JsResult, JsValue,
    Member, PrototypeBase,
};
use js::dom::{world_interface_object, world_prototype, wrap_object};
use js::interop::object_to_pointer;
use js::jsapi::JSObject;
use js::rooted;
use js::rust::{HandleObject, MutableHandleObject};
use script_bindings::codegen::Globals::Globals;
use script_bindings::codegen::PrototypeList;
use script_bindings::guard::{Condition, Guard};
use script_bindings::interface::{
    CallbackInit, InterfaceInit, NamespaceInit, ProtoOrIfaceIndex,
    create_callback_interface_objects, create_interface, create_namespace_interface_objects,
    define_dom_interface, define_exposed_interfaces, get_per_interface_object_handle,
    is_exposed_in,
};
use script_bindings::interfaces::Interface;
use script_bindings::root::MaybeUnreflectedDom;
use servo_config::prefs;

use crate::dom::types::Element;
use crate::harness::Page;
use crate::with_page;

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
                constructor: None,
                factory_functions: &[],
                members: &[],
                static_members: &[],
                constants: &[],
            },
        );
    }
}

mod node {
    use super::*;

    /// `Node`'s one member that has a condition: `[Pref="dom_testbinding_enabled"] undefined answer()`.
    fn answer(_this: &JsValue, _args: &[JsValue], _context: &mut Context) -> JsResult<JsValue> {
        Ok(JsValue::from(42))
    }

    /// What `BindingTables::<D>::CONDITIONS_0` is, and `condition_0`, as `BoaConditions` writes them.
    const CONDITIONS_0: &[Condition] = &[
        Condition::Pref("dom_testbinding_enabled"),
        Condition::Exposed(Globals::WINDOW),
    ];

    fn secure_context(_cx: &mut JSContext) -> bool {
        true
    }

    fn condition_0(cx: &mut JSContext, obj: HandleObject, global: HandleObject) -> bool {
        Guard::new(CONDITIONS_0, ())
            .expose_with(cx, obj, global, secure_context)
            .is_some()
    }

    const MEMBERS: &[Member] = &[Member {
        name: "answer",
        length: 0,
        function: Function::Method(answer),
        attributes: Attributes::OPERATION,
        condition: Some(condition_0),
    }];

    const CONSTANTS: &[ConstantGroup] = &[ConstantGroup {
        condition: None,
        constants: &[
            Constant {
                name: "ELEMENT_NODE",
                value: ConstantValue::Uint(1),
            },
            Constant {
                name: "TEXT_NODE",
                value: ConstantValue::Uint(3),
            },
        ],
    }];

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
                members: MEMBERS,
                static_members: &[],
                constants: CONSTANTS,
            },
        );
    }
}

/// `Element` has no descendants, so it has no constructor id: `GetConstructorObject` is not written for it.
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
                constructor: None,
                factory_functions: &[],
                members: &[],
                static_members: &[],
                constants: &[],
            },
        );
    }
}

/// `[Pref="dom_bluetooth_enabled", Exposed=Window] interface Hidden`, written over the prototype id of `Document`,
/// which nothing else here defines: `ConstructorEnabled` as `CGConstructorEnabled` writes it for a preference.
mod hidden {
    use super::*;

    pub fn DefineDOMInterface(cx: &mut JSContext, global: HandleObject) {
        define_dom_interface(
            cx,
            global,
            ProtoOrIfaceIndex::ID(PrototypeList::ID::Document),
            CreateInterfaceObjects,
            ConstructorEnabled,
        )
    }

    pub fn ConstructorEnabled(cx: &mut JSContext, aObj: HandleObject) -> bool {
        is_exposed_in(cx, aObj, Globals::WINDOW) && servo_config::pref!(dom_bluetooth_enabled)
    }

    fn CreateInterfaceObjects(cx: &mut JSContext, global: HandleObject) {
        create_interface(
            cx,
            global,
            InterfaceInit {
                name: "Hidden",
                base: PrototypeBase::Object,
                parent_prototype: None,
                parent_interface: None,
                prototype_id: PrototypeList::ID::Document,
                constructor_id: None,
                has_interface_object: true,
                length: 2,
                constructor: None,
                factory_functions: &[],
                members: &[],
                static_members: &[],
                constants: &[],
            },
        );
    }
}

/// `TestNoInterfaceObject`, which has `[LegacyNoInterfaceObject]`.
fn create_the_interface_without_an_interface_object(cx: &mut JSContext, global: HandleObject) {
    create_interface(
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
            members: &[],
            static_members: &[],
            constants: &[],
        },
    );
}

// --- The tests -------------------------------------------------------------------------------

/// A page whose realm has the three interfaces of the chain, defined child first as the map of names may give them.
fn with_the_chain(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        define_the_chain(page);
        test(page);
    });
}

fn define_the_chain(page: &mut Page<'_>) {
    let global = page.global_handle();
    page.in_the_realm(|realm| {
        element::DefineDOMInterface(realm, global);
        node::DefineDOMInterface(realm, global);
        event_target::DefineDOMInterface(realm, global);
    });
}

/// The wrapper of a new `Element` in the realm of `page`, as a property of the page's global for the duration of
/// `code`, which must give `true`.
fn check_a_wrapper(page: &mut Page<'_>, code: &str) {
    let element = page.in_the_realm(|realm| {
        MaybeUnreflectedDom::from_box(Box::new(Element::for_a_test())).reflect_in_realm(realm)
    });
    let wrapper = page.in_the_realm(|realm| {
        let wrapper = wrap_object(&*element, realm);
        object_to_pointer(realm, &wrapper)
    });
    page.define_object("wrapper", wrapper);
    page.check(code);
    page.check("delete globalThis.wrapper; return true;");
    drop(element);
}

#[test]
fn an_interface_object_has_what_webidl_says() {
    with_the_chain(|page| {
        // On the global: writable, configurable, not enumerable.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(globalThis, 'Node');
            return d.writable && d.configurable && !d.enumerable && d.value === Node &&
                typeof Node === 'function';",
        );
        // `name` and `length`: configurable only.
        page.check(
            "for (const [f, name] of [[EventTarget, 'EventTarget'], [Node, 'Node'], [Element, 'Element']]) {
                const n = Object.getOwnPropertyDescriptor(f, 'name');
                const l = Object.getOwnPropertyDescriptor(f, 'length');
                if (n.value !== name || n.writable || n.enumerable || !n.configurable) return false;
                if (l.value !== 0 || l.writable || l.enumerable || !l.configurable) return false;
            }
            return true;",
        );
        // `prototype`: not writable, not enumerable, not configurable. `constructor` of the prototype object:
        // writable and configurable, not enumerable.
        page.check(
            "for (const f of [EventTarget, Node, Element]) {
                const p = Object.getOwnPropertyDescriptor(f, 'prototype');
                if (p.writable || p.enumerable || p.configurable || p.value !== f.prototype) return false;
                const c = Object.getOwnPropertyDescriptor(f.prototype, 'constructor');
                if (!c.writable || c.enumerable || !c.configurable || c.value !== f) return false;
            }
            return true;",
        );
        // `prototype` cannot be replaced, and `Symbol.toStringTag` is the name: configurable and nothing else.
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; Element.prototype = {}; })();"
        ));
        page.check(
            "for (const f of [EventTarget, Node, Element]) {
                const t = Object.getOwnPropertyDescriptor(f.prototype, Symbol.toStringTag);
                if (t.value !== f.name || t.writable || t.enumerable || !t.configurable) return false;
                if (Object.prototype.toString.call(f.prototype) !== '[object ' + f.name + ']') return false;
            }
            return true;",
        );
    });
}

#[test]
fn an_interface_object_without_a_constructor_throws_when_it_is_called_or_constructed() {
    with_the_chain(|page| {
        for interface in ["EventTarget", "Node", "Element"] {
            assert!(
                page.throws("TypeError", &format!("new {interface}();")),
                "new {interface}()"
            );
            assert!(
                page.throws("TypeError", &format!("{interface}();")),
                "{interface}()"
            );
        }
    });
}

#[test]
fn the_chains_of_prototypes_follow_the_interfaces() {
    with_the_chain(|page| {
        // The interface objects: each one's prototype is its parent's, and the root's is `Function.prototype`.
        page.check(
            "return Object.getPrototypeOf(Element) === Node && Object.getPrototypeOf(Node) === EventTarget &&
                Object.getPrototypeOf(EventTarget) === Function.prototype;",
        );
        // The prototype objects: the same, and the root's is `Object.prototype`.
        page.check(
            "return Object.getPrototypeOf(Element.prototype) === Node.prototype &&
                Object.getPrototypeOf(Node.prototype) === EventTarget.prototype &&
                Object.getPrototypeOf(EventTarget.prototype) === Object.prototype;",
        );
        page.check(
            "return Element.prototype instanceof Node && Element.prototype instanceof EventTarget &&
                !(Node.prototype instanceof Element);",
        );
        page.check(
            "return Element.prototype !== Node.prototype && Node.prototype !== EventTarget.prototype &&
                Element.prototype.constructor === Element && Node.prototype.constructor === Node;",
        );
    });
}

#[test]
fn a_wrapper_has_the_prototype_of_its_interface() {
    with_the_chain(|page| {
        check_a_wrapper(
            page,
            "return Object.getPrototypeOf(wrapper) === Element.prototype &&
                wrapper instanceof Element && wrapper instanceof Node && wrapper instanceof EventTarget &&
                Object.prototype.toString.call(wrapper) === '[object Element]' &&
                wrapper.constructor === Element;",
        );
    });
}

#[test]
fn constants_are_on_both_objects_and_script_cannot_change_them() {
    with_the_chain(|page| {
        // On the interface object and on the prototype object: enumerable, not writable, not configurable.
        page.check(
            "for (const target of [Node, Node.prototype]) {
                for (const [name, value] of [['ELEMENT_NODE', 1], ['TEXT_NODE', 3]]) {
                    const d = Object.getOwnPropertyDescriptor(target, name);
                    if (d.value !== value || d.writable || !d.enumerable || d.configurable) return false;
                }
            }
            return true;",
        );
        // A derived interface sees them through its chain and has none of its own.
        page.check(
            "return Element.ELEMENT_NODE === 1 && Element.prototype.TEXT_NODE === 3 &&
                !Object.hasOwn(Element, 'ELEMENT_NODE') && !Object.hasOwn(Element.prototype, 'TEXT_NODE');",
        );
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; Node.ELEMENT_NODE = 5; })();"
        ));
        assert!(page.throws(
            "TypeError",
            "(function () { 'use strict'; delete Node.TEXT_NODE; })();"
        ));
        page.check("Node.ELEMENT_NODE = 5; return Node.ELEMENT_NODE === 1;");
    });
}

/// The preferences are the process's: a test that sets one takes its lock, and the tests that read it by defining
/// the interface that has it take the lock as well.
static BLUETOOTH: Mutex<()> = Mutex::new(());
pub(crate) static TESTBINDING: Mutex<()> = Mutex::new(());

/// Sets a preference now, and turns it off again when dropped.
pub(crate) struct Preference(pub(crate) fn(&mut prefs::Preferences, bool));

impl Preference {
    pub(crate) fn set(&self, value: bool) {
        let mut preferences = (*prefs::get()).clone();
        (self.0)(&mut preferences, value);
        prefs::set(preferences);
    }
}

impl Drop for Preference {
    fn drop(&mut self) {
        self.set(false);
    }
}

#[test]
fn an_interface_that_a_preference_hides_is_defined_when_the_preference_is_on() {
    let _lock = BLUETOOTH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let preference = Preference(|preferences, value| preferences.dom_bluetooth_enabled = value);
    preference.set(false);
    with_the_chain(move |page| {
        let global = page.global_handle();
        // Off: `ConstructorEnabled` says no, nothing is made, and the world has no prototype for it.
        page.in_the_realm(|realm| hidden::DefineDOMInterface(realm, global));
        page.check("return typeof Hidden === 'undefined' && !('Hidden' in globalThis);");
        assert!(
            page.in_the_realm(|realm| world_prototype(realm, PrototypeList::ID::Document as u16))
                .is_none()
        );
        // The interfaces that have no preference are there.
        page.check("return typeof Node === 'function';");

        // On: the same realm defines it when it is asked again (nothing was cached as absent).
        preference.set(true);
        page.in_the_realm(|realm| hidden::DefineDOMInterface(realm, global));
        page.check(
            "return typeof Hidden === 'function' && Hidden.length === 2 && Hidden.name === 'Hidden';",
        );
        // Off again: what was defined stays, as it does for SpiderMonkey once the name has been resolved.
        preference.set(false);
        page.check("return typeof Hidden === 'function';");
    });
}

#[test]
fn a_member_that_a_preference_hides_is_defined_in_the_realms_made_while_it_is_on() {
    let _lock = TESTBINDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let preference = Preference(|preferences, value| preferences.dom_testbinding_enabled = value);
    preference.set(false);
    with_the_chain(move |page| {
        // Off: the prototype object of `Node` has its constants and not `answer`.
        page.check(
            "return !('answer' in Node.prototype) && Node.ELEMENT_NODE === 1 &&
                Object.hasOwn(Node.prototype, 'TEXT_NODE');",
        );
        // On: a realm made afterwards has it, as a method that works and has the attributes of an operation.
        preference.set(true);
        page.in_another_world(1, u32::from(Globals::WINDOW.bits()), |second| {
            let global = second.global_handle();
            second.in_the_realm(|realm| node::DefineDOMInterface(realm, global));
            second.check(
                "const d = Object.getOwnPropertyDescriptor(Node.prototype, 'answer');
                return d.writable && d.enumerable && d.configurable && d.value.name === 'answer' &&
                    d.value.length === 0 && Node.prototype.answer() === 42;",
            );
        });
        preference.set(false);
    });
}

#[test]
fn the_conditions_are_checked_as_they_are_for_spidermonkey() {
    fn secure(_cx: &mut JSContext) -> bool {
        true
    }
    fn insecure(_cx: &mut JSContext) -> bool {
        false
    }
    fn yes(_cx: &mut JSContext, _obj: HandleObject) -> bool {
        true
    }
    fn no(_cx: &mut JSContext, _obj: HandleObject) -> bool {
        false
    }
    const WORKER: Globals = Globals::TEST_WORKER_GLOBAL_SCOPE;
    static CASES: [(&[Condition], bool, bool); 9] = [
        // `Satisfied` is "exposed everywhere" (what a member with no `Exposed` of its own has), and `Exposed` is the
        // window, which is what this page's world is.
        (&[Condition::Satisfied], true, true),
        (&[Condition::Exposed(Globals::WINDOW)], true, true),
        // Exposed in a global that this world is not: no. One of several `Exposed` is enough.
        (&[Condition::Exposed(WORKER)], true, false),
        (
            &[
                Condition::Exposed(WORKER),
                Condition::Exposed(Globals::WINDOW),
            ],
            true,
            true,
        ),
        // A function.
        (
            &[Condition::Func(yes), Condition::Exposed(Globals::WINDOW)],
            true,
            true,
        ),
        (
            &[Condition::Func(no), Condition::Exposed(Globals::WINDOW)],
            true,
            false,
        ),
        // A secure context, which the caller answers.
        (
            &[
                Condition::SecureContext(),
                Condition::Exposed(Globals::WINDOW),
            ],
            true,
            true,
        ),
        (
            &[
                Condition::SecureContext(),
                Condition::Exposed(Globals::WINDOW),
            ],
            false,
            false,
        ),
        // Conditions that are all satisfied but name no global (and are not `Satisfied`) expose nothing.
        (&[Condition::Func(yes)], true, false),
    ];
    with_page(|page| {
        let global = page.global_handle();
        page.in_the_realm(|realm| {
            for (index, (conditions, is_secure, expected)) in CASES.iter().enumerate() {
                let secure_context: fn(&mut JSContext) -> bool =
                    if *is_secure { secure } else { insecure };
                let exposed = Guard::new(conditions, ())
                    .expose_with(realm, global, global, secure_context)
                    .is_some();
                assert_eq!(exposed, *expected, "case {index}");
            }
        });
    });
}

#[test]
fn an_interface_that_the_realm_is_not_exposed_as_is_not_defined() {
    with_the_chain(|page| {
        // A world that is exposed as another global (a worker, say), and one that has not been told what it is:
        // `Exposed=Window` interfaces are not defined in either.
        for exposure in [u32::from(Globals::TEST_WORKER_GLOBAL_SCOPE.bits()), 0] {
            page.in_another_world(1, exposure, |worker| {
                let global = worker.global_handle();
                worker.in_the_realm(|realm| {
                    element::DefineDOMInterface(realm, global);
                    node::DefineDOMInterface(realm, global);
                    event_target::DefineDOMInterface(realm, global);
                });
                worker.check(
                    "return typeof EventTarget === 'undefined' && typeof Node === 'undefined' &&
                        typeof Element === 'undefined';",
                );
                assert!(
                    worker
                        .in_the_realm(|realm| world_prototype(
                            realm,
                            PrototypeList::ID::Node as u16
                        ))
                        .is_none()
                );
                assert!(
                    worker
                        .in_the_realm(|realm| world_interface_object(
                            realm,
                            PrototypeList::Constructor::Node as u16
                        ))
                        .is_none()
                );
            });
        }
        // The page's own realm is as it was.
        page.check("return typeof Node === 'function' && typeof Element === 'function';");
    });
}

#[test]
fn a_second_world_has_its_own_objects_and_its_own_prototypes() {
    with_the_chain(|page| {
        // The page's objects, kept to be compared with the second world's: the world's table holds each one.
        let first = [
            page.eval_object("EventTarget"),
            page.eval_object("Node"),
            page.eval_object("Element"),
            page.eval_object("Node.prototype"),
            page.eval_object("Element.prototype"),
        ];
        page.in_another_world(1, u32::from(Globals::WINDOW.bits()), |second| {
            let global = second.global_handle();
            // Before anything is defined in it, the second world has none of the first's objects.
            second.check("return typeof Node === 'undefined' && typeof Element === 'undefined';");
            second.in_the_realm(|realm| {
                element::DefineDOMInterface(realm, global);
                node::DefineDOMInterface(realm, global);
                event_target::DefineDOMInterface(realm, global);
            });
            for (name, object) in [
                "first_event_target",
                "first_node",
                "first_element",
                "first_node_proto",
                "first_element_proto",
            ]
            .into_iter()
            .zip(first)
            {
                second.define_object(name, object);
            }
            second.check(
                "return first_node !== Node && first_element !== Element && first_event_target !== EventTarget &&
                    first_node.prototype !== Node.prototype && first_element.prototype !== Element.prototype &&
                    first_node_proto === first_node.prototype && first_element_proto === first_element.prototype;",
            );
            // Its chain is its own: the second world's `Element` extends the second world's `Node`.
            second.check(
                "return Object.getPrototypeOf(Element) === Node &&
                    Object.getPrototypeOf(Element.prototype) === Node.prototype &&
                    Object.getPrototypeOf(Element) !== first_node &&
                    Object.getPrototypeOf(Element.prototype) !== first_node.prototype &&
                    Object.getPrototypeOf(first_element) === first_node &&
                    Object.getPrototypeOf(first_element.prototype) === first_node.prototype;",
            );
            // A wrapper is made in the page world only (`reflect_in_realm` asks for it: another world's wrappers
            // are not issue 10's), so the second world's prototypes are the ones that wrappers will find there
            // (`wrap` reads `world_prototype`) and the world's table is the world's own.
            let found = second.in_the_realm(|realm| {
                let element = world_prototype(realm, PrototypeList::ID::Element as u16)
                    .expect("the second world has the prototype of Element");
                object_to_pointer(realm, &element)
            });
            second.define_object("second_element_proto", found);
            second.check(
                "return second_element_proto === Element.prototype &&
                    second_element_proto !== first_element_proto;",
            );
            second.check("delete globalThis.second_element_proto; return true;");
            // And the world's tables are the world's.
            let same = second.in_the_realm(|realm| {
                let found = world_interface_object(realm, PrototypeList::Constructor::Node as u16)
                    .expect("the second world has a Node");
                object_to_pointer(realm, &found) == first[1]
            });
            assert!(!same);
            second.check(
                "for (const name of ['first_event_target', 'first_node', 'first_element',
                    'first_node_proto', 'first_element_proto']) delete globalThis[name];
                return true;",
            );
        });
        // Back in the page, the first world is as it was.
        page.check(
            "return Object.getPrototypeOf(Element) === Node && Element.prototype instanceof Node;",
        );
        check_a_wrapper(
            page,
            "return Object.getPrototypeOf(wrapper) === Element.prototype;",
        );
    });
}

#[test]
fn every_interface_of_a_map_is_defined_once_whatever_the_order_and_the_repeats() {
    let _lock = BLUETOOTH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    fn define_element(cx: &mut JSContext, global: HandleObject) {
        element::DefineDOMInterface(cx, global)
    }
    fn element_enabled(cx: &mut JSContext, global: HandleObject) -> bool {
        element::ConstructorEnabled(cx, global)
    }
    fn define_node(cx: &mut JSContext, global: HandleObject) {
        node::DefineDOMInterface(cx, global)
    }
    fn node_enabled(cx: &mut JSContext, global: HandleObject) -> bool {
        node::ConstructorEnabled(cx, global)
    }
    fn define_event_target(cx: &mut JSContext, global: HandleObject) {
        event_target::DefineDOMInterface(cx, global)
    }
    fn event_target_enabled(cx: &mut JSContext, global: HandleObject) -> bool {
        event_target::ConstructorEnabled(cx, global)
    }
    fn define_hidden(cx: &mut JSContext, global: HandleObject) {
        hidden::DefineDOMInterface(cx, global)
    }
    fn hidden_enabled(cx: &mut JSContext, global: HandleObject) -> bool {
        hidden::ConstructorEnabled(cx, global)
    }
    // The child first, the parent after it, a name twice (an alias or a legacy factory function is a row of its
    // own in the map), and one that a preference hides (`dom_bluetooth_enabled` is off here).
    static INTERFACES: [Interface; 5] = [
        Interface {
            define: define_element,
            enabled: element_enabled,
        },
        Interface {
            define: define_hidden,
            enabled: hidden_enabled,
        },
        Interface {
            define: define_event_target,
            enabled: event_target_enabled,
        },
        Interface {
            define: define_node,
            enabled: node_enabled,
        },
        Interface {
            define: define_element,
            enabled: element_enabled,
        },
    ];
    let preference = Preference(|preferences, value| preferences.dom_bluetooth_enabled = value);
    preference.set(false);
    with_page(|page| {
        let global = page.global_handle();
        page.in_the_realm(|realm| define_exposed_interfaces(realm, global, &INTERFACES));
        page.check(
            "return Object.getPrototypeOf(Element) === Node && Object.getPrototypeOf(Node) === EventTarget &&
                Element.prototype instanceof EventTarget && typeof Hidden === 'undefined';",
        );
        // Each was made once: the interface object is the same after a second pass.
        let before = page.eval_object("Element");
        page.in_the_realm(|realm| define_exposed_interfaces(realm, global, &INTERFACES));
        assert_eq!(page.eval_object("Element"), before);
    });
}

#[test]
fn an_interface_without_an_interface_object_has_only_a_prototype_object() {
    with_page(|page| {
        let global = page.global_handle();
        page.in_the_realm(|realm| create_the_interface_without_an_interface_object(realm, global));
        // The world has its prototype, so that `wrap` works, and the global has nothing by its name.
        assert!(
            page.in_the_realm(|realm| world_prototype(
                realm,
                PrototypeList::ID::TestNoInterfaceObject as u16
            ))
            .is_some()
        );
        page.check(
            "return typeof TestNoInterfaceObject === 'undefined' &&
                Object.getOwnPropertyNames(globalThis).every(name => !name.includes('NoInterfaceObject'));",
        );
    });
}

#[test]
fn the_object_of_a_callback_interface_and_of_a_namespace_is_a_plain_object() {
    const CONSTANTS: &[ConstantGroup] = &[ConstantGroup {
        condition: None,
        constants: &[
            Constant {
                name: "FILTER_ACCEPT",
                value: ConstantValue::Uint(1),
            },
            Constant {
                name: "SHOW_ALL",
                value: ConstantValue::Uint(0xFFFF_FFFF),
            },
        ],
    }];
    with_page(|page| {
        let global = page.global_handle();
        page.in_the_realm(|realm| {
            // A callback interface that has constants (`NodeFilter`); the test set has none, so the constructor id
            // is one that it has and nothing else here uses.
            create_callback_interface_objects(
                realm,
                CallbackInit {
                    constants: CONSTANTS,
                    constructor_name: PrototypeList::Constructor::HTMLCollection,
                    name: "NodeFilter",
                },
                global,
            );
            create_namespace_interface_objects(
                realm,
                NamespaceInit {
                    members: &[],
                    constants: CONSTANTS,
                    constructor_name: PrototypeList::Constructor::Console,
                    name: "console",
                },
                global,
            );
        });
        // A callback interface's object: ordinary, with the constants and a `name`, and no `prototype`.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(globalThis, 'NodeFilter');
            return typeof NodeFilter === 'object' && Object.getPrototypeOf(NodeFilter) === Object.prototype &&
                NodeFilter.FILTER_ACCEPT === 1 && NodeFilter.SHOW_ALL === 4294967295 &&
                NodeFilter.name === 'NodeFilter' && !('prototype' in NodeFilter) &&
                d.writable && d.configurable && !d.enumerable;",
        );
        // A namespace's: the same constants, and `Symbol.toStringTag`, which a callback interface's has not.
        page.check(
            "const t = Object.getOwnPropertyDescriptor(console, Symbol.toStringTag);
            return typeof console === 'object' && console.FILTER_ACCEPT === 1 &&
                Object.prototype.toString.call(console) === '[object console]' &&
                t.value === 'console' && !t.writable && !t.enumerable && t.configurable &&
                Object.prototype.toString.call(NodeFilter) === '[object Object]';",
        );
        // The world keeps both, so that `GetConstructorObject` finds them.
        for id in [
            PrototypeList::Constructor::HTMLCollection,
            PrototypeList::Constructor::Console,
        ] {
            assert!(
                page.in_the_realm(|realm| world_interface_object(realm, id as u16))
                    .is_some()
            );
        }
    });
}

#[test]
fn what_the_world_keeps_survives_a_collection_and_a_deleted_name() {
    with_the_chain(|page| {
        // A collection while only the world and the global hold the objects.
        js::dom::testing::collect();
        page.check(
            "return Object.getPrototypeOf(Element.prototype) === Node.prototype &&
                Object.getPrototypeOf(Node) === EventTarget && Element.prototype.constructor === Element;",
        );
        // Deleting the name from the global does not undo the world's table: a later `GetProtoObject` is the
        // object that was made and not a second one.
        let before = page.eval_object("Node.prototype");
        page.check("return delete globalThis.Node;");
        js::dom::testing::collect();
        let global = page.global_handle();
        let found = page.in_the_realm(|realm| {
            rooted!(&in(realm) let mut proto = ptr::null_mut::<JSObject>());
            node::GetProtoObject(realm, global, proto.handle_mut());
            proto.get()
        });
        assert_eq!(found, before);
    });
}
