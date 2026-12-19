// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 9 of `docs/design/boa-swap/milestone-4.md` (the shared names, errors, conversions and
//! constructors): `CallArgs`, `PrivateValue`, the handles (`Handle`, `HandleObject`, `HandleValue`, `MutableHandle`,
//! `MutableHandleObject` and their `Raw` forms), `IntoHandle`, `JSErrNum`, `UnwrapObjectStatic`, `GetArrayLength`,
//! `IsConstructor`, `Construct1`, `SameValue`, `JS_ParseJSON`, the dates, `CompilationType`. Empty until that issue
//! is done. Each submodule is re-exported, with a glob, by the module of `js` of the same name (decision D4), so a
//! name added here is found at the path that `mozjs` gives it.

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
