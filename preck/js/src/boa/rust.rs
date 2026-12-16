// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::rust`: handles, the engine and runtime, and the global class, plus
//! `js::rust::wrappers2`, the functions of SpiderMonkey's interface that this slice offers.

use std::cell::Cell;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use boa_engine::Context;

use super::context::{JSContext, RawJSContext};
pub use super::gc::{
    Handle, HandleObject, HandleString, HandleValue, MutableHandle, MutableHandleObject,
    MutableHandleString, MutableHandleValue, Trace,
};
use super::jsapi;
use super::jsapi::{JSClass, JSClassOps};

thread_local! {
    /// The context of this thread's runtime, while there is one ([`Runtime::get`]).
    static RUNTIME_CONTEXT: Cell<Option<NonNull<RawJSContext>>> = const { Cell::new(None) };
}

/// Options for a new realm. Not used by this slice.
#[derive(Default)]
pub struct RealmOptions(jsapi::RealmOptions);

impl Deref for RealmOptions {
    type Target = jsapi::RealmOptions;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for RealmOptions {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[derive(PartialEq)]
enum EngineState {
    Uninitialized,
    Initialized,
    ShutDown,
}

static ENGINE_STATE: Mutex<EngineState> = Mutex::new(EngineState::Uninitialized);

/// Why the engine could not be started.
#[derive(Debug)]
pub enum JSEngineError {
    /// It is running already.
    AlreadyInitialized,
    /// It was shut down, and cannot be started again.
    AlreadyShutDown,
    /// Not used on Boa.
    InitFailed,
}

/// The engine of the process. As on SpiderMonkey, it can be started once.
pub struct JSEngine {
    outstanding_handles: Arc<AtomicU32>,
    // Keeps the type on the thread that made it.
    marker: PhantomData<*mut ()>,
}

/// A handle that a `Runtime` needs, to keep the engine alive.
pub struct JSEngineHandle(Arc<AtomicU32>);

impl Clone for JSEngineHandle {
    fn clone(&self) -> JSEngineHandle {
        self.0.fetch_add(1, Ordering::SeqCst);
        JSEngineHandle(self.0.clone())
    }
}

impl Drop for JSEngineHandle {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl JSEngine {
    /// Starts the engine.
    pub fn init() -> Result<JSEngine, JSEngineError> {
        let mut state = ENGINE_STATE
            .lock()
            .expect("the engine state is not poisoned");
        match *state {
            EngineState::Initialized => Err(JSEngineError::AlreadyInitialized),
            EngineState::ShutDown => Err(JSEngineError::AlreadyShutDown),
            EngineState::Uninitialized => {
                *state = EngineState::Initialized;
                Ok(JSEngine {
                    outstanding_handles: Arc::new(AtomicU32::new(0)),
                    marker: PhantomData,
                })
            },
        }
    }

    /// Whether every handle has been given back.
    pub fn can_shutdown(&self) -> bool {
        self.outstanding_handles.load(Ordering::SeqCst) == 0
    }

    /// A handle for a `Runtime`.
    pub fn handle(&self) -> JSEngineHandle {
        self.outstanding_handles.fetch_add(1, Ordering::SeqCst);
        JSEngineHandle(self.outstanding_handles.clone())
    }
}

impl Drop for JSEngine {
    fn drop(&mut self) {
        let mut state = ENGINE_STATE
            .lock()
            .expect("the engine state is not poisoned");
        *state = EngineState::ShutDown;
        assert!(
            self.can_shutdown(),
            "There are outstanding JSEngineHandles."
        );
    }
}

/// A runtime: Boa's context, with the thread's collector. One per thread.
pub struct Runtime {
    /// The context, from `Box::leak`: owned by the runtime, given back in `drop`, and reached
    /// only through this pointer and copies of it (`cx`, [`Runtime::get`]), so that no `Box` of
    /// it is moved or used while they are.
    state: NonNull<RawJSContext>,
    cx: JSContext,
    _engine: JSEngineHandle,
}

impl Runtime {
    /// Makes the runtime of this thread.
    pub fn new(engine: JSEngineHandle) -> Runtime {
        assert!(
            RUNTIME_CONTEXT.get().is_none(),
            "this thread has a runtime already"
        );
        let mut state = Box::new(RawJSContext::new(Context::default()));
        // The realm that the context starts in, so that `AutoRealm::new` on its global enters it
        // from another realm.
        let global = state.ctx.global_object();
        let realm = state.ctx.realm().clone();
        super::object::register_realm(&mut state.ctx, &global, &realm);
        // With the feature `gc-stress`, the thread is in the mode that collects at every
        // allocation from here on (`js::dom::start_thread`). Not before: the thousands of objects
        // that Boa makes for its built-ins are not what the mode is for.
        #[cfg(target_pointer_width = "64")]
        super::dom::start_thread();
        let state = NonNull::from(Box::leak(state));
        // SAFETY: the context is alive as long as the runtime, and this is its first `JSContext`.
        let cx = unsafe { JSContext::from_ptr(state) };
        RUNTIME_CONTEXT.set(Some(state));
        Runtime {
            state,
            cx,
            _engine: engine,
        }
    }

    /// The context of this thread's runtime, or `None` if the thread has none, as on
    /// SpiderMonkey. `script_bindings` uses it where no `JSContext` is at hand (when a
    /// `PermanentRoot` is dropped, for instance).
    ///
    /// The pointer is the one that every `JSContext` of the runtime holds. A `JSContext` made
    /// from it with [`JSContext::from_ptr`] is subject to that function's rules: in particular,
    /// `from_ptr` panics while a native function that `js::context::in_native_function` runs is
    /// running on the thread, because that function's own `JSContext` is the one to use then.
    pub fn get() -> Option<NonNull<RawJSContext>> {
        RUNTIME_CONTEXT.get()
    }

    /// The context.
    pub fn cx(&mut self) -> &mut JSContext {
        &mut self.cx
    }

    /// The context, for what cannot collect.
    pub fn cx_no_gc(&self) -> &JSContext {
        &self.cx
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // Boa frees what is left while the thread's other state is being destroyed, and a
        // thread must not be left with live objects (the plan, 4.1: "Leaving a thread in
        // order"). So what the thread holds for pointers (the realms and the strings that were
        // handed out) goes, the context goes, and everything is collected.
        super::object::clear_thread_state();
        super::roots::clear();
        RUNTIME_CONTEXT.set(None);
        // SAFETY: made by `Box::leak` in `new` and given back here only; `cx` is not used again,
        // and `Runtime::get` gives no pointer from now on.
        drop(unsafe { Box::from_raw(self.state.as_ptr()) });
        boa_gc::force_collect();
    }
}

/// What `evaluate_script` is told about a script: its name and its first line, for the messages and the
/// stack of an error. SpiderMonkey's wrapper of this name also holds the options that its compiler is given;
/// on Boa there are none, so only the name and the line are kept.
pub struct CompileOptionsWrapper {
    filename: std::ffi::CString,
    line: u32,
}

impl CompileOptionsWrapper {
    /// The options for a script called `filename` that begins at `line`.
    pub fn new(_cx: &JSContext, filename: std::ffi::CString, line: u32) -> Self {
        CompileOptionsWrapper { filename, line }
    }

    /// The name of the script.
    pub fn filename(&self) -> &str {
        self.filename.to_str().unwrap_or("<not UTF-8>")
    }

    /// The first line of the script.
    pub fn line(&self) -> u32 {
        self.line
    }
}

/// Runs a script in the realm of `glob` and stores what it gives in `rval`. If it throws, the error is the
/// pending exception of the context and the result is `Err(())`, as on SpiderMonkey.
///
/// Boa gives the value of the last statement, as SpiderMonkey does. A symbol or a big integer is a
/// `TypeError` (the stand-in has no `JSVal` for them). `rval` must be a rooted slot, as the result of
/// `rooted!` is.
// The error is the pending exception of the context, and the signature copies mozjs's `evaluate_script`.
#[allow(clippy::result_unit_err)]
pub fn evaluate_script(
    cx: &mut JSContext,
    glob: HandleObject,
    script: &str,
    mut rval: MutableHandleValue,
    _options: CompileOptionsWrapper,
) -> Result<(), ()> {
    let mut realm = super::realm::AutoRealm::new_from_handle(cx, glob);
    let result = realm
        .state()
        .ctx
        .eval(boa_engine::Source::from_bytes(script));
    // A Rust panic that a native function of the DOM caught (`js::panic::wrap_panic`) stopped the script as an
    // error that script cannot catch: it goes on here, on the Rust side of the call, as it does after
    // `mozjs`'s `evaluate_script`.
    super::panic::maybe_resume_unwind();
    match result {
        Ok(value) => match super::value::to_jsval(&mut realm, &value) {
            Some(value) => {
                rval.set(value);
                Ok(())
            },
            None => Err(()),
        },
        Err(error) => {
            super::value::set_pending(&mut realm, error);
            Err(())
        },
    }
}

/// `ToString` of ECMAScript (`mozjs::rust::ToString`): the string that `value` converts to, or null with the
/// exception pending if the conversion throws (a symbol, an object whose `toString` throws).
///
/// The string is not rooted: the caller puts it in a rooting slot before anything else can allocate, as on
/// SpiderMonkey.
///
/// # Safety
/// `value` must hold a live value, as every handle does.
pub unsafe fn ToString(cx: &mut JSContext, value: HandleValue) -> *mut jsapi::JSString {
    // SAFETY: a handle holds a live value.
    let value = unsafe { super::value::from_jsval(value.get()) };
    match value.to_string(&mut cx.state().ctx) {
        Ok(string) => super::object::string_to_raw(string),
        Err(error) => {
            super::value::set_pending(cx, error);
            std::ptr::null_mut()
        },
    }
}

static SIMPLE_GLOBAL_CLASS_OPS: JSClassOps = JSClassOps {
    addProperty: None,
    delProperty: None,
    enumerate: None,
    newEnumerate: None,
    resolve: None,
    mayResolve: None,
    finalize: None,
    call: None,
    construct: None,
    trace: None,
};

/// A simple class for global objects, mainly for tests. On Boa the class of a global is not
/// used: every global is Boa's own global object.
pub static SIMPLE_GLOBAL_CLASS: JSClass = JSClass {
    name: c"Global".as_ptr(),
    flags: 0,
    cOps: &raw const SIMPLE_GLOBAL_CLASS_OPS,
    spec: std::ptr::null(),
    ext: std::ptr::null(),
    oOps: std::ptr::null(),
};

/// The functions of SpiderMonkey's interface that this slice offers, as `js::rust::wrappers2`.
pub mod wrappers2 {
    use std::ffi::{CStr, c_char};

    use boa_engine::object::JsObject;
    use boa_engine::{JsError, JsString};

    use super::super::context::JSContext;
    use super::super::gc::{HandleObject, HandleValue, MutableHandleValue};
    use super::super::jsapi::{
        ExceptionStackBehavior, GCReason, JSClass, JSObject, JSPrincipals, OnNewGlobalHookOption,
        RealmOptions, Value,
    };
    use super::super::object::{ClassData, object_to_raw, register_realm};
    use super::super::roots;
    use super::super::value::{from_jsval, set_pending, to_jsval};

    fn property_key(name: *const c_char) -> JsString {
        // SAFETY: the caller of the public functions promises a valid C string.
        let name = unsafe { CStr::from_ptr(name) };
        JsString::from(name.to_string_lossy().as_ref())
    }

    /// Makes a new realm with a global object and returns the global.
    ///
    /// The class, the principals and the options are ignored: the global is Boa's. Returns null,
    /// with an exception pending, if Boa cannot make the realm.
    ///
    /// # Safety
    /// As on SpiderMonkey, the result must be rooted before anything else can allocate.
    pub unsafe fn JS_NewGlobalObject(
        cx: &mut JSContext,
        _clasp: *const JSClass,
        _principals: *mut JSPrincipals,
        _hook_option: OnNewGlobalHookOption,
        _options: *const RealmOptions,
    ) -> *mut JSObject {
        let realm = match cx.state().ctx.create_realm() {
            Ok(realm) => realm,
            Err(error) => {
                set_pending(cx, error);
                return std::ptr::null_mut();
            },
        };
        let ctx = &mut cx.state().ctx;
        let old = ctx.enter_realm(realm.clone());
        let global = ctx.global_object();
        ctx.enter_realm(old);
        register_realm(ctx, &global, &realm);
        object_to_raw(&global)
    }

    /// Makes an object like `{}` in the current realm.
    ///
    /// # Safety
    /// As on SpiderMonkey, the result must be rooted before anything else can allocate.
    pub unsafe fn JS_NewPlainObject(cx: &mut JSContext) -> *mut JSObject {
        let ctx = &mut cx.state().ctx;
        let object = JsObject::with_object_proto(ctx.intrinsics());
        object_to_raw(&object)
    }

    /// Makes an object of a class in the current realm. Boa calls the class's `finalize` when it
    /// frees the object. The first argument is null (there is no `GCContext`); the second is the
    /// dying object's address (`ClassData::this`), which is good while the finalizer runs and
    /// must not be used to make a handle (`stand-in-slice-1.md`, row 10). A null `clasp` is
    /// SpiderMonkey's plain class: the object is the one that [`JS_NewPlainObject`] makes.
    ///
    /// # Safety
    /// `clasp` must be null or outlive the object. As on SpiderMonkey, the result must be rooted
    /// before anything else can allocate.
    pub unsafe fn JS_NewObject(cx: &mut JSContext, clasp: *const JSClass) -> *mut JSObject {
        if clasp.is_null() {
            // SAFETY: as for this function.
            return unsafe { JS_NewPlainObject(cx) };
        }
        let ctx = &mut cx.state().ctx;
        let prototype = ctx.intrinsics().constructors().object().prototype();
        let realm = ctx.realm().clone();
        let object = ClassData::object(clasp, realm, prototype);
        object_to_raw(&object)
    }

    /// Whether `obj` or its prototype chain has the property `name`, in `*foundp`. Returns false,
    /// with an exception pending, if asking fails (a proxy's trap that throws).
    ///
    /// # Safety
    /// `name` must be a valid C string, `obj` a live object and `foundp` writable.
    pub unsafe fn JS_HasProperty(
        cx: &mut JSContext,
        obj: HandleObject,
        name: *const c_char,
        foundp: *mut bool,
    ) -> bool {
        let key = property_key(name);
        // SAFETY: the handle holds a live object.
        let object = unsafe { object_of(obj) };
        match object.has_property(key, &mut cx.state().ctx) {
            Ok(found) => {
                // SAFETY: the caller promises a writable `foundp`.
                unsafe { *foundp = found };
                true
            },
            Err(error) => {
                set_pending(cx, error);
                false
            },
        }
    }

    /// Whether `obj` has the own property `name`, in `*foundp`. Returns false, with an exception
    /// pending, if asking fails.
    ///
    /// # Safety
    /// `name` must be a valid C string, `obj` a live object and `foundp` writable.
    pub unsafe fn JS_HasOwnProperty(
        cx: &mut JSContext,
        obj: HandleObject,
        name: *const c_char,
        foundp: *mut bool,
    ) -> bool {
        let key = property_key(name);
        // SAFETY: the handle holds a live object.
        let object = unsafe { object_of(obj) };
        match object.has_own_property(key, &mut cx.state().ctx) {
            Ok(found) => {
                // SAFETY: the caller promises a writable `foundp`.
                unsafe { *foundp = found };
                true
            },
            Err(error) => {
                set_pending(cx, error);
                false
            },
        }
    }

    /// Reads a property. Returns false, with an exception pending, if reading fails.
    ///
    /// # Safety
    /// `name` must be a valid C string and `obj` a live object.
    pub unsafe fn JS_GetProperty(
        cx: &mut JSContext,
        obj: HandleObject,
        name: *const c_char,
        mut vp: MutableHandleValue,
    ) -> bool {
        let key = property_key(name);
        // SAFETY: the handle holds a live object.
        let object = unsafe { object_of(obj) };
        match object.get(key, &mut cx.state().ctx) {
            Ok(value) => match to_jsval(cx, &value) {
                Some(value) => {
                    vp.set(value);
                    true
                },
                None => false,
            },
            Err(error) => {
                set_pending(cx, error);
                false
            },
        }
    }

    /// Writes a property. Returns false, with an exception pending, if writing fails.
    ///
    /// # Safety
    /// `name` must be a valid C string, `obj` a live object, and `v` a live value.
    pub unsafe fn JS_SetProperty(
        cx: &mut JSContext,
        obj: HandleObject,
        name: *const c_char,
        v: HandleValue,
    ) -> bool {
        let key = property_key(name);
        // SAFETY: the handles hold live values.
        let (object, value) = unsafe { (object_of(obj), from_jsval(v.get())) };
        match object.set(key, value, true, &mut cx.state().ctx) {
            Ok(_) => true,
            Err(error) => {
                set_pending(cx, error);
                false
            },
        }
    }

    /// Runs a full collection.
    ///
    /// # Safety
    /// As on SpiderMonkey, anything that is not rooted may be freed.
    pub unsafe fn JS_GC(_cx: &mut JSContext, _reason: GCReason) {
        boa_gc::force_collect();
    }

    /// Whether an exception is pending.
    ///
    /// # Safety
    /// None needed beyond a live context; `unsafe` as on SpiderMonkey.
    pub unsafe fn JS_IsExceptionPending(cx: &JSContext) -> bool {
        cx.is_pending()
    }

    /// Clears the pending exception.
    ///
    /// # Safety
    /// None needed beyond a live context; `unsafe` as on SpiderMonkey.
    pub unsafe fn JS_ClearPendingException(cx: &JSContext) {
        cx.clear_pending();
    }

    /// Makes `v` the pending exception, in place of any that was: what script sees thrown when the native
    /// function that is running returns. `behavior` is not used (Boa keeps no stack with the exception).
    ///
    /// # Safety
    /// `v` must hold a live value; `unsafe` as on SpiderMonkey.
    pub unsafe fn JS_SetPendingException(
        cx: &mut JSContext,
        v: HandleValue,
        _behavior: ExceptionStackBehavior,
    ) {
        // SAFETY: the handle holds a live value.
        let value = unsafe { from_jsval(v.get()) };
        set_pending(cx, JsError::from_opaque(value));
    }

    /// The pending exception, as a value, in `vp`, and leaves it pending. Returns false, and leaves `vp`
    /// as it was, if none is pending. An error that the engine made (a `TypeError` of a conversion, say) is
    /// made an object here, and that object stays pending, so that a second call gives the same object.
    ///
    /// # Safety
    /// None needed beyond a live context; `unsafe` as on SpiderMonkey.
    pub unsafe fn JS_GetPendingException(cx: &mut JSContext, mut vp: MutableHandleValue) -> bool {
        let Some(error) = cx.take_pending() else {
            return false;
        };
        let value = error.into_opaque(&mut cx.state().ctx);
        let value = match value {
            Ok(value) => value,
            // An error that cannot be made a value (an engine error that script cannot catch) stays
            // pending as it was, and there is no value to give.
            Err(error) => {
                set_pending(cx, error);
                return false;
            },
        };
        // The value is put back first: the pending slot roots it while it is converted.
        set_pending(cx, JsError::from_opaque(value.clone()));
        match to_jsval(cx, &value) {
            Some(raw) => {
                vp.set(raw);
                true
            },
            // A symbol or a big integer that was thrown: the stand-in has no value for it, and the
            // conversion has replaced the pending exception by its `TypeError`.
            None => false,
        }
    }

    /// Makes the location `vp` a root until [`RemoveRawValueRoot`]: the value in it is kept alive
    /// even if `vp` is in an object that the collector traces. Returns true. `name` is not used.
    ///
    /// On Boa the root is a counted handle in a table of the thread, made now; a write to a
    /// stand-in slot (`Heap::set`) is followed, a write through the pointer is not.
    ///
    /// # Safety
    /// `vp` must point at a live `JSVal` that holds a live value, and must stay valid until the
    /// root is removed or the runtime ends.
    pub unsafe fn AddRawValueRoot(_cx: &JSContext, vp: *mut Value, _name: *const c_char) -> bool {
        // SAFETY: as for the caller.
        unsafe { roots::add(vp) }
    }

    /// Ends the root that [`AddRawValueRoot`] made at `vp`. Nothing happens if there is none.
    ///
    /// # Safety
    /// None needed beyond a live context; `unsafe` as on SpiderMonkey.
    pub unsafe fn RemoveRawValueRoot(_cx: &JSContext, vp: *mut Value) {
        roots::remove(vp);
    }

    /// # Safety
    /// The handle must hold a live object.
    unsafe fn object_of(handle: HandleObject) -> JsObject {
        let pointer = std::ptr::NonNull::new(handle.get()).expect("the object is not null");
        // SAFETY: the caller promises that the object is alive.
        unsafe { super::super::object::object_from_raw(pointer) }
    }
}
