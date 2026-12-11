// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The model: four DOM structs, written with `#[dom_struct]` and `#[derive(JSTraceable)]`, as the
//! scripting crates write them.
//!
//! - `EventTarget` starts with a `Reflector` and keeps the listeners that script registered. A
//!   listener is a JavaScript function in a `Heap`, the realm it was registered in, and a name.
//! - `Node` starts with an `EventTarget`. It links to its parent, its first child and its next
//!   sibling through `MutNullableDom`, as Servo's `Node` does, and has a name that a test reads of
//!   the collector's work (a "canary": it records its name when the allocation it sits in is
//!   freed).
//! - `Element` and `Document` each start with a `Node`. An element has a tag, attributes in a
//!   `DomRefCell`, and a handle that only elements have (`related`), so that a test can see that
//!   an element that is held as a `Dom<Node>` is traced as the element it is.
//!
//! What the macros do not write is here too: the bridge to the traits of `js::dom` (a safe trait
//! of the crate's root is what the macros implement, and `js::dom` has its own, `unsafe` ones),
//! and `Inherits`, which the binding generator writes in the real tree, for every pair of an
//! interface and one of its ancestors.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ptr::{self, NonNull};

use boa_engine::object::{JsObject, ObjectInitializer};
use boa_engine::property::Attribute;
use boa_engine::realm::Realm;
use boa_engine::{Context, JsResult, JsString, JsValue, js_string};
use dom_struct::dom_struct;
use js::dom::{DomRefCell, DomRoot, MaybeUnreflectedDom, MutNullableDom, wrap_object};
use js::jsapi::{Heap, JSObject};
use malloc_size_of_derive::MallocSizeOf;

use crate::script_bindings::codegen::PrototypeList::ID;
use crate::{DomObject, Reflector, script_bindings};

thread_local! {
    /// The names of the objects of this thread that have been freed.
    static DROPPED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records its name when the allocation it sits in is freed, which is what a test reads of the
/// collector's work. It holds no handle, and is not traceable, so a field of this type is
/// `#[no_trace]` with no reason.
pub struct Canary(String);

impl Drop for Canary {
    fn drop(&mut self) {
        // When a thread ends, the collector frees what is left while the thread's other state
        // is being destroyed, and the list may be gone by then.
        let _ = DROPPED.try_with(|dropped| dropped.borrow_mut().push(std::mem::take(&mut self.0)));
    }
}

/// Whether an object of this thread that was made with `name` has been freed.
#[must_use]
pub fn was_dropped(name: &str) -> bool {
    DROPPED.with(|dropped| dropped.borrow().iter().any(|dropped| dropped == name))
}

/// A listener that script registered: a function of its realm, held in a `Heap` as SpiderMonkey
/// code holds one.
#[derive(JSTraceable)]
pub struct Listener {
    #[no_trace = "a name: empty under the engine"]
    kind: String,
    callback: Heap<*mut JSObject>,
    /// The realm that registered it, which the function is called in.
    realm: Realm,
}

/// The function that a `Heap` holds.
#[expect(unsafe_code)]
fn function_of(heap: &Heap<*mut JSObject>) -> JsObject {
    let pointer = NonNull::new(heap.get()).expect("a listener has a function");
    // SAFETY: the `Heap` holds a counted handle to the object's box, so the object is alive.
    unsafe { js::interop::pointer_to_object(pointer) }
}

/// An event target: what holds the listeners.
#[dom_struct]
pub struct EventTarget {
    reflector_: Reflector,
    #[ignore_malloc_size_of = "handles of the engine"]
    listeners: DomRefCell<Vec<Listener>>,
}

impl EventTarget {
    /// A target with no listener.
    #[must_use]
    pub fn new_inherited() -> EventTarget {
        EventTarget {
            reflector_: Reflector::default(),
            listeners: DomRefCell::new(Vec::new()),
        }
    }

    /// Registers `callback`, a function of the current realm, for events of `kind`. This is what
    /// `addEventListener` does when script calls it: the function is held in a `Heap`, in the
    /// target, and nowhere else.
    pub fn add_listener(&self, kind: &str, callback: &JsObject, context: &mut Context) {
        let slot = Heap::default();
        slot.set(js::interop::object_to_pointer_in(context, callback));
        self.listeners.borrow_mut().push(Listener {
            kind: kind.to_owned(),
            callback: slot,
            realm: context.realm().clone(),
        });
    }

    /// How many listeners are registered for `kind`.
    #[must_use]
    pub fn listener_count(&self, kind: &str) -> usize {
        self.listeners
            .borrow()
            .iter()
            .filter(|listener| listener.kind == kind)
            .count()
    }

    /// Calls every listener of `kind`, in the order they were registered, each in the realm that
    /// registered it, with `this` the target's wrapper in that realm and an event object that has
    /// the two properties `type` and `detail`. Returns the number of listeners called, and stops
    /// at the first one that throws.
    ///
    /// The list is copied before anything is called, and no borrow is held while script runs: a
    /// listener may add a listener, and a collection may run in it.
    ///
    /// # Errors
    /// What a listener throws.
    pub fn dispatch(&self, kind: &str, detail: &JsValue, context: &mut Context) -> JsResult<usize> {
        let calls: Vec<(JsObject, Realm)> = self
            .listeners
            .borrow()
            .iter()
            .filter(|listener| listener.kind == kind)
            .map(|listener| (function_of(&listener.callback), listener.realm.clone()))
            .collect();
        let mut called = 0;
        for (function, realm) in calls {
            let before = context.enter_realm(realm);
            let result = self.call(&function, kind, detail, context);
            context.enter_realm(before);
            result?;
            called += 1;
        }
        Ok(called)
    }

    fn call(
        &self,
        function: &JsObject,
        kind: &str,
        detail: &JsValue,
        context: &mut Context,
    ) -> JsResult<()> {
        let this = wrap_object(self, context);
        let event = ObjectInitializer::new(context)
            .property(js_string!("type"), JsString::from(kind), Attribute::all())
            .property(js_string!("detail"), detail.clone(), Attribute::all())
            .build();
        function.call(&this.into(), &[event.into()], context)?;
        Ok(())
    }
}

/// A node, with the links that Servo's `Node` has (its parent, its first child and its next
/// sibling), and a canary.
#[dom_struct]
pub struct Node {
    event_target: EventTarget,
    #[no_trace]
    #[ignore_malloc_size_of = "a name"]
    canary: Canary,
    #[ignore_malloc_size_of = "handles of the engine"]
    parent: MutNullableDom<Node>,
    #[ignore_malloc_size_of = "handles of the engine"]
    first_child: MutNullableDom<Node>,
    #[ignore_malloc_size_of = "handles of the engine"]
    next_sibling: MutNullableDom<Node>,
    #[no_trace = "a count: empty under the engine"]
    #[ignore_malloc_size_of = "a count"]
    ticks: Cell<u32>,
}

impl Node {
    /// A node with no links. `name` is what its canary says when it is freed.
    #[must_use]
    pub fn new_inherited(name: &str) -> Node {
        Node {
            event_target: EventTarget::new_inherited(),
            canary: Canary(name.to_owned()),
            parent: MutNullableDom::new(None),
            first_child: MutNullableDom::new(None),
            next_sibling: MutNullableDom::new(None),
            ticks: Cell::new(0),
        }
    }

    /// A plain node, in the collector, as a root.
    #[must_use]
    pub fn new(name: &str) -> DomRoot<Node> {
        MaybeUnreflectedDom::from_box(Box::new(Node::new_inherited(name))).into_root()
    }

    /// The name that the node was made with.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.canary.0
    }

    /// The target that this node starts with.
    #[must_use]
    pub fn event_target(&self) -> &EventTarget {
        &self.event_target
    }

    /// The parent, if the node has one.
    #[must_use]
    pub fn parent_node(&self) -> Option<DomRoot<Node>> {
        self.parent.get()
    }

    /// The first child, if the node has one.
    #[must_use]
    pub fn first_child(&self) -> Option<DomRoot<Node>> {
        self.first_child.get()
    }

    /// The next sibling, if the node has one.
    #[must_use]
    pub fn next_sibling(&self) -> Option<DomRoot<Node>> {
        self.next_sibling.get()
    }

    /// The number of children.
    #[must_use]
    pub fn child_count(&self) -> usize {
        let mut count = 0;
        let mut child = self.first_child();
        while let Some(node) = child {
            count += 1;
            child = node.next_sibling();
        }
        count
    }

    /// Makes `child` the last child of this node.
    ///
    /// # Panics
    /// If `child` has a parent already.
    pub fn append_child(&self, child: &Node) {
        assert!(child.parent.get().is_none(), "the child has a parent");
        child.parent.set(Some(self));
        match self.first_child.get() {
            None => self.first_child.set(Some(child)),
            Some(mut last) => {
                while let Some(next) = last.next_sibling.get() {
                    last = next;
                }
                last.next_sibling.set(Some(child));
            },
        }
    }

    /// Takes `child` out of this node, with the subtree under it. Returns false if it is not a
    /// child of this node.
    pub fn remove_child(&self, child: &Node) -> bool {
        if !child
            .parent
            .get()
            .is_some_and(|parent| ptr::eq(&*parent, self))
        {
            return false;
        }
        let next = child.next_sibling.get();
        let Some(first) = self.first_child.get() else {
            return false;
        };
        if ptr::eq(&*first, child) {
            self.first_child.set(next.as_deref());
        } else {
            let mut previous = first;
            loop {
                match previous.next_sibling.get() {
                    Some(node) if ptr::eq(&*node, child) => {
                        previous.next_sibling.set(next.as_deref());
                        break;
                    },
                    Some(node) => previous = node,
                    None => return false,
                }
            }
        }
        child.parent.clear();
        child.next_sibling.clear();
        true
    }

    /// Counts one run of a job that a native method queued (`page.rs`).
    pub fn tick(&self) {
        self.ticks.set(self.ticks.get() + 1);
    }

    /// How many times [`Node::tick`] was called.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        self.ticks.get()
    }
}

/// An element: a node with a tag and attributes, and a handle that only elements have.
#[dom_struct]
pub struct Element {
    node: Node,
    #[no_trace = "a name: empty under the engine"]
    #[ignore_malloc_size_of = "a name"]
    tag: String,
    #[ignore_malloc_size_of = "a map of names"]
    attributes: DomRefCell<BTreeMap<String, String>>,
    /// What only an `Element` reports to the collector.
    #[ignore_malloc_size_of = "handles of the engine"]
    related: MutNullableDom<Element>,
}

impl Element {
    /// An element with no links. `name` is what its canary says when it is freed.
    #[must_use]
    pub fn new_inherited(tag: &str, name: &str) -> Element {
        Element {
            node: Node::new_inherited(name),
            tag: tag.to_owned(),
            attributes: DomRefCell::new(BTreeMap::new()),
            related: MutNullableDom::new(None),
        }
    }

    /// An element, in the collector, as a root.
    #[must_use]
    pub fn new(tag: &str, name: &str) -> DomRoot<Element> {
        MaybeUnreflectedDom::from_box(Box::new(Element::new_inherited(tag, name))).into_root()
    }

    /// The tag.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// The value of an attribute.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<String> {
        self.attributes.borrow().get(name).cloned()
    }

    /// Sets an attribute.
    pub fn set_attribute(&self, name: &str, value: &str) {
        self.attributes
            .borrow_mut()
            .insert(name.to_owned(), value.to_owned());
    }

    /// The element that this one is related to, which only this element keeps alive.
    #[must_use]
    pub fn related(&self) -> Option<DomRoot<Element>> {
        self.related.get()
    }

    /// Sets the related element.
    pub fn set_related(&self, element: Option<&Element>) {
        self.related.set(element);
    }
}

/// A document, which starts with a node.
#[dom_struct]
pub struct Document {
    node: Node,
}

impl Document {
    /// A document with no children. `name` is what its canary says when it is freed.
    #[must_use]
    pub fn new_inherited(name: &str) -> Document {
        Document {
            node: Node::new_inherited(name),
        }
    }

    /// A document, in the collector, as a root.
    #[must_use]
    pub fn new(name: &str) -> DomRoot<Document> {
        MaybeUnreflectedDom::from_box(Box::new(Document::new_inherited(name))).into_root()
    }
}

// What the structs need of `js::dom`, which has its own traits (`unsafe` ones, with the table of
// which prototype ids derive from which). `script_bindings` will write the same in milestone 3.
macro_rules! bridge {
    ($ty:ident: $($derived:ident),+) => {
        // SAFETY: the struct is `#[repr(C)]` and starts with the reflector (through its parent, if
        // it has one), which `#[dom_struct]` asserts; `derives` lists the ids of the struct and of
        // every struct that starts with it, and nothing else.
        #[expect(unsafe_code)]
        unsafe impl js::dom::DomObject for $ty {
            type ReflectorType = ();

            fn reflector(&self) -> &js::dom::Reflector<()> {
                crate::DomObject::reflector(self).inner()
            }

            fn derives(proto_id: u16) -> bool {
                [$(ID::$derived as u16),+].contains(&proto_id)
            }
        }

        impl js::dom::HasPrototype for $ty {
            const PROTOTYPE_ID: u16 = ID::$ty as u16;
        }

        impl js::dom::PrototypeInitializer for $ty {
            fn set_proto_id(&mut self, id: u16) {
                script_bindings::reflector::PrototypeInitializer::set_proto_id(
                    self,
                    ID::from_u16(id),
                );
            }
        }
    };
}

bridge!(EventTarget: EventTarget, Node, Element, Document);
bridge!(Node: Node, Element, Document);
bridge!(Element: Element);
bridge!(Document: Document);

/// The prototype id that an object says it has.
fn id_of(object: &impl DomObject) -> ID {
    ID::from_u16(object.reflector().inner().proto_id())
}

// `Inherits` is what the binding generator writes: for every pair of an interface and one of its
// ancestors. Whether an object is an instance is the prototype id that its reflector holds.
//
// SAFETY (all five): each struct starts with the one it is `Inherits` of, at offset 0, which
// `#[dom_struct]` asserts of its first field; and `is_instance` is true only for the ids of the
// struct itself or of one that starts with it.
#[expect(unsafe_code)]
unsafe impl js::dom::Inherits<EventTarget> for Node {
    fn is_instance(parent: &EventTarget) -> bool {
        matches!(id_of(parent), ID::Node | ID::Element | ID::Document)
    }
}

#[expect(unsafe_code)]
unsafe impl js::dom::Inherits<Node> for Element {
    fn is_instance(parent: &Node) -> bool {
        id_of(parent) == ID::Element
    }
}

#[expect(unsafe_code)]
unsafe impl js::dom::Inherits<EventTarget> for Element {
    fn is_instance(parent: &EventTarget) -> bool {
        id_of(parent) == ID::Element
    }
}

#[expect(unsafe_code)]
unsafe impl js::dom::Inherits<Node> for Document {
    fn is_instance(parent: &Node) -> bool {
        id_of(parent) == ID::Document
    }
}

#[expect(unsafe_code)]
unsafe impl js::dom::Inherits<EventTarget> for Document {
    fn is_instance(parent: &EventTarget) -> bool {
        id_of(parent) == ID::Document
    }
}
