// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 5 of `docs/design/boa-swap/milestone-4.md` (a realm and a global for a window, and the
//! page world): `get_object_class`, `JSCLASS_IS_GLOBAL`. Empty until that issue is done. Each submodule is
//! re-exported, with a glob, by the module of `js` of the same name (decision D4), so a name added here is found at
//! the path that `mozjs` gives it.

/// Re-exported by `js::jsapi`.
pub mod jsapi {}
/// Re-exported by `js::rust::wrappers2`.
pub mod wrappers2 {}
/// Re-exported by `js::glue`.
pub mod glue {}
/// Re-exported by `js::jsval`.
pub mod jsval {}
/// Re-exported by `js::rust`.
pub mod rust {}
/// Re-exported by `js::gc`.
pub mod gc {}
