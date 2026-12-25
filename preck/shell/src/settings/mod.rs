// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The settings page (issue #285; `docs/design/ux/settings.md`, issue #79). Everything here is
//! plain data and rules: the tree of the seven categories ([`tree`], [`data`]), a profile and what
//! it holds ([`profile`]), the keys of commands ([`keys`]), the search ([`search`]), putting
//! everything back ([`reset`]), the file beside the program and the view of a profile that is
//! older than the checks ([`fixed`]), the settings file in the profile ([`store`]) and the page
//! as a machine that takes one key at a time ([`page`]). Nothing knows of Iced or of the engine,
//! so the tests of the specification's tables (rule ET1) need neither.

pub mod cards;
pub mod data;
pub mod describe;
pub mod fixed;
pub mod keys;
pub mod page;
pub mod place;
pub mod profile;
pub mod proxy;
pub mod reset;
pub mod search;
pub mod store;
pub mod towns;
pub mod tree;
pub mod window;
