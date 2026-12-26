/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::mem::ManuallyDrop;
use std::sync::Mutex;
#[cfg(feature = "spidermonkey")]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use js::rust::{JSEngine, JSEngineHandle};

static JS_ENGINE: Mutex<Option<JSEngineHandle>> = Mutex::new(None);

pub(crate) fn current_js_engine_handle() -> JSEngineHandle {
    JS_ENGINE.lock().unwrap().as_ref().unwrap().clone()
}

/// The runtimes that are neither destroyed nor left.
#[cfg(feature = "spidermonkey")]
static RUNTIMES: AtomicUsize = AtomicUsize::new(0);
/// Whether a thread that ended by a panic left its runtime (issue #1816). Its handle to the engine
/// is never given back, so `JSEngine` is not dropped.
#[cfg(feature = "spidermonkey")]
static RUNTIME_LEFT: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "spidermonkey")]
pub(crate) fn runtime_made() {
    RUNTIMES.fetch_add(1, Ordering::SeqCst);
}

#[cfg(feature = "spidermonkey")]
pub(crate) fn runtime_destroyed() {
    RUNTIMES.fetch_sub(1, Ordering::SeqCst);
}

#[cfg(feature = "spidermonkey")]
pub(crate) fn runtime_left() {
    RUNTIME_LEFT.store(true, Ordering::SeqCst);
    RUNTIMES.fetch_sub(1, Ordering::SeqCst);
}

pub struct JSEngineSetup(ManuallyDrop<JSEngine>);

impl Default for JSEngineSetup {
    fn default() -> Self {
        let engine = JSEngine::init().unwrap();
        *JS_ENGINE.lock().unwrap() = Some(engine.handle());
        Self(ManuallyDrop::new(engine))
    }
}

impl Drop for JSEngineSetup {
    #[expect(unsafe_code)]
    fn drop(&mut self) {
        *JS_ENGINE.lock().unwrap() = None;

        while !self.0.can_shutdown() {
            #[cfg(feature = "spidermonkey")]
            if RUNTIME_LEFT.load(Ordering::SeqCst) && RUNTIMES.load(Ordering::SeqCst) == 0 {
                // The engine's handle is never given back, so `JSEngine` cannot be dropped. The
                // engine must be shut down all the same: without that the end of the process
                // destroys a lock that the helper threads still use, and crashes. SpiderMonkey
                // allows the call while a runtime is left.
                // SAFETY: the engine was initialized, no runtime is in use any more, and this
                // is the only place that shuts the engine down when a runtime was left.
                unsafe { js::jsapi::JS_ShutDown() };
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        // SAFETY: this is the only place that drops the engine, and it is not used again.
        unsafe { ManuallyDrop::drop(&mut self.0) };
    }
}
