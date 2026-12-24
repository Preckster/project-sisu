/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#[cfg(feature = "spidermonkey")]
use std::ptr;
#[cfg(feature = "spidermonkey")]
use std::sync::LazyLock;

#[cfg(feature = "spidermonkey")]
use js::glue::{AppendToIdVector, CreateProxyHandler, ProxyTraps};
#[cfg(feature = "spidermonkey")]
use js::jsapi::{
    Handle, HandleId, HandleObject, JSCLASS_DELAY_METADATA_BUILDER, JSCLASS_IS_PROXY,
    JSCLASS_RESERVED_SLOTS_MASK, JSCLASS_RESERVED_SLOTS_SHIFT, JSClass, JSClass_NON_NATIVE,
    JSContext, JSErrNum, JSPROP_READONLY, MutableHandle, MutableHandleIdVector,
    MutableHandleObject, ObjectOpResult, PropertyDescriptor, ProxyClassExtension, ProxyClassOps,
    ProxyObjectOps, SymbolCode, UndefinedHandleValue,
};
#[cfg(feature = "spidermonkey")]
use js::jsid::SymbolId;
#[cfg(feature = "spidermonkey")]
use js::jsval::UndefinedValue;
#[cfg(feature = "spidermonkey")]
use js::rust::wrappers2::{GetWellKnownSymbol, JS_SetImmutablePrototype, NewProxyObject};
#[cfg(feature = "spidermonkey")]
use js::rust::{
    Handle as RustHandle, HandleObject as RustHandleObject, MutableHandle as RustMutableHandle,
    MutableHandleObject as RustMutableHandleObject,
};
#[cfg(not(feature = "spidermonkey"))]
use script_bindings::proxyhandler::generic_proxy_getter;
#[cfg(feature = "spidermonkey")]
use script_bindings::proxyhandler::set_property_descriptor;
use script_bindings::str::DOMString;

use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
#[cfg(feature = "spidermonkey")]
use crate::dom::bindings::root::Root;
#[cfg(feature = "spidermonkey")]
use crate::dom::bindings::utils::has_property_on_prototype;
#[cfg(feature = "spidermonkey")]
use crate::dom::globalscope::GlobalScope;
use crate::dom::window::Window;
use crate::js::conversions::ToJSValConvertible;

#[cfg(feature = "spidermonkey")]
struct SyncWrapper(*const libc::c_void);
#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe impl Sync for SyncWrapper {}
#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe impl Send for SyncWrapper {}

#[cfg(feature = "spidermonkey")]
static HANDLER: LazyLock<SyncWrapper> = LazyLock::new(|| {
    let traps = ProxyTraps {
        enter: None,
        getOwnPropertyDescriptor: Some(get_own_property_descriptor),
        defineProperty: Some(define_property),
        ownPropertyKeys: Some(own_property_keys),
        delete_: Some(delete),
        enumerate: None,
        getPrototypeIfOrdinary: Some(get_prototype_if_ordinary),
        getPrototype: None,
        setPrototype: None,
        setImmutablePrototype: None,
        preventExtensions: Some(prevent_extensions),
        isExtensible: Some(is_extensible),
        has: None,
        get: None,
        set: None,
        call: None,
        construct: None,
        hasOwn: None,
        getOwnEnumerablePropertyKeys: None,
        nativeCall: None,
        objectClassIs: None,
        className: Some(class_name),
        fun_toString: None,
        boxedValue_unbox: None,
        defaultValue: None,
        trace: None,
        finalize: None,
        objectMoved: None,
        isCallable: None,
        isConstructor: None,
    };

    #[expect(unsafe_code)]
    unsafe {
        SyncWrapper(CreateProxyHandler(&traps, ptr::null()))
    }
});

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn get_own_property_descriptor(
    cx: *mut JSContext,
    proxy: HandleObject,
    id: HandleId,
    desc: MutableHandle<PropertyDescriptor>,
    is_none: *mut bool,
) -> bool {
    // SAFETY: it is safe to construct a JSContext from an engine callback.
    let mut cx = unsafe { js::context::JSContext::from_ptr(ptr::NonNull::new(cx).unwrap()) };

    if id.is_symbol() {
        if id.get().asBits_ ==
            SymbolId(unsafe { GetWellKnownSymbol(&cx, SymbolCode::toStringTag) }).asBits_
        {
            rooted!(&in(cx) let mut rval = UndefinedValue());
            "WindowProperties".to_jsval(&mut cx, rval.handle_mut());
            set_property_descriptor(
                unsafe { RustMutableHandle::from_raw(desc) },
                rval.handle(),
                JSPROP_READONLY.into(),
                unsafe { &mut *is_none },
            );
        }
        return true;
    }

    let mut found = false;
    let lookup_succeeded = has_property_on_prototype(
        &mut cx,
        unsafe { RustHandle::from_raw(proxy) },
        unsafe { RustHandle::from_raw(id) },
        &mut found,
    );
    if !lookup_succeeded {
        return false;
    }
    if found {
        return true;
    }

    let s = if id.is_string() {
        unsafe {
            DOMString::from_raw_js_string(&cx, id.to_string())
                .expect("Should always be able to convert because id is string")
        }
    } else if id.is_int() {
        // If the property key is an integer index, convert it to a String too.
        // For indexed access on the window object, which may shadow this, see
        // the getOwnPropertyDescriptor trap in dom/windowproxy.rs.
        DOMString::from(id.to_int().to_string())
    } else if id.is_symbol() {
        // Symbol properties were already handled above.
        unreachable!()
    } else {
        unimplemented!()
    };
    if s.is_empty() {
        return true;
    }

    let window = Root::downcast::<Window>(unsafe { GlobalScope::from_object(proxy.get()) })
        .expect("global is not a window");
    if let Some(obj) = window.NamedGetter(&mut cx, s) {
        rooted!(&in(cx) let mut rval = UndefinedValue());
        obj.to_jsval(&mut cx, rval.handle_mut());
        set_property_descriptor(
            unsafe { RustMutableHandle::from_raw(desc) },
            rval.handle(),
            0,
            unsafe { &mut *is_none },
        );
    }
    true
}

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn own_property_keys(
    cx: *mut JSContext,
    _proxy: HandleObject,
    props: MutableHandleIdVector,
) -> bool {
    // TODO is this all we need to return? compare with gecko:
    // https://searchfox.org/mozilla-central/rev/af78418c4b5f2c8721d1a06486cf4cf0b33e1e8d/dom/base/WindowNamedPropertiesHandler.cpp#175-232
    // see also https://github.com/whatwg/html/issues/9068
    unsafe {
        rooted!(in(cx) let mut rooted = SymbolId(js::jsapi::GetWellKnownSymbol(cx, SymbolCode::toStringTag)));
        AppendToIdVector(props, rooted.handle().into());
    }
    true
}

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn define_property(
    _cx: *mut JSContext,
    _proxy: HandleObject,
    _id: HandleId,
    _desc: Handle<PropertyDescriptor>,
    result: *mut ObjectOpResult,
) -> bool {
    unsafe {
        (*result).code_ = JSErrNum::JSMSG_CANT_DEFINE_WINDOW_NAMED_PROPERTY as usize;
    }
    true
}

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn delete(
    _cx: *mut JSContext,
    _proxy: HandleObject,
    _id: HandleId,
    result: *mut ObjectOpResult,
) -> bool {
    unsafe {
        (*result).code_ = JSErrNum::JSMSG_CANT_DELETE_WINDOW_NAMED_PROPERTY as usize;
    }
    true
}

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn get_prototype_if_ordinary(
    _cx: *mut JSContext,
    proxy: HandleObject,
    is_ordinary: *mut bool,
    proto: MutableHandleObject,
) -> bool {
    unsafe {
        *is_ordinary = true;
        proto.set(js::jsapi::GetStaticPrototype(proxy.get()));
    }
    true
}

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn prevent_extensions(
    _cx: *mut JSContext,
    _proxy: HandleObject,
    result: *mut ObjectOpResult,
) -> bool {
    unsafe {
        (*result).code_ = JSErrNum::JSMSG_CANT_PREVENT_EXTENSIONS as usize;
    }
    true
}

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn is_extensible(
    _cx: *mut JSContext,
    _proxy: HandleObject,
    extensible: *mut bool,
) -> bool {
    unsafe {
        *extensible = true;
    }
    true
}

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
unsafe extern "C" fn class_name(_cx: *mut JSContext, _proxy: HandleObject) -> *const libc::c_char {
    c"WindowProperties".as_ptr()
}

#[cfg(feature = "spidermonkey")]
// Maybe this should be a DOMJSClass. See https://bugzilla.mozilla.org/show_bug.cgi?id=787070
#[expect(unsafe_code)]
static CLASS: JSClass = JSClass {
    name: c"WindowProperties".as_ptr(),
    flags: JSClass_NON_NATIVE |
        JSCLASS_IS_PROXY |
        JSCLASS_DELAY_METADATA_BUILDER |
        ((1 & JSCLASS_RESERVED_SLOTS_MASK) << JSCLASS_RESERVED_SLOTS_SHIFT), /* JSCLASS_HAS_RESERVED_SLOTS(1) */
    cOps: unsafe { &ProxyClassOps },
    spec: ptr::null(),
    ext: unsafe { &ProxyClassExtension },
    oOps: unsafe { &ProxyObjectOps },
};

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
pub(crate) fn create(
    cx: &mut js::context::JSContext,
    proto: RustHandleObject,
    mut properties_obj: RustMutableHandleObject,
) {
    unsafe {
        properties_obj.set(NewProxyObject(
            cx,
            HANDLER.0,
            RustHandle::from_raw(UndefinedHandleValue),
            proto.get(),
            &CLASS,
            false,
        ));
    }
    assert!(!properties_obj.get().is_null());
    let mut succeeded = false;
    unsafe {
        assert!(JS_SetImmutablePrototype(
            cx,
            properties_obj.handle(),
            &mut succeeded
        ));
    }
    assert!(succeeded);
}

/// The named properties object of `Window` (`WindowProperties`, between the global's prototype object and
/// `EventTarget`'s): the names of the window's frames and of the named elements of its document
/// (`js::dom::new_named_properties_object`, over the `NamedGetter` of `Window`).
#[cfg(not(feature = "spidermonkey"))]
pub(crate) fn create(
    cx: &mut js::context::JSContext,
    proto: js::rust::HandleObject,
    mut properties_obj: js::rust::MutableHandleObject,
) {
    properties_obj.set(js::dom::new_named_properties_object(
        cx,
        proto,
        "WindowProperties",
        named_property,
    ));
}

/// The value of the name `name` in the window whose global object is `global`, if the window supports it.
#[cfg(not(feature = "spidermonkey"))]
fn named_property(
    context: &mut js::dom::interface::Context,
    global: &js::dom::interface::JsObject,
    name: &js::dom::proxy::JsString,
) -> js::dom::interface::JsResult<Option<js::dom::interface::JsValue>> {
    generic_proxy_getter::<Window>(context, global, |cx, window, rval, found| {
        let name = DOMString::from(name.to_std_string_lossy());
        if let Some(value) = window.NamedGetter(cx, name) {
            value.to_jsval(cx, rval);
            *found = true;
        }
        true
    })
}
