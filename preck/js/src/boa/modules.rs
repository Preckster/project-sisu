// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Module records for `script`'s module scripts on Boa. Not names of `mozjs`.
//!
//! `script` loads a module graph itself, because the loader of Boa is a future and the job executor of
//! [`jobs`](super::jobs) runs none that waits: it asks a record for its [`requests`](CompiledModule::requests),
//! gives each the record that stands for it ([`set_imported`](CompiledModule::set_imported)), and then calls
//! [`link`] and [`evaluate`].

use boa_engine::module::{Module, ModuleRequest};
use boa_engine::object::builtins::JsPromise;
use boa_engine::{JsError, JsNativeError, JsString, JsValue, NativeFunction};
use boa_gc::{Finalize, Trace};

use super::context::JSContext;
use super::jsapi::JSObject;
use super::rust::HandleValue;

/// A module record. A holder that is on the collector's heap traces it, as with
/// [`CompiledScript`](super::rust::CompiledScript).
#[derive(Clone, Finalize, Trace)]
pub struct CompiledModule(Module);

/// One entry of a record's `[[RequestedModules]]`.
pub struct RequestedModule {
    pub specifier: String,
    /// The `type` import attribute, if there is one.
    pub module_type: Option<String>,
    request: ModuleRequest,
}

/// ParseModule, for the current realm. `filename` and `first_line` are as for
/// [`compile_script`](super::rust::compile_script).
///
/// # Errors
///
/// The `SyntaxError` is the pending exception: the text was not parsed, or asks for an import attribute other
/// than `type`, which is all that the web has.
// The error is the pending exception of the context, as with `compile_script`'s callers.
#[allow(clippy::result_unit_err)]
pub fn compile_module(
    cx: &mut JSContext,
    source: &str,
    filename: &str,
    first_line: u32,
) -> Result<CompiledModule, ()> {
    let first_line = first_line.max(1);
    let padded = super::rust::start_on_line(source, first_line);
    let code =
        boa_engine::Source::from_bytes(padded.as_bytes()).with_path(std::path::Path::new(filename));
    let module = match Module::parse(code, None, &mut cx.state().ctx) {
        Ok(module) => module,
        Err(error) => {
            cx.set_pending(super::rust::syntax_error(
                error, &padded, filename, first_line,
            ));
            return Err(());
        },
    };
    let unsupported = module
        .requested_modules()
        .iter()
        .any(|request| request.attributes().iter().any(|a| *a.key() != "type"));
    if unsupported {
        cx.set_pending(
            JsNativeError::syntax()
                .with_message("unsupported import attribute")
                .into(),
        );
        return Err(());
    }
    Ok(CompiledModule(module))
}

/// `ParseJSONModule(source)`: a record whose default export is what `source` parses to, with the intrinsics of
/// the current realm and none of the page's code.
///
/// # Errors
///
/// The `SyntaxError` is the pending exception.
// The error is the pending exception of the context, as with `compile_module`.
#[allow(clippy::result_unit_err)]
pub fn compile_json_module(cx: &mut JSContext, source: &str) -> Result<CompiledModule, ()> {
    match Module::parse_json(JsString::from(source), &mut cx.state().ctx) {
        Ok(module) => Ok(CompiledModule(module)),
        Err(error) => {
            cx.set_pending(error);
            Err(())
        },
    }
}

/// `CreateDefaultExportSyntheticModule(value)`, for the current realm: what a CSS and a text module are.
pub fn create_default_export_module(cx: &mut JSContext, value: HandleValue) -> CompiledModule {
    // SAFETY: what a handle points at is rooted.
    let value = unsafe { super::value::from_jsval(value.get()) };
    CompiledModule(Module::from_value_as_default(value, &mut cx.state().ctx))
}

impl CompiledModule {
    /// The record's `[[RequestedModules]]`, in the order of the source.
    #[must_use]
    pub fn requests(&self) -> Vec<RequestedModule> {
        self.0
            .requested_modules()
            .iter()
            .map(|request| RequestedModule {
                specifier: request.specifier().to_std_string_lossy(),
                module_type: request
                    .get_attribute("type")
                    .map(|value| value.to_std_string_lossy()),
                request: request.clone(),
            })
            .collect()
    }

    /// Records `module` as what `request`, one of [`requests`](Self::requests), stands for.
    ///
    /// # Panics
    /// If the request is another record's.
    pub fn set_imported(&self, request: &RequestedModule, module: &CompiledModule) {
        self.0
            .set_imported_module(request.request.clone(), &module.0);
    }
}

/// `record.Link()`. Every request of the graph must have its record.
///
/// # Errors
/// The exception is pending.
#[allow(clippy::result_unit_err)]
pub fn link(cx: &mut JSContext, module: &CompiledModule) -> Result<(), ()> {
    let result = module.0.link(&mut cx.state().ctx);
    result.map_err(|error| cx.set_pending(error))
}

/// How [`evaluate`] ended.
pub enum Evaluation {
    /// The graph ran to its end.
    Done,
    /// It threw: the error is the pending exception.
    Threw,
    /// A top-level `await` waits: the promise of the evaluation, which nothing keeps alive yet.
    Waiting(*mut JSObject),
}

/// `record.Evaluate()` of a linked record. A promise that is rejected at once counts as handled: the caller
/// reports the exception.
pub fn evaluate(cx: &mut JSContext, module: &CompiledModule) -> Evaluation {
    let result = module.0.evaluate(&mut cx.state().ctx);
    // As after a classic script: a panic of a native function goes on here.
    super::panic::maybe_resume_unwind();
    let result = result.and_then(|promise| match promise.state() {
        boa_engine::builtins::promise::PromiseState::Fulfilled(_) => Ok(Evaluation::Done),
        boa_engine::builtins::promise::PromiseState::Rejected(reason) => {
            handle(cx, &promise);
            Err(JsError::from_opaque(reason))
        },
        boa_engine::builtins::promise::PromiseState::Pending => Ok(Evaluation::Waiting(
            super::object::object_to_raw(&promise.into()),
        )),
    });
    result.unwrap_or_else(|error| {
        cx.set_pending(error);
        Evaluation::Threw
    })
}

/// Gives a rejected promise a handler that does nothing. `catch` reads the page's `Symbol.species`, so
/// this runs the page's code.
fn handle(cx: &mut JSContext, promise: &JsPromise) {
    let context = &mut cx.state().ctx;
    let nothing = NativeFunction::from_copy_closure(|_, _, _| Ok(JsValue::undefined()))
        .to_js_function(context.realm());
    // What the page's code throws here is dropped: the caller reports the error of the evaluation.
    let _ = promise.catch(nothing, context);
}
