// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that files of several areas of `script` need (issue 9 of
//! `docs/design/boa-swap/milestone-4.md`, section 6.1), on both engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `Handle`, `HandleObject`, `HandleValue`, `MutableHandle`, `MutableHandleObject`, `MutableHandleValue`, `CallArgs` (its methods), `JSErrNum`, `CompilationType`, `ClippedTime`, `IsConstructor` | `mozjs::jsapi` |
//! | `PrivateValue` | `mozjs::jsval` |
//! | `UnwrapObjectStatic` | `mozjs::glue` |
//! | `IntoHandle`, `IntoMutableHandle`, `describe_scripted_caller`, `error_info_from_exception_stack` | `mozjs::rust` |
//! | `GetArrayLength`, `SameValue`, `Construct1`, `JS_ParseJSON`, `JS_HasOwnPropertyById`, `JS_DefineProperty`, `JS_GetPrototype`, `JS_SetPrototype`, `NewDateObject`, `ObjectIsDate`, `DateGetMsecSinceEpoch` | `mozjs::rust::wrappers2` |
//!
//! `CallArgs` is made differently on the two engines (SpiderMonkey's from `vp` and `argc`, Boa's from a
//! `NativeCall`), so here it is only compiled against: a function that reads the arguments and writes a result is
//! written once, with the names that both have. What Boa does with it is in `preck/js/tests/call_args.rs`.

use std::ffi::{CString, c_void};
use std::ptr;

use js::context::JSContext;
use js::glue::UnwrapObjectStatic;
use js::jsapi::{
    CallArgs, ClippedTime, CompilationType, HandleValue as RawHandleValue, HandleValueArray,
    IsConstructor, JSErrNum, JSITER_OWNONLY, JSObject, JSPROP_ENUMERATE, JSPROP_PERMANENT,
    JSPROP_READONLY,
    MutableHandleValue as RawMutableHandleValue,
};
use js::jsval::{
    BooleanValue, DoubleValue, Int32Value, NullValue, ObjectValue, PrivateValue, UndefinedValue,
};
use js::realm::CurrentRealm;
use js::rooted;
use js::rust::wrappers2::{
    Construct1, DateGetMsecSinceEpoch, GetArrayLength, GetPropertyKeys, JS_ClearPendingException,
    JS_DefineProperty, JS_GetProperty, JS_GetPrototype, JS_HasOwnPropertyById,
    JS_IsExceptionPending, JS_NewPlainObject, JS_ParseJSON, JS_SetPrototype, NewDateObject,
    ObjectIsDate, SameValue,
};
use js::rust::{
    CompileOptionsWrapper, HandleObject, HandleValue, IdVector, IntoHandle, IntoMutableHandle,
    MutableHandleValue, describe_scripted_caller, error_info_from_exception_stack, evaluate_script,
};

/// Evaluates `code` in `global` and gives what it makes to `read`, in a rooted slot. `read` is told whether the
/// script finished: if it threw, the value is `undefined` and the exception is pending.
fn evaluate<R>(
    cx: &mut JSContext,
    global: HandleObject,
    code: &str,
    read: impl FnOnce(&mut JSContext, HandleValue, bool) -> R,
) -> R {
    rooted!(&in(cx) let mut value = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("values_names").unwrap(), 1);
    let finished = evaluate_script(cx, global, code, value.handle_mut(), options).is_ok();
    read(cx, value.handle(), finished)
}

/// The raw handles of the C++ interface, and the way back from them: a function that takes the raw forms is
/// written once for both engines, as the callers of `CallArgs` in `script` are.
#[allow(unused_unsafe)] // `Handle::from_raw` is `unsafe` on SpiderMonkey and safe on Boa.
fn raw_handles(cx: &mut JSContext) {
    fn read(raw: RawHandleValue) -> i32 {
        // SAFETY: the handle is that of a rooted slot that is alive.
        unsafe { HandleValue::from_raw(raw) }.get().to_int32()
    }
    fn write(raw: RawMutableHandleValue, value: i32) {
        // SAFETY: the handle is that of a rooted slot that is alive.
        let mut handle = unsafe { MutableHandleValue::from_raw(raw) };
        handle.set(Int32Value(value));
    }

    rooted!(&in(cx) let value = Int32Value(5));
    assert_eq!(read(value.handle().into_handle()), 5);
    rooted!(&in(cx) let mut out = UndefinedValue());
    write(out.handle_mut().into_handle_mut(), 7);
    assert_eq!(out.get().to_int32(), 7);
}

/// What a native function does with its `CallArgs`: reads an argument and `this`, writes the result. Only
/// compiled here; the call is made on Boa in `preck/js/tests/call_args.rs`.
#[allow(dead_code, unused_unsafe)] // `Handle::from_raw` is `unsafe` on SpiderMonkey and safe on Boa.
fn use_call_args(args: &CallArgs) -> bool {
    // SAFETY: the handles are those of the call.
    let first = unsafe { HandleValue::from_raw(args.get(0)) }.get();
    // SAFETY: as above.
    let _this = unsafe { HandleValue::from_raw(args.thisv()) }.get();
    let _callee: *mut JSObject = args.callee();
    let _argc: u32 = args.argc_;
    let _constructing: bool = args.is_constructing();
    // SAFETY: the handle is that of the call.
    let mut rval = unsafe { MutableHandleValue::from_raw(args.rval()) };
    rval.set(first);
    true
}

/// A private value is a pointer that script cannot see, in a `JSVal`, and gives the pointer back.
fn private_values() {
    let local = 42_u32;
    let pointer = &local as *const u32 as *const c_void;
    let value = PrivateValue(pointer);
    assert_eq!(value.to_private(), pointer);
    // A null pointer is a private value too.
    assert!(PrivateValue(ptr::null()).to_private().is_null());
    // It is eight bytes, as every `JSVal` is.
    assert_eq!(size_of_val(&value), 8);
}

/// The numbers of the names of `JSErrNum` that the proxies of `script` write into a result, and of
/// `CompilationType`, which are the engine's.
fn enumerations() {
    assert_eq!(JSErrNum::JSMSG_READ_ONLY as usize, 9);
    assert_eq!(JSErrNum::JSMSG_CANT_SET_PROTO as usize, 75);
    assert_eq!(JSErrNum::JSMSG_CANT_DEFINE_WINDOW_ELEMENT as usize, 643);
    assert_eq!(JSErrNum::JSMSG_CANT_DELETE_WINDOW_ELEMENT as usize, 644);
    assert_eq!(
        JSErrNum::JSMSG_CANT_DEFINE_WINDOW_NAMED_PROPERTY as usize,
        645
    );
    assert_eq!(
        JSErrNum::JSMSG_CANT_DELETE_WINDOW_NAMED_PROPERTY as usize,
        646
    );
    assert_eq!(JSErrNum::JSMSG_CANT_PREVENT_EXTENSIONS as usize, 647);
    assert_eq!(JSErrNum::JSMSG_WASM_ERROR_CONSUMING_RESPONSE as usize, 687);
    assert_eq!(CompilationType::DirectEval as i32, 0);
    assert_eq!(CompilationType::IndirectEval as i32, 1);
    assert_eq!(CompilationType::Function as i32, 2);
    assert_eq!(CompilationType::Undefined as i32, 3);
}

/// A `Date` made from a time says that it is a date and gives the time back; an object that is not one says no; a
/// time that is not a number is an invalid date.
fn dates(cx: &mut JSContext) {
    // SAFETY: the object is rooted at once, and the handles are rooted.
    unsafe {
        rooted!(&in(cx) let date = NewDateObject(cx, ClippedTime { t: 86_400_000.0 }));
        assert!(!date.get().is_null());
        let mut is_date = false;
        assert!(ObjectIsDate(cx, date.handle(), &mut is_date));
        assert!(is_date);
        let mut time = 0.0;
        assert!(DateGetMsecSinceEpoch(cx, date.handle(), &mut time));
        assert_eq!(time, 86_400_000.0);

        rooted!(&in(cx) let invalid = NewDateObject(cx, ClippedTime { t: f64::NAN }));
        assert!(DateGetMsecSinceEpoch(cx, invalid.handle(), &mut time));
        assert!(time.is_nan());

        rooted!(&in(cx) let plain = JS_NewPlainObject(cx));
        assert!(ObjectIsDate(cx, plain.handle(), &mut is_date));
        assert!(!is_date);
    }
}

/// JSON text is parsed into the values that the standard says; text that is not JSON is a pending exception.
fn json(cx: &mut JSContext) {
    let text: Vec<u16> = r#"{"a":[1,2,3],"b":"x","c":null}"#.encode_utf16().collect();
    // SAFETY: the pointers are those of a vector that is alive, and the handles are rooted.
    unsafe {
        rooted!(&in(cx) let mut value = UndefinedValue());
        assert!(JS_ParseJSON(
            cx,
            text.as_ptr(),
            text.len() as u32,
            value.handle_mut()
        ));
        assert!(value.get().is_object());
        rooted!(&in(cx) let object = value.get().to_object());

        rooted!(&in(cx) let mut member = UndefinedValue());
        assert!(JS_GetProperty(
            cx,
            object.handle(),
            c"a".as_ptr(),
            member.handle_mut()
        ));
        assert!(member.get().is_object());
        rooted!(&in(cx) let array = member.get().to_object());
        let mut length = 0;
        assert!(GetArrayLength(cx, array.handle(), &mut length));
        assert_eq!(length, 3);

        assert!(JS_GetProperty(
            cx,
            object.handle(),
            c"c".as_ptr(),
            member.handle_mut()
        ));
        assert!(member.get().is_null());

        // Not JSON: false, and an exception is pending.
        let bad: Vec<u16> = "{".encode_utf16().collect();
        rooted!(&in(cx) let mut nothing = UndefinedValue());
        assert!(!JS_ParseJSON(
            cx,
            bad.as_ptr(),
            bad.len() as u32,
            nothing.handle_mut()
        ));
        assert!(JS_IsExceptionPending(cx));
        JS_ClearPendingException(cx);

        // No text at all is not JSON either.
        let empty: Vec<u16> = Vec::new();
        assert!(!JS_ParseJSON(cx, empty.as_ptr(), 0, nothing.handle_mut()));
        assert!(JS_IsExceptionPending(cx));
        JS_ClearPendingException(cx);
    }
}

/// `SameValue` is `Object.is`: `NaN` is the same as `NaN`, `0` and `-0` are not the same, an object is the same as
/// itself and as nothing else.
fn same_values(cx: &mut JSContext) {
    // SAFETY: the handles are rooted.
    unsafe {
        let mut same = false;
        rooted!(&in(cx) let nan = DoubleValue(f64::NAN));
        rooted!(&in(cx) let other_nan = DoubleValue(f64::NAN));
        assert!(SameValue(cx, nan.handle(), other_nan.handle(), &mut same));
        assert!(same);

        rooted!(&in(cx) let zero = DoubleValue(0.0));
        rooted!(&in(cx) let minus_zero = DoubleValue(-0.0));
        assert!(SameValue(cx, zero.handle(), minus_zero.handle(), &mut same));
        assert!(!same);

        rooted!(&in(cx) let first = JS_NewPlainObject(cx));
        rooted!(&in(cx) let second = JS_NewPlainObject(cx));
        rooted!(&in(cx) let first_value = ObjectValue(first.get()));
        rooted!(&in(cx) let again = ObjectValue(first.get()));
        rooted!(&in(cx) let second_value = ObjectValue(second.get()));
        assert!(SameValue(
            cx,
            first_value.handle(),
            again.handle(),
            &mut same
        ));
        assert!(same);
        assert!(SameValue(
            cx,
            first_value.handle(),
            second_value.handle(),
            &mut same
        ));
        assert!(!same);

        rooted!(&in(cx) let one = Int32Value(1));
        rooted!(&in(cx) let one_double = DoubleValue(1.0));
        assert!(SameValue(cx, one.handle(), one_double.handle(), &mut same));
        assert!(same);
    }
}

/// A class is a constructor and an arrow function is not; `Construct1` makes the object and gives the exception of
/// a constructor that throws.
fn constructors(cx: &mut JSContext, global: HandleObject) {
    for (code, expected) in [
        ("(class A { constructor() { this.made = true; } })", true),
        ("(function F() { this.made = true; })", true),
        ("(() => 1)", false),
        ("({})", false),
    ] {
        evaluate(cx, global, code, |cx, value, finished| {
            assert!(finished, "{code}");
            rooted!(&in(cx) let object = value.get().to_object());
            // SAFETY: a live object.
            assert_eq!(unsafe { IsConstructor(object.get()) }, expected, "{code}");
        });
    }

    evaluate(
        cx,
        global,
        "(class A { constructor(...args) { this.count = args.length; } })",
        |cx, constructor, _| {
            rooted!(&in(cx) let mut made = ptr::null_mut::<JSObject>());
            // SAFETY: the handles are rooted, and there are no arguments.
            let constructed = unsafe {
                Construct1(
                    cx,
                    constructor,
                    &HandleValueArray::empty(),
                    made.handle_mut(),
                )
            };
            assert!(constructed);
            assert!(!made.get().is_null());
            rooted!(&in(cx) let mut count = UndefinedValue());
            // SAFETY: the handles are rooted.
            assert!(unsafe {
                JS_GetProperty(cx, made.handle(), c"count".as_ptr(), count.handle_mut())
            });
            assert_eq!(count.get().to_number(), 0.0);
        },
    );

    evaluate(
        cx,
        global,
        "(class B { constructor() { throw new RangeError('no'); } })",
        |cx, constructor, _| {
            rooted!(&in(cx) let mut made = ptr::null_mut::<JSObject>());
            // SAFETY: the handles are rooted, and there are no arguments.
            let constructed = unsafe {
                Construct1(
                    cx,
                    constructor,
                    &HandleValueArray::empty(),
                    made.handle_mut(),
                )
            };
            assert!(!constructed);
            // SAFETY: a live context.
            unsafe {
                assert!(JS_IsExceptionPending(cx));
                JS_ClearPendingException(cx);
            }
        },
    );
}

/// An own property, defined with `JS_DefineProperty`, is asked for by its key; the prototype of a plain object is
/// `Object.prototype`, and that of `Object.create(null)` is none; `UnwrapObjectStatic` is the object itself.
fn properties(cx: &mut JSContext, global: HandleObject) {
    // SAFETY: the handles are rooted.
    unsafe {
        rooted!(&in(cx) let object = JS_NewPlainObject(cx));
        rooted!(&in(cx) let value = Int32Value(5));
        assert!(JS_DefineProperty(
            cx,
            object.handle(),
            c"answer".as_ptr(),
            value.handle(),
            JSPROP_ENUMERATE as u32,
        ));
        rooted!(&in(cx) let mut read = UndefinedValue());
        assert!(JS_GetProperty(
            cx,
            object.handle(),
            c"answer".as_ptr(),
            read.handle_mut()
        ));
        assert_eq!(read.get().to_int32(), 5);

        // The id of the property, from the keys of the object.
        let mut ids = IdVector::new(cx);
        assert!(GetPropertyKeys(
            cx,
            object.handle(),
            JSITER_OWNONLY,
            ids.handle_mut()
        ));
        assert_eq!(ids.len(), 1);
        rooted!(&in(cx) let id = ids[0]);
        let mut found = false;
        assert!(JS_HasOwnPropertyById(
            cx,
            object.handle(),
            id.handle(),
            &mut found
        ));
        assert!(found);

        // Not an own property of another object, which has the same key.
        rooted!(&in(cx) let other = JS_NewPlainObject(cx));
        assert!(JS_HasOwnPropertyById(
            cx,
            other.handle(),
            id.handle(),
            &mut found
        ));
        assert!(!found);

        // A key that is only inherited is not own: `toString` is on `Object.prototype`, so a plain object has it
        // (`in`) and does not have it of its own. The id is taken from an object that has the key of its own.
        rooted!(&in(cx) let holder = JS_NewPlainObject(cx));
        assert!(JS_DefineProperty(
            cx,
            holder.handle(),
            c"toString".as_ptr(),
            value.handle(),
            JSPROP_ENUMERATE as u32,
        ));
        let mut inherited_ids = IdVector::new(cx);
        assert!(GetPropertyKeys(
            cx,
            holder.handle(),
            JSITER_OWNONLY,
            inherited_ids.handle_mut()
        ));
        assert_eq!(inherited_ids.len(), 1);
        rooted!(&in(cx) let inherited = inherited_ids[0]);
        assert!(JS_HasOwnPropertyById(
            cx,
            holder.handle(),
            inherited.handle(),
            &mut found
        ));
        assert!(found);
        assert!(JS_HasOwnPropertyById(
            cx,
            other.handle(),
            inherited.handle(),
            &mut found
        ));
        assert!(!found, "toString is inherited by `other`, not its own");

        rooted!(&in(cx) let mut prototype = ptr::null_mut::<JSObject>());
        assert!(JS_GetPrototype(cx, object.handle(), prototype.handle_mut()));
        assert!(!prototype.get().is_null());
        assert_eq!(UnwrapObjectStatic(object.get()), object.get());

        // The prototype is set, and set to none; `other` is made the prototype of `object`, then taken off.
        assert!(JS_SetPrototype(cx, object.handle(), other.handle()));
        rooted!(&in(cx) let mut now = ptr::null_mut::<JSObject>());
        assert!(JS_GetPrototype(cx, object.handle(), now.handle_mut()));
        assert_eq!(now.get(), other.get());
        rooted!(&in(cx) let none = ptr::null_mut::<JSObject>());
        assert!(JS_SetPrototype(cx, object.handle(), none.handle()));
        assert!(JS_GetPrototype(cx, object.handle(), now.handle_mut()));
        assert!(now.get().is_null());
    }

    evaluate(cx, global, "Object.create(null)", |cx, value, _| {
        rooted!(&in(cx) let bare = value.get().to_object());
        rooted!(&in(cx) let mut prototype = ptr::null_mut::<JSObject>());
        // SAFETY: the handles are rooted.
        assert!(unsafe { JS_GetPrototype(cx, bare.handle(), prototype.handle_mut()) });
        assert!(prototype.get().is_null());
    });
}

/// The attributes that `JS_DefineProperty` is given are the property's: read back through script's own
/// `Object.getOwnPropertyDescriptor`, a property that is read-only and permanent is neither writable nor
/// configurable, and one that is not enumerable says so; a property with only `JSPROP_ENUMERATE` is all three.
fn attributes(cx: &mut JSContext, global: HandleObject) {
    // (the attributes, then what the descriptor must say: writable, enumerable, configurable)
    let cases = [
        (JSPROP_ENUMERATE as u32, [true, true, true]),
        (
            (JSPROP_READONLY | JSPROP_PERMANENT) as u32,
            [false, false, false],
        ),
        (
            (JSPROP_ENUMERATE | JSPROP_READONLY) as u32,
            [false, true, true],
        ),
        (
            (JSPROP_ENUMERATE | JSPROP_PERMANENT) as u32,
            [true, true, false],
        ),
    ];
    for (attrs, [writable, enumerable, configurable]) in cases {
        // SAFETY: the handles are rooted.
        unsafe {
            rooted!(&in(cx) let object = JS_NewPlainObject(cx));
            rooted!(&in(cx) let value = Int32Value(7));
            assert!(JS_DefineProperty(
                cx,
                object.handle(),
                c"k".as_ptr(),
                value.handle(),
                attrs,
            ));
            rooted!(&in(cx) let probe = ObjectValue(object.get()));
            assert!(JS_DefineProperty(
                cx,
                global,
                c"attribute_probe".as_ptr(),
                probe.handle(),
                JSPROP_ENUMERATE as u32,
            ));
        }
        let code = format!(
            "(() => {{ const d = Object.getOwnPropertyDescriptor(attribute_probe, 'k'); \
             return d.value === 7 && d.writable === {writable} && d.enumerable === {enumerable} \
             && d.configurable === {configurable}; }})()"
        );
        evaluate(cx, global, &code, |_, value, finished| {
            assert!(finished);
            assert!(
                value.get().to_boolean(),
                "attributes {attrs}: writable {writable}, enumerable {enumerable}, configurable {configurable}"
            );
        });
    }
}

/// With no script running there is no scripted caller; an exception that script threw is taken off the context and
/// tells its message; a value that is not an error says what it is; with nothing pending there is nothing to tell.
fn errors(cx: &mut JSContext, global: HandleObject) {
    assert!(describe_scripted_caller(cx).is_err());

    // An error object.
    evaluate(
        cx,
        global,
        "throw new RangeError('boom')",
        |cx, _, finished| {
            assert!(!finished);
            rooted!(&in(cx) let mut thrown = NullValue());
            let info = error_info_from_exception_stack(cx, thrown.handle_mut())
                .expect("an error is reported");
            assert!(info.message.contains("boom"), "{}", info.message);
            assert!(thrown.get().is_object());
            // SAFETY: a live context.
            assert!(!unsafe { JS_IsExceptionPending(cx) });
        },
    );

    // A value that is not an error.
    evaluate(cx, global, "throw 'plain'", |cx, _, finished| {
        assert!(!finished);
        rooted!(&in(cx) let mut thrown = NullValue());
        let info =
            error_info_from_exception_stack(cx, thrown.handle_mut()).expect("a value is reported");
        assert!(info.message.contains("plain"), "{}", info.message);
        assert!(thrown.get().is_string());
    });

    // Nothing pending: mozjs still answers (with "uncaught exception: undefined"), Boa answers with none; callers
    // look for a pending exception first, so only what both do is checked: nothing is pending afterwards.
    rooted!(&in(cx) let mut thrown = BooleanValue(true));
    let _ = error_info_from_exception_stack(cx, thrown.handle_mut());
    // SAFETY: a live context.
    assert!(!unsafe { JS_IsExceptionPending(cx) });
}

fn names(cx: &mut JSContext) {
    let current = CurrentRealm::assert(cx).global().get();
    rooted!(&in(cx) let global = current);
    raw_handles(cx);
    private_values();
    enumerations();
    dates(cx);
    json(cx);
    same_values(cx);
    constructors(cx, global.handle());
    properties(cx, global.handle());
    attributes(cx, global.handle());
    errors(cx, global.handle());
}

#[test]
fn the_shared_names_by_the_paths_of_mozjs() {
    preck_js_check::run(names);
}
