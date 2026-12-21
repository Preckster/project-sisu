// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that `script_webcrypto` and `script_webgpu` use and issue 13 of
//! `docs/design/boa-swap/milestone-4.md` adds, on both engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `Type::byte_size` (`gpuqueue.rs`) | `mozjs::jsapi::Type`, a method |
//!
//! `gpuqueue.rs` uses it to find how many bytes one element of a typed array has, from the kind of the array. The
//! sizes are the ones of SpiderMonkey's `ScalarType.h`, and are asserted for both engines.

use js::jsapi::Type;

#[test]
fn byte_size_of_each_kind_of_typed_array() {
    let sizes = [
        (Type::Int8, 1),
        (Type::Uint8, 1),
        (Type::Uint8Clamped, 1),
        (Type::Int16, 2),
        (Type::Uint16, 2),
        (Type::Float16, 2),
        (Type::Int32, 4),
        (Type::Uint32, 4),
        (Type::Float32, 4),
        (Type::Int64, 8),
        (Type::Float64, 8),
        (Type::BigInt64, 8),
        (Type::BigUint64, 8),
        (Type::Simd128, 16),
    ];
    for (kind, size) in sizes {
        assert_eq!(kind.byte_size(), Some(size), "{kind:?}");
    }
}

#[test]
fn the_number_of_kinds_is_not_a_kind() {
    assert_eq!(Type::MaxTypedArrayViewType.byte_size(), None);
}
