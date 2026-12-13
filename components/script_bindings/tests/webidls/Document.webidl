/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The document that `Window` has, and that `callback.rs` calls `ensure_safe_to_run_script_or_layout` on (a 14th
// interface that the crate's code names, through the type of `Window::Document`):
// https://dom.spec.whatwg.org/#interface-document
[Exposed=Window]
interface Document : Node {};
