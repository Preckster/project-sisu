// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::error`: raising exceptions.

use std::ffi::CStr;

use super::context::JSContext;
use super::value::set_pending_type_error;

/// Makes a `TypeError` with `error` as its message and leaves it pending on the context.
pub fn throw_type_error(cx: &mut JSContext, error: &CStr) {
    set_pending_type_error(cx, &error.to_string_lossy());
}
