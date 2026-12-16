// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trial's checks as unit tests (issue 16 of `docs/design/boa-swap/milestone-2.md`): one
//! test for each of the seven areas that the phase 0 trial covered, named for the area.
//! `docs/design/boa-swap/trial-checks.md` says for each which of the probe's 16 checks it
//! repeats and what it adds.
//!
//! The model is `preck_dom_trial::model` (an event target, a node, an element and a document,
//! written with the real macros) and the page around it is `preck_dom_trial::page` (a Boa
//! context with a job executor and host hooks of ours, a realm for each world, and the natives
//! that script calls). Script is evaluated in a world with `Page::eval` and `Page::check`; what
//! Rust does to the model (a dispatch, a change of the tree) is written in Rust.
//!
//! Every test runs on a thread of its own, with a collector and a count of its own, and ends by
//! the thread's orderly shutdown (issue 14): the test fails if a DOM object or a wrapper is
//! alive after it, and names the type of each.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]
#![deny(unsafe_code)]

use std::ptr;

use boa_engine::gc::{Trace, control, force_collect};
use boa_engine::object::JsObject;
use boa_engine::{JsString, JsValue, js_string};
use js::dom::{
    DomRoot, collect_at_every_allocation, live_wrappers, testing, unwrap_dom, unwrap_dom_value,
    wrap, wrap_object, wrapper_world,
};
use preck_dom_trial::HasParent;
use preck_dom_trial::model::{Document, Element, EventTarget, Node, was_dropped};
use preck_dom_trial::page::{Operation, Page, Rejection, ticked};

/// Runs `test` on a thread of its own, and then shuts the thread down and checks that no DOM
/// object and no wrapper is left alive.
#[track_caller]
fn on_a_thread_of_its_own(test: impl FnOnce() + Send + 'static) {
    let report = testing::on_a_thread_of_its_own(test);
    assert_eq!(report.live_objects, Some(0), "{report}");
    assert_eq!(report.live_wrappers, Some(0), "{report}");
}

/// The address of the allocation that a value is in, as bytes, to compare the handles of
/// different types (a handle dereferences to the value).
fn address<T: Trace + 'static>(object: &T) -> *const u8 {
    ptr::from_ref::<T>(object).cast()
}

fn names_dropped(names: &[&str]) -> Vec<bool> {
    names.iter().map(|name| was_dropped(name)).collect()
}

// --- Inheritance -----------------------------------------------------------------------------

/// Upcast and downcast through three levels (an element is a node, which is an event target); a
/// handle that is held as a `Node` and is traced as the `Element` it is; and a method that is
/// resolved on a parent's prototype from a child's wrapper.
///
/// Repeats probe checks 11 and 12 (an object held only through a reference to its parent type is
/// still traced as what it is; a reference to a node can be read as its element), on the four
/// structs of the macros and on a chain of three levels, which the probe did not have; adds the
/// parent's prototype in script.
#[test]
fn inheritance() {
    on_a_thread_of_its_own(|| {
        // Up, by two steps and by one, and down again.
        let element = Element::new("div", "inheritance-div");
        let node: DomRoot<Node> = DomRoot::upcast(element.clone());
        let target: DomRoot<EventTarget> = DomRoot::upcast(node.clone());
        let direct: DomRoot<EventTarget> = DomRoot::upcast(element.clone());
        assert!(target == direct);
        // One allocation, seen as three types.
        assert_eq!(address(&*element), address(&*node));
        assert_eq!(address(&*node), address(&*target));
        let as_node = DomRoot::downcast::<Node>(target.clone()).expect("an element is a node");
        let back = DomRoot::downcast::<Element>(as_node).expect("and it is an element");
        assert!(back == element);

        // Not what it is not.
        let plain = Node::new("inheritance-plain");
        let document = Document::new("inheritance-document");
        let document_node: DomRoot<Node> = DomRoot::upcast(document.clone());
        assert!(DomRoot::downcast::<Element>(plain.clone()).is_none());
        assert!(DomRoot::downcast::<Element>(document_node.clone()).is_none());
        assert!(DomRoot::downcast::<Document>(document_node).is_some());
        let plain_target: DomRoot<EventTarget> = DomRoot::upcast(plain);
        assert!(DomRoot::downcast::<Element>(plain_target.clone()).is_none());
        assert!(DomRoot::downcast::<Node>(plain_target).is_some());

        // An element held only as a node is traced as the element it is: what it alone holds
        // (`related`) is alive after a collection.
        let body = Element::new("body", "inheritance-body");
        let paragraph = Element::new("p", "inheritance-p");
        let related = Element::new("span", "inheritance-related");
        paragraph.set_related(Some(&related));
        body.as_parent().append_child(paragraph.as_parent());
        drop(paragraph);
        drop(related);
        force_collect();
        assert_eq!(
            names_dropped(&["inheritance-p", "inheritance-related"]),
            [false, false]
        );
        let child = body.as_parent().first_child().expect("the body's child");
        let paragraph = DomRoot::downcast::<Element>(child).expect("the child is an element");
        assert_eq!(
            paragraph.related().expect("held by the element").tag(),
            "span"
        );
        assert!(body.as_parent().remove_child(paragraph.as_parent()));
        drop(paragraph);
        force_collect();
        assert_eq!(
            names_dropped(&["inheritance-p", "inheritance-related"]),
            [true, true]
        );

        // A method on a parent's prototype, from a child's wrapper: `addEventListener` is on the
        // event target's prototype, two levels above an element's.
        let mut page = Page::new(1);
        assert!(page.check(
            0,
            "var e = createElement('div', 'inheritance-wrapper');\
             var p1 = Object.getPrototypeOf(e), p2 = Object.getPrototypeOf(p1),\
                 p3 = Object.getPrototypeOf(p2);\
             p1 === ElementPrototype && p2 === NodePrototype && p3 === EventTargetPrototype\
             && !e.hasOwnProperty('addEventListener') && !p1.hasOwnProperty('addEventListener')\
             && !p2.hasOwnProperty('addEventListener') && p3.hasOwnProperty('addEventListener')\
             && typeof e.firstChild === 'object'"
        ));
        assert!(page.check(
            0,
            "e.addEventListener('x', function () {}); e.listenerCount('x') === 1\
             && getDocument().listenerCount('x') === 0"
        ));
        // The method wants an event target, and a plain object is not one.
        assert!(page.check(
            0,
            "(function () {\
                try { EventTargetPrototype.addEventListener.call({}, 'x', function () {}); }\
                catch (error) { return error instanceof TypeError; }\
                return false;\
             })()"
        ));
        // From Rust, the wrapper of an element reads as each of its ancestors, and not as what it
        // is not; the wrapper of the document is a node and no element.
        let wrapper = page.eval(0, "e");
        assert!(unwrap_dom_value::<EventTarget>(&wrapper).is_some());
        assert!(unwrap_dom_value::<Node>(&wrapper).is_some());
        assert!(unwrap_dom_value::<Element>(&wrapper).is_some());
        assert!(unwrap_dom_value::<Document>(&wrapper).is_none());
        let wrapper = page.eval(0, "getDocument()");
        assert!(unwrap_dom_value::<EventTarget>(&wrapper).is_some());
        assert!(unwrap_dom_value::<Node>(&wrapper).is_some());
        assert!(unwrap_dom_value::<Element>(&wrapper).is_none());
        assert!(unwrap_dom_value::<Document>(&wrapper).is_some());
    });
}

// --- Wrapper identity ------------------------------------------------------------------------

/// The same DOM object gives the same wrapper, from script and from Rust, and across a
/// collection, with what script put on it.
///
/// Repeats probe checks 1 and 7 (the same object, the same wrapper; a wrapper that script no
/// longer holds keeps its properties while its DOM object lives); adds the same from Rust, for an
/// object that Rust made and wrapped first.
#[test]
fn wrapper_identity() {
    on_a_thread_of_its_own(|| {
        let mut page = Page::new(1);
        assert!(page.check(0, "getDocument() === getDocument()"));
        page.eval(
            0,
            "var d = createElement('div', 'identity-div'); getDocument().appendChild(d);\
             d.mark = 7; d = undefined;",
        );
        let before = page
            .eval(0, "getDocument().firstChild")
            .as_object()
            .expect("an object");
        // Nothing in script holds the wrapper now; the DOM object does.
        force_collect();
        let after = page
            .eval(0, "getDocument().firstChild")
            .as_object()
            .expect("an object");
        assert!(JsObject::equals(&before, &after));
        assert!(page.check(0, "getDocument().firstChild.mark === 7"));
        assert!(!was_dropped("identity-div"));

        // From Rust, whatever calls ask: the same wrapper, and the one script has.
        let element = unwrap_dom::<Element>(&after).expect("the wrapper of an element");
        let (first, second, object) = page.run(0, |context| {
            (
                wrap(&*element, context),
                wrap(&*element, context),
                wrap_object(&*element, context),
            )
        });
        assert_eq!(first, second);
        assert!(JsObject::equals(&object, &before));
        assert_eq!(wrapper_world(&before), Some(0));

        // An object that Rust made, wrapped by Rust first, with a property set from Rust. The
        // wrapper is dropped here and a collection runs: it is the same wrapper afterwards.
        let made = Element::new("span", "identity-span");
        let pointer = page.run(0, |context| {
            let wrapper = wrap_object(&*made, context);
            wrapper
                .set(js_string!("mark"), 9, true, context)
                .expect("a property can be set");
            wrap(&*made, context)
        });
        force_collect();
        let (again, mark) = page.run(0, |context| {
            let wrapper = wrap_object(&*made, context);
            let mark = wrapper
                .get(js_string!("mark"), context)
                .expect("a property can be read");
            (wrap(&*made, context), mark)
        });
        assert_eq!(pointer, again);
        assert_eq!(mark.as_number(), Some(9.0));
        assert!(!was_dropped("identity-span"));
        // Script gets the same wrapper for the same object.
        let wrapper = page.run(0, |context| wrap_object(&*made, context));
        page.set_global(0, "made", wrapper);
        assert!(page.check(0, "made.mark === 9 && made === made"));
    });
}

// --- Events ----------------------------------------------------------------------------------

/// A listener that script registers (a function, held in a `Heap` in the target) is called by a
/// dispatch written in Rust, with `this` and the argument right; it survives collections while
/// nothing but the target holds it; and it is freed with the target.
///
/// Repeats probe check 10 (with no reference left, the object and what it holds are freed) for a
/// function that a `Heap` holds; adds the listener, the dispatch and `this`.
#[test]
fn events() {
    on_a_thread_of_its_own(|| {
        let mut page = Page::new(1);
        // The listener is a function that holds an element of its own (`marker`), so that its
        // being alive can be read from the element's canary. Nothing in script keeps it after
        // this: the only reference is the target's `Heap`.
        page.eval(
            0,
            "globalThis.seen = [];\
             globalThis.target = createElement('div', 'events-target');\
             (function () {\
                 var listener = function (event) {\
                     seen[seen.length] = [this === target, event.type, event.detail];\
                 };\
                 listener.marker = createElement('i', 'events-marker');\
                 target.addEventListener('ping', listener);\
             })();\
             undefined",
        );
        let wrapper = page.eval(0, "target");
        let target = unwrap_dom_value::<EventTarget>(&wrapper).expect("the target");
        assert_eq!(target.listener_count("ping"), 1);

        // A dispatch written in Rust: `this` is the target's wrapper, the argument is the event.
        let called = page.run(0, |context| {
            target
                .dispatch("ping", &JsValue::from(42), context)
                .expect("the listener runs")
        });
        assert_eq!(called, 1);
        assert!(page.check(
            0,
            "seen.length === 1 && seen[0][0] === true && seen[0][1] === 'ping' && seen[0][2] === 42"
        ));
        // Another kind of event has no listener.
        let called = page.run(0, |context| {
            target
                .dispatch("pong", &JsValue::undefined(), context)
                .expect("nothing runs")
        });
        assert_eq!(called, 0);

        // Collections, with the function held by the `Heap` and nothing else: it still runs, and
        // what it holds is still alive.
        force_collect();
        force_collect();
        assert!(!was_dropped("events-marker"));
        let called = page.run(0, |context| {
            target
                .dispatch("ping", &JsValue::from(JsString::from("again")), context)
                .expect("the listener runs after a collection")
        });
        assert_eq!(called, 1);
        assert!(page.check(
            0,
            "seen.length === 2 && seen[1][0] === true && seen[1][2] === 'again'"
        ));

        // Freed with the target: the function, and so the element that it holds.
        page.eval(0, "delete globalThis.target; undefined");
        drop(wrapper);
        force_collect();
        assert!(
            !was_dropped("events-target"),
            "the Rust handle still holds it"
        );
        drop(target);
        force_collect();
        assert_eq!(
            names_dropped(&["events-target", "events-marker"]),
            [true, true]
        );
    });
}

// --- Collection ------------------------------------------------------------------------------

/// A mixed tree (a document, elements, a plain node and a text, with wrappers on some, a
/// listener and a property that holds an element), built from Rust and from script, partly
/// detached and collected: what is detached is freed, with its wrappers, and what is attached is
/// not; and then all of it is freed.
///
/// `stress` turns on the mode that collects at every allocation (issue 15) after the page is
/// built, so that every allocation of the test, the tree's included, runs a collection.
fn collect_a_mixed_tree(stress: bool) {
    on_a_thread_of_its_own(move || {
        let mut page = Page::new(1);
        let collections = control::collections();
        if stress {
            collect_at_every_allocation(true);
        }

        let document = page.document().clone();
        let html = Element::new("html", "tree-html");
        let head = Element::new("head", "tree-head");
        let body = Element::new("body", "tree-body");
        let div = Element::new("div", "tree-div");
        let text = Node::new("tree-div-text");
        let span = Element::new("span", "tree-div-span");
        let paragraph = Element::new("p", "tree-paragraph");
        let note = Node::new("tree-note");
        document.as_parent().append_child(html.as_parent());
        html.as_parent().append_child(head.as_parent());
        html.as_parent().append_child(body.as_parent());
        body.as_parent().append_child(div.as_parent());
        div.as_parent().append_child(&text);
        div.as_parent().append_child(span.as_parent());
        body.as_parent().append_child(paragraph.as_parent());
        body.as_parent().append_child(&note);
        assert_eq!(body.as_parent().child_count(), 3);

        // Wrappers, from Rust, on one element that stays and one that goes; each has a listener
        // and a property that holds an element of its own.
        let wrapper = page.run(0, |context| wrap_object(&*paragraph, context));
        page.set_global(0, "p", wrapper);
        let wrapper = page.run(0, |context| wrap_object(&*div, context));
        page.set_global(0, "d", wrapper);
        page.eval(
            0,
            "p.addEventListener('go', function () {});\
             p.keep = createElement('i', 'tree-paragraph-keep');\
             d.addEventListener('go', function () {});\
             d.keep = createElement('i', 'tree-div-keep');\
             delete globalThis.d; undefined",
        );

        // Everything is held.
        force_collect();
        let everything = [
            "tree-html",
            "tree-head",
            "tree-body",
            "tree-div",
            "tree-div-text",
            "tree-div-span",
            "tree-paragraph",
            "tree-note",
            "tree-paragraph-keep",
            "tree-div-keep",
        ];
        assert!(names_dropped(&everything).iter().all(|dropped| !dropped));

        // Detach a subtree: the div, with its text, its span and what it holds.
        assert!(body.as_parent().remove_child(div.as_parent()));
        drop(div);
        drop(text);
        drop(span);
        force_collect();
        assert_eq!(
            names_dropped(&everything),
            [
                false, false, false, true, true, true, false, false, false, true
            ]
        );
        assert_eq!(body.as_parent().child_count(), 2);

        // The rest: out of the document, with the Rust handles gone. The paragraph is held by the
        // script's `p`, and holds its parent, so the body and the html stay with it.
        assert!(document.as_parent().remove_child(html.as_parent()));
        drop((html, head, body, paragraph, note));
        force_collect();
        assert_eq!(
            names_dropped(&everything[..3]),
            [false, false, false],
            "the paragraph's wrapper holds the paragraph, which holds its parent"
        );
        assert_eq!(
            names_dropped(&["tree-note", "tree-head"]),
            [false, false],
            "the siblings are held through the parent's links"
        );
        page.eval(0, "p = undefined; undefined");
        force_collect();
        assert!(names_dropped(&everything).iter().all(|dropped| *dropped));

        if stress {
            // Nodes, elements and documents: at least one collection for each of the 10 objects
            // that the test made, and the wrappers and the objects of script besides.
            assert!(control::collections() >= collections + 10);
        }
    });
}

/// The mixed tree, collected where the test asks.
#[test]
fn collection() {
    collect_a_mixed_tree(false);
}

/// The same tree under stress (issue 15): a collection runs at every allocation.
#[test]
fn collection_at_every_allocation() {
    collect_a_mixed_tree(true);
}

// --- Jobs ------------------------------------------------------------------------------------

/// A promise job queued from a native method runs at the checkpoint, through the job executor of
/// ours, and holds what it captured until then; an unhandled rejection reaches the host hook.
///
/// Not a check of the probe, which had no jobs; the probe's `nojit` ran a promise job under the
/// ban of machine code, which `preck/js/tests/no_new_machine_code.rs` repeats.
#[test]
fn jobs() {
    on_a_thread_of_its_own(|| {
        let mut page = Page::new(1);

        // The node is held by the job and nothing else; the job has not run.
        page.eval(0, "createElement('i', 'jobs-target').tick(); undefined");
        assert_eq!(page.jobs.pending(), 1);
        assert_eq!(page.jobs.ran(), 0);
        assert!(ticked().is_empty());
        force_collect();
        assert!(!was_dropped("jobs-target"), "the queued job holds the node");

        // The checkpoint runs it, through the executor of ours.
        page.run_jobs();
        assert_eq!(page.jobs.pending(), 0);
        assert_eq!(page.jobs.ran(), 1);
        assert_eq!(ticked(), ["jobs-target"]);
        force_collect();
        assert!(
            was_dropped("jobs-target"),
            "the job is done, and so is the node"
        );

        // The jobs of script itself go through the same executor, in order, and a job that is
        // queued by a job runs at the same checkpoint.
        let enqueued = page.jobs.enqueued();
        page.eval(
            0,
            "globalThis.order = [];\
             Promise.resolve(1).then(function () { order[order.length] = 'script'; });\
             getDocument().tick().then(function () { order[order.length] = 'after-tick'; });\
             order[order.length] = 'sync'; undefined",
        );
        assert_eq!(page.jobs.pending(), 2);
        assert!(page.check(0, "order.length === 1 && getDocument().ticks === 0"));
        page.run_jobs();
        assert_eq!(page.jobs.enqueued(), enqueued + 3);
        assert_eq!(page.jobs.pending(), 0);
        assert!(page.check(
            0,
            "order.join() === 'sync,script,after-tick' && getDocument().ticks === 1"
        ));
        assert_eq!(page.document().as_parent().ticks(), 1);

        // Rejections: the host's hook hears of one that has no handler, and of the handler that
        // comes later, and of one that never gets one.
        page.eval(
            0,
            "globalThis.kept = getDocument().fail('jobs-kept'); undefined",
        );
        assert_eq!(
            page.hooks.log(),
            [Rejection {
                operation: Operation::Reject,
                reason: "Error: jobs-kept".to_owned(),
            }]
        );
        page.eval(0, "kept.catch(function () {}); undefined");
        assert_eq!(
            page.hooks.log(),
            [
                Rejection {
                    operation: Operation::Reject,
                    reason: "Error: jobs-kept".to_owned(),
                },
                Rejection {
                    operation: Operation::Handle,
                    reason: "Error: jobs-kept".to_owned(),
                },
            ]
        );
        assert!(page.hooks.unhandled().is_empty());
        page.eval(
            0,
            "getDocument().fail('jobs-lost'); Promise.reject(new Error('jobs-script')); undefined",
        );
        assert_eq!(
            page.hooks.unhandled(),
            ["Error: jobs-lost", "Error: jobs-script"]
        );
        page.run_jobs();
    });
}

// --- Realms ----------------------------------------------------------------------------------

/// Three worlds on one model, one document: one wrapper for each, the same within a world and
/// different across worlds; properties, globals and patched prototypes not shared; a change of the
/// DOM seen in all; and a dispatch from Rust that calls the listener of each world in its own
/// realm, with the wrapper of that world as `this`.
///
/// Repeats probe checks 1 to 6 (and 2, 3 for a third world, which the probe did not have); adds
/// the listeners of the worlds and the dispatch.
#[test]
fn realms() {
    on_a_thread_of_its_own(|| {
        let mut page = Page::new(3);
        let document = page.document().clone();

        // Within a world, the same wrapper; across worlds, different ones, of one DOM object.
        for world in 0..3 {
            assert!(page.check(world, "getDocument() === getDocument()"));
        }
        let wrappers: Vec<JsObject> = (0..3)
            .map(|world| page.run(world, |context| wrap_object(&*document, context)))
            .collect();
        for (number, wrapper) in (0u32..).zip(&wrappers) {
            assert_eq!(wrapper_world(wrapper), Some(number));
            assert!(unwrap_dom::<Document>(wrapper).expect("a document") == document);
        }
        assert!(!JsObject::equals(&wrappers[0], &wrappers[1]));
        assert!(!JsObject::equals(&wrappers[0], &wrappers[2]));
        assert!(!JsObject::equals(&wrappers[1], &wrappers[2]));
        assert_eq!(live_wrappers(), Some(3));

        // A listener in each world, on the one document.
        for world in 0..3 {
            page.eval(
                world,
                "globalThis.log = [];\
                 getDocument().addEventListener('go', function (event) {\
                     log[log.length] = [this === getDocument(), event.type, event.detail];\
                 }); undefined",
            );
        }
        let target: DomRoot<EventTarget> = DomRoot::upcast(document.clone());
        assert_eq!(target.listener_count("go"), 3);
        // Dispatched from the page world: each listener runs in the realm that registered it.
        let called = page.run(0, |context| {
            target
                .dispatch("go", &JsValue::from(5), context)
                .expect("the listeners run")
        });
        assert_eq!(called, 3);
        for world in 0..3 {
            assert!(
                page.check(
                    world,
                    "log.length === 1 && log[0][0] === true && log[0][1] === 'go' && log[0][2] === 5"
                ),
                "the listener of world {world}"
            );
        }

        // Properties and globals are not shared.
        page.eval(
            0,
            "getDocument().secret = 'page data'; globalThis.leak = 1; undefined",
        );
        for world in 1..3 {
            assert!(page.check(
                world,
                "typeof getDocument().secret === 'undefined' && typeof leak === 'undefined'"
            ));
        }
        // Patching the prototypes of the page does not reach the other worlds.
        page.eval(
            0,
            "NodePrototype.appendChild = function () { throw new Error('patched by the page'); };\
             Object.prototype.polluted = true; Array.prototype.map = null; undefined",
        );
        assert!(page.check(
            2,
            "var d = createElement('div', 'realms-div'); getDocument().appendChild(d);\
             typeof ({}).polluted === 'undefined' && typeof [].map === 'function'\
             && getDocument().firstChild === d"
        ));
        assert!(page.check(0, "typeof ({}).polluted !== 'undefined' && [].map === null"));
        // A change of the DOM made in one world is seen in the others, and by Rust.
        assert!(page.check(1, "getDocument().firstChild.tagName === 'div'"));
        assert!(page.check(
            0,
            "getDocument().firstChild.tagName === 'div' && getDocument().firstChild !== undefined"
        ));
        let first = document.as_parent().first_child().expect("the div");
        assert_eq!(first.name(), "realms-div");
    });
}

// --- Proxies ---------------------------------------------------------------------------------

/// A `JsProxyBuilder` with traps written in Rust, around the wrapper of an element: a trap reads
/// the element through the wrapper's handle, one writes through it, a method called on the proxy
/// is refused as it is in a browser, and the proxy keeps the element alive and lets it go.
///
/// Not a check of the probe.
#[test]
fn proxies() {
    on_a_thread_of_its_own(|| {
        let mut page = Page::new(1);
        page.eval(
            0,
            "var el = createElement('div', 'proxy-div');\
             var child = createElement('b', 'proxy-child'); el.appendChild(child);\
             var p = proxyOf(el); undefined",
        );
        // Read through the handle: the tag is in capitals (the wrapper's own getter says it as
        // it is), and `childCount` is a property that only the trap has.
        assert!(page.check(0, "p.tagName === 'DIV' && el.tagName === 'div'"));
        assert!(page.check(
            0,
            "p.childCount === 1 && typeof el.childCount === 'undefined'"
        ));
        assert!(page.check(
            0,
            "('tagName' in p) && ('childCount' in p) && (('nope' in p) === false)"
        ));
        // Anything else is what the wrapper says.
        assert!(page.check(
            0,
            "p.nope === undefined && p.appendChild === NodePrototype.appendChild"
        ));
        // Written through the handle.
        assert!(page.check(0, "p.id = 'x'; el.getAttribute('id') === 'x'"));
        // The proxy is not the wrapper, and a method of the DOM called on it is refused.
        assert!(page.check(
            0,
            "p !== el && (function () {\
                 try { p.getAttribute('id'); } catch (error) { return error instanceof TypeError; }\
                 return false;\
             })()"
        ));
        // Rust sees what the trap wrote, and the trap sees what Rust does to the tree.
        let wrapper = page.eval(0, "el");
        let element = unwrap_dom_value::<Element>(&wrapper).expect("the element");
        assert_eq!(element.attribute("id").as_deref(), Some("x"));
        let text = Node::new("proxy-text");
        element.as_parent().append_child(&text);
        assert!(page.check(0, "p.childCount === 2"));
        drop(text);

        // The proxy's target is the wrapper, and the wrapper holds the element: with every other
        // reference gone, the proxy keeps it and what it holds.
        page.eval(0, "el = undefined; child = undefined; undefined");
        drop(element);
        drop(wrapper);
        force_collect();
        assert_eq!(
            names_dropped(&["proxy-div", "proxy-child", "proxy-text"]),
            [false, false, false]
        );
        assert!(page.check(0, "p.tagName === 'DIV' && p.childCount === 2"));
        page.eval(0, "p = undefined; undefined");
        force_collect();
        assert_eq!(
            names_dropped(&["proxy-div", "proxy-child", "proxy-text"]),
            [true, true, true]
        );
    });
}
