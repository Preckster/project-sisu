// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The functions of `script_bindings/conversions.rs` that read what a wrapper is, on Boa (issue 9 of
//! `docs/design/boa-swap/milestone-4.md`): `is_dom_proxy`, `get_dom_class`, `private_from_object`,
//! `native_from_object_static`, `native_from_object` and `root_from_object`.
//!
//! The wrappers are those of the DOM structs of `structs.rs`: an `Element`, which derives from `Node`, and a `Node`
//! that is no more than a node, and a `Document`, which is `Node`'s other child. The wrapper of an interface with
//! indexed or named properties, which is a proxy, is in `proxies.rs`, where the interfaces that make one are.

use std::ptr::NonNull;

use js::dom::{set_world_prototype, wrap_object};
use js::interop::object_to_pointer;
use script_bindings::codegen::PrototypeList::ID;
use script_bindings::conversions::{
    get_dom_class, is_dom_proxy, native_from_object, native_from_object_static, private_from_object,
    root_from_object,
};
use script_bindings::root::MaybeUnreflectedDom;

use crate::dom::types::{Document, Element, EventTarget, Node};
use crate::with_page;

fn every_id() -> impl Iterator<Item = u16> {
    0..ID::Last as u16
}

#[test]
fn a_wrapper_gives_its_dom_object_its_interface_and_its_chain() {
    with_page(|page| {
        let global = NonNull::new(page.global().get()).expect("the page has a global");
        // SAFETY: the global is a live object.
        let prototype = unsafe { js::interop::pointer_to_object(global) };
        page.in_the_realm(|realm| {
            for id in every_id() {
                set_world_prototype(realm, id, &prototype);
            }
            let element = MaybeUnreflectedDom::from_box(Box::new(Element::for_a_test()))
                .reflect_in_realm(realm);
            let node =
                MaybeUnreflectedDom::from_box(Box::new(Node::for_a_test())).reflect_in_realm(realm);
            let element_object = wrap_object(&*element, realm);
            let node_object = wrap_object(&*node, realm);
            let element_pointer = object_to_pointer(realm, &element_object);
            let node_pointer = object_to_pointer(realm, &node_object);
            let element_address = std::ptr::from_ref(&*element) as usize;
            let node_address = std::ptr::from_ref(&*node) as usize;

            // The private pointer is the address of the DOM object, whatever interface it is read as.
            // SAFETY: the pointers are of live wrappers.
            unsafe {
                assert_eq!(
                    private_from_object(element_pointer) as usize,
                    element_address
                );
                assert_eq!(private_from_object(node_pointer) as usize, node_address);
                assert_ne!(element_address, node_address);

                // The class is the interface the object was made as, and the chain starts at the root.
                let class = get_dom_class(element_pointer).expect("an element is a DOM object");
                assert_eq!(class.interface, ID::Element);
                assert_eq!(
                    class.interface_chain,
                    &[ID::EventTarget, ID::Node, ID::Element]
                );
                let class = get_dom_class(node_pointer).expect("a node is a DOM object");
                assert_eq!(class.interface, ID::Node);
                assert_eq!(class.interface_chain, &[ID::EventTarget, ID::Node]);

                // A wrapper of an interface that has no indexed or named properties is no proxy.
                assert!(!is_dom_proxy(element_pointer));
                assert!(!is_dom_proxy(node_pointer));

                // The object as what it is, and as what it derives from, at the one address.
                let as_element = native_from_object_static::<Element>(element_pointer)
                    .expect("an element is an element");
                assert_eq!(as_element as usize, element_address);
                let as_node = native_from_object_static::<Node>(element_pointer)
                    .expect("an element is a node");
                assert_eq!(as_node as usize, element_address);
                let as_event_target = native_from_object_static::<EventTarget>(element_pointer)
                    .expect("an element is an event target");
                assert_eq!(as_event_target as usize, element_address);

                // Not as an interface that derives from the one it is, nor as a sibling.
                assert!(native_from_object_static::<Element>(node_pointer).is_err());
                assert!(native_from_object_static::<Document>(node_pointer).is_err());
                assert!(native_from_object_static::<Document>(element_pointer).is_err());
                assert!(native_from_object_static::<Node>(node_pointer).is_ok());

                // `native_from_object` and `root_from_object` say the same, and the root is of the same object.
                let found = native_from_object::<Node>(realm, element_pointer)
                    .expect("an element is a node");
                assert_eq!(found as usize, element_address);
                assert!(native_from_object::<Element>(realm, node_pointer).is_err());
                let root =
                    root_from_object::<Node>(realm, element_pointer).expect("an element is a node");
                assert_eq!(std::ptr::from_ref(&*root) as usize, element_address);
                assert!(root_from_object::<Element>(realm, node_pointer).is_err());
                assert!(root_from_object::<Document>(realm, element_pointer).is_err());
            }
        });
        drop(prototype);
    });
}

#[test]
fn an_object_that_is_no_wrapper_of_a_dom_object_is_none_of_it() {
    with_page(|page| {
        for code in [
            "({})",
            "Object.create(null)",
            "(function () {})",
            "[1, 2]",
            "Object.prototype",
        ] {
            page.with_value(code, |realm, value| {
                let object = value.get().to_object();
                // SAFETY: the object is rooted by the value.
                unsafe {
                    assert!(!is_dom_proxy(object), "{code}");
                    assert!(private_from_object(object).is_null(), "{code}");
                    assert!(get_dom_class(object).is_err(), "{code}");
                    assert!(native_from_object_static::<Node>(object).is_err(), "{code}");
                    assert!(native_from_object::<Node>(realm, object).is_err(), "{code}");
                    assert!(root_from_object::<Node>(realm, object).is_err(), "{code}");
                }
            });
        }
        // A null pointer is no object.
        // SAFETY: the functions look at a null pointer first.
        unsafe {
            assert!(!is_dom_proxy(std::ptr::null_mut()));
            assert!(private_from_object(std::ptr::null_mut()).is_null());
            assert!(get_dom_class(std::ptr::null_mut()).is_err());
        }
    });
}
