// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 11 of `docs/design/boa-swap/milestone-4.md` (structured cloning, message ports and
//! IndexedDB keys, with stubs for 6d). Each submodule is re-exported, with a glob, by the module of `js` of the same
//! name (decision D4), so a name added here is found at the path that `mozjs` gives it.
//!
//! What the three files of the issue need, and the stand-in lacks, is the keys of properties, which `key.rs` (the
//! conversion of IndexedDB keys, and the evaluation of key paths) reads and writes:
//!
//! | `mozjs` path | Names |
//! | --- | --- |
//! | `js::jsapi` | `PropertyKey` (here the same type as `jsid`), `JS_GetStringLength` |
//! | `js::rust::wrappers2` | `NewArrayObject1`, `JS_StringToId`, `JS_IndexToId`, `JS_IsIdentifier`, `JS_DefinePropertyById2` |
//!
//! **Not here: `JSStructuredCloneReader`, `JSStructuredCloneWriter`, `JS_ReadUint32Pair`,
//! `JS_WriteUint32PairUnchecked`.** The document lists them for this issue, but writing and reading a structured
//! clone is 6d's (the serialiser of the plan's 4.4 has its own form on Boa, and is not SpiderMonkey's reader and
//! writer with callbacks), so `structuredclone.rs` keeps its SpiderMonkey text under `spidermonkey` and has stubs
//! marked `6d` on Boa, and needs none of them. Issue 5's `principals.rs` stubs its own use, as section 6.1 says.

/// Re-exported by `js::jsapi`.
pub mod jsapi {
    use std::ptr::NonNull;

    use crate::boa::jsapi::{JSString, jsid};
    use crate::boa::object::string_from_raw;

    /// The key of a property (`JS::PropertyKey`). `mozjs` has `jsid` as another name of it; here it is the other way
    /// round, and the type is the one that `js::jsapi::jsid` is.
    pub type PropertyKey = jsid;

    /// The length of a string, in UTF-16 code units (`JS_GetStringLength`).
    ///
    /// # Safety
    /// `string` must point to a live string, which something roots.
    pub unsafe fn JS_GetStringLength(string: *mut JSString) -> usize {
        let string = NonNull::new(string).expect("the string is not null");
        // SAFETY: the caller promises that the string is alive.
        unsafe { string_from_raw(string) }.len()
    }
}

/// Re-exported by `js::rust::wrappers2`.
pub mod wrappers2 {
    use std::ptr::NonNull;

    use boa_engine::object::JsObject;
    use boa_engine::object::builtins::JsArray;
    use boa_engine::parser::Lexer;
    use boa_engine::parser::lexer::TokenKind;
    use boa_engine::parser::source::UTF16Input;
    use boa_engine::property::{PropertyDescriptor as BoaPropertyDescriptor, PropertyKey};
    use boa_engine::{JsString, js_string};

    use crate::boa::context::JSContext;
    use crate::boa::gc::{HandleId, HandleObject, HandleString, HandleValue, MutableHandleId};
    use crate::boa::jsapi::{JSObject, JSPROP_ENUMERATE, JSPROP_PERMANENT, JSPROP_READONLY};
    use crate::boa::object::{
        id_to_key, key_to_id, object_from_raw, object_to_raw, string_from_raw,
    };
    use crate::boa::value::{from_jsval, set_pending, set_pending_type_error};

    /// The object that a handle holds.
    ///
    /// # Safety
    /// The handle must hold a live object, which is not null.
    unsafe fn object_of(handle: HandleObject) -> JsObject {
        let pointer = NonNull::new(handle.get()).expect("the object is not null");
        // SAFETY: as for the caller.
        unsafe { object_from_raw(pointer) }
    }

    /// A new, empty `Array` with the length `length`, in the current realm. The result is not rooted: root it
    /// before anything else can allocate. Null, with an exception pending, if it cannot be made.
    ///
    /// # Safety
    /// As on SpiderMonkey, the result must be rooted before anything else can allocate.
    pub unsafe fn NewArrayObject1(cx: &mut JSContext, length: usize) -> *mut JSObject {
        let ctx = &mut cx.state().ctx;
        let result = JsArray::new(ctx).map(JsObject::from).and_then(|object| {
            if length != 0 {
                object.set(js_string!("length"), length as f64, true, ctx)?;
            }
            Ok(object)
        });
        match result {
            Ok(object) => object_to_raw(&object),
            Err(error) => {
                set_pending(cx, error);
                std::ptr::null_mut()
            },
        }
    }

    /// The key that names the property `s` (`ToPropertyKey` of a string), in `idp`. A string that is the decimal
    /// form of an array index gives the index, as on SpiderMonkey. Returns true: on Boa a string always makes a
    /// key.
    ///
    /// # Safety
    /// `s` must hold a live string, and `idp` must be the handle of a rooted slot.
    pub unsafe fn JS_StringToId(
        _cx: &mut JSContext,
        s: HandleString,
        mut idp: MutableHandleId,
    ) -> bool {
        let pointer = NonNull::new(s.get()).expect("the string is not null");
        // SAFETY: the handle holds a live string.
        let string = unsafe { string_from_raw(pointer) };
        idp.set(key_to_id(&PropertyKey::from(string)));
        true
    }

    /// The key that names the element `index` of an array, in `idp`. Returns true.
    ///
    /// # Safety
    /// `idp` must be the handle of a rooted slot.
    pub unsafe fn JS_IndexToId(_cx: &JSContext, index: u32, mut idp: MutableHandleId) -> bool {
        idp.set(key_to_id(&PropertyKey::from(index)));
        true
    }

    /// Whether `string` is an `IdentifierName` of the standard, in `*is_identifier`. Reserved words are (`class`,
    /// `null` and `true` are names of properties); the empty string and a string with a backslash, a space or a
    /// comment are not. Returns true: on Boa asking cannot fail. It runs Boa's own lexer, so it agrees with what a
    /// script can write after a `.`.
    ///
    /// # Safety
    /// `string` must hold a live string and `is_identifier` must be writable.
    pub unsafe fn JS_IsIdentifier(
        _cx: &JSContext,
        string: HandleString,
        is_identifier: *mut bool,
    ) -> bool {
        let pointer = NonNull::new(string.get()).expect("the string is not null");
        // SAFETY: the handle holds a live string.
        let string = unsafe { string_from_raw(pointer) };
        // SAFETY: the caller promises a writable `is_identifier`.
        unsafe { is_identifier.write(is_identifier_name(&string)) };
        true
    }

    /// Whether the whole of `name` is one `IdentifierName`: the lexer's first token is a name that reads as `name`
    /// does (so it had no escape and nothing before it), and there is no second token.
    fn is_identifier_name(name: &JsString) -> bool {
        // A lone surrogate is no part of a name; neither is a backslash (an escape: `JS_IsIdentifier` reads the
        // characters as they are).
        let Ok(text) = name.to_std_string() else {
            return false;
        };
        if text.is_empty() || text.contains('\\') {
            return false;
        }
        let mut interner = boa_engine::interner::Interner::default();
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut lexer = Lexer::new(UTF16Input::new(&units));
        let Ok(Some(token)) = lexer.next(&mut interner) else {
            return false;
        };
        let first = match token.kind() {
            TokenKind::IdentifierName((symbol, _)) => interner.resolve_expect(*symbol).to_string(),
            TokenKind::Keyword((keyword, _)) => keyword.to_string(),
            TokenKind::BooleanLiteral((value, _)) => value.to_string(),
            TokenKind::NullLiteral(_) => String::from("null"),
            _ => return false,
        };
        first == text && matches!(lexer.next(&mut interner), Ok(None))
    }

    /// Defines the data property `id` on `obj` itself, with `value` and the attributes `attrs`
    /// (`JSPROP_ENUMERATE`, `JSPROP_READONLY`, `JSPROP_PERMANENT`): no setter of the prototype chain runs. Returns
    /// false, with an exception pending, if the object refuses, or if `id` is the key that is nothing.
    ///
    /// # Safety
    /// `obj`, `id` and `value` must hold a live object, a live key and a live value.
    pub unsafe fn JS_DefinePropertyById2(
        cx: &mut JSContext,
        obj: HandleObject,
        id: HandleId,
        value: HandleValue,
        attrs: u32,
    ) -> bool {
        // SAFETY: the handles hold a live object and a live key.
        let (object, key) = unsafe { (object_of(obj), id_to_key(id.get())) };
        let Some(key) = key else {
            set_pending_type_error(cx, "the key of a property is void");
            return false;
        };
        // SAFETY: the handle holds a live value.
        let value = unsafe { from_jsval(value.get()) };
        let descriptor = BoaPropertyDescriptor::builder()
            .value(value)
            .writable(attrs & u32::from(JSPROP_READONLY) == 0)
            .enumerable(attrs & u32::from(JSPROP_ENUMERATE) != 0)
            .configurable(attrs & u32::from(JSPROP_PERMANENT) == 0);
        match object.define_property_or_throw(key, descriptor, &mut cx.state().ctx) {
            Ok(_) => true,
            Err(error) => {
                set_pending(cx, error);
                false
            },
        }
    }
}

/// Re-exported by `js::glue`.
pub mod glue {}
/// Re-exported by `js::jsval`.
pub mod jsval {}
/// Re-exported by `js::rust`.
pub mod rust {}
/// Re-exported by `js::gc`.
pub mod gc {}
