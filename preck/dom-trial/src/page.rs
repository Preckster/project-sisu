// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a page is made of around the model: a Boa context with a job executor and host hooks of
//! ours, one realm for each world, the natives that script calls, and the helpers that the tests
//! use to run script in a world.
//!
//! The natives are Boa's own, written with `js::dom::{wrap_object, unwrap_dom_value}`: the
//! stand-in has no script interface to define them with before milestone 3, and the test
//! `preck/js/tests/dom_wrappers.rs` does the same. Every world gets the same table (the
//! prototypes of the four interfaces, derived from one another as the interfaces are, and the
//! globals below), and all of them share one document.
//!
//! In every world, script has these globals:
//!
//! - `getDocument()`, `createElement(tag, name)` and `createNode(name)`, which make wrappers of
//!   the model's objects (`name` is what the object's canary says when it is freed);
//! - `proxyOf(object)`, a `Proxy` whose traps are written in Rust (see `proxy_get`);
//! - the four prototypes, as `EventTargetPrototype`, `NodePrototype`, `ElementPrototype` and
//!   `DocumentPrototype`.
//!
//! `EventTarget` has `addEventListener(kind, function)`, `dispatchEvent(kind, detail)` and
//! `listenerCount(kind)`. `Node` has `appendChild`, `removeChild`, `firstChild`, `nextSibling`,
//! `parentNode`, `ticks`, and two methods that queue promise jobs from Rust: `tick()` and
//! `fail(message)`. `Element` has `tagName`, `getAttribute` and `setAttribute`.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use boa_engine::builtins::promise::{OperationType, Promise, PromiseState};
use boa_engine::context::HostHooks;
use boa_engine::job::{Job, JobExecutor};
use boa_engine::native_function::NativeFunction;
use boa_engine::object::builtins::{JsFunction, JsPromise, JsProxy};
use boa_engine::object::{FunctionObjectBuilder, JsObject, ObjectInitializer};
use boa_engine::property::Attribute;
use boa_engine::realm::Realm;
use boa_engine::{
    Context, JsArgs, JsError, JsNativeError, JsResult, JsString, JsValue, Source, js_string,
};
use js::dom::{
    DomRoot, install_world, set_world_document, set_world_prototype, unwrap_dom_value,
    world_document, wrap_object,
};

use crate::HasParent;
use crate::model::{Document, Element, EventTarget, Node};
use crate::script_bindings::codegen::PrototypeList::ID;

thread_local! {
    /// The names of the nodes whose jobs have run, in order.
    static TICKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The names of the nodes whose `tick()` job has run on this thread, in order.
#[must_use]
pub fn ticked() -> Vec<String> {
    TICKED.with(|ticked| ticked.borrow().clone())
}

/// Boa's threshold when nothing has set it: 1 MiB.
const DEFAULT_THRESHOLD: usize = 1_048_576;

/// Makes the collector of this thread run at every allocation (a threshold of 0 and the growth
/// rule off: `boa_gc::control`), or puts Boa's rule back. `gc-stress` of issue 15 is the same
/// thing as a function of `preck-js` and a feature.
pub fn collect_at_every_allocation(on: bool) {
    boa_engine::gc::control::set_growth(!on);
    boa_engine::gc::control::set_threshold(if on { 0 } else { DEFAULT_THRESHOLD });
}

// --- The job executor and the host hooks ---------------------------------------------------------

/// A job executor of ours: a queue of the jobs that the engine enqueues, run by whoever calls
/// `run_jobs` (the page's microtask checkpoint), in order, and nothing else. Boa's own default
/// runs the same queue with more kinds of job; the trial only needs promise jobs and generic
/// ones, and says so if it meets another.
#[derive(Default)]
pub struct Jobs {
    queue: RefCell<VecDeque<Job>>,
    enqueued: Cell<usize>,
    ran: Cell<usize>,
}

impl Jobs {
    /// The number of jobs waiting.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.queue.borrow().len()
    }

    /// The number of jobs that the engine has enqueued, in all.
    #[must_use]
    pub fn enqueued(&self) -> usize {
        self.enqueued.get()
    }

    /// The number of jobs that have run, in all.
    #[must_use]
    pub fn ran(&self) -> usize {
        self.ran.get()
    }
}

impl JobExecutor for Jobs {
    fn enqueue_job(self: Rc<Self>, job: Job, _: &mut Context) {
        self.enqueued.set(self.enqueued.get() + 1);
        self.queue.borrow_mut().push_back(job);
    }

    fn run_jobs(self: Rc<Self>, context: &mut Context) -> JsResult<()> {
        loop {
            // The borrow ends before the job runs: a job enqueues more jobs.
            let job = self.queue.borrow_mut().pop_front();
            let Some(job) = job else {
                return Ok(());
            };
            match job {
                Job::PromiseJob(job) => job.call(context)?,
                Job::GenericJob(job) => job.call(context)?,
                _ => panic!("the trial's job executor runs promise jobs and generic jobs only"),
            };
            self.ran.set(self.ran.get() + 1);
        }
    }
}

/// What the host's rejection hook was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// A promise was rejected with no handler.
    Reject,
    /// A handler was added to a promise that was rejected.
    Handle,
}

/// One call of the host's rejection hook: what happened, and the reason of the promise as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejection {
    /// What happened.
    pub operation: Operation,
    /// The reason that the promise was rejected with (`Error: boom`).
    pub reason: String,
}

/// Host hooks of ours: the one that the unhandled rejections reach, which writes down what it
/// was told.
#[derive(Default)]
pub struct Hooks {
    log: RefCell<Vec<Rejection>>,
}

impl Hooks {
    /// Every call of the rejection hook, in order.
    #[must_use]
    pub fn log(&self) -> Vec<Rejection> {
        self.log.borrow().clone()
    }

    /// The reasons of the promises that were rejected and had no handler by the time of the
    /// last call (reasons are taken to be different from one another).
    #[must_use]
    pub fn unhandled(&self) -> Vec<String> {
        let log = self.log.borrow();
        log.iter()
            .enumerate()
            .filter(|(index, entry)| {
                entry.operation == Operation::Reject &&
                    !log[*index..].iter().any(|later| {
                        later.operation == Operation::Handle && later.reason == entry.reason
                    })
            })
            .map(|(_, entry)| entry.reason.clone())
            .collect()
    }
}

impl HostHooks for Hooks {
    fn promise_rejection_tracker(
        &self,
        promise: &JsObject<Promise>,
        operation: OperationType,
        context: &mut Context,
    ) {
        let reason = JsPromise::from_object(promise.clone().upcast())
            .ok()
            .and_then(|promise| match promise.state() {
                PromiseState::Rejected(reason) => Some(reason),
                _ => None,
            })
            .and_then(|reason| reason.to_string(context).ok())
            .map(|reason| reason.to_std_string_escaped())
            .unwrap_or_default();
        self.log.borrow_mut().push(Rejection {
            operation: match operation {
                OperationType::Reject => Operation::Reject,
                OperationType::Handle => Operation::Handle,
            },
            reason,
        });
    }
}

// --- The natives -------------------------------------------------------------------------------

fn illegal_invocation(what: &str) -> JsError {
    JsNativeError::typ()
        .with_message(format!("illegal invocation: not {what}"))
        .into()
}

fn target_of(this: &JsValue) -> JsResult<DomRoot<EventTarget>> {
    unwrap_dom_value::<EventTarget>(this).ok_or_else(|| illegal_invocation("an EventTarget"))
}

fn node_of(value: &JsValue) -> JsResult<DomRoot<Node>> {
    unwrap_dom_value::<Node>(value).ok_or_else(|| illegal_invocation("a Node"))
}

fn element_of(value: &JsValue) -> JsResult<DomRoot<Element>> {
    unwrap_dom_value::<Element>(value).ok_or_else(|| illegal_invocation("an Element"))
}

fn string_arg(args: &[JsValue], index: usize, context: &mut Context) -> JsResult<String> {
    Ok(args
        .get_or_undefined(index)
        .to_string(context)?
        .to_std_string_escaped())
}

fn wrapper_or_null(node: Option<DomRoot<Node>>, context: &mut Context) -> JsValue {
    match node {
        Some(node) => wrap_object(&*node, context).into(),
        None => JsValue::null(),
    }
}

// EventTarget.

fn add_event_listener(
    this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    let target = target_of(this)?;
    let kind = string_arg(args, 0, context)?;
    let callback = args
        .get_or_undefined(1)
        .as_object()
        .filter(|object| object.is_callable())
        .ok_or_else(|| JsNativeError::typ().with_message("the listener is not a function"))?;
    target.add_listener(&kind, &callback, context);
    Ok(JsValue::undefined())
}

fn dispatch_event(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let target = target_of(this)?;
    let kind = string_arg(args, 0, context)?;
    let called = target.dispatch(&kind, args.get_or_undefined(1), context)?;
    Ok(JsValue::from(
        i32::try_from(called).expect("a few listeners"),
    ))
}

fn listener_count(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let target = target_of(this)?;
    let kind = string_arg(args, 0, context)?;
    Ok(JsValue::from(
        i32::try_from(target.listener_count(&kind)).expect("a few listeners"),
    ))
}

// Node.

fn append_child(this: &JsValue, args: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    let node = node_of(this)?;
    let child = node_of(args.get_or_undefined(0))?;
    if child.parent_node().is_some() {
        return Err(JsNativeError::typ()
            .with_message("the child has a parent already")
            .into());
    }
    node.append_child(&child);
    Ok(args.get_or_undefined(0).clone())
}

fn remove_child(this: &JsValue, args: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    let node = node_of(this)?;
    let child = node_of(args.get_or_undefined(0))?;
    if !node.remove_child(&child) {
        return Err(JsNativeError::typ()
            .with_message("the node is not a child of this node")
            .into());
    }
    Ok(args.get_or_undefined(0).clone())
}

fn first_child(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    Ok(wrapper_or_null(node_of(this)?.first_child(), context))
}

fn next_sibling(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    Ok(wrapper_or_null(node_of(this)?.next_sibling(), context))
}

fn parent_node(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    Ok(wrapper_or_null(node_of(this)?.parent_node(), context))
}

fn ticks(this: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    Ok(JsValue::from(
        i32::try_from(node_of(this)?.ticks()).expect("a few ticks"),
    ))
}

/// What the job of `tick` captures: the handle of the node, which is traced with the function.
type Captured = DomRoot<Node>;

/// A promise job queued from a native method: the node is held by the job and by nothing else,
/// and the job counts a tick on it when the executor runs it.
fn tick(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let node = node_of(this)?;
    let promise = JsPromise::resolve(JsValue::undefined(), context)?;
    let on_fulfilled = NativeFunction::from_copy_closure_with_captures(
        |_, _, node: &Captured, _| {
            node.tick();
            TICKED.with(|ticked| ticked.borrow_mut().push(node.name().to_owned()));
            Ok(JsValue::undefined())
        },
        node,
    )
    .to_js_function(context.realm());
    Ok(promise.then(Some(on_fulfilled), None, context)?.into())
}

/// A promise that is already rejected, so that the engine tells the host's hook.
fn fail(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let message = string_arg(args, 0, context)?;
    let promise = JsPromise::reject(JsNativeError::error().with_message(message), context)?;
    Ok(promise.into())
}

// Element.

fn tag_name(this: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    Ok(JsString::from(element_of(this)?.tag()).into())
}

fn get_attribute(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let element = element_of(this)?;
    let name = string_arg(args, 0, context)?;
    Ok(element
        .attribute(&name)
        .map_or_else(JsValue::null, |value| JsString::from(value.as_str()).into()))
}

fn set_attribute(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let element = element_of(this)?;
    let name = string_arg(args, 0, context)?;
    let value = string_arg(args, 1, context)?;
    element.set_attribute(&name, &value);
    Ok(JsValue::undefined())
}

// The globals.

fn get_document(_: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let document = world_document::<Document>(context).expect("the world has a document");
    Ok(wrap_object(&*document, context).into())
}

fn create_element(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let tag = string_arg(args, 0, context)?;
    let name = if args.get_or_undefined(1).is_undefined() {
        tag.clone()
    } else {
        string_arg(args, 1, context)?
    };
    let element = Element::new(&tag, &name);
    Ok(wrap_object(&*element, context).into())
}

fn create_node(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let name = string_arg(args, 0, context)?;
    let node = Node::new(&name);
    Ok(wrap_object(&*node, context).into())
}

// A proxy with its traps in Rust, around the wrapper of an element. Every trap reads the element
// through the wrapper's handle, and not through a property of the wrapper.

fn proxy_of(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let target = args
        .get_or_undefined(0)
        .as_object()
        .ok_or_else(|| JsNativeError::typ().with_message("a proxy needs an object"))?;
    let proxy = JsProxy::builder(target)
        .get(proxy_get)
        .set(proxy_set)
        .has(proxy_has)
        .build(context)?;
    Ok(proxy.into())
}

/// `get(target, key, receiver)`: `tagName` is the tag in capitals and `childCount` is the number
/// of children, both read from the element through the handle; anything else is what the wrapper
/// says.
fn proxy_get(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let target = args.get_or_undefined(0);
    let key = args.get_or_undefined(1);
    let element = element_of(target)?;
    match key
        .as_string()
        .map(|key| key.to_std_string_escaped())
        .as_deref()
    {
        Some("tagName") => return Ok(JsString::from(element.tag().to_uppercase().as_str()).into()),
        Some("childCount") => {
            let count = element.as_parent().child_count();
            return Ok(JsValue::from(i32::try_from(count).expect("a few children")));
        },
        _ => {},
    }
    let object = target
        .as_object()
        .expect("an element's wrapper is an object");
    object.get(key.to_property_key(context)?, context)
}

/// `set(target, key, value, receiver)`: `id` is written to the element's attributes through the
/// handle; anything else is set on the wrapper.
fn proxy_set(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let target = args.get_or_undefined(0);
    let key = args.get_or_undefined(1);
    let value = args.get_or_undefined(2);
    let element = element_of(target)?;
    if key.as_string().is_some_and(|key| key == js_string!("id")) {
        let text = value.to_string(context)?.to_std_string_escaped();
        element.set_attribute("id", &text);
        return Ok(true.into());
    }
    let object = target
        .as_object()
        .expect("an element's wrapper is an object");
    let done = object.set(key.to_property_key(context)?, value.clone(), false, context)?;
    Ok(done.into())
}

/// `has(target, key)`: `tagName` and `childCount` are there because the trap says so.
fn proxy_has(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let target = args.get_or_undefined(0);
    let key = args.get_or_undefined(1);
    element_of(target)?;
    if key
        .as_string()
        .is_some_and(|key| key == js_string!("tagName") || key == js_string!("childCount"))
    {
        return Ok(true.into());
    }
    let object = target
        .as_object()
        .expect("an element's wrapper is an object");
    Ok(object
        .has_property(key.to_property_key(context)?, context)?
        .into())
}

// --- A world ----------------------------------------------------------------------------------------

/// The type of a native function that is a plain function.
type Native = fn(&JsValue, &[JsValue], &mut Context) -> JsResult<JsValue>;

fn getter(function: Native, context: &mut Context) -> JsFunction {
    FunctionObjectBuilder::new(context.realm(), NativeFunction::from_fn_ptr(function)).build()
}

/// Makes the current realm world `number`: its prototypes (derived from one another as the
/// interfaces are), its document, and the globals that script uses.
fn set_up_world(context: &mut Context, number: u32, document: &Document) -> JsResult<()> {
    install_world(context, number);

    let mut event_target = ObjectInitializer::new(context);
    event_target
        .function(
            NativeFunction::from_fn_ptr(add_event_listener),
            js_string!("addEventListener"),
            2,
        )
        .function(
            NativeFunction::from_fn_ptr(dispatch_event),
            js_string!("dispatchEvent"),
            2,
        )
        .function(
            NativeFunction::from_fn_ptr(listener_count),
            js_string!("listenerCount"),
            1,
        );
    let event_target = event_target.build();

    let (first_child, next_sibling, parent_node, ticks) = (
        getter(first_child, context),
        getter(next_sibling, context),
        getter(parent_node, context),
        getter(ticks, context),
    );
    let mut node = ObjectInitializer::new(context);
    node.function(
        NativeFunction::from_fn_ptr(append_child),
        js_string!("appendChild"),
        1,
    )
    .function(
        NativeFunction::from_fn_ptr(remove_child),
        js_string!("removeChild"),
        1,
    )
    .function(NativeFunction::from_fn_ptr(tick), js_string!("tick"), 0)
    .function(NativeFunction::from_fn_ptr(fail), js_string!("fail"), 1)
    .accessor(
        js_string!("firstChild"),
        Some(first_child),
        None,
        Attribute::all(),
    )
    .accessor(
        js_string!("nextSibling"),
        Some(next_sibling),
        None,
        Attribute::all(),
    )
    .accessor(
        js_string!("parentNode"),
        Some(parent_node),
        None,
        Attribute::all(),
    )
    .accessor(js_string!("ticks"), Some(ticks), None, Attribute::all());
    let node = node.build();
    assert!(node.set_prototype(Some(event_target.clone())));

    let tag_name = getter(tag_name, context);
    let mut element = ObjectInitializer::new(context);
    element
        .function(
            NativeFunction::from_fn_ptr(get_attribute),
            js_string!("getAttribute"),
            1,
        )
        .function(
            NativeFunction::from_fn_ptr(set_attribute),
            js_string!("setAttribute"),
            2,
        )
        .accessor(
            js_string!("tagName"),
            Some(tag_name),
            None,
            Attribute::all(),
        );
    let element = element.build();
    assert!(element.set_prototype(Some(node.clone())));

    let document_prototype = ObjectInitializer::new(context).build();
    assert!(document_prototype.set_prototype(Some(node.clone())));

    for (name, prototype, id) in [
        ("EventTargetPrototype", &event_target, ID::EventTarget),
        ("NodePrototype", &node, ID::Node),
        ("ElementPrototype", &element, ID::Element),
        ("DocumentPrototype", &document_prototype, ID::Document),
    ] {
        context.register_global_property(
            JsString::from(name),
            prototype.clone(),
            Attribute::all(),
        )?;
        set_world_prototype(context, id as u16, prototype);
    }
    set_world_document(context, document);

    for (name, length, function) in [
        ("getDocument", 0, get_document as Native),
        ("createElement", 2, create_element),
        ("createNode", 1, create_node),
        ("proxyOf", 1, proxy_of),
    ] {
        context.register_global_builtin_callable(
            JsString::from(name),
            length,
            NativeFunction::from_fn_ptr(function),
        )?;
    }
    Ok(())
}

// --- The page --------------------------------------------------------------------------------------

/// A Boa context with our job executor and host hooks, a realm for each world (the first is the
/// page's) and one document that all of them share. Dropping it drops the context and what it
/// held; the document, and the objects that the test made, are the test's to drop.
pub struct Page {
    context: Context,
    realms: Vec<Realm>,
    document: DomRoot<Document>,
    /// The job executor that the context was built with.
    pub jobs: Rc<Jobs>,
    /// The host hooks that the context was built with.
    pub hooks: Rc<Hooks>,
}

impl Page {
    /// A page with `worlds` worlds, numbered from 0.
    ///
    /// # Panics
    /// If a world cannot be set up.
    #[must_use]
    pub fn new(worlds: u32) -> Page {
        let jobs = Rc::new(Jobs::default());
        let hooks = Rc::new(Hooks::default());
        let mut context = Context::builder()
            .host_hooks(hooks.clone())
            .job_executor(jobs.clone())
            .build()
            .expect("a context");
        let document = Document::new("document");
        let mut realms = vec![context.realm().clone()];
        for _ in 1..worlds {
            realms.push(context.create_realm().expect("a realm"));
        }
        let mut page = Page {
            context,
            realms,
            document,
            jobs,
            hooks,
        };
        let document = page.document.clone();
        for number in 0..worlds {
            page.run(number, |context| {
                set_up_world(context, number, &document).expect("a world can be set up");
            });
        }
        page
    }

    /// The document that all the worlds share.
    #[must_use]
    pub fn document(&self) -> &DomRoot<Document> {
        &self.document
    }

    /// Runs `f` with the context, in the realm of world `world`, and leaves the realm after.
    pub fn run<R>(&mut self, world: u32, f: impl FnOnce(&mut Context) -> R) -> R {
        let realm = self.realms[world as usize].clone();
        let before = self.context.enter_realm(realm);
        let result = f(&mut self.context);
        self.context.enter_realm(before);
        result
    }

    /// Evaluates `code` in a world and returns what it gives.
    ///
    /// # Panics
    /// If the script throws.
    #[track_caller]
    pub fn eval(&mut self, world: u32, code: &str) -> JsValue {
        self.run(world, |context| {
            match context.eval(Source::from_bytes(code)) {
                Ok(value) => value,
                Err(error) => panic!("script failed in world {world}: {error}\n{code}"),
            }
        })
    }

    /// Evaluates `code` in a world and returns what it gives, which must be a boolean.
    ///
    /// # Panics
    /// If the script throws or does not give a boolean.
    #[track_caller]
    pub fn check(&mut self, world: u32, code: &str) -> bool {
        self.eval(world, code)
            .as_boolean()
            .unwrap_or_else(|| panic!("not a boolean: {code}"))
    }

    /// Sets a global of a world.
    ///
    /// # Panics
    /// If the property cannot be set.
    pub fn set_global(&mut self, world: u32, name: &str, value: impl Into<JsValue>) {
        let value = value.into();
        self.run(world, |context| {
            context
                .register_global_property(JsString::from(name), value, Attribute::all())
                .expect("a global can be set");
        });
    }

    /// Runs the queued jobs, as the page's microtask checkpoint does.
    ///
    /// # Panics
    /// If a job throws.
    pub fn run_jobs(&mut self) {
        self.context.run_jobs().expect("the jobs run");
    }
}
