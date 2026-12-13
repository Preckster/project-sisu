// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The generated identity of an interface on Boa (issue 8 of `docs/design/boa-swap/milestone-3.md`): the prototype
//! ids and the table of ancestors of `PrototypeList.rs`, and what `ConcreteInheritTypes.rs` writes for each
//! interface (`IDLInterface`, `js::dom::DomObject` with `derives`, `HasPrototype`, `PrototypeInitializer`, and
//! `Inherits` for each pair of an interface and one of its ancestors), here compiled over the DOM structs of
//! `structs.rs` and used.
//!
//! The chain of three is `EventTarget`, `Node` and `Element`; `Document` is `Node`'s other child, the sibling of
//! `Element`; `GlobalScope` and `Window` are a chain of their own, which `EventTarget` is the root of as well.
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, under
//! `gc-stress` too.

use std::ptr::{self, NonNull};

use js::dom::testing::{collect, on_a_thread_of_its_own};
use js::dom::{live_objects, set_world_prototype, unwrap_dom, wrap_object};
use script_bindings::codegen::PrototypeList::{self, ID};
use script_bindings::conversions::IDLInterface;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::DomObject as CrateDomObject;
use script_bindings::root::{DomRoot, MaybeUnreflectedDom};

use crate::dom::types::{Document, Element, EventTarget, GlobalScope, Node, Window};
use crate::with_page;

/// A struct of the test build, in the collector and as a root. It is not wrapped: that takes a world.
fn made<T>(value: T) -> DomRoot<T>
where
    T: js::dom::DomObject + js::dom::PrototypeInitializer + js::dom::HasPrototype,
{
    MaybeUnreflectedDom::from_box(Box::new(value)).into_root()
}

/// The address of an object, whatever it is seen as.
fn address<T>(object: &T) -> usize {
    ptr::from_ref(object) as usize
}

/// Whether a handle to a `T` is also one to a `C` that derives from it, by `DomRoot::downcast`.
fn down<C, T>(object: &T) -> bool
where
    T: js::dom::DomStruct,
    C: js::dom::Inherits<T>,
{
    DomRoot::downcast::<C>(DomRoot::from_ref(object)).is_some()
}

fn alive() -> usize {
    collect();
    live_objects().expect("a build that counts DOM objects: a debug build, or dom-live-count")
}

fn every_id() -> impl Iterator<Item = u16> {
    0..ID::Last as u16
}

#[test]
fn the_ids_are_in_depth_first_order_and_the_table_of_ancestors_says_who_derives_from_whom() {
    let chain = |id: ID| PrototypeList::ancestors(id as u16).to_vec();
    assert_eq!(
        chain(ID::Element),
        vec![ID::EventTarget, ID::Node, ID::Element]
    );
    assert_eq!(chain(ID::Node), vec![ID::EventTarget, ID::Node]);
    assert_eq!(chain(ID::EventTarget), vec![ID::EventTarget]);
    assert_eq!(
        chain(ID::Document),
        vec![ID::EventTarget, ID::Node, ID::Document]
    );
    assert_eq!(
        chain(ID::Window),
        vec![ID::EventTarget, ID::GlobalScope, ID::Window]
    );

    // The ids of an interface and of what derives from it are a range that starts at the interface's own, and a
    // child's range is inside its parent's.
    let range = |id: ID| id as u16..=PrototypeList::LAST_DESCENDANT[id as usize];
    for (child, parent) in [
        (ID::Node, ID::EventTarget),
        (ID::Element, ID::Node),
        (ID::Document, ID::Node),
        (ID::GlobalScope, ID::EventTarget),
        (ID::Window, ID::GlobalScope),
    ] {
        let (child_range, parent_range) = (range(child), range(parent));
        assert!(
            parent_range.contains(child_range.start()),
            "{child:?} in {parent:?}"
        );
        assert!(
            parent_range.contains(child_range.end()),
            "{child:?} in {parent:?}"
        );
        assert!(child as u16 > parent as u16);
    }
    // Two siblings do not overlap.
    assert!(!range(ID::Element).contains(&(ID::Document as u16)));
    assert!(!range(ID::Document).contains(&(ID::Element as u16)));
    // A leaf's range is its own id.
    assert_eq!(range(ID::Element), ID::Element as u16..=ID::Element as u16);
    assert_eq!(
        range(ID::Document),
        ID::Document as u16..=ID::Document as u16
    );
    // The range of the root holds the whole tree under it and no other interface that is not under it.
    assert!(range(ID::EventTarget).contains(&(ID::Window as u16)));
    assert!(!range(ID::EventTarget).contains(&(ID::Promise as u16)));

    // Every id has a chain that ends in itself, whose range says the same as the table of the last descendant.
    for id in every_id() {
        let chain = PrototypeList::ancestors(id);
        assert_eq!(chain.last().map(|id| *id as u16), Some(id));
        for ancestor in chain {
            assert!(PrototypeList::derives(id, *ancestor));
        }
    }
}

#[test]
fn derives_is_true_for_the_id_of_the_interface_and_the_ids_that_derive_from_it_and_for_no_other() {
    // `derives` of each struct is the table of ancestors read the other way, for every id there is.
    fn agrees<T: js::dom::DomObject>(interface: ID) {
        for id in every_id() {
            let in_table = PrototypeList::ancestors(id).contains(&interface);
            assert_eq!(
                <T as js::dom::DomObject>::derives(id),
                in_table,
                "{interface:?} and id {id}"
            );
            assert_eq!(PrototypeList::derives(id, interface), in_table);
        }
        // An object whose id was not set yet derives from nothing.
        assert!(!<T as js::dom::DomObject>::derives(u16::MAX));
    }
    agrees::<EventTarget>(ID::EventTarget);
    agrees::<Node>(ID::Node);
    agrees::<Element>(ID::Element);
    agrees::<Document>(ID::Document);
    agrees::<GlobalScope>(ID::GlobalScope);
    agrees::<Window>(ID::Window);

    // `IDLInterface` (what `Castable::is` compares with) says the same range.
    fn says<T: IDLInterface>(interface: ID) {
        assert_eq!(T::PROTO_ID, interface);
        assert_eq!(T::PROTO_FIRST, interface as u16);
        assert_eq!(
            T::PROTO_LAST,
            PrototypeList::LAST_DESCENDANT[interface as usize]
        );
    }
    says::<EventTarget>(ID::EventTarget);
    says::<Node>(ID::Node);
    says::<Element>(ID::Element);
    says::<Document>(ID::Document);
    says::<Window>(ID::Window);

    // The id that a struct starts with is the id of its interface, in both traits.
    assert_eq!(
        <Element as js::dom::HasPrototype>::PROTOTYPE_ID,
        ID::Element as u16
    );
    assert_eq!(
        <Window as js::dom::HasPrototype>::PROTOTYPE_ID,
        ID::Window as u16
    );
    let element = made(Element::for_a_test());
    assert_eq!(element.reflector().proto_id(), ID::Element as u16);
    let document = made(Document::for_a_test());
    assert_eq!(document.reflector().proto_id(), ID::Document as u16);
    // (`MaybeUnreflectedDom::from_box` set it, through `js::dom::PrototypeInitializer`, which the generated text
    // writes over what `#[dom_struct]` wrote.)
}

#[test]
fn a_handle_goes_up_one_step_and_two_and_back_down_by_the_same_steps() {
    on_a_thread_of_its_own(|| {
        let element = made(Element::for_a_test());
        let element_address = address(&*element);

        // Up through one step, and two, which are the same object.
        let node: DomRoot<Node> = DomRoot::upcast(element.clone());
        let event_target: DomRoot<EventTarget> = DomRoot::upcast(element.clone());
        let node_then_event_target: DomRoot<EventTarget> = DomRoot::upcast(node.clone());
        assert_eq!(address(&*node), element_address);
        assert_eq!(address(&*event_target), element_address);
        assert_eq!(address(&*node_then_event_target), element_address);

        // Down through one step and two, to the object that it is.
        let back: DomRoot<Element> =
            DomRoot::downcast(node.clone()).expect("a node that is an element");
        assert_eq!(address(&*back), element_address);
        let back: DomRoot<Element> =
            DomRoot::downcast(event_target.clone()).expect("an event target that is an element");
        assert_eq!(address(&*back), element_address);
        let back: DomRoot<Node> =
            DomRoot::downcast(event_target.clone()).expect("an event target that is a node");
        assert_eq!(address(&*back), element_address);
        // A step in two halves is the same as the whole.
        let half: DomRoot<Node> = DomRoot::downcast(event_target).expect("a node");
        let whole: DomRoot<Element> = DomRoot::downcast(half).expect("an element");
        assert_eq!(address(&*whole), element_address);

        // The handles are counted as handles: one object, however many of them there are.
        assert_eq!(alive(), 1);
        drop((element, node, node_then_event_target, back, whole));
    });
}

#[test]
fn a_downcast_to_a_sibling_or_to_a_derived_interface_that_the_object_is_not_is_refused() {
    on_a_thread_of_its_own(|| {
        let document = made(Document::for_a_test());
        let element = made(Element::for_a_test());
        let node = made(Node::for_a_test());
        let event_target = made(EventTarget::for_a_test());

        // A document is not an element, though both are nodes and both are event targets.
        let document_as_node: DomRoot<Node> = DomRoot::upcast(document.clone());
        assert!(!down::<Element, _>(&*document_as_node));
        assert!(down::<Document, _>(&*document_as_node));
        let document_as_event_target: DomRoot<EventTarget> = DomRoot::upcast(document.clone());
        assert!(!down::<Element, _>(&*document_as_event_target));
        assert!(down::<Node, _>(&*document_as_event_target));
        assert!(!down::<Window, _>(&*document_as_event_target));

        let element_as_node: DomRoot<Node> = DomRoot::upcast(element.clone());
        assert!(!down::<Document, _>(&*element_as_node));

        // An object that is only what it is made as: a node is not an element, and an event target is neither.
        assert!(!down::<Element, _>(&*node));
        assert!(!down::<Document, _>(&*node));
        let node_as_event_target: DomRoot<EventTarget> = DomRoot::upcast(node);
        assert!(down::<Node, _>(&*node_as_event_target));
        assert!(!down::<Node, _>(&*event_target));
        assert!(!down::<Element, _>(&*event_target));

        // The other chain: an event target that is not a global, and a global that is not a window.
        let window = made(Window::for_a_test());
        let window_as_global: DomRoot<GlobalScope> = DomRoot::upcast(window.clone());
        assert!(down::<Window, _>(&*window_as_global));
        let window_as_event_target: DomRoot<EventTarget> = DomRoot::upcast(window_as_global);
        assert!(down::<GlobalScope, _>(&*window_as_event_target));
        assert!(!down::<Node, _>(&*window_as_event_target));

        drop((document, element, window));
    });
}

#[test]
fn castable_is_a_comparison_of_the_id_with_the_range_and_agrees_with_the_handles() {
    on_a_thread_of_its_own(|| {
        let element = made(Element::for_a_test());
        let document = made(Document::for_a_test());

        let as_node: &Node = element.upcast();
        let as_event_target: &EventTarget = element.upcast();
        assert_eq!(address(as_node), address(&*element));
        assert_eq!(address(as_event_target), address(&*element));
        assert!(as_node.is::<Element>());
        assert!(!as_node.is::<Document>());
        assert!(as_event_target.is::<Node>());
        assert!(as_event_target.is::<Element>());
        assert!(!as_event_target.is::<Window>());
        assert!(as_node.downcast::<Element>().is_some());
        assert!(as_node.downcast::<Document>().is_none());
        assert!(as_event_target.downcast::<Element>().is_some());

        let document_as_event_target: &EventTarget = document.upcast();
        assert!(document_as_event_target.is::<Document>());
        assert!(document_as_event_target.is::<Node>());
        assert!(!document_as_event_target.is::<Element>());
        // `is` is the one comparison, over the whole range: an interface is an instance of itself too.
        assert!(as_node.is::<Node>());

        drop((element, document));
        assert_eq!(alive(), 0);
    });
}

#[test]
fn unwrap_dom_as_a_parent_on_the_wrapper_of_a_child_gives_the_child_and_a_sibling_gives_nothing() {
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
            let document = MaybeUnreflectedDom::from_box(Box::new(Document::for_a_test()))
                .reflect_in_realm(realm);
            let object = wrap_object(&*element, realm);

            // The wrapper of an element, read as what it is, as its parent and as its parent's parent.
            let as_element = unwrap_dom::<Element>(&object).expect("an element");
            let as_node = unwrap_dom::<Node>(&object).expect("a node");
            let as_event_target = unwrap_dom::<EventTarget>(&object).expect("an event target");
            assert_eq!(address(&*as_element), address(&*element));
            assert_eq!(address(&*as_node), address(&*element));
            assert_eq!(address(&*as_event_target), address(&*element));
            // Not as a sibling, and not as an interface of another chain or one derived from it.
            assert!(unwrap_dom::<Document>(&object).is_none());
            assert!(unwrap_dom::<Window>(&object).is_none());
            assert!(unwrap_dom::<GlobalScope>(&object).is_none());

            let document_object = wrap_object(&*document, realm);
            assert!(unwrap_dom::<Node>(&document_object).is_some());
            assert!(unwrap_dom::<Element>(&document_object).is_none());
            assert!(unwrap_dom::<Document>(&document_object).is_some());
        });
        drop(prototype);
    });
}
