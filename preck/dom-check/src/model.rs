// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Four DOM-shaped structs, written with `#[dom_struct]` and `#[derive(JSTraceable)]`:
//!
//! - `EventTarget`, which starts with a `Reflector`;
//! - `Node`, which starts with an `EventTarget`;
//! - `Element` and `Document`, each of which starts with a `Node`.
//!
//! The probe of the plan used a node and an element. This model has the same chain as Servo's
//! (`EventTarget`, `Node`, then `Element` and `Document` side by side), and the `Element` is
//! aligned to 16 as the probe's was not, so that the macros' check of the alignment has a struct
//! that sits on its limit.
//!
//! On Boa the structs also hold the handles that a DOM object holds (`Dom<Node>` in a traced
//! cell, one in a cell that is left untraced on purpose); on SpiderMonkey there is no `Dom`, and
//! a `Heap` takes their place as the thing that the struct reports.

use std::cell::Cell;

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
use boa_engine::gc::GcRefCell;
use dom_struct::dom_struct;
#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
use js::dom::Dom;
use js::jsapi::{Heap, JSObject};
use malloc_size_of_derive::MallocSizeOf;

use crate::script_bindings::codegen::PrototypeList;
use crate::script_bindings::reflector::PrototypeInitializer;
use crate::{Reflector, malloc_size_of, script_bindings};

/// A value of the engine that script gave to an event target: what a listener is.
#[dom_struct]
pub struct EventTarget {
    reflector_: Reflector,
    #[ignore_malloc_size_of = "a handle of the engine"]
    listener: Heap<*mut JSObject>,
}

impl EventTarget {
    /// A target with no listener, with the prototype id of the interface, as `new_inherited` of a
    /// DOM struct does.
    pub fn new_inherited() -> EventTarget {
        let mut target = EventTarget {
            reflector_: Reflector::default(),
            listener: Heap::default(),
        };
        target.set_proto_id(PrototypeList::ID::EventTarget);
        target
    }

    /// The slot that the listener is in.
    pub fn listener(&self) -> &Heap<*mut JSObject> {
        &self.listener
    }
}

/// Says when the struct that holds it is dropped, which is what a test reads of the collector's
/// work: a struct is dropped when the collector frees its allocation. It holds no handle, and is
/// not traceable on either engine, so a field of this type is `#[no_trace]` with no reason.
pub struct Canary(pub &'static str);

thread_local! {
    /// The names of the objects of this thread that have been dropped.
    static DROPPED: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl Drop for Canary {
    fn drop(&mut self) {
        // When a thread ends, the collector frees what is left while the thread's other state
        // is being destroyed, and the list may be gone by then.
        let _ = DROPPED.try_with(|dropped| dropped.borrow_mut().push(self.0));
    }
}

impl malloc_size_of::MallocSizeOf for Canary {
    fn size_of(&self, _: &mut malloc_size_of::MallocSizeOfOps) -> usize {
        0
    }
}

/// Whether an object of this thread that was made with `name` has been dropped.
pub fn was_dropped(name: &str) -> bool {
    DROPPED.with(|dropped| dropped.borrow().contains(&name))
}

/// A node, with the children that it owns.
#[dom_struct]
pub struct Node {
    event_target: EventTarget,
    #[no_trace]
    canary: Canary,
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    #[ignore_malloc_size_of = "handles of the engine"]
    children: GcRefCell<Vec<Dom<Node>>>,
}

impl Node {
    /// A node with no children. The prototype id is that of the interface that this struct is
    /// the start of, set by whoever derives from it.
    pub fn new_inherited(name: &'static str) -> Node {
        Node {
            event_target: EventTarget::new_inherited(),
            canary: Canary(name),
            #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
            children: GcRefCell::new(Vec::new()),
        }
    }

    /// The name that the node was made with.
    pub fn name(&self) -> &'static str {
        self.canary.0
    }

    /// The target that this node starts with.
    pub fn event_target(&self) -> &EventTarget {
        &self.event_target
    }

    /// The children, as handles.
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    pub fn children(&self) -> &GcRefCell<Vec<Dom<Node>>> {
        &self.children
    }
}

/// Sixteen bytes of alignment, as a struct of SIMD values would have.
#[derive(Default)]
#[repr(align(16))]
pub struct Wide(pub u64);

impl malloc_size_of::MallocSizeOf for Wide {
    fn size_of(&self, _: &mut malloc_size_of::MallocSizeOfOps) -> usize {
        0
    }
}

/// An element, which derives from `Node`, is aligned to 16, and has a traced field of its own.
#[dom_struct]
pub struct Element {
    node: Node,
    #[no_trace = "a name that lives for ever: empty under either engine"]
    tag: &'static str,
    #[no_trace = "a number that sets the alignment: empty under either engine"]
    wide: Wide,
    /// What only an `Element` reports: a handle, so that a `Dom<Node>` that is read as its
    /// `Element` still reaches it.
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    #[ignore_malloc_size_of = "a handle of the engine"]
    extra: GcRefCell<Option<Dom<Node>>>,
    /// The same, for SpiderMonkey, which has no `Dom`.
    #[cfg(feature = "spidermonkey")]
    #[ignore_malloc_size_of = "a handle of the engine"]
    extra: Heap<*mut JSObject>,
    /// A handle that this struct forgets to report, which is what the probe's check 14 is. It
    /// must say so: `#[no_trace]` with no reason is refused for a type that is traceable.
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    #[no_trace = "a leak on purpose: probe check 14"]
    #[ignore_malloc_size_of = "a handle of the engine"]
    hidden: std::cell::RefCell<Option<Dom<Node>>>,
}

impl Element {
    /// An element with the given tag. Its prototype id is that of `Element`.
    pub fn new_inherited(tag: &'static str) -> Element {
        let mut element = Element {
            node: Node::new_inherited(tag),
            tag,
            wide: Wide::default(),
            #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
            extra: GcRefCell::new(None),
            #[cfg(feature = "spidermonkey")]
            extra: Heap::default(),
            #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
            hidden: std::cell::RefCell::new(None),
        };
        element.set_proto_id(PrototypeList::ID::Element);
        element
    }

    /// The tag.
    pub fn tag(&self) -> &'static str {
        self.tag
    }

    /// The address that the alignment is read from.
    pub fn wide(&self) -> &Wide {
        &self.wide
    }

    /// The field that only an element reports.
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    pub fn extra(&self) -> &GcRefCell<Option<Dom<Node>>> {
        &self.extra
    }

    /// The field that only an element reports.
    #[cfg(feature = "spidermonkey")]
    pub fn extra(&self) -> &Heap<*mut JSObject> {
        &self.extra
    }

    /// The field that is not reported.
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    pub fn hidden(&self) -> &std::cell::RefCell<Option<Dom<Node>>> {
        &self.hidden
    }
}

/// A document, which derives from `Node` and holds its root element.
#[dom_struct]
pub struct Document {
    node: Node,
    #[no_trace = "a flag: empty under either engine"]
    loaded: Cell<bool>,
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    #[ignore_malloc_size_of = "a handle of the engine"]
    document_element: GcRefCell<Option<Dom<Element>>>,
}

impl Document {
    /// A document that is not loaded and has no root element. Its prototype id is that of
    /// `Document`.
    pub fn new_inherited(name: &'static str) -> Document {
        let mut document = Document {
            node: Node::new_inherited(name),
            loaded: Cell::new(false),
            #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
            document_element: GcRefCell::new(None),
        };
        document.set_proto_id(PrototypeList::ID::Document);
        document
    }

    /// Whether the document is loaded.
    pub fn loaded(&self) -> &Cell<bool> {
        &self.loaded
    }

    /// The root element.
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    pub fn document_element(&self) -> &GcRefCell<Option<Dom<Element>>> {
        &self.document_element
    }
}

/// The structs of the model are the ones that the generator writes `Inherits` for, as below. They are
/// here and not in a test because a test crate may implement neither side of them.
#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
mod inherits {
    use super::*;

    // `Inherits` is what the binding generator writes: for every pair of an interface and one of its
    // ancestors. Whether an object is an instance is the prototype id that its reflector holds.
    //
    // SAFETY (all four): each struct starts with the one it is `Inherits` of, at offset 0, which
    // `#[dom_struct]` asserts of its first field; and `is_instance` is true only for the ids of the
    // struct itself or of one that starts with it.
    #[expect(unsafe_code)]
    unsafe impl js::dom::Inherits<EventTarget> for Node {
        fn is_instance(parent: &EventTarget) -> bool {
            use PrototypeList::ID;
            matches!(id_of(parent), ID::Node | ID::Element | ID::Document)
        }
    }

    #[expect(unsafe_code)]
    unsafe impl js::dom::Inherits<Node> for Element {
        fn is_instance(parent: &Node) -> bool {
            id_of(parent) == PrototypeList::ID::Element
        }
    }

    #[expect(unsafe_code)]
    unsafe impl js::dom::Inherits<EventTarget> for Element {
        fn is_instance(parent: &EventTarget) -> bool {
            id_of(parent) == PrototypeList::ID::Element
        }
    }

    #[expect(unsafe_code)]
    unsafe impl js::dom::Inherits<Node> for Document {
        fn is_instance(parent: &Node) -> bool {
            id_of(parent) == PrototypeList::ID::Document
        }
    }

    /// The prototype id that an object says it has.
    fn id_of(object: &impl crate::DomObject) -> PrototypeList::ID {
        match object.reflector().proto_id() {
            id if id == PrototypeList::ID::EventTarget as u16 => PrototypeList::ID::EventTarget,
            id if id == PrototypeList::ID::Node as u16 => PrototypeList::ID::Node,
            id if id == PrototypeList::ID::Element as u16 => PrototypeList::ID::Element,
            id if id == PrototypeList::ID::Document as u16 => PrototypeList::ID::Document,
            other => panic!("{other} is not the id of a struct of the model"),
        }
    }
}
