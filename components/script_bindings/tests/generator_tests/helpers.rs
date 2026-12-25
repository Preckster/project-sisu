// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `DomTypes` asks of the test set besides the structs and the `…Methods` traits: the helpers that the
//! generated glue calls on the embedder (`DomHelpers`, `GlobalScopeHelpers`, `PromiseHelpers`), and the
//! `Maplike`, `Setlike` and `Iterable` impls of the interfaces that declare them. Everything here does nothing
//! and says so when it is called: it is what a later issue of the milestone replaces, with the behaviour that
//! its test needs.

use std::cell::RefCell;
use std::ops::Deref;
use std::thread::LocalKey;

use js::context::JSContext;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
#[cfg(feature = "spidermonkey")]
use js::jsapi::CallArgs;
use js::realm::CurrentRealm;
use js::rust::{HandleObject, HandleValue, MutableHandleValue};
use script_bindings::codegen::PrototypeList;
use script_bindings::conversions::DerivedFrom;
use script_bindings::error::Error;
use script_bindings::interfaces::{
    DocumentHelpers, DomHelpers, GlobalScopeHelpers, HeapTracedPromiseHelpers, Interface,
    PromiseHelpers, StackRootPromiseHelpers, ThreadTrustedPromiseHelpers,
};
#[cfg(feature = "spidermonkey")]
use script_bindings::iterable::Iterable;
#[cfg(feature = "spidermonkey")]
use script_bindings::js::PrincipalsCallbacks;
#[cfg(feature = "spidermonkey")]
use script_bindings::like::{Maplike, Setlike};
use script_bindings::reflector::{DomObject, DomObjectWrap};
use script_bindings::root::{Dom, DomRoot};
use script_bindings::settings_stack::StackEntry;
#[cfg(feature = "spidermonkey")]
use script_bindings::str::{ByteString, DOMString};
#[cfg(feature = "spidermonkey")]
use script_bindings::utils::ProtoOrIfaceArray;
use servo_base::id::PipelineId;
use servo_constellation_traits::ScriptToConstellationChan;
use servo_url::{MutableOrigin, ServoUrl};

use crate::DomTypeHolder;
use crate::dom::types::*;

/// The body of what no test calls yet. Its message says so, and the test that needs the call writes it.
#[track_caller]
pub(crate) fn unused() -> ! {
    unimplemented!(
        "the test build of script_bindings has no behaviour for this yet: the issue of the milestone that \
         writes the glue that calls it writes it"
    )
}

/// The principals of the page's global (`Window::Wrap` makes them from an origin): not a system principal, not an
/// add-on, and never written (no test of generated glue clones a structured value yet).
#[cfg(feature = "spidermonkey")]
static PRINCIPALS_CALLBACKS: PrincipalsCallbacks = PrincipalsCallbacks {
    write: None,
    isSystemPrincipal: Some(is_not_privileged),
    isAddonPrincipal: Some(is_not_privileged),
};

#[cfg(feature = "spidermonkey")]
unsafe extern "C" fn is_not_privileged(_principals: *mut js::jsapi::JSPrincipals) -> bool {
    false
}

#[cfg(feature = "spidermonkey")]
impl DomHelpers<DomTypeHolder> for DomTypeHolder {
    fn throw_dom_exception(_cx: &mut JSContext, _global: &GlobalScope, _result: Error) {
        unused()
    }

    fn call_html_constructor<T: DerivedFrom<Element> + DomObject>(
        _cx: &mut JSContext,
        _args: &CallArgs,
        _global: &GlobalScope,
        _proto_id: PrototypeList::ID,
        _creator: unsafe fn(&mut JSContext, HandleObject, *mut ProtoOrIfaceArray),
    ) -> bool {
        unused()
    }

    fn settings_stack() -> &'static LocalKey<RefCell<Vec<StackEntry<DomTypeHolder>>>> {
        thread_local! {
            static STACK: RefCell<Vec<StackEntry<DomTypeHolder>>> = const { RefCell::new(Vec::new()) };
        }
        &STACK
    }

    fn principals_callbacks() -> &'static PrincipalsCallbacks {
        &PRINCIPALS_CALLBACKS
    }

    fn interface_map() -> &'static phf::Map<&'static [u8], Interface> {
        &crate::dom::bindings::codegen::InterfaceObjectMap::MAP
    }

    fn push_new_element_queue() {
        unused()
    }

    fn pop_current_element_queue(_cx: &mut JSContext) {
        unused()
    }

    fn reflect_dom_object<T, U>(_cx: &mut JSContext, _obj: Box<T>, _global: &U) -> DomRoot<T>
    where
        T: DomObject + DomObjectWrap<DomTypeHolder>,
        U: DerivedFrom<GlobalScope>,
    {
        unused()
    }

    fn report_pending_exception(_cx: &mut CurrentRealm) {
        unused()
    }
}

#[cfg(not(feature = "spidermonkey"))]
impl DomHelpers<DomTypeHolder> for DomTypeHolder {
    fn throw_dom_exception(cx: &mut JSContext, _global: &GlobalScope, error: Error) {
        // A `TypeError`, a `RangeError` and an exception that is pending already are the library's; the test build
        // has no `DOMException` (no test of generated glue throws one yet).
        script_bindings::error::throw_error(cx, error, |cx, error, rval| match error {
            // A string stands for the `DOMException`, which the test build does not have.
            Error::Security(_) => "SecurityError".to_jsval(cx, rval),
            _ => unused(),
        })
    }

    fn call_html_constructor<T: DerivedFrom<Element> + DomObject>(
        _cx: &mut JSContext,
        _new_target: &js::dom::interface::JsValue,
        _global: &GlobalScope,
        _proto_id: PrototypeList::ID,
        _creator: fn(&mut JSContext, HandleObject),
        _rval: MutableHandleValue,
    ) -> bool {
        unused()
    }

    fn window_proxy_of_object(_object: *mut js::jsapi::JSObject) -> Option<DomRoot<WindowProxy>> {
        unused()
    }

    fn settings_stack() -> &'static LocalKey<RefCell<Vec<StackEntry<DomTypeHolder>>>> {
        thread_local! {
            static STACK: RefCell<Vec<StackEntry<DomTypeHolder>>> = const { RefCell::new(Vec::new()) };
        }
        &STACK
    }

    fn interface_map() -> &'static phf::Map<&'static [u8], Interface> {
        &crate::dom::bindings::codegen::InterfaceObjectMap::MAP
    }

    fn push_new_element_queue() {
        unused()
    }

    fn pop_current_element_queue(_cx: &mut JSContext) {
        unused()
    }

    /// What `script`'s helper does: the wrapper of the object, from the `Wrap` that its interface has.
    fn reflect_dom_object<T, U>(cx: &mut JSContext, obj: Box<T>, global: &U) -> DomRoot<T>
    where
        T: DomObject + DomObjectWrap<DomTypeHolder>,
        U: DerivedFrom<GlobalScope>,
    {
        script_bindings::reflector::reflect_dom_object::<DomTypeHolder, T, U>(cx, obj, global)
    }

    fn report_pending_exception(_cx: &mut CurrentRealm) {
        unused()
    }
}

impl GlobalScopeHelpers<DomTypeHolder> for GlobalScope {
    /// The DOM object of the global object of the current realm, which is the realm of the function that is
    /// running (a native function of the generated glue is run in its own realm).
    #[cfg(not(feature = "spidermonkey"))]
    fn from_current_realm(realm: &'_ mut CurrentRealm) -> DomRoot<GlobalScope> {
        use js::dom::ContextAccess;
        let global = realm.boa_context().global_object();
        js::dom::unwrap_dom::<GlobalScope>(&global)
            .expect("the global object of the realm is the wrapper of a global")
    }

    #[cfg(feature = "spidermonkey")]
    fn from_current_realm(_realm: &'_ mut CurrentRealm) -> DomRoot<GlobalScope> {
        unused()
    }

    unsafe fn from_object(_obj: *mut js::jsapi::JSObject) -> DomRoot<GlobalScope> {
        unused()
    }

    fn from_reflector(_reflector: &impl DomObject) -> DomRoot<GlobalScope> {
        unused()
    }

    fn origin(&self) -> MutableOrigin {
        unused()
    }

    fn incumbent() -> Option<DomRoot<GlobalScope>> {
        unused()
    }

    fn perform_a_microtask_checkpoint(&self, _cx: &mut JSContext) {
        unused()
    }

    fn get_url(&self) -> ServoUrl {
        unused()
    }

    fn is_secure_context(&self) -> bool {
        unused()
    }

    fn pipeline_id(&self) -> PipelineId {
        unused()
    }

    fn script_to_constellation_chan(&self) -> ScriptToConstellationChan {
        unused()
    }

    fn entry() -> DomRoot<Self> {
        unused()
    }
}

impl DocumentHelpers for Document {
    fn ensure_safe_to_run_script_or_layout(&self) {
        unused()
    }
}

/// A promise that a native function holds on the stack.
pub(crate) struct PromiseRoot(DomRoot<Promise>);

/// A promise that a DOM object holds in a field.
#[derive(JSTraceable, MallocSizeOf)]
pub(crate) struct PromiseTraced(Dom<Promise>);

/// A promise that another thread holds.
pub(crate) struct PromiseTrusted;

impl PromiseHelpers<DomTypeHolder> for Promise {
    type StackRoot = PromiseRoot;
    type HeapTraced = PromiseTraced;
    type ThreadTrusted = PromiseTrusted;

    fn new_in_realm(_cx: &mut CurrentRealm) -> PromiseRoot {
        unused()
    }

    fn new(_cx: &mut JSContext, _global: &GlobalScope) -> PromiseRoot {
        unused()
    }

    fn reject_error(&self, _cx: &mut JSContext, _error: Error) {
        unused()
    }

    fn is_rejected(&self) -> bool {
        unused()
    }

    fn is_pending(&self) -> bool {
        unused()
    }

    fn is_fulfilled(&self) -> bool {
        unused()
    }

    fn resolve_native<T: ToJSValConvertible>(&self, _cx: &mut JSContext, _val: &T) {
        unused()
    }

    fn reject_native<T: ToJSValConvertible>(&self, _cx: &mut JSContext, _val: &T) {
        unused()
    }
}

impl Deref for PromiseRoot {
    type Target = Promise;

    fn deref(&self) -> &Promise {
        &self.0
    }
}

impl FromJSValConvertible for PromiseRoot {
    type Config = ();

    fn from_jsval(
        _cx: &mut JSContext,
        _value: HandleValue,
        _config: (),
    ) -> Result<ConversionResult<PromiseRoot>, ()> {
        unused()
    }
}

impl ToJSValConvertible for PromiseRoot {
    fn to_jsval(&self, _cx: &mut JSContext, _rval: MutableHandleValue) {
        unused()
    }
}

impl StackRootPromiseHelpers<DomTypeHolder> for PromiseRoot {
    type HeapTraced = PromiseTraced;
    type ThreadTrusted = PromiseTrusted;

    fn to_traced(&self) -> PromiseTraced {
        unused()
    }

    fn to_trusted(&self) -> PromiseTrusted {
        unused()
    }
}

impl Deref for PromiseTraced {
    type Target = Promise;

    fn deref(&self) -> &Promise {
        &self.0
    }
}

impl HeapTracedPromiseHelpers<DomTypeHolder> for PromiseTraced {
    type StackRoot = PromiseRoot;

    fn root(&self, _cx: &JSContext) -> PromiseRoot {
        unused()
    }
}

impl ThreadTrustedPromiseHelpers<DomTypeHolder> for PromiseTrusted {
    type StackRoot = PromiseRoot;

    fn root(self, _cx: &JSContext) -> PromiseRoot {
        unused()
    }
}

#[cfg(feature = "spidermonkey")]
impl Iterable for Headers {
    type Key = ByteString;
    type Value = ByteString;

    fn get_iterable_length(&self, _cx: &mut JSContext) -> u32 {
        unused()
    }

    fn get_value_at_index(&self, _cx: &mut JSContext, _index: u32) -> ByteString {
        unused()
    }

    fn get_key_at_index(&self, _cx: &mut JSContext, _index: u32) -> ByteString {
        unused()
    }
}

#[cfg(feature = "spidermonkey")]
impl Maplike for TestMaplike {
    type Key = DOMString;
    type Value = i32;

    fn get_index(&self, _cx: &mut JSContext, _index: u32) -> Option<(DOMString, i32)> {
        unused()
    }

    fn get(&self, _cx: &mut JSContext, _key: DOMString) -> Option<i32> {
        unused()
    }

    fn size(&self, _cx: &mut JSContext) -> u32 {
        unused()
    }

    fn set(&self, _cx: &mut JSContext, _key: DOMString, _value: i32) {
        unused()
    }

    fn has(&self, _cx: &mut JSContext, _key: DOMString) -> bool {
        unused()
    }

    fn clear(&self, _cx: &mut JSContext) {
        unused()
    }

    fn delete(&self, _cx: &mut JSContext, _key: DOMString) -> bool {
        unused()
    }
}

#[cfg(feature = "spidermonkey")]
impl Setlike for TestSetOfNames {
    type Key = DOMString;

    fn get_index(&self, _cx: &mut JSContext, _index: u32) -> Option<DOMString> {
        unused()
    }

    fn size(&self, _cx: &mut JSContext) -> u32 {
        unused()
    }

    fn add(&self, _cx: &mut JSContext, _key: DOMString) {
        unused()
    }

    fn has(&self, _cx: &mut JSContext, _key: DOMString) -> bool {
        unused()
    }

    fn clear(&self, _cx: &mut JSContext) {
        unused()
    }

    fn delete(&self, _cx: &mut JSContext, _key: DOMString) -> bool {
        unused()
    }
}
