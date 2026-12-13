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
use js::rooted;
use js::rust::{
    CompileOptionsWrapper, HandleObject, JSEngine, JSEngineHandle, Runtime, evaluate_script,
};
use script_bindings::js::JS_NewSimpleGlobal;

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

/// Starts a runtime with a global on a thread of its own, runs `test` with it, drops the runtime and ends the
/// thread. Every test of generated glue is written as the argument of this function.
#[track_caller]
pub fn with_page(test: impl FnOnce(&mut Page) + Send + 'static) {
    on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        {
            let cx = runtime.cx();
            // The global is rooted at once, before anything else can allocate. It is dropped before the runtime.
            rooted!(&in(cx) let global = JS_NewSimpleGlobal(cx));
            assert!(!global.get().is_null(), "the runtime has no global");
            let mut page = Page {
                cx,
                global: global.handle(),
            };
            test(&mut page);
        }
        drop(runtime);
    });
}

impl Page<'_> {
    /// The context, for what the helper has no method for.
    pub fn cx(&mut self) -> &mut JSContext {
        self.cx
    }

    /// The global object that the page's script runs in.
    pub fn global(&self) -> HandleObject<'_> {
        self.global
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
