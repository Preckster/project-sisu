// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window knows about the page. It is plain data, so that the self-check can be tested
//! without an engine.

/// What the engine reports about the page, at one moment.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PageState {
    pub url: Option<String>,
    pub title: Option<String>,
    /// Whether the page, and everything it needs, has finished loading.
    pub loaded: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// How many changes the engine has reported so far (address, title, load state, history
    /// moves). It only ever grows.
    pub changes: u64,
    /// How many times a page has finished loading so far.
    pub loads: u64,
    /// Why the page crashed, if it did.
    pub crashed: Option<String>,
}
