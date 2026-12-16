// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window tells the engine for the location (issue #372, rule LP3 of
//! `docs/design/location.md`): which tabs show one of the window's own pages in front of the
//! page of the web, so that a page that watches is told its position only while it is on screen.
//!
//! The place itself is the window's setting, and the engine is given it with
//! [`crate::engine::Engine::set_place`]; the engine answers pages by itself
//! (`engine/location.rs`).

use super::*;

impl App {
    /// Tells the engine, for each tab, whether something other than the page of the web is
    /// shown in front of it: Settings, the new tab page, the report, the downloads or the
    /// bookmarks. A page that watches is told nothing meanwhile, and what it missed when it is
    /// in front again. Cheap: the engine acts only on a change.
    pub(super) fn location_follow(&mut self) {
        let Some(engine) = &self.engine else {
            return;
        };
        for index in 0..self.tabs.len() {
            let covered = self
                .tabs
                .get(index)
                .is_some_and(|tab| tab.content != Content::Web);
            engine.set_covered_of(index, covered);
        }
    }
}
