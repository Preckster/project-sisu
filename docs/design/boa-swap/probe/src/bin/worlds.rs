// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Probe: can DOM objects shaped like Servo's live in Boa's collector, with one
//! wrapper per JavaScript world?
//!
//! The model, in small:
//!   * A DOM object is a Rust struct allocated with `boa_gc::Gc`. A derived
//!     interface embeds its parent as the first field of a `#[repr(C)]`
//!     struct, as Servo's DOM structs do.
//!   * `Dom<T>` is one `Gc` handle. It is upcast with `Gc::cast_unchecked`.
//!   * A wrapper (Servo says "reflector") is a `JsObject` whose native data
//!     holds a `Dom<Node>`. The DOM object holds its wrappers, one per world.
//!   * A world is a Boa realm in the same `Context`: its own global object and
//!     its own prototypes.
//!
//! Every check prints PASS or FAIL; the process exits non-zero on any FAIL.

use std::cell::RefCell;
use std::ops::Deref;

use boa_engine::object::ObjectInitializer;
use boa_engine::property::Attribute;
use boa_engine::realm::Realm;
use boa_engine::{
    Context, JsArgs, JsData, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction,
    Source, js_string,
};
use boa_gc::{Finalize, Gc, GcRefCell, Trace, force_collect};

const WORLDS: usize = 2;

thread_local! {
    /// Names of everything whose memory has been released, in order.
    static FREED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records its name when it is dropped, that is, when the collector frees the
/// allocation it sits in.
struct Canary(String);

impl Drop for Canary {
    fn drop(&mut self) {
        // At thread exit the collector frees what is left while thread-locals
        // are being torn down; the log may already be gone by then.
        let _ = FREED.try_with(|freed| freed.borrow_mut().push(self.0.clone()));
    }
}

fn freed(name: &str) -> bool {
    FREED.with(|freed| freed.borrow().iter().any(|n| n == name))
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Document,
    Element,
}

#[repr(C)]
#[derive(Trace, Finalize)]
struct Node {
    #[unsafe_ignore_trace]
    kind: Kind,
    #[unsafe_ignore_trace]
    canary: Canary,
    /// One wrapper per world, made on first use.
    wrappers: GcRefCell<[Option<JsObject>; WORLDS]>,
    children: GcRefCell<Vec<Dom<Node>>>,
}

#[repr(C)]
#[derive(Trace, Finalize)]
struct Element {
    node: Node,
    #[unsafe_ignore_trace]
    tag: String,
    /// A traced reference that exists only in the derived struct.
    extra: GcRefCell<Option<Dom<Node>>>,
    /// A reference the collector is never told about.
    #[unsafe_ignore_trace]
    hidden: RefCell<Option<Dom<Node>>>,
}

/// A reference from one DOM object to another, or from the stack to a DOM object.
#[derive(Trace, Finalize)]
struct Dom<T: Trace + 'static>(Gc<T>);

impl<T: Trace + 'static> Clone for Dom<T> {
    fn clone(&self) -> Self {
        Dom(self.0.clone())
    }
}

impl<T: Trace + 'static> Deref for Dom<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl Dom<Element> {
    fn upcast(self) -> Dom<Node> {
        // `Element` is `#[repr(C)]` and starts with a `Node`. `GcBox` is
        // `#[repr(C)]` too, and both types have the same alignment, so the
        // value sits at the same offset under either type.
        assert_eq!(align_of::<Element>(), align_of::<Node>());
        Dom(unsafe { Gc::cast_unchecked::<Node>(self.0.clone()) })
    }
}

impl Dom<Node> {
    fn as_element(&self) -> Option<&Element> {
        (self.kind == Kind::Element)
            .then(|| unsafe { &*(std::ptr::from_ref::<Node>(self).cast::<Element>()) })
    }
}

fn new_node(kind: Kind, name: &str) -> Node {
    Node {
        kind,
        canary: Canary(name.to_owned()),
        wrappers: GcRefCell::new([None, None]),
        children: GcRefCell::new(Vec::new()),
    }
}

fn new_element(tag: &str) -> Dom<Element> {
    Dom(Gc::new(Element {
        node: new_node(Kind::Element, tag),
        tag: tag.to_owned(),
        extra: GcRefCell::new(None),
        hidden: RefCell::new(None),
    }))
}

/// The native data of a wrapper object.
#[derive(Trace, Finalize, JsData)]
struct Wrapper {
    node: Dom<Node>,
    #[unsafe_ignore_trace]
    _canary: Canary,
}

/// What a realm knows about the world it belongs to.
#[derive(Trace, Finalize, JsData)]
struct WorldInfo {
    #[unsafe_ignore_trace]
    id: usize,
    node_prototype: JsObject,
    document: Dom<Node>,
}

/// Returns the wrapper of `node` in the world of the current realm.
fn wrap(node: &Dom<Node>, context: &mut Context) -> JsObject {
    let (world, prototype) = {
        let host_defined = context.realm().host_defined();
        let info = host_defined.get::<WorldInfo>().expect("realm has no world");
        (info.id, info.node_prototype.clone())
    };
    if let Some(wrapper) = node.wrappers.borrow()[world].clone() {
        return wrapper;
    }
    let name = format!("wrapper:{}:{world}", node.canary.0);
    let wrapper = JsObject::from_proto_and_data(
        prototype,
        Wrapper {
            node: node.clone(),
            _canary: Canary(name),
        },
    );
    node.wrappers.borrow_mut()[world] = Some(wrapper.clone());
    wrapper
}

fn unwrap(value: &JsValue) -> JsResult<Dom<Node>> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<Wrapper>().map(|w| w.node.clone()))
        .ok_or_else(|| JsNativeError::typ().with_message("not a Node").into())
}

fn get_document(_: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let document = {
        let host_defined = context.realm().host_defined();
        host_defined
            .get::<WorldInfo>()
            .expect("world")
            .document
            .clone()
    };
    Ok(wrap(&document, context).into())
}

fn create_element(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let tag = args
        .get_or_undefined(0)
        .to_string(context)?
        .to_std_string_escaped();
    Ok(wrap(&new_element(&tag).upcast(), context).into())
}

fn tag_name(this: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    let node = unwrap(this)?;
    Ok(match node.as_element() {
        Some(element) => JsString::from(element.tag.as_str()).into(),
        None => JsValue::null(),
    })
}

fn first_child(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let node = unwrap(this)?;
    let first = node.children.borrow().first().cloned();
    Ok(match first {
        Some(child) => wrap(&child, context).into(),
        None => JsValue::null(),
    })
}

fn append_child(this: &JsValue, args: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    let node = unwrap(this)?;
    let child = unwrap(args.get_or_undefined(0))?;
    node.children.borrow_mut().push(child);
    Ok(args.get_or_undefined(0).clone())
}

fn remove_children(this: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    unwrap(this)?.children.borrow_mut().clear();
    Ok(JsValue::undefined())
}

/// Gives the current realm a `Node.prototype` of its own and the two globals.
fn set_up_world(id: usize, document: &Dom<Node>, context: &mut Context) -> JsResult<()> {
    let realm = context.realm().clone();
    let getter = |f, context: &mut Context| {
        boa_engine::object::FunctionObjectBuilder::new(
            context.realm(),
            NativeFunction::from_fn_ptr(f),
        )
        .build()
    };
    let tag_name = getter(tag_name, context);
    let first_child = getter(first_child, context);
    let node_prototype = ObjectInitializer::new(context)
        .accessor(
            js_string!("tagName"),
            Some(tag_name),
            None,
            Attribute::all(),
        )
        .accessor(
            js_string!("firstChild"),
            Some(first_child),
            None,
            Attribute::all(),
        )
        .function(
            NativeFunction::from_fn_ptr(append_child),
            js_string!("appendChild"),
            1,
        )
        .function(
            NativeFunction::from_fn_ptr(remove_children),
            js_string!("removeChildren"),
            0,
        )
        .build();
    context.register_global_property(
        js_string!("NodePrototype"),
        node_prototype.clone(),
        Attribute::all(),
    )?;
    realm.host_defined_mut().insert(WorldInfo {
        id,
        node_prototype,
        document: document.clone(),
    });
    context.register_global_builtin_callable(
        js_string!("getDocument"),
        0,
        NativeFunction::from_fn_ptr(get_document),
    )?;
    context.register_global_builtin_callable(
        js_string!("createElement"),
        1,
        NativeFunction::from_fn_ptr(create_element),
    )?;
    Ok(())
}

fn eval_in(realm: &Realm, code: &str, context: &mut Context) -> JsValue {
    let previous = context.enter_realm(realm.clone());
    let result = context.eval(Source::from_bytes(code));
    context.enter_realm(previous);
    match result {
        Ok(value) => value,
        Err(error) => panic!("script failed: {error}\n{code}"),
    }
}

struct Report {
    failures: usize,
    count: usize,
}

impl Report {
    fn check(&mut self, name: &str, ok: bool) {
        self.count += 1;
        if !ok {
            self.failures += 1;
        }
        println!(
            "{} {:2}. {name}",
            if ok { "PASS" } else { "FAIL" },
            self.count
        );
    }
}

fn is_true(value: &JsValue) -> bool {
    value.as_boolean() == Some(true)
}

fn main() {
    let mut report = Report {
        failures: 0,
        count: 0,
    };
    let context = &mut Context::default();

    let document = Dom(Gc::new(new_node(Kind::Document, "document")));

    // World 0 is the page; world 1 is what a content script would get.
    let page = context.realm().clone();
    let isolated = context.create_realm().expect("second realm");
    set_up_world(0, &document, context).expect("world 0");
    let previous = context.enter_realm(isolated.clone());
    set_up_world(1, &document, context).expect("world 1");
    context.enter_realm(previous);

    // --- Wrappers and worlds -------------------------------------------------
    let v = eval_in(&page, "getDocument() === getDocument()", context);
    report.check(
        "page world: the same DOM object gives the same wrapper",
        is_true(&v),
    );
    let v = eval_in(&isolated, "getDocument() === getDocument()", context);
    report.check(
        "isolated world: the same DOM object gives the same wrapper",
        is_true(&v),
    );

    let page_wrapper = eval_in(&page, "getDocument()", context);
    let isolated_wrapper = eval_in(&isolated, "getDocument()", context);
    let distinct = !JsObject::equals(
        &page_wrapper.as_object().expect("object"),
        &isolated_wrapper.as_object().expect("object"),
    );
    report.check(
        "the two worlds get different wrappers for one DOM object",
        distinct,
    );

    eval_in(
        &page,
        "getDocument().secret = 'page data'; globalThis.leak = 1;",
        context,
    );
    let v = eval_in(
        &isolated,
        "typeof getDocument().secret === 'undefined' && typeof leak === 'undefined'",
        context,
    );
    report.check(
        "a property set on a wrapper or global in one world is not seen in the other",
        is_true(&v),
    );

    eval_in(
        &page,
        "NodePrototype.appendChild = function () { throw new Error('patched by the page'); };\
         Object.prototype.polluted = true; Array.prototype.push = null;",
        context,
    );
    let v = eval_in(
        &isolated,
        "var d = createElement('div'); getDocument().appendChild(d);\
         typeof ({}).polluted === 'undefined' && typeof [].push === 'function' && getDocument().firstChild === d",
        context,
    );
    report.check(
        "patching prototypes in the page does not reach the isolated world",
        is_true(&v),
    );

    let v = eval_in(&page, "getDocument().firstChild.tagName === 'div'", context);
    report.check(
        "a DOM change made in one world is visible in the other",
        is_true(&v),
    );

    // --- Lifetime --------------------------------------------------------------
    eval_in(
        &isolated,
        "getDocument().firstChild.mark = 42; d = undefined;",
        context,
    );
    force_collect();
    let v = eval_in(&isolated, "getDocument().firstChild.mark === 42", context);
    report.check(
        "a wrapper with no JavaScript reference keeps its properties while its DOM object lives",
        is_true(&v) && !freed("div") && !freed("wrapper:div:1"),
    );

    eval_in(
        &isolated,
        "globalThis.keep = getDocument().firstChild; getDocument().removeChildren();",
        context,
    );
    force_collect();
    report.check(
        "a DOM object out of the tree stays alive while one world still holds its wrapper",
        !freed("div"),
    );
    let v = eval_in(
        &isolated,
        "keep.tagName === 'div' && keep.mark === 42",
        context,
    );
    report.check("and it is still usable through that wrapper", is_true(&v));

    eval_in(&isolated, "keep = undefined;", context);
    force_collect();
    report.check(
        "with no reference left, the DOM object and its wrappers in both worlds are freed",
        freed("div") && freed("wrapper:div:0") && freed("wrapper:div:1"),
    );

    // --- Inheritance -----------------------------------------------------------
    let holder = new_element("holder");
    *holder.extra.borrow_mut() = Some(new_element("only-via-extra").upcast());
    document.children.borrow_mut().push(holder.clone().upcast());
    drop(holder);
    force_collect();
    report.check(
        "an object held only as Dom<Node> is still traced as the Element it is",
        !freed("holder") && !freed("only-via-extra"),
    );
    let first = document.children.borrow().first().cloned().expect("child");
    let element = first.as_element().expect("an element");
    report.check(
        "a Dom<Node> can be read as its Element",
        element.tag == "holder",
    );
    *element.extra.borrow_mut() = None;
    force_collect();
    report.check(
        "dropping the last traced reference frees the target",
        freed("only-via-extra"),
    );

    // --- A reference the collector is not told about ---------------------------
    *element.hidden.borrow_mut() = Some(new_element("untraced").upcast());
    force_collect();
    force_collect();
    let still_there = element
        .hidden
        .borrow()
        .as_ref()
        .is_some_and(|node| node.as_element().is_some_and(|e| e.tag == "untraced"));
    report.check(
        "an untraced Dom keeps its target alive (a leak, not a dangling pointer)",
        still_there && !freed("untraced"),
    );
    *element.hidden.borrow_mut() = None;
    force_collect();
    report.check(
        "clearing the untraced Dom lets the target go",
        freed("untraced"),
    );

    // --- A cycle through both heaps ---------------------------------------------
    eval_in(
        &isolated,
        "var a = createElement('cycle-a'); var b = createElement('cycle-b');\
         a.appendChild(b); b.appendChild(a); a.other = b; b.other = a; a = b = undefined;",
        context,
    );
    force_collect();
    report.check(
        "a cycle through DOM references and wrapper properties is collected",
        freed("cycle-a") && freed("cycle-b"),
    );

    println!(
        "\n{} checks, {} failed. Sizes: Dom<Node> {} bytes, Option<Dom<Node>> {} bytes, JsObject {} bytes.",
        report.count,
        report.failures,
        size_of::<Dom<Node>>(),
        size_of::<Option<Dom<Node>>>(),
        size_of::<JsObject>(),
    );
    std::process::exit(i32::from(report.failures != 0));
}
