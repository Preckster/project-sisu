// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The seam between Servo's scripting crates and the JavaScript engine.
//!
//! Servo's scripting crates name this crate `js` in their manifests, so every `use js::…` in
//! their files resolves here.
//!
//! - With the feature `spidermonkey`, which is on by default, this crate passes SpiderMonkey
//!   through unchanged: it re-exports `mozjs` whole, macros included.
//! - With the feature `boa` and without `spidermonkey`, it offers the same paths and names on top
//!   of Boa, as far as the first slice of the stand-in goes (see the `boa` module).
//!
//! If both features are on, `spidermonkey` wins and the Boa side is not compiled in, because the
//! two sides use the same names. Cargo features add up, and a build of the whole workspace with
//! `--all-features` must not fail for that.

#[cfg(feature = "spidermonkey")]
pub use mozjs::*;

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
mod boa;

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
pub use boa::*;
