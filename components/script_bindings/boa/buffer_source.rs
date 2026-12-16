// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of the buffer sources on Boa, with nothing behind them (milestone 3, issue 5 of
//! `docs/design/boa-swap/milestone-3.md`).
//!
//! The `...Methods` traits that the generator writes take `CustomAutoRooterGuard<typedarray::Uint8Array>` and
//! return `RootedTraceableBox<HeapArrayBuffer>` where an interface has a buffer source in its signature, and
//! both engines write them the same way. SpiderMonkey's names are `js::typedarray` and
//! `js::rust::CustomAutoRooterGuard`; the stand-in has neither. These types are the names, so that the traits
//! compile and the crate builds: they hold no data, and no conversion of them is written (the conversions
//! that name them are stubs). Issue 19 replaces this file with `buffer_source.rs` over a `js::typedarray` of
//! the stand-in.

use std::marker::PhantomData;

/// A buffer source, rooted for the length of a call: `rust::CustomAutoRooterGuard` of `mozjs`.
pub struct CustomAutoRooterGuard<'a, T>(PhantomData<&'a T>);

macro_rules! names {
    ($($name:ident),+ $(,)?) => {
        $(
            /// The name of a buffer source type, and nothing else.
            pub struct $name;

            // SAFETY: there is nothing in it for the collector to see.
            unsafe impl js::gc::Traceable for $name {
                js::custom_trace!(this, mark, {});
            }

            js::impl_finalize!($name);
        )+
    };
}

/// `js::typedarray`.
pub mod typedarray {
    names!(
        ArrayBuffer,
        ArrayBufferView,
        Float32Array,
        Float64Array,
        Int8Array,
        Uint8Array,
        Uint8ClampedArray,
        HeapArrayBuffer,
        HeapArrayBufferView,
        HeapFloat32Array,
        HeapFloat64Array,
        HeapInt32Array,
        HeapUint32Array,
        HeapUint8Array,
        HeapUint8ClampedArray,
    );
}
