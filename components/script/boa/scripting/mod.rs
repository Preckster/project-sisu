// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Boa versions of the files of `scripting/` and of the files that compile and run script: issue 7 of
//! `docs/design/boa-swap/milestone-4.md`.
//!
//! What a page's `import()` is told until modules are ported (issue 8 of `docs/design/boa-swap/milestone-5.md`).

pub(crate) mod modules;

use js::context::JSContext;
use js::realm::CurrentRealm;

use crate::dom::bindings::error::{Error, throw_dom_exception};
use crate::dom::globalscope::GlobalScope;

/// Throws the `NotSupportedError` that every `import()` rejects with: **a stub marked `6c`.** The runtime gives it to
/// `js::jobs::refuse_modules_with`, which calls it in the realm of the `import()`.
pub(crate) fn refuse_import(cx: &mut JSContext) {
    let mut realm = CurrentRealm::assert(cx);
    let global = GlobalScope::from_current_realm(&mut realm);
    let message = js::boa_stub_message!("importing a module", "6c").to_owned();
    throw_dom_exception(&mut realm, &global, Error::NotSupported(Some(message)));
}
