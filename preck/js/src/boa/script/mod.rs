// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that the scripting crates need and the stand-in did not have, one module for each issue
//! of milestone 4 that adds some (decision D4 of `docs/design/boa-swap/milestone-4.md`). Each module has a
//! submodule for each module of `js` that its names belong to, and the module of `js` re-exports it with a glob,
//! so a name is at the path that `mozjs` has it at.

pub mod values;
