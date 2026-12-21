// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 13 of `docs/design/boa-swap/milestone-4.md` (`script_webcrypto` and `script_webgpu`
//! by hand on Boa). Each submodule is re-exported, with a glob, by the module of `js` of the same name (decision
//! D4), so a name added here is found at the path that `mozjs` gives it.
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `Type::byte_size` (`gpuqueue.rs`) | `mozjs::jsapi::Type`, a method |
//!
//! A method is not re-exported: it belongs to its type, which is `js::jsapi::Type` on both engines, so it is
//! written here, in the crate of the type, and found wherever the type is.

use super::super::jsapi::Type;

impl Type {
    /// The size in bytes of one element of this kind (`mozjs_sys`'s `Type::byte_size`, which is what the same
    /// method of SpiderMonkey's `Type` says); `None` for the number of kinds, which is not a kind.
    pub const fn byte_size(&self) -> Option<usize> {
        match self {
            Type::Int8 | Type::Uint8 | Type::Uint8Clamped => Some(1),
            Type::Int16 | Type::Uint16 | Type::Float16 => Some(2),
            Type::Int32 | Type::Uint32 | Type::Float32 => Some(4),
            Type::Int64 | Type::Float64 | Type::BigInt64 | Type::BigUint64 => Some(8),
            Type::Simd128 => Some(16),
            Type::MaxTypedArrayViewType => None,
        }
    }
}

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
