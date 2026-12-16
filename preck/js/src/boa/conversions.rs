// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::conversions`: Rust values to and from `JSVal`, for the types of WebIDL that this slice
//! covers: booleans, numbers and strings, and `Option` of them.
//!
//! The rules are those of WebIDL, as `mozjs` writes them: `boolean` is `ToBoolean`; the integer
//! types wrap, throw or clamp as `ConversionBehavior` says; `USVString` replaces lone
//! surrogates with U+FFFD.

use std::borrow::Cow;
use std::ffi::CStr;

use super::context::JSContext;
use super::error::throw_type_error;
use super::gc::{HandleValue, Heap, MutableHandleValue};
use super::jsapi::JSObject;
use super::jsval::{
    BooleanValue, DoubleValue, Int32Value, JSVal, NullValue, ObjectOrNullValue, StringValue,
    UInt32Value, UndefinedValue,
};
use super::object::string_to_raw;
use super::value::{from_jsval, set_pending};

/// Converts a Rust value into a `JSVal`.
pub trait ToJSValConvertible {
    /// Converts `self` and writes the result to `rval`.
    fn to_jsval(&self, cx: &mut JSContext, rval: MutableHandleValue);
}

/// The result of a conversion that can fail without an exception.
#[derive(PartialEq, Eq, Clone, Debug)]
pub enum ConversionResult<T> {
    /// Everything went fine.
    Success(T),
    /// The conversion failed, with no exception pending.
    Failure(Cow<'static, CStr>),
}

impl<T> ConversionResult<T> {
    /// The value, if the conversion succeeded.
    pub fn get_success_value(&self) -> Option<&T> {
        match *self {
            ConversionResult::Success(ref v) => Some(v),
            _ => None,
        }
    }
}

/// Converts a `JSVal` into a Rust value.
pub trait FromJSValConvertible: Sized {
    /// A setting for the conversion; `()` where there is none.
    type Config;

    /// Converts `val`. `Err(())` means that an exception is pending; `Ok(Failure(reason))` means
    /// that there is none.
    // `mozjs` has this signature, and the stand-in must have it too.
    #[allow(clippy::result_unit_err)]
    fn from_jsval(
        cx: &mut JSContext,
        val: HandleValue,
        option: Self::Config,
    ) -> Result<ConversionResult<Self>, ()>;
}

/// What to do with an integer that is out of range.
#[derive(PartialEq, Eq, Clone, Debug)]
pub enum ConversionBehavior {
    /// Wrap into the integer's range.
    Default,
    /// Throw a `TypeError`.
    EnforceRange,
    /// Clamp into the integer's range.
    Clamp,
}

fn to_number(cx: &mut JSContext, value: HandleValue) -> Result<f64, ()> {
    let value = value.get();
    if value.is_number() {
        return Ok(value.to_number());
    }
    // SAFETY: a handle holds a live value.
    let value = unsafe { from_jsval(value) };
    match value.to_number(&mut cx.state().ctx) {
        Ok(number) => Ok(number),
        Err(error) => {
            set_pending(cx, error);
            Err(())
        },
    }
}

/// `d` modulo 2^`bits`, in `0..2^bits`; 0 for `NaN` and the infinities (ECMAScript's `ToInt32`
/// and its relatives).
fn wrap(d: f64, bits: u32) -> i128 {
    if !d.is_finite() {
        return 0;
    }
    let modulus = 2f64.powi(bits as i32);
    // The remainder of a division of doubles is exact, and below 2^64 in magnitude here.
    ((d.trunc() % modulus) as i128).rem_euclid(1i128 << bits)
}

macro_rules! convert_int {
    ($t:ty, $bits:expr, $min:expr, $max:expr, $to:expr) => {
        impl ToJSValConvertible for $t {
            #[inline]
            fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
                let to: fn($t) -> JSVal = $to;
                rval.set(to(*self));
            }
        }

        impl FromJSValConvertible for $t {
            type Config = ConversionBehavior;

            fn from_jsval(
                cx: &mut JSContext,
                val: HandleValue,
                option: ConversionBehavior,
            ) -> Result<ConversionResult<$t>, ()> {
                let number = to_number(cx, val)?;
                match option {
                    ConversionBehavior::Default => {
                        Ok(ConversionResult::Success(wrap(number, $bits) as $t))
                    },
                    ConversionBehavior::EnforceRange => {
                        if number.is_infinite() {
                            throw_type_error(cx, c"value out of range in an EnforceRange argument");
                            return Err(());
                        }
                        let rounded = number.signum() * number.abs().floor();
                        if ($min..=$max).contains(&rounded) {
                            Ok(ConversionResult::Success(rounded as $t))
                        } else {
                            throw_type_error(cx, c"value out of range in an EnforceRange argument");
                            Err(())
                        }
                    },
                    ConversionBehavior::Clamp => {
                        // Round half to even, as WebIDL's ConvertToInt does; NaN is 0.
                        let clamped = if number.is_nan() {
                            0.0
                        } else {
                            number.clamp($min, $max).round_ties_even()
                        };
                        Ok(ConversionResult::Success(clamped as $t))
                    },
                }
            }
        }
    };
}

// https://webidl.spec.whatwg.org/#es-byte and the five after it.
convert_int!(i8, 32, -128.0, 127.0, |v: i8| Int32Value(i32::from(v)));
convert_int!(u8, 32, 0.0, 255.0, |v: u8| Int32Value(i32::from(v)));
convert_int!(i16, 32, -32768.0, 32767.0, |v: i16| Int32Value(i32::from(
    v
)));
convert_int!(u16, 32, 0.0, 65535.0, |v: u16| Int32Value(i32::from(v)));
convert_int!(i32, 32, -2147483648.0, 2147483647.0, Int32Value);
convert_int!(u32, 32, 0.0, 4294967295.0, UInt32Value);
// `long long` and `unsigned long long` are held to the integers that a double holds exactly.
convert_int!(
    i64,
    64,
    -9007199254740991.0,
    9007199254740991.0,
    |v: i64| DoubleValue(v as f64)
);
convert_int!(u64, 64, 0.0, 9007199254740991.0, |v: u64| DoubleValue(
    v as f64
));

// https://webidl.spec.whatwg.org/#es-boolean
impl ToJSValConvertible for bool {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(BooleanValue(*self));
    }
}

// https://webidl.spec.whatwg.org/#es-boolean
impl FromJSValConvertible for bool {
    type Config = ();

    fn from_jsval(
        _cx: &mut JSContext,
        val: HandleValue,
        _option: (),
    ) -> Result<ConversionResult<bool>, ()> {
        // SAFETY: a handle holds a live value.
        Ok(ConversionResult::Success(
            unsafe { from_jsval(val.get()) }.to_boolean(),
        ))
    }
}

// https://webidl.spec.whatwg.org/#es-float
impl ToJSValConvertible for f32 {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(DoubleValue(f64::from(*self)));
    }
}

// https://webidl.spec.whatwg.org/#es-float
impl FromJSValConvertible for f32 {
    type Config = ();

    fn from_jsval(
        cx: &mut JSContext,
        val: HandleValue,
        _option: (),
    ) -> Result<ConversionResult<f32>, ()> {
        to_number(cx, val).map(|f| ConversionResult::Success(f as f32))
    }
}

// https://webidl.spec.whatwg.org/#es-double
impl ToJSValConvertible for f64 {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(DoubleValue(*self));
    }
}

// https://webidl.spec.whatwg.org/#es-double
impl FromJSValConvertible for f64 {
    type Config = ();

    fn from_jsval(
        cx: &mut JSContext,
        val: HandleValue,
        _option: (),
    ) -> Result<ConversionResult<f64>, ()> {
        to_number(cx, val).map(ConversionResult::Success)
    }
}

// https://webidl.spec.whatwg.org/#es-USVString
impl ToJSValConvertible for str {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        let raw = string_to_raw(boa_engine::JsString::from(self));
        // SAFETY: the pointer stays valid until the next collection, and `set` takes a counted
        // handle of its own.
        rval.set(StringValue(unsafe { &*raw }));
    }
}

// https://webidl.spec.whatwg.org/#es-USVString
impl ToJSValConvertible for String {
    #[inline]
    fn to_jsval(&self, cx: &mut JSContext, rval: MutableHandleValue) {
        (**self).to_jsval(cx, rval);
    }
}

// https://webidl.spec.whatwg.org/#es-USVString
impl FromJSValConvertible for String {
    type Config = ();

    fn from_jsval(
        cx: &mut JSContext,
        value: HandleValue,
        _config: (),
    ) -> Result<ConversionResult<String>, ()> {
        // SAFETY: a handle holds a live value.
        let value = unsafe { from_jsval(value.get()) };
        match value.to_string(&mut cx.state().ctx) {
            Ok(string) => Ok(ConversionResult::Success(string.to_std_string_lossy())),
            Err(error) => {
                set_pending(cx, error);
                Err(())
            },
        }
    }
}

/// The Rust string for a string of the engine (`mozjs::conversions::jsstr_to_string`). Code units that are not
/// valid UTF-16 (a lone surrogate) become U+FFFD.
///
/// # Safety
/// `jsstr` must point to a live string, which something roots.
pub unsafe fn jsstr_to_string(
    _cx: &JSContext,
    jsstr: std::ptr::NonNull<super::jsapi::JSString>,
) -> String {
    // SAFETY: the caller promises that the string is alive.
    let string = unsafe { super::object::string_from_raw(jsstr) };
    string.to_std_string_lossy()
}

impl ToJSValConvertible for () {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(UndefinedValue());
    }
}

impl ToJSValConvertible for JSVal {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(*self);
    }
}

/// An object, or `null`: `mozjs`'s `impl ToJSValConvertible for *mut JSObject` (`js::conversions`). It is what
/// `#[dom_struct]` writes for every DOM struct, through `Reflector::get_jsobject()`, whose handle derefs to
/// the pointer. `mozjs` also wraps the object for the realm that `cx` is in, which one world's wrapper needs
/// no more than a realm's own object does (`js::dom::wrap` is the way to another world's wrapper).
impl ToJSValConvertible for *mut JSObject {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(ObjectOrNullValue(*self));
    }
}

impl FromJSValConvertible for JSVal {
    type Config = ();

    fn from_jsval(
        _cx: &mut JSContext,
        value: HandleValue,
        _option: (),
    ) -> Result<ConversionResult<JSVal>, ()> {
        Ok(ConversionResult::Success(value.get()))
    }
}

impl ToJSValConvertible for Heap<JSVal> {
    #[inline]
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(self.get());
    }
}

impl<T: ToJSValConvertible> ToJSValConvertible for Option<T> {
    #[inline]
    fn to_jsval(&self, cx: &mut JSContext, mut rval: MutableHandleValue) {
        match self {
            Some(value) => value.to_jsval(cx, rval),
            None => rval.set(NullValue()),
        }
    }
}

impl<T: FromJSValConvertible> FromJSValConvertible for Option<T> {
    type Config = T::Config;

    fn from_jsval(
        cx: &mut JSContext,
        value: HandleValue,
        option: T::Config,
    ) -> Result<ConversionResult<Option<T>>, ()> {
        if value.get().is_null_or_undefined() {
            Ok(ConversionResult::Success(None))
        } else {
            Ok(match T::from_jsval(cx, value, option)? {
                ConversionResult::Success(v) => ConversionResult::Success(Some(v)),
                ConversionResult::Failure(v) => ConversionResult::Failure(v),
            })
        }
    }
}

impl<T: ToJSValConvertible + ?Sized> ToJSValConvertible for &'_ T {
    #[inline]
    fn to_jsval(&self, cx: &mut JSContext, rval: MutableHandleValue) {
        (**self).to_jsval(cx, rval)
    }
}
