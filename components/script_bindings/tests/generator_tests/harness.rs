// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What every test of generated glue starts from: a runtime with a global, script that is run in it, and the
//! end of the thread in order.
//!
//! The helper is written in SpiderMonkey's own names (`Runtime`, `JS_NewGlobalObject`, `evaluate_script`), which
//! `js` offers on Boa as well, so one text starts a runtime under either engine and the same JavaScript
//! assertions run under both. That is the answer to the question that issue 7 of
//! `docs/design/boa-swap/milestone-3.md` asks of its pull request.
//!
//! - **On Boa** each test runs through `js::dom::testing::on_a_thread_of_its_own`: a thread of its own, with a
//!   collector and a count of its own, which collects at every allocation under the feature `gc-stress`, and
//!   which ends with the thread's orderly shutdown and the count of the DOM objects that are still alive: above
//!   zero fails the test and names the types.
//! - **On SpiderMonkey** a test runs on a thread of its own too, and the runtime is dropped at its end.
//!   SpiderMonkey has no count of live DOM objects (its collector frees them), and `gc-stress` is Boa's.

// Each later issue of the milestone uses more of this than the first test does.
#![allow(dead_code)]

use std::ffi::CString;
use std::sync::{Mutex, OnceLock, mpsc};

use js::context::JSContext;
use js::jsval::{JSVal, UndefinedValue};
use js::realm::AutoRealm;
use js::rooted;
use js::rust::{
    CompileOptionsWrapper, HandleObject, JSEngine, JSEngineHandle, Runtime, evaluate_script,
};
#[cfg(not(feature = "spidermonkey"))]
use script_bindings::codegen::Globals::Globals;
#[cfg(not(feature = "spidermonkey"))]
use script_bindings::js::JS_NewSimpleGlobal;
use script_bindings::reflector::DomObject;
use script_bindings::root::DomRoot;
use servo_url::{ImmutableOrigin, MutableOrigin};
#[cfg(feature = "spidermonkey")]
use style::thread_state::{self, ThreadState};

use crate::DomTypeHolder;
use crate::dom::bindings::codegen::GenericBindings::WindowBinding::Window_Binding::Wrap;
#[cfg(feature = "spidermonkey")]
use crate::dom::bindings::codegen::InterfaceObjectMap;
#[cfg(feature = "spidermonkey")]
use crate::dom::bindings::codegen::RegisterBindings;
use crate::dom::types::Window;

/// What the thread that owns the engine is asked.
enum Command {
    /// A handle for a runtime.
    Handle(mpsc::Sender<JSEngineHandle>),
    /// Stop the engine, and say when it is done.
    Stop(mpsc::Sender<()>),
}

static ENGINE: OnceLock<Mutex<mpsc::Sender<Command>>> = OnceLock::new();

/// The engine starts once in a process: a thread of its own owns it, and every test thread asks that thread for a
/// handle for its runtime. The thread stops the engine when the process ends (`atexit`), after the tests: an
/// engine that is still running when SpiderMonkey's static destructors run crashes the process.
fn engine() -> &'static Mutex<mpsc::Sender<Command>> {
    ENGINE.get_or_init(|| {
        let (commands, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let engine = JSEngine::init().expect("the engine starts once in a process");
            // What `script`'s `init` does once the engine is up: the tables that the generated classes and
            // proxies keep in statics, which the generated `Wrap` of a global reads.
            #[cfg(feature = "spidermonkey")]
            {
                script_bindings::proxyhandler::init();
                RegisterBindings::RegisterProxyHandlers::<DomTypeHolder>();
                RegisterBindings::InitAllStatics::<DomTypeHolder>();
            }
            while let Ok(command) = receiver.recv() {
                match command {
                    Command::Handle(reply) => {
                        let _ = reply.send(engine.handle());
                    },
                    Command::Stop(done) => {
                        drop(engine);
                        let _ = done.send(());
                        return;
                    },
                }
            }
        });
        // SAFETY: `atexit` is given a function that takes nothing and does not unwind.
        unsafe { libc::atexit(stop_engine) };
        Mutex::new(commands)
    })
}

extern "C" fn stop_engine() {
    let Some(engine) = ENGINE.get() else { return };
    let (done, finished) = mpsc::channel();
    let sent = engine
        .lock()
        .map(|commands| commands.send(Command::Stop(done)).is_ok())
        .unwrap_or(false);
    if sent {
        let _ = finished.recv();
    }
}

/// A handle to the engine for a runtime.
fn engine_handle() -> JSEngineHandle {
    let (reply, handle) = mpsc::channel();
    engine()
        .lock()
        .expect("the engine's commands are not poisoned")
        .send(Command::Handle(reply))
        .expect("the engine thread is running");
    handle.recv().expect("the engine thread sends a handle")
}

/// Runs `test` on a thread of its own and ends the thread in order (see the module's documentation).
#[cfg(not(feature = "spidermonkey"))]
fn on_a_thread_of_its_own(test: impl FnOnce() + Send + 'static) {
    js::dom::testing::on_a_thread_of_its_own(test);
}

/// Runs `test` on a thread of its own. If it panics, the test fails with its message.
#[cfg(feature = "spidermonkey")]
fn on_a_thread_of_its_own(test: impl FnOnce() + Send + 'static) {
    if let Err(panic) = std::thread::spawn(test).join() {
        std::panic::resume_unwind(panic);
    }
}

/// A runtime with one global, in which a test evaluates script.
pub struct Page<'a> {
    cx: &'a mut JSContext,
    global: HandleObject<'a>,
}

/// The page's global on SpiderMonkey is what the generated `Wrap` of the test set's `Window` makes (a global of
/// the DOM, with the table of the interface objects that `define` fills), from a `Window` that does nothing. On Boa
/// it is what [`with_window_page`] starts from, and is the same.
pub fn new_window(cx: &mut JSContext) -> DomRoot<Window> {
    let origin = MutableOrigin::new(ImmutableOrigin::new_opaque());
    new_window_in(cx, &origin)
}

/// [`new_window`] for a window of `origin`: two windows that are given the same origin are same-origin.
pub fn new_window_in(cx: &mut JSContext, origin: &MutableOrigin) -> DomRoot<Window> {
    Wrap::<DomTypeHolder>(cx, origin, Box::new(Window::for_a_test()))
}

/// Defines each interface object of the set that the page's global exposes, as `define_all_exposed_interfaces`
/// of `script` does for a worker's global, so that script finds `EventTarget` and the others by name.
#[cfg(feature = "spidermonkey")]
fn define_the_interfaces(cx: &mut JSContext, global: HandleObject) {
    for (_, interface) in &InterfaceObjectMap::MAP {
        (interface.define)(cx, global);
    }
}

/// Starts a runtime with a global on a thread of its own, runs `test` with it, drops the runtime and ends the
/// thread. Every test of generated glue is written as the argument of this function.
///
/// The page's global is made as the engine's own tests make one, and the helper gives it what the browser's
/// page has:
///
/// - **a world:** on Boa the global's realm is `PAGE_WORLD` (`js::dom::install_world`), as every wrapper of a DOM
///   object needs, and a test asks it with [`Page::world_number`]. SpiderMonkey has no worlds.
/// - **the interface objects:** the generated interface objects of the set are defined on the global, so script
///   finds `EventTarget`, `Node` and the others. On Boa the generated `DefineDOMInterface` needs a `DomTypes`
///   (issue 21), so a test defines the interfaces that it needs (`interface_objects.rs`); the library's part of it
///   is what those tests run.
/// - **the globals it is exposed as:** on Boa the realm's world is a window (`js::dom::set_world_exposure`), which
///   is what `Exposed=Window` is checked against.
#[track_caller]
pub fn with_page(test: impl FnOnce(&mut Page) + Send + 'static) {
    on_a_thread_of_its_own(move || {
        // The crate's own assertions of the thread (`assert_in_script`, which making a root asks) are about its
        // state, as the script thread sets it. Boa's roots have no such assertions.
        #[cfg(feature = "spidermonkey")]
        thread_state::initialize(ThreadState::SCRIPT);
        let mut runtime = Runtime::new(engine_handle());
        #[cfg(feature = "spidermonkey")]
        script_bindings::js::JS_InitTestPrincipalsCallbacks(runtime.cx());
        // Without them the first collection after `Wrap` makes the global calls through a null pointer
        // (SpiderMonkey 153.9, issue 921).
        #[cfg(feature = "spidermonkey")]
        script_bindings::js::JS_InitTestPreserveWrapperCallbacks(runtime.cx());
        {
            let cx = runtime.cx();
            // The global is rooted at once, before anything else can allocate. It is dropped before the runtime
            // (and, on SpiderMonkey, before the `Window` that it is the reflector of).
            #[cfg(feature = "spidermonkey")]
            let window = new_window(cx);
            #[cfg(feature = "spidermonkey")]
            let global_object = window.reflector().get_jsobject().get();
            #[cfg(not(feature = "spidermonkey"))]
            let global_object = JS_NewSimpleGlobal(cx);
            rooted!(&in(cx) let global = global_object);
            assert!(!global.get().is_null(), "the runtime has no global");
            {
                let mut realm = AutoRealm::new_from_handle(cx, global.handle());
                #[cfg(not(feature = "spidermonkey"))]
                js::dom::install_world(&mut realm, js::dom::PAGE_WORLD);
                // The page is a window, as far as `Exposed=` goes.
                #[cfg(not(feature = "spidermonkey"))]
                js::dom::set_world_exposure(&mut realm, u32::from(Globals::WINDOW.bits()));
                // The interfaces are defined here on SpiderMonkey. On Boa this page is a plain global with a world
                // that nothing is defined on: the tests of the hand-written glue of issues 9 to 22 define the
                // interfaces that they need themselves (`interface_objects.rs`), and the page whose global the
                // generated `Wrap` of `Window` makes, with every interface of the set defined, is
                // [`with_window_page`].
                #[cfg(feature = "spidermonkey")]
                define_the_interfaces(&mut realm, global.handle());
            }
            let mut page = Page {
                cx,
                global: global.handle(),
            };
            test(&mut page);
        }
        drop(runtime);
    });
}

/// [`with_page`] with the page's global made as the generated `Wrap` of the test set's `Window` makes it, on Boa
/// (issue 21): the realm is the first world of the thread (`PAGE_WORLD`), exposed as a window, and every interface
/// that a window exposes is defined on it, from the generated `InterfaceObjectMap`. This is the page that tests of
/// the generated glue itself run in; `test` is given the `Window` too, for what it needs to make objects (the global
/// that `reflect_dom_object` wraps them for). The window is dropped before the runtime, as `with_page` does.
#[cfg(not(feature = "spidermonkey"))]
#[track_caller]
pub fn with_window_page(test: impl FnOnce(&mut Page, &Window) + Send + 'static) {
    with_window_page_in(move |page, window, _| test(page, window));
}

/// [`with_window_page`] for a test that makes more windows of the page's origin: `test` is given the origin of the
/// page's window as well, to pass to [`new_window_in`].
#[cfg(not(feature = "spidermonkey"))]
#[track_caller]
pub fn with_window_page_in(test: impl FnOnce(&mut Page, &Window, &MutableOrigin) + Send + 'static) {
    on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        {
            let cx = runtime.cx();
            let origin = MutableOrigin::new(ImmutableOrigin::new_opaque());
            let window = new_window_in(cx, &origin);
            let global_object = window.reflector().get_jsobject().get();
            rooted!(&in(cx) let global = global_object);
            assert!(!global.get().is_null(), "the window has no global object");
            {
                let mut page = Page {
                    cx,
                    global: global.handle(),
                };
                test(&mut page, &window, &origin);
            }
            drop(window);
        }
        drop(runtime);
    });
}

impl<'a> Page<'a> {
    /// A page whose script runs in `global`, which the generated `Wrap` of a global made: its realm is the one
    /// that script runs in (`evaluate_script` enters it), and it is a world that `Wrap` made, not this helper.
    #[cfg(not(feature = "spidermonkey"))]
    pub fn in_global(cx: &'a mut JSContext, global: HandleObject<'a>) -> Page<'a> {
        Page { cx, global }
    }
    /// The number of the world that the page's realm is, which is `PAGE_WORLD` for a page made by `with_page`.
    #[cfg(not(feature = "spidermonkey"))]
    pub fn world_number(&mut self) -> Option<u32> {
        let mut realm = AutoRealm::new_from_handle(&mut *self.cx, self.global);
        js::dom::world_number(&mut realm)
    }

    /// The context, for what the helper has no method for.
    pub fn cx(&mut self) -> &mut JSContext {
        self.cx
    }

    /// The global object that the page's script runs in, as the engine's own object.
    #[cfg(not(feature = "spidermonkey"))]
    #[expect(unsafe_code)]
    pub fn global_object(&self) -> js::dom::interface::JsObject {
        let pointer = std::ptr::NonNull::new(self.global.get()).expect("the page has a global");
        // SAFETY: the page's global is rooted for as long as the page is.
        unsafe { js::interop::pointer_to_object(pointer) }
    }

    /// Makes another global, in a realm of its own that is a world with the number `number` and is exposed as the
    /// globals `exposure` (`js::dom::set_world_exposure`), and runs `test` with a page for it: its script runs in
    /// that realm. The page's own realm is the current one again afterwards.
    #[cfg(not(feature = "spidermonkey"))]
    pub fn in_another_world(
        &mut self,
        number: u32,
        exposure: u32,
        test: impl FnOnce(&mut Page<'_>),
    ) {
        let cx = &mut *self.cx;
        let global_object = JS_NewSimpleGlobal(cx);
        rooted!(&in(cx) let global = global_object);
        assert!(!global.get().is_null(), "the runtime has no second global");
        {
            let mut realm = AutoRealm::new_from_handle(cx, global.handle());
            js::dom::install_world(&mut realm, number);
            js::dom::set_world_exposure(&mut realm, exposure);
        }
        let mut page = Page {
            cx,
            global: global.handle(),
        };
        test(&mut page);
    }

    /// Evaluates `code` in the page's global, which must give an object, and returns it as a pointer. Nothing keeps
    /// the object alive: the caller asks for one that something else holds (an interface object, which the world's
    /// table holds) and keeps it until it is a property of another global (`define_object`).
    ///
    /// # Panics
    /// If the script throws or does not give an object.
    #[cfg(not(feature = "spidermonkey"))]
    #[track_caller]
    pub fn eval_object(&mut self, code: &str) -> *mut js::jsapi::JSObject {
        self.evaluate(code, |value| {
            assert!(value.is_object(), "not an object:\n{code}");
            value.to_object()
        })
    }

    /// Runs `f` with the page's realm entered, which is what the functions of `js::dom` that read the
    /// current world (`set_world_prototype`, `wrap`, `reflect_in_realm`) ask for.
    #[cfg(not(feature = "spidermonkey"))]
    pub fn in_the_realm<R>(&mut self, f: impl FnOnce(&mut AutoRealm<'_>) -> R) -> R {
        let mut realm = AutoRealm::new_from_handle(&mut *self.cx, self.global);
        f(&mut realm)
    }

    /// The global object that the page's script runs in.
    pub fn global(&self) -> HandleObject<'_> {
        self.global
    }

    /// The same handle, for as long as the page's own lifetime and not as long as this borrow of the page: a test
    /// that enters the page's realm (`in_the_realm`) needs it while it borrows the page again.
    pub fn global_handle(&self) -> HandleObject<'a> {
        self.global
    }

    /// Runs the jobs that are queued, as the page's microtask checkpoint does: the reactions of promises that
    /// have settled, and the jobs that they queue, in order, through the job executor of the runtime
    /// (`js::jobs`, the trial's).
    ///
    /// # Panics
    /// If a job throws.
    #[cfg(not(feature = "spidermonkey"))]
    #[track_caller]
    pub fn run_jobs(&mut self) {
        assert!(js::jobs::run_jobs(self.cx), "a job threw");
    }

    /// The number of jobs that are queued.
    #[cfg(not(feature = "spidermonkey"))]
    pub fn pending_jobs(&mut self) -> usize {
        js::jobs::pending_jobs(self.cx)
    }

    /// What the runtime's rejection hook was told since the last call, in order: a promise rejected with no
    /// handler (`Operation::Reject`), and a handler added to a promise that was rejected (`Operation::Handle`).
    #[cfg(not(feature = "spidermonkey"))]
    pub fn take_rejections(&mut self) -> Vec<js::jobs::Rejection> {
        js::jobs::take_rejections(self.cx)
    }

    /// Makes `object` the property `name` of the page's global, as script sees it. The caller keeps the object
    /// alive until this returns (a root, or a table that holds it).
    #[cfg(not(feature = "spidermonkey"))]
    pub fn define_object(&mut self, name: &str, object: *mut js::jsapi::JSObject) {
        let cx = &mut *self.cx;
        rooted!(&in(cx) let value = js::jsval::ObjectValue(object));
        let name = CString::new(name).expect("no nul");
        assert!(script_bindings::js::JS_SetProperty(
            cx,
            self.global,
            &name,
            value.handle()
        ));
    }

    /// Evaluates `code` in the page's global and gives what it returns to `f`, in a rooted slot and with the
    /// page's realm entered: for a test that converts a value with a generated type and reads the result in Rust.
    ///
    /// # Panics
    /// If the script throws.
    #[cfg(not(feature = "spidermonkey"))]
    #[track_caller]
    pub fn with_value<R>(
        &mut self,
        code: &str,
        f: impl FnOnce(&mut JSContext, js::rust::HandleValue) -> R,
    ) -> R {
        let cx = &mut *self.cx;
        rooted!(&in(cx) let mut rval = UndefinedValue());
        let options =
            CompileOptionsWrapper::new(cx, CString::new("generator-test").expect("no nul"), 1);
        assert!(
            evaluate_script(cx, self.global, code, rval.handle_mut(), options).is_ok(),
            "script failed:\n{code}"
        );
        let mut realm = AutoRealm::new_from_handle(cx, self.global);
        f(&mut realm, rval.handle())
    }

    /// Makes the value that `make` writes, with the page's realm entered, the property `name` of the page's
    /// global: for a test that converts a Rust value with a generated type and reads the result in script.
    #[cfg(not(feature = "spidermonkey"))]
    pub fn define_value(
        &mut self,
        name: &str,
        make: impl FnOnce(&mut JSContext, js::rust::MutableHandleValue),
    ) {
        let cx = &mut *self.cx;
        rooted!(&in(cx) let mut value = UndefinedValue());
        {
            let mut realm = AutoRealm::new_from_handle(cx, self.global);
            make(&mut realm, value.handle_mut());
        }
        let name = CString::new(name).expect("no nul");
        assert!(script_bindings::js::JS_SetProperty(
            cx,
            self.global,
            &name,
            value.handle()
        ));
    }

    /// Evaluates `code` in the page's global and gives what it returns to `read`, while it is rooted.
    #[track_caller]
    fn evaluate<R>(&mut self, code: &str, read: impl FnOnce(JSVal) -> R) -> R {
        let cx = &mut *self.cx;
        rooted!(&in(cx) let mut rval = UndefinedValue());
        let options =
            CompileOptionsWrapper::new(cx, CString::new("generator-test").expect("no nul"), 1);
        assert!(
            evaluate_script(cx, self.global, code, rval.handle_mut(), options).is_ok(),
            "script failed:\n{code}"
        );
        read(rval.get())
    }

    /// Evaluates `code` in the page's global and returns the number that it gives.
    ///
    /// # Panics
    /// If the script throws, or does not give a number.
    #[track_caller]
    pub fn eval_number(&mut self, code: &str) -> f64 {
        self.evaluate(code, |value| {
            assert!(value.is_number(), "not a number:\n{code}");
            value.to_number()
        })
    }

    /// Evaluates `code` in the page's global and returns what it gives, which must be a boolean.
    ///
    /// # Panics
    /// If the script throws, or does not give a boolean.
    #[track_caller]
    pub fn eval_bool(&mut self, code: &str) -> bool {
        self.evaluate(code, |value| {
            assert!(value.is_boolean(), "not a boolean:\n{code}");
            value.to_boolean()
        })
    }

    /// Evaluates `code`, which must give `true`. The code runs in a function of its own, so the names that two
    /// checks of one test declare do not meet.
    ///
    /// # Panics
    /// If the script throws, or does not give `true`.
    #[track_caller]
    pub fn check(&mut self, code: &str) {
        let wrapped = format!("(() => {{\n{code}\n}})()");
        assert!(
            self.eval_bool(&wrapped),
            "the script did not give true:\n{code}"
        );
    }

    /// Whether `code` throws an exception of the kind that `kind` names (`"TypeError"`, say), as script sees it.
    ///
    /// # Panics
    /// If the script does not run to its end or its error is not an `Error`.
    #[track_caller]
    pub fn throws(&mut self, kind: &str, code: &str) -> bool {
        let wrapped = format!(
            "(() => {{ try {{\n{code}\n}} catch (error) {{ return error instanceof {kind}; }} return false; }})()"
        );
        self.eval_bool(&wrapped)
    }
}
