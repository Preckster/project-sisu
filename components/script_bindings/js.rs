/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ffi::CStr;
use std::os::raw::c_uint;
use std::ptr;

use bitflags::bitflags;
use js::context::JSContext;
use js::jsapi::{
    ExceptionStackBehavior, JSClass, JSObject, JSPROP_ENUMERATE, JSPROP_PERMANENT, JSPROP_READONLY,
    MutableHandleIdVector, PropertyDescriptor, jsid,
};
use js::rust::{
    HandleId, HandleObject, HandleValue, MutableHandle, MutableHandleObject, MutableHandleValue,
};

bitflags! {
    /// Flags for property definitions in JavaScript.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct PropertyFlags: u8 {
        /// The property shows up when enumerating properties on the object.
        const ENUMERABLE = 1 << 0;
        /// The property can be changed.
        const WRITABLE = 1 << 1;
        /// The property can be deleted or have its attributes changed.
        const CONFIGURABLE = 1 << 2;
    }
}

impl PropertyFlags {
    /// Convert the flags to the underlying SpiderMonkey `JSPROP_*` attributes, which the stand-in on Boa has
    /// under the same names.
    pub fn as_jsprop_flags(&self) -> u32 {
        let mut attrs: u32 = 0;
        if self.contains(Self::ENUMERABLE) {
            attrs |= JSPROP_ENUMERATE as u32;
        }
        if !self.contains(Self::CONFIGURABLE) {
            attrs |= JSPROP_PERMANENT as u32;
        }
        if !self.contains(Self::WRITABLE) {
            attrs |= JSPROP_READONLY as u32;
        }
        attrs
    }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_DefineProperty`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_DefineProperty(
    cx: &mut JSContext,
    obj: HandleObject,
    name: &CStr,
    value: HandleValue,
    flags: PropertyFlags,
) -> bool {
    let attrs = flags.as_jsprop_flags();
    unsafe { js::rust::wrappers2::JS_DefineProperty(cx, obj, name.as_ptr(), value, attrs) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_HasOwnPropertyById`]: whether `obj` has the own property `id`, in
/// `found`. False, with an exception pending, if asking fails.
#[allow(non_snake_case)]
#[inline]
pub fn JS_HasOwnPropertyById(
    cx: &mut JSContext,
    obj: HandleObject,
    id: HandleId,
    found: &mut bool,
) -> bool {
    unsafe { js::rust::wrappers2::JS_HasOwnPropertyById(cx, obj, id, found) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_SetPendingException`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_SetPendingException(
    cx: &mut JSContext,
    value: HandleValue,
    behavior: ExceptionStackBehavior,
) {
    unsafe { js::rust::wrappers2::JS_SetPendingException(cx, value, behavior) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_IsExceptionPending`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_IsExceptionPending(cx: &mut JSContext) -> bool {
    unsafe { js::rust::wrappers2::JS_IsExceptionPending(cx) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_GetPendingException`]: the pending exception in `vp`, which
/// stays pending; false, with `vp` as it was, if none is.
#[allow(non_snake_case)]
#[inline]
pub fn JS_GetPendingException(cx: &mut JSContext, vp: MutableHandleValue) -> bool {
    unsafe { js::rust::wrappers2::JS_GetPendingException(cx, vp) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_ClearPendingException`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_ClearPendingException(cx: &mut JSContext) {
    unsafe { js::rust::wrappers2::JS_ClearPendingException(cx) }
}

/// Wrapper around [`js::rust::wrappers2::Call`]: calls `fun` with `thisv` and the values of `args`, and stores the
/// result in `rval`. Returns false, with the exception pending, if it throws or is not callable.
///
/// # Safety
/// `args` must hold `length_` values that are rooted for as long as the call lasts: a `HandleValueArray` cannot say
/// so, which is why this is not a safe function. The generated callbacks call `Call` itself (`import.rs`); this
/// is for the code of the crate that is not generated.
#[allow(non_snake_case)]
#[inline]
pub unsafe fn Call(
    cx: &mut JSContext,
    thisv: HandleValue,
    fun: HandleValue,
    args: &js::jsapi::HandleValueArray,
    rval: MutableHandleValue,
) -> bool {
    unsafe { js::rust::wrappers2::Call(cx, thisv, fun, args, rval) }
}

/// Safe wrapper around [`js::rust::wrappers2::CallOriginalPromiseReject`]: a new promise of the current realm,
/// rejected with `value` (`Promise.reject` with the realm's original `Promise`), or null with an exception
/// pending.
///
/// The result is not rooted: root it before anything else can allocate.
#[allow(non_snake_case)]
#[inline]
pub fn CallOriginalPromiseReject(cx: &mut JSContext, value: HandleValue) -> *mut JSObject {
    unsafe { js::rust::wrappers2::CallOriginalPromiseReject(cx, value) }
}

/// Safe wrapper around [`js::rust::wrappers2::CallOriginalPromiseResolve`]: `Promise.resolve(value)` with the
/// current realm's original `Promise` (the value itself if it is such a promise), or null with an exception
/// pending. What `script`'s `Promise` does to convert a `Promise<T>` argument; the test build's does the same.
///
/// The result is not rooted: root it before anything else can allocate.
#[cfg(feature = "generator-tests")]
#[allow(non_snake_case)]
#[inline]
pub fn CallOriginalPromiseResolve(cx: &mut JSContext, value: HandleValue) -> *mut JSObject {
    unsafe { js::rust::wrappers2::CallOriginalPromiseResolve(cx, value) }
}

/// Safe wrapper around [`js::rust::wrappers2::NewPromiseObject`] without an executor: a pending promise of the
/// current realm, for the test build's promises (the test files make no call of the engine's API of their own,
/// `etc/ci/check_engine_calls.py`).
///
/// The result is not rooted: root it before anything else can allocate.
#[cfg(feature = "generator-tests")]
#[allow(non_snake_case)]
pub fn NewPromiseObject(cx: &mut JSContext) -> *mut JSObject {
    js::rooted!(&in(cx) let executor = ptr::null_mut::<JSObject>());
    unsafe { js::rust::wrappers2::NewPromiseObject(cx, executor.handle()) }
}

/// Safe wrapper around [`js::rust::wrappers2::ResolvePromise`], for the test build's promises.
#[cfg(feature = "generator-tests")]
#[allow(non_snake_case)]
#[inline]
pub fn ResolvePromise(cx: &mut JSContext, promise: HandleObject, value: HandleValue) -> bool {
    unsafe { js::rust::wrappers2::ResolvePromise(cx, promise, value) }
}

/// Safe wrapper around [`js::rust::wrappers2::RejectPromise`], for the test build's promises.
#[cfg(feature = "generator-tests")]
#[allow(non_snake_case)]
#[inline]
pub fn RejectPromise(cx: &mut JSContext, promise: HandleObject, value: HandleValue) -> bool {
    unsafe { js::rust::wrappers2::RejectPromise(cx, promise, value) }
}

/// Safe wrapper around [`js::rust::wrappers2::GetPromiseState`], for the test build's promises. `promise`
/// must be a promise.
#[cfg(feature = "generator-tests")]
#[allow(non_snake_case)]
#[inline]
pub fn GetPromiseState(promise: HandleObject) -> js::jsapi::PromiseState {
    unsafe { js::rust::wrappers2::GetPromiseState(promise) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_IdToValue`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_IdToValue(cx: &mut JSContext, id: jsid, vp: MutableHandleValue) -> bool {
    unsafe { js::rust::wrappers2::JS_IdToValue(cx, id, vp) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_GetPropertyById`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_GetPropertyById(
    cx: &mut JSContext,
    obj: HandleObject,
    id: HandleId,
    vp: MutableHandleValue,
) -> bool {
    unsafe { js::rust::wrappers2::JS_GetPropertyById(cx, obj, id, vp) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_NewObject`].
/// Passing `None` for `clasp` creates a plain object.
#[allow(non_snake_case)]
#[inline]
pub fn JS_NewObject(cx: &mut JSContext, clasp: Option<&'static JSClass>) -> *mut JSObject {
    let clasp = clasp.map_or(ptr::null(), |clasp| clasp as *const JSClass);
    unsafe { js::rust::wrappers2::JS_NewObject(cx, clasp) }
}

// SpiderMonkey's: the object of a class with a given prototype, which `wrap.rs` and the unscopables of `interface.rs`
// make. Boa makes a wrapper with `js::dom::wrap` and the unscopables of an interface in issue 13.
#[cfg(feature = "spidermonkey")]
/// Safe wrapper around [`js::rust::wrappers2::JS_NewObjectWithGivenProto`].
/// Passing `None` for `clasp` creates a plain object.
#[allow(non_snake_case)]
#[inline]
pub fn JS_NewObjectWithGivenProto(
    cx: &mut JSContext,
    clasp: Option<&'static JSClass>,
    proto: HandleObject,
) -> *mut JSObject {
    let clasp = clasp.map_or(ptr::null(), |clasp| clasp as *const JSClass);
    unsafe { js::rust::wrappers2::JS_NewObjectWithGivenProto(cx, clasp, proto) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_GetProperty`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_GetProperty(
    cx: &mut JSContext,
    obj: HandleObject,
    name: &CStr,
    vp: MutableHandleValue,
) -> bool {
    unsafe { js::rust::wrappers2::JS_GetProperty(cx, obj, name.as_ptr(), vp) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_SetProperty`]. It is on both engines: the generated glue's
/// tests (`tests/generator_tests/`) put the objects that they make on the page's global with it.
#[allow(non_snake_case)]
#[inline]
pub fn JS_SetProperty(cx: &mut JSContext, obj: HandleObject, name: &CStr, v: HandleValue) -> bool {
    unsafe { js::rust::wrappers2::JS_SetProperty(cx, obj, name.as_ptr(), v) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_GetPrototype`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_GetPrototype(cx: &mut JSContext, obj: HandleObject, result: MutableHandleObject) -> bool {
    unsafe { js::rust::wrappers2::JS_GetPrototype(cx, obj, result) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_SetPrototype`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_SetPrototype(cx: &mut JSContext, obj: HandleObject, proto: HandleObject) -> bool {
    unsafe { js::rust::wrappers2::JS_SetPrototype(cx, obj, proto) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_WrapObject`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_WrapObject(cx: &mut JSContext, obj: MutableHandleObject) -> bool {
    unsafe { js::rust::wrappers2::JS_WrapObject(cx, obj) }
}

/// Safe wrapper around [`js::rust::wrappers2::GetPropertyKeys`].
#[allow(non_snake_case)]
#[inline]
pub fn GetPropertyKeys(
    cx: &mut JSContext,
    obj: HandleObject,
    flags: c_uint,
    props: MutableHandleIdVector,
) -> bool {
    unsafe { js::rust::wrappers2::GetPropertyKeys(cx, obj, flags, props) }
}

/// Safe wrapper around [`js::rust::wrappers2::JS_GetOwnPropertyDescriptorById`].
#[allow(non_snake_case)]
#[inline]
pub fn JS_GetOwnPropertyDescriptorById(
    cx: &mut JSContext,
    obj: HandleObject,
    id: HandleId,
    desc: MutableHandle<PropertyDescriptor>,
    is_none: &mut bool,
) -> bool {
    unsafe { js::rust::wrappers2::JS_GetOwnPropertyDescriptorById(cx, obj, id, desc, is_none) }
}

/// For the test build (the feature `generator-tests`, issue 7 of `docs/design/boa-swap/milestone-3.md`): a new
/// global object of the simple class, with the context's realm options, which is where every test of generated
/// glue starts. A safe wrapper around [`js::rust::wrappers2::JS_NewGlobalObject`], so that the test files make
/// no call of the engine's API of their own (`etc/ci/check_engine_calls.py`).
///
/// The result is not rooted: root it before anything else can allocate.
#[cfg(feature = "generator-tests")]
#[allow(non_snake_case)]
pub fn JS_NewSimpleGlobal(cx: &mut JSContext) -> *mut JSObject {
    let options = js::rust::RealmOptions::default();
    unsafe {
        js::rust::wrappers2::JS_NewGlobalObject(
            cx,
            &js::rust::SIMPLE_GLOBAL_CLASS,
            ptr::null_mut(),
            js::jsapi::OnNewGlobalHookOption::FireOnNewGlobalHook,
            &*options,
        )
    }
}

/// The type of the principals' callbacks that `DomHelpers::principals_callbacks` gives, for the test build's
/// `DomHelpers`, which cannot name `js::glue` without being on the list of `etc/ci/check_engine_calls.py`.
#[cfg(all(feature = "generator-tests", feature = "spidermonkey"))]
pub type PrincipalsCallbacks = js::glue::JSPrincipalsCallbacks;

/// Look at what SpiderMonkey answers when it is asked to finish the loading of an imported module
/// (`FinishLoadingImportedModuleFailed` and its relatives): `finished` is false when it could not. A caller that
/// goes on regardless would leave the exception pending, for the next load to be finished with. Out of memory ends
/// the thread with a panic. Any other exception is cleared, as Gecko does (`HandleFinishLoadingFailure`).
#[cfg(feature = "spidermonkey")]
pub fn check_finished_module_load(cx: &mut JSContext, finished: bool) {
    if finished {
        return;
    }
    assert!(
        !unsafe { js::rust::wrappers2::JS_IsThrowingOutOfMemory(cx) },
        "out of memory while finishing the loading of a module"
    );
    unsafe { js::rust::wrappers2::JS_ClearPendingException(cx) };
}

/// The end of a dynamic import: `namespace` is what `GetModuleNamespace` answered for the module. Resolves `promise`
/// with it. A null answer rejects the promise with the pending exception (undefined if none is pending), as the engine
/// does in its own dynamic import (`DynamicImportResolved`).
#[cfg(feature = "spidermonkey")]
pub fn settle_with_module_namespace(
    cx: &mut JSContext,
    namespace: *mut JSObject,
    promise: HandleObject,
) {
    js::rooted!(&in(cx) let mut value = js::jsval::UndefinedValue());
    let settled = if namespace.is_null() {
        unsafe {
            // Leaves `value` undefined when there is no exception to take.
            js::rust::wrappers2::JS_GetPendingException(cx, value.handle_mut());
            js::rust::wrappers2::JS_ClearPendingException(cx);
            js::rust::wrappers2::RejectPromise(cx, promise, value.handle())
        }
    } else {
        value.set(js::jsval::ObjectValue(namespace));
        unsafe { js::rust::wrappers2::ResolvePromise(cx, promise, value.handle()) }
    };
    if !settled {
        unsafe { js::rust::wrappers2::JS_ClearPendingException(cx) };
    }
}

/// For the test build's runtime on SpiderMonkey, which makes a DOM global with the generated `Wrap` (its realm
/// holds the principals that `ServoJSPrincipals` makes): the callback that frees those principals, which `script`'s
/// `Runtime::new` sets and which the engine calls, through a null pointer if it is not set, when the last
/// reference to them is dropped. A safe wrapper, like `JS_NewSimpleGlobal`.
#[cfg(all(feature = "generator-tests", feature = "spidermonkey"))]
#[allow(non_snake_case)]
pub fn JS_InitTestPrincipalsCallbacks(cx: &mut JSContext) {
    unsafe extern "C" fn destroy_principals(principals: *mut js::jsapi::JSPrincipals) {
        // SAFETY: the engine gives the principals that `ServoJSPrincipals::new` made, whose private data is the
        // `Box<MutableOrigin>` that it leaked.
        unsafe {
            drop(Box::from_raw(
                js::glue::GetRustJSPrincipalsPrivate(principals) as *mut servo_url::MutableOrigin,
            ));
            js::glue::DestroyRustJSPrincipals(principals);
        }
    }
    // SAFETY: `cx` is a context, and the callback is a function that lives as long as the process.
    unsafe {
        js::rust::wrappers2::JS_InitDestroyPrincipalsCallback(cx, Some(destroy_principals));
    }
}

/// For the test build's runtime on SpiderMonkey: the callbacks that preserve a DOM object's wrapper, which
/// `script`'s `Runtime::new` sets (to callbacks that do nothing, as here) for every runtime of the browser. Since
/// SpiderMonkey 153.9 (`mozjs` 0.29) setting the prototype of a DOM object, which the generated `Wrap` of a global
/// does, queues the object for preservation, and the next collection of the runtime (at the latest the one when
/// it is dropped) calls the preserve callback for it, through a null pointer if it is not set. A safe wrapper,
/// like `JS_InitTestPrincipalsCallbacks`.
#[cfg(all(feature = "generator-tests", feature = "spidermonkey"))]
#[allow(non_snake_case)]
pub fn JS_InitTestPreserveWrapperCallbacks(cx: &mut JSContext) {
    unsafe extern "C" fn preserve_wrapper(
        _: *mut js::jsapi::JSContext,
        _: js::jsapi::HandleObject,
    ) -> bool {
        true
    }
    unsafe extern "C" fn has_released_wrapper(_: js::jsapi::HandleObject) -> bool {
        false
    }
    // SAFETY: `cx` is a context, and the callbacks are functions that live as long as the process.
    unsafe {
        js::rust::wrappers2::SetPreserveWrapperCallbacks(
            cx,
            Some(preserve_wrapper),
            Some(has_released_wrapper),
        );
    }
}

// The test of `as_jsprop_flags`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_property_flags_mapping() {
        // Enumerable, Writable, Configurable -> only JSPROP_ENUMERATE
        let all = PropertyFlags::ENUMERABLE | PropertyFlags::WRITABLE | PropertyFlags::CONFIGURABLE;
        assert_eq!(all.as_jsprop_flags(), JSPROP_ENUMERATE as u32);

        // Constant property: Enumerable, but not Writable or Configurable
        // -> JSPROP_ENUMERATE | JSPROP_READONLY | JSPROP_PERMANENT
        let constant = PropertyFlags::ENUMERABLE;
        assert_eq!(
            constant.as_jsprop_flags(),
            (JSPROP_ENUMERATE | JSPROP_READONLY | JSPROP_PERMANENT) as u32
        );

        // Non-enumerable, non-writable, non-configurable (empty)
        // -> JSPROP_READONLY | JSPROP_PERMANENT
        let empty = PropertyFlags::empty();
        assert_eq!(
            empty.as_jsprop_flags(),
            (JSPROP_READONLY | JSPROP_PERMANENT) as u32
        );

        // Writable and Configurable, not Enumerable
        // -> 0
        let method = PropertyFlags::WRITABLE | PropertyFlags::CONFIGURABLE;
        assert_eq!(method.as_jsprop_flags(), 0);
    }
}

#[cfg(all(test, feature = "spidermonkey"))]
mod module_load_tests {
    use js::jsapi::{OnNewGlobalHookOption, PromiseState};
    use js::jsval::UndefinedValue;
    use js::realm::AutoRealm;
    use js::rooted;
    use js::rust::{JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS};

    use super::*;

    // One test, because the engine can be started once in a process.
    #[test]
    fn test_check_finished_module_load() {
        let engine = JSEngine::init().expect("the engine starts once in a process");
        let mut runtime = Runtime::new(engine.handle());
        let context = runtime.cx();
        let options = RealmOptions::default();
        rooted!(&in(context) let global = unsafe {
            js::rust::wrappers2::JS_NewGlobalObject(
                context,
                &SIMPLE_GLOBAL_CLASS,
                ptr::null_mut(),
                OnNewGlobalHookOption::FireOnNewGlobalHook,
                &*options,
            )
        });
        let mut realm = AutoRealm::new_from_handle(context, global.handle());
        let cx: &mut JSContext = &mut realm;
        let pending = |cx: &mut JSContext| JS_IsExceptionPending(cx);

        // A load that was finished: nothing is touched.
        js::error::throw_type_error(cx, c"not ours to clear");
        check_finished_module_load(cx, true);
        assert!(pending(cx));

        // A load that could not be finished leaves nothing behind.
        check_finished_module_load(cx, false);
        assert!(!pending(cx));

        // Nothing pending: an uncatchable failure.
        check_finished_module_load(cx, false);
        assert!(!pending(cx));

        // Out of memory does not go on.
        unsafe { js::rust::wrappers2::JS_ReportOutOfMemory(cx) };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_finished_module_load(cx, false)
        }));
        assert!(result.is_err());
        unsafe { js::rust::wrappers2::JS_ClearPendingException(cx) };

        // What the engine answers when asked for a module's namespace. No answer rejects with the pending error.
        let state =
            |promise: HandleObject| unsafe { js::rust::wrappers2::GetPromiseState(promise) };
        rooted!(&in(cx) let executor = ptr::null_mut::<JSObject>());
        rooted!(&in(cx) let mut result = UndefinedValue());
        rooted!(&in(cx) let mut error = UndefinedValue());

        rooted!(&in(cx) let promise = unsafe { js::rust::wrappers2::NewPromiseObject(cx, executor.handle()) });
        js::error::throw_type_error(cx, c"no namespace");
        assert!(unsafe { js::rust::wrappers2::JS_GetPendingException(cx, error.handle_mut()) });
        settle_with_module_namespace(cx, ptr::null_mut(), promise.handle());
        assert!(!pending(cx));
        assert!(state(promise.handle()) == PromiseState::Rejected);
        unsafe { js::rust::wrappers2::JS_GetPromiseResult(promise.handle(), result.handle_mut()) };
        assert!(error.is_object());
        assert_eq!(result.to_object(), error.to_object());

        // With nothing pending it rejects with undefined.
        rooted!(&in(cx) let promise = unsafe { js::rust::wrappers2::NewPromiseObject(cx, executor.handle()) });
        settle_with_module_namespace(cx, ptr::null_mut(), promise.handle());
        assert!(state(promise.handle()) == PromiseState::Rejected);
        unsafe { js::rust::wrappers2::JS_GetPromiseResult(promise.handle(), result.handle_mut()) };
        assert!(result.is_undefined());

        // An answer resolves the promise with that object.
        rooted!(&in(cx) let promise = unsafe { js::rust::wrappers2::NewPromiseObject(cx, executor.handle()) });
        rooted!(&in(cx) let namespace = unsafe { js::rust::wrappers2::JS_NewPlainObject(cx) });
        settle_with_module_namespace(cx, namespace.get(), promise.handle());
        assert!(state(promise.handle()) == PromiseState::Fulfilled);
        unsafe { js::rust::wrappers2::JS_GetPromiseResult(promise.handle(), result.handle_mut()) };
        assert_eq!(result.to_object(), namespace.get());
    }
}
