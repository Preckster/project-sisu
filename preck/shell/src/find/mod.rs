// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Find in the page (issue #365; `docs/design/ux/find-and-zoom.md`, rules FP1 to FP9).
//!
//! Everything here is plain data and rules: the find bar as a machine that takes what is typed
//! and what the page answered ([`bar`]), where the text is in the page ([`matcher`]), and the
//! scripts that the page is searched with
//! ([`script`]). Nothing knows of Iced or of the engine, so the page test
//! (`tests/find_page.rs`) and the unit tests need neither.

pub mod bar;
pub mod matcher;
pub mod script;

/// One question to the page: find this text and say where the match is. The window makes it and
/// the engine runs it ([`matcher::search`] and [`script`]).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ask {
    /// The number of the question. An answer to any but the last one asked is thrown away, so that
    /// a slow page cannot put an old count on screen (rule FP5).
    pub id: u64,
    pub query: String,
    /// The match that is current now, counted from 0, if there is one.
    pub current: Option<usize>,
    /// 0 to start at the first match, 1 for the next, -1 for the previous (rule FP5).
    pub step: i32,
}

/// What the page answered: how many matches there are and which one it selected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Answer {
    pub total: usize,
    /// The match that was selected, counted from 0. None where there are none.
    pub index: Option<usize>,
}

/// What the bar shows, for the window's tree and its drawing: the text in the field and the
/// words of the count (empty while there is nothing to count).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Facts {
    pub query: String,
    pub count: String,
}
