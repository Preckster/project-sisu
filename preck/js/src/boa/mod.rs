// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs`, on top of Boa.
//!
//! This is the first slice of the stand-in (issue 39; the plan in `docs/design/boa-swap.md`,
//! section 3). The module paths are those of `mozjs` 0.28, so that a file that uses only the
//! names offered here compiles against either engine. What is offered, and where it behaves
//! differently, is listed in `docs/design/boa-swap/stand-in-slice-1.md`.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types)]

pub mod context;
pub mod conversions;
// `Gc::from_ref`, which the handles are built on, is offered on 64-bit targets only.
#[cfg(target_pointer_width = "64")]
pub mod dom;
pub mod error;
pub mod gc;
pub mod glue;
pub mod interop;
pub mod jobs;
pub mod jsapi;
pub mod jsval;
pub mod panic;
pub mod realm;
pub mod rust;
pub mod script;
pub mod typedarray;

mod buffers;
mod callbacks;
mod collections;
mod custom;
mod object;
mod roots;
mod value;
