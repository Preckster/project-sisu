// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The seam between Servo's scripting crates and the JavaScript engine.
//!
//! Servo's scripting crates name this crate `js` in their manifests, so every `use js::…` in
//! their files resolves here. With the feature `spidermonkey`, which is on by default, this
//! crate passes SpiderMonkey through unchanged: it re-exports `mozjs` whole, macros included.

#[cfg(feature = "spidermonkey")]
pub use mozjs::*;
