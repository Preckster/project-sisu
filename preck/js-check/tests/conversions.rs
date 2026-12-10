// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Converting numbers, booleans and strings to values and back.

use js::context::JSContext;
use js::conversions::{
    ConversionBehavior, ConversionResult, FromJSValConvertible, ToJSValConvertible,
};
use js::jsval::{BooleanValue, DoubleValue, Int32Value, JSVal, NullValue, UndefinedValue};
use js::rooted;
use js::rust::wrappers2::{
    JS_ClearPendingException, JS_GetProperty, JS_IsExceptionPending, JS_NewPlainObject,
    JS_SetProperty,
};

/// The value for `value`, as the scripting layer makes it for a return value.
fn to_js<T: ToJSValConvertible + ?Sized>(cx: &mut JSContext, value: &T) -> JSVal {
    rooted!(&in(cx) let mut out = UndefinedValue());
    value.to_jsval(cx, out.handle_mut());
    out.get()
}

/// `T` from `value`, which must work and leave no exception.
fn from_js<T: FromJSValConvertible>(cx: &mut JSContext, value: JSVal, config: T::Config) -> T {
    rooted!(&in(cx) let value = value);
    match T::from_jsval(cx, value.handle(), config) {
        Ok(ConversionResult::Success(converted)) => converted,
        Ok(ConversionResult::Failure(reason)) => panic!("failed: {reason:?}"),
        Err(()) => panic!("an exception is pending"),
    }
}

/// Whether the conversion throws, which leaves an exception pending that this clears.
fn throws<T: FromJSValConvertible>(cx: &mut JSContext, value: JSVal, config: T::Config) -> bool {
    rooted!(&in(cx) let value = value);
    let threw = T::from_jsval(cx, value.handle(), config).is_err();
    // SAFETY: a live context.
    unsafe {
        assert_eq!(JS_IsExceptionPending(cx), threw);
        JS_ClearPendingException(cx);
        assert!(!JS_IsExceptionPending(cx));
    }
    threw
}

fn numbers(cx: &mut JSContext) {
    // Integers become int32 where they fit, and doubles where they do not.
    assert!(to_js(cx, &5i32).is_int32());
    assert_eq!(to_js(cx, &-5i32).to_int32(), -5);
    assert!(to_js(cx, &200u8).is_int32());
    assert!(to_js(cx, &-7i16).is_int32());
    assert!(to_js(cx, &u32::MAX).is_number());
    assert_eq!(to_js(cx, &u32::MAX).to_number(), 4294967295.0);
    assert!(to_js(cx, &7u32).is_int32());
    assert_eq!(
        to_js(cx, &9007199254740991i64).to_number(),
        9007199254740991.0
    );
    assert_eq!(
        to_js(cx, &9007199254740991u64).to_number(),
        9007199254740991.0
    );
    assert!(to_js(cx, &3.5f64).is_double());
    assert_eq!(to_js(cx, &3.5f64).to_double(), 3.5);
    assert_eq!(to_js(cx, &1.5f32).to_number(), 1.5);
    assert!(to_js(cx, &f64::NAN).to_number().is_nan());
    assert_eq!(to_js(cx, &f64::NEG_INFINITY).to_number(), f64::NEG_INFINITY);

    // And back, whichever kind the value is.
    let behaviour = ConversionBehavior::Default;
    assert_eq!(from_js::<i32>(cx, Int32Value(-8), behaviour.clone()), -8);
    assert_eq!(from_js::<i32>(cx, DoubleValue(-8.0), behaviour.clone()), -8);
    assert_eq!(from_js::<i8>(cx, Int32Value(-8), behaviour.clone()), -8);
    assert_eq!(from_js::<u8>(cx, Int32Value(200), behaviour.clone()), 200);
    assert_eq!(
        from_js::<i16>(cx, Int32Value(-300), behaviour.clone()),
        -300
    );
    assert_eq!(
        from_js::<u16>(cx, Int32Value(60000), behaviour.clone()),
        60000
    );
    assert_eq!(
        from_js::<u32>(cx, DoubleValue(4294967295.0), behaviour.clone()),
        u32::MAX
    );
    assert_eq!(
        from_js::<i64>(cx, DoubleValue(-9007199254740991.0), behaviour.clone()),
        -9007199254740991
    );
    assert_eq!(
        from_js::<u64>(cx, DoubleValue(9007199254740991.0), behaviour.clone()),
        9007199254740991
    );
    assert_eq!(from_js::<f64>(cx, DoubleValue(3.5), ()), 3.5);
    assert_eq!(from_js::<f64>(cx, Int32Value(3), ()), 3.0);
    assert_eq!(from_js::<f32>(cx, DoubleValue(0.25), ()), 0.25);
    assert!(from_js::<f64>(cx, DoubleValue(f64::NAN), ()).is_nan());

    // Integers that do not fit wrap, as WebIDL says. Fractions are cut off, not rounded.
    assert_eq!(
        from_js::<i32>(cx, DoubleValue(4294967301.0), behaviour.clone()),
        5
    );
    assert_eq!(
        from_js::<i32>(cx, DoubleValue(2147483648.0), behaviour.clone()),
        i32::MIN
    );
    assert_eq!(from_js::<i32>(cx, DoubleValue(-1.9), behaviour.clone()), -1);
    assert_eq!(
        from_js::<i32>(cx, DoubleValue(f64::NAN), behaviour.clone()),
        0
    );
    assert_eq!(
        from_js::<i32>(cx, DoubleValue(f64::INFINITY), behaviour.clone()),
        0
    );
    assert_eq!(
        from_js::<u32>(cx, Int32Value(-1), behaviour.clone()),
        u32::MAX
    );
    assert_eq!(from_js::<u8>(cx, Int32Value(300), behaviour.clone()), 44);
    assert_eq!(from_js::<i8>(cx, Int32Value(200), behaviour.clone()), -56);
    assert_eq!(from_js::<u16>(cx, Int32Value(-1), behaviour.clone()), 65535);
    assert_eq!(
        from_js::<u64>(cx, DoubleValue(-1.0), behaviour.clone()),
        u64::MAX
    );

    // Out of range with `EnforceRange` throws, and in range does not.
    let enforce = ConversionBehavior::EnforceRange;
    assert_eq!(from_js::<u8>(cx, Int32Value(255), enforce.clone()), 255);
    assert_eq!(from_js::<u8>(cx, DoubleValue(2.9), enforce.clone()), 2);
    assert!(throws::<u8>(cx, Int32Value(256), enforce.clone()));
    assert!(throws::<u8>(cx, Int32Value(-1), enforce.clone()));
    assert!(throws::<i32>(
        cx,
        DoubleValue(f64::INFINITY),
        enforce.clone()
    ));
    assert!(throws::<i32>(cx, DoubleValue(f64::NAN), enforce.clone()));
    assert!(!throws::<i32>(cx, Int32Value(4), enforce.clone()));

    // `Clamp` takes the nearest value, halves to even.
    let clamp = ConversionBehavior::Clamp;
    assert_eq!(from_js::<u8>(cx, Int32Value(300), clamp.clone()), 255);
    assert_eq!(from_js::<u8>(cx, Int32Value(-5), clamp.clone()), 0);
    assert_eq!(from_js::<u8>(cx, DoubleValue(2.5), clamp.clone()), 2);
    assert_eq!(from_js::<u8>(cx, DoubleValue(3.5), clamp.clone()), 4);
    assert_eq!(
        from_js::<i16>(cx, DoubleValue(-40000.0), clamp.clone()),
        i16::MIN
    );
    assert_eq!(from_js::<i32>(cx, DoubleValue(f64::NAN), clamp.clone()), 0);

    // Other kinds of value are made numbers first.
    assert_eq!(from_js::<f64>(cx, NullValue(), ()), 0.0);
    assert_eq!(from_js::<f64>(cx, BooleanValue(true), ()), 1.0);
    assert!(from_js::<f64>(cx, UndefinedValue(), ()).is_nan());
    let text = to_js(cx, "12.5");
    assert_eq!(from_js::<f64>(cx, text, ()), 12.5);
    let text = to_js(cx, "not a number");
    assert!(from_js::<f64>(cx, text, ()).is_nan());
    let text = to_js(cx, "17");
    assert_eq!(from_js::<i32>(cx, text, behaviour), 17);
}

fn booleans(cx: &mut JSContext) {
    assert!(to_js(cx, &true).is_boolean());
    assert!(to_js(cx, &true).to_boolean());
    assert!(!to_js(cx, &false).to_boolean());
    assert!(from_js::<bool>(cx, BooleanValue(true), ()));
    assert!(!from_js::<bool>(cx, BooleanValue(false), ()));

    // Every other kind of value is true or false by the rules of the language.
    assert!(from_js::<bool>(cx, Int32Value(5), ()));
    assert!(!from_js::<bool>(cx, Int32Value(0), ()));
    assert!(from_js::<bool>(cx, DoubleValue(0.5), ()));
    assert!(!from_js::<bool>(cx, DoubleValue(0.0), ()));
    assert!(!from_js::<bool>(cx, DoubleValue(-0.0), ()));
    assert!(!from_js::<bool>(cx, DoubleValue(f64::NAN), ()));
    assert!(!from_js::<bool>(cx, NullValue(), ()));
    assert!(!from_js::<bool>(cx, UndefinedValue(), ()));
    let text = to_js(cx, "x");
    assert!(from_js::<bool>(cx, text, ()));
    let text = to_js(cx, "");
    assert!(!from_js::<bool>(cx, text, ()));
    // SAFETY: rooted as it is made.
    rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
    assert!(from_js::<bool>(
        cx,
        js::jsval::ObjectValue(object.get()),
        ()
    ));
}

fn strings(cx: &mut JSContext) {
    for sample in [
        "hello",
        "",
        "héllo ☃",
        "𝄞 clef",
        "tab\tand\nnewline",
        "nul\0inside",
    ] {
        let value = to_js(cx, sample);
        assert!(value.is_string(), "{sample:?}");
        rooted!(&in(cx) let value = value);
        let back = match String::from_jsval(cx, value.handle(), ()) {
            Ok(ConversionResult::Success(back)) => back,
            _ => panic!("no string for {sample:?}"),
        };
        assert_eq!(back, sample);
    }
    // `String` and `&str` convert alike.
    let owned = String::from("owned");
    let from_owned = to_js(cx, &owned);
    assert!(from_owned.is_string());
    assert_eq!(from_js::<String>(cx, from_owned, ()), "owned");

    // Other kinds of value are made strings first.
    assert_eq!(from_js::<String>(cx, Int32Value(5), ()), "5");
    assert_eq!(from_js::<String>(cx, DoubleValue(1.5), ()), "1.5");
    assert_eq!(from_js::<String>(cx, BooleanValue(true), ()), "true");
    assert_eq!(from_js::<String>(cx, NullValue(), ()), "null");
    assert_eq!(from_js::<String>(cx, UndefinedValue(), ()), "undefined");

    // `Option` is `null` or the value.
    assert!(to_js(cx, &None::<i32>).is_null());
    assert_eq!(to_js(cx, &Some(3i32)).to_int32(), 3);
    assert_eq!(
        from_js::<Option<i32>>(cx, NullValue(), ConversionBehavior::Default),
        None
    );
    assert_eq!(
        from_js::<Option<i32>>(cx, UndefinedValue(), ConversionBehavior::Default),
        None
    );
    assert_eq!(
        from_js::<Option<i32>>(cx, Int32Value(3), ConversionBehavior::Default),
        Some(3)
    );
}

/// A string that goes into the engine as a property comes out equal, and a number too.
fn through_a_property(cx: &mut JSContext) {
    // SAFETY: rooted as it is made.
    rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
    rooted!(&in(cx) let mut value = UndefinedValue());
    rooted!(&in(cx) let mut out = UndefinedValue());

    "kept ☃".to_jsval(cx, value.handle_mut());
    // SAFETY: the handles are rooted, and the names are C strings.
    assert!(unsafe { JS_SetProperty(cx, object.handle(), c"s".as_ptr(), value.handle()) });
    1234.5f64.to_jsval(cx, value.handle_mut());
    assert!(unsafe { JS_SetProperty(cx, object.handle(), c"d".as_ptr(), value.handle()) });
    true.to_jsval(cx, value.handle_mut());
    assert!(unsafe { JS_SetProperty(cx, object.handle(), c"b".as_ptr(), value.handle()) });

    assert!(unsafe { JS_GetProperty(cx, object.handle(), c"s".as_ptr(), out.handle_mut()) });
    assert!(out.get().is_string());
    assert_eq!(from_js::<String>(cx, out.get(), ()), "kept ☃");
    assert!(unsafe { JS_GetProperty(cx, object.handle(), c"d".as_ptr(), out.handle_mut()) });
    assert_eq!(from_js::<f64>(cx, out.get(), ()), 1234.5);
    assert!(unsafe { JS_GetProperty(cx, object.handle(), c"b".as_ptr(), out.handle_mut()) });
    assert!(from_js::<bool>(cx, out.get(), ()));
}

#[test]
fn conversions() {
    preck_js_check::run(|cx| {
        numbers(cx);
        booleans(cx);
        strings(cx);
        through_a_property(cx);
    });
}
