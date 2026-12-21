// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! SpiderMonkey as Servo builds it (`mozjs`, through the crate `preck-js`), with its compilers on
//! or, with `--no-jit`, off in the way Servo's preference `js_disable_jit` does it.

use std::ffi::CString;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use js::context::JSContext;
use js::conversions::FromJSValConvertible;
use js::glue::{CreateJobQueue, JobQueueTraps};
use js::jsapi::{
    GetExecutionGlobalFromJSMicroTask, IsJSMicroTask, JSContext as RawContext, JSTracer,
    MutableHandleObject, OnNewGlobalHookOption, ToMaybeWrappedJSMicroTask,
};
use js::jsval::{JSVal, UndefinedValue};
use js::realm::AutoRealm;
use js::rooted;
use js::rust::wrappers2::{
    ClearKeptObjects, HasAnyMicroTasks, JS_AddInterruptCallback, JS_ClearPendingException,
    JS_DequeueNextMicroTask, JS_GetPendingException, JS_IsExceptionPending, JS_NewGlobalObject,
    JobQueueIsEmpty, MaybeGetHostDefinedDataFromJSMicroTask, RunJSMicroTask, SetJobQueue,
};
use js::rust::{
    CompileOptionsWrapper, HandleObject, JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS,
    evaluate_script,
};

use crate::{Config, Kind, Outcome};

pub const NAME: &str = "spidermonkey";
pub const HAS_JIT: bool = true;

/// Milliseconds since `START` after which the running file is stopped; 0 while none runs.
static DEADLINE_MS: AtomicU64 = AtomicU64::new(0);
/// Set by the watchdog thread when it asked for the stop.
static STOP: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn interrupt(_cx: *mut RawContext) -> bool {
    // `false` ends the running script with an exception that script cannot catch.
    !STOP.load(Ordering::SeqCst)
}

// SpiderMonkey wants a job queue before the first promise reaction is queued, and its own
// (`UseInternalJobQueues`) has to be asked for before the runtime starts, which `Runtime::new` does
// not let us do. So this is a queue of the kind Servo sets (`components/script/runtime/job_queue.rs`),
// with nothing of the page in it: no incumbent global, no host data, and only promise jobs, which
// `drain` runs.
static JOB_QUEUE_TRAPS: JobQueueTraps = JobQueueTraps {
    getHostDefinedData: Some(host_defined_data),
    getHostDefinedGlobal: Some(host_defined_global),
    runJobs: Some(run_jobs),
    traceNonGCThingMicroTask: Some(trace_micro_task),
};

unsafe extern "C" fn host_defined_data(
    _cx: *mut RawContext,
    incumbent_global: MutableHandleObject,
    data: MutableHandleObject,
) -> bool {
    incumbent_global.set(ptr::null_mut());
    data.set(ptr::null_mut());
    true
}

unsafe extern "C" fn host_defined_global(_cx: *mut RawContext, out: MutableHandleObject) -> bool {
    out.set(ptr::null_mut());
    true
}

unsafe extern "C" fn run_jobs(_cx: *mut RawContext) {}

unsafe extern "C" fn trace_micro_task(_trc: *mut JSTracer, _value: *mut JSVal) {}

/// Runs the promise jobs that are queued, until none is left: the microtask checkpoint of Servo's
/// `job_queue_microtask_checkpoint`, without the parts that need a page.
fn drain(cx: &mut JSContext) {
    rooted!(&in(cx) let mut generic_task: js::jsapi::GenericMicroTask);
    rooted!(&in(cx) let mut micro_task: *mut js::jsapi::JSMicroTask);
    rooted!(&in(cx) let mut execution_global: *mut js::jsapi::JSObject);
    rooted!(&in(cx) let mut incumbent_global: *mut js::jsapi::JSObject);
    rooted!(&in(cx) let mut data: *mut js::jsapi::JSObject);
    // SAFETY: a live context; every value taken from the queue is rooted before the next call.
    unsafe {
        while HasAnyMicroTasks(cx) {
            JS_DequeueNextMicroTask(cx, generic_task.handle_mut());
            if !HasAnyMicroTasks(cx) {
                JobQueueIsEmpty(cx);
            }
            if !IsJSMicroTask(generic_task.as_ptr()) {
                continue;
            }
            micro_task.set(ToMaybeWrappedJSMicroTask(generic_task.as_ptr()));
            execution_global.set(GetExecutionGlobalFromJSMicroTask(micro_task.get()));
            if execution_global.get().is_null() {
                continue;
            }
            if !MaybeGetHostDefinedDataFromJSMicroTask(
                micro_task.get(),
                incumbent_global.handle_mut(),
                data.handle_mut(),
            ) {
                continue;
            }
            let mut realm = AutoRealm::new_from_handle(cx, execution_global.handle());
            if !RunJSMicroTask(&mut realm, micro_task.handle()) && JS_IsExceptionPending(&realm) {
                // A job that throws is reported on a page; here it is dropped.
                JS_ClearPendingException(&realm);
            }
        }
        ClearKeptObjects(cx);
    }
}

pub struct Engine<'a> {
    cx: &'a mut JSContext,
    global: HandleObject<'a>,
    /// The time a file may run, before it is divided for a short file.
    base_abort: Duration,
    abort: Duration,
    started: Instant,
}

impl Engine<'_> {
    /// The limits of the next files are the configured ones divided by `divisor`.
    pub fn set_limit_divisor(&mut self, divisor: u64) {
        self.abort = self.base_abort / divisor.max(1) as u32;
    }

    pub fn eval(&mut self, name: &str, source: &str, want_value: bool) -> Outcome {
        let cx = &mut *self.cx;
        STOP.store(false, Ordering::SeqCst);
        let started = Instant::now();
        let deadline = (started - self.started + self.abort).as_millis() as u64;
        DEADLINE_MS.store(deadline.max(1), Ordering::SeqCst);

        rooted!(&in(cx) let mut value = UndefinedValue());
        let options = CompileOptionsWrapper::new(cx, CString::new(name).expect("no nul"), 1);
        let result = evaluate_script(cx, self.global, source, value.handle_mut(), options);

        // What the file gave, as text, before the jobs it left are run.
        let mut text = String::new();
        if result.is_ok() {
            if want_value &&
                let Ok(js::conversions::ConversionResult::Success(converted)) =
                    String::from_jsval(cx, value.handle(), ())
            {
                text = converted;
            }
        } else {
            // SAFETY: a live context.
            if unsafe { JS_IsExceptionPending(cx) } {
                rooted!(&in(cx) let mut exception = UndefinedValue());
                if unsafe { JS_GetPendingException(cx, exception.handle_mut()) } {
                    unsafe { JS_ClearPendingException(cx) };
                    if let Ok(js::conversions::ConversionResult::Success(message)) =
                        String::from_jsval(cx, exception.handle(), ())
                    {
                        text = message;
                    }
                }
                unsafe { JS_ClearPendingException(cx) };
            }
        }
        // The promise jobs the file left are part of running it, as they are on Boa.
        drain(cx);
        let total = started.elapsed();
        DEADLINE_MS.store(0, Ordering::SeqCst);
        let stopped = STOP.swap(false, Ordering::SeqCst);

        let kind = match (stopped, result) {
            (true, _) => Kind::Aborted,
            (false, Ok(())) => Kind::Ok,
            (false, Err(())) => Kind::Threw,
        };
        Outcome {
            kind,
            total,
            parse: None,
            text,
        }
    }
}

pub fn run(config: &Config, work: impl FnOnce(&mut Engine)) {
    if config.no_jit {
        // SAFETY: no preconditions; Servo calls it the same way, before the engine starts.
        unsafe { js::jsapi::DisableJitBackend() };
    }
    let engine = JSEngine::init().expect("the engine starts once in a process");
    let mut runtime = Runtime::new(engine.handle());
    let thread_safe = runtime.thread_safe_js_context();
    let started = Instant::now();
    let cx = runtime.cx();
    // SAFETY: a live context; the queue lives as long as the process, which ends without shutting
    // the engine down.
    unsafe {
        SetJobQueue(cx, CreateJobQueue(&JOB_QUEUE_TRAPS) as *mut _);
        JS_AddInterruptCallback(cx, Some(interrupt));
    }

    // The watchdog: asks the engine to call `interrupt` once the running file is past its time.
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(20));
            let deadline = DEADLINE_MS.load(Ordering::SeqCst);
            if deadline != 0 && started.elapsed().as_millis() as u64 > deadline {
                STOP.store(true, Ordering::SeqCst);
                thread_safe.request_interrupt_callback();
            }
        }
    });

    let options = RealmOptions::default();
    // SAFETY: the global object is rooted at once.
    rooted!(&in(cx) let global = unsafe {
        JS_NewGlobalObject(
            cx,
            &SIMPLE_GLOBAL_CLASS,
            ptr::null_mut(),
            OnNewGlobalHookOption::FireOnNewGlobalHook,
            &*options,
        )
    });
    let mut realm = AutoRealm::new_from_handle(cx, global.handle());
    let mut host = Engine {
        // Every file runs with the global object's realm entered, as a script of a page does: turning
        // an exception into text, or running a promise job, needs one.
        cx: &mut realm,
        global: global.handle(),
        base_abort: Duration::from_millis(config.abort_ms),
        abort: Duration::from_millis(config.abort_ms),
        started,
    };
    work(&mut host);
}
