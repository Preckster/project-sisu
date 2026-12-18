// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that the files of the scripting crates need and the stand-in does not have yet, one module
//! for each issue that adds names (milestone 4 of `docs/design/boa-swap.md`, broken into issues in
//! `docs/design/boa-swap/milestone-4.md`, decision D4).
//!
//! Many issues of the milestone need such names, and `jsapi.rs`, `rust.rs`, `glue.rs`, `jsval.rs` and `gc.rs` would
//! be edited by all of them. So each issue has a module of its own here, empty at the start, with one submodule for
//! each module of `js` where `mozjs` has the names it would add (`jsapi`, `wrappers2`, `glue`, `jsval`, `rust`,
//! `gc`), and each of those files re-exports the submodules with a glob, from the module of `js` where `mozjs` has
//! them. An issue then edits only its own module of this directory, and writes the name under the path that `mozjs`
//! gives it: a name added in `values::jsapi` is `js::jsapi::<name>`.
//!
//! A name that two areas need is added once, by the issue that section 6.1 of the document gives it to; every
//! other issue with a file that uses it merges after that one, unless the use is on a path that a later milestone
//! ports, where the file's owner puts the use under `spidermonkey` and writes the stub (`js::boa_stub!`) instead.
//! Milestone 3's decision D4 still holds: SpiderMonkey's glue interface (its tables, hooks, proxy traps and class
//! flags) is not offered; a file that uses it gets a Boa version of the items that do.

// Each area is a module of its own, in the file of the same name. They are not public to the crate's users:
// `jsapi.rs` and the other files re-export their contents.

/// Issue 11: `JSStructuredCloneReader`, `JSStructuredCloneWriter` and the other names of cloning.
pub(super) mod clone;
/// Issue 7: `Compile1`, `JS_ExecuteScript`, `transform_str_to_source_text`, `offthread`.
pub(super) mod execution;
/// Issue 5: `get_object_class`, `JSCLASS_IS_GLOBAL`.
pub(super) mod globals;
/// Issue 8: `AddPromiseReactions`, `IsPromiseObject`, the native functions.
pub(super) mod promises;
/// Issue 4: `temp_cx`, `ParentRuntime`, `during_gc_collection`, `GetNonCCWObjectGlobal`, `JSGCParamKey`,
/// `PromiseUserInputEventHandlingState`.
pub(super) mod runtime;
/// Issue 3: `Rootable`, `Traceable` (and the `Traceable` of `Rc<T>`), `Initialize` of `js::gc`.
pub(super) mod tracing;
/// Issue 9: `CallArgs`, `PrivateValue`, the handles, `IntoHandle`, `JSErrNum` and the other shared names.
pub(super) mod values;
/// Issue 10: `serialize_jsval_to_json_utf8`, `js_string_to_code_units`.
pub(super) mod web;
/// Issue 13: the names `script_webcrypto` and `script_webgpu` need.
pub(super) mod webapis;
/// Issue 6: the names `WindowProxy` needs.
pub(super) mod window_proxy;
/// Issue 12: the names workers and worklets need.
pub(super) mod workers;
