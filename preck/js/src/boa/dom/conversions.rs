// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The conversions of the handles and of the reflector to and from a `JSVal`.
//!
//! On SpiderMonkey `script_bindings/conversions.rs` writes them for `Reflector<T>`, `DomRoot<T>` and
//! `Dom<T>`: its own types. On Boa the three are `js::dom`'s types (milestone 3, issue 6 of
//! `docs/design/boa-swap/milestone-3.md`: the types are the same types) and the traits are `js`'s own, so
//! the impls are in one of the crates that own them, and it is this one: the orphan rules refuse them in
//! `script_bindings`.
//!
//! - **To a value:** the reflector's own wrapper, and for a handle the wrapper that [`wrap`] gives for the
//!   world of the current realm. SpiderMonkey's `DomRoot<T>::to_jsval` gives the reflector's one object; here
//!   there is one for each world, so the realm that script runs in is the one that decides (a native function
//!   of a world gets its own world's wrapper).
//! - **From a value:** the DOM object that the wrapper stands for, if it is a `T` or derived from one
//!   ([`unwrap_dom_of_script`], which asks `DomObject::derives` of the wrapper's prototype id), and a failure with
//!   no exception pending if the value is not.

use super::{AssociatedMemorySize, Dom, DomObject, DomRoot, Reflector, unwrap_dom_of_script, wrap};
use crate::boa::context::JSContext;
use crate::boa::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use crate::boa::gc::{HandleValue, MutableHandleValue};
use crate::boa::jsval::ObjectValue;
use crate::boa::value::from_jsval;

/// The wrapper of the page's world, which the reflector holds. SpiderMonkey's `Reflector<T>::to_jsval`.
///
/// # Panics
/// If the object has not been reflected yet.
impl<T: AssociatedMemorySize> ToJSValConvertible for Reflector<T> {
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        let object = self.get_jsobject().get();
        assert!(!object.is_null(), "the object has not been reflected");
        rval.set(ObjectValue(object));
    }
}

impl<T: DomObject> FromJSValConvertible for DomRoot<T> {
    type Config = ();

    fn from_jsval(
        cx: &mut JSContext,
        value: HandleValue,
        _config: (),
    ) -> Result<ConversionResult<DomRoot<T>>, ()> {
        // SAFETY: a value that script passed holds live objects, as the callers promise on SpiderMonkey.
        let value = unsafe { from_jsval(value.get()) };
        Ok(
            match value
                .as_object()
                .and_then(|object| unwrap_dom_of_script::<T>(cx, &object))
            {
                Some(root) => ConversionResult::Success(root),
                None => ConversionResult::Failure(c"value is not an object".into()),
            },
        )
    }
}

impl<T: DomObject> ToJSValConvertible for DomRoot<T> {
    fn to_jsval(&self, cx: &mut JSContext, mut rval: MutableHandleValue) {
        // The wrapper is held by the DOM object (or the world's table), which `self` keeps alive.
        rval.set(ObjectValue(wrap(&**self, cx)));
    }
}

impl<T: DomObject> ToJSValConvertible for Dom<T> {
    fn to_jsval(&self, cx: &mut JSContext, rval: MutableHandleValue) {
        self.as_rooted().to_jsval(cx, rval);
    }
}
