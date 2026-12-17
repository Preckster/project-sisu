// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The steps of the check of the place in Settings (`check_place.rs`).

use super::*;

impl Script {
    /// Tells the script what the window says of the place in Settings. Call it before
    /// [`Script::poll`].
    pub fn see_place(&mut self, facts: PlaceFacts) {
        self.place = Some(facts);
    }

    /// What the window said of the place when the page test last looked, for the message of a
    /// step that never came true.
    pub fn place_seen(&self) -> Option<String> {
        self.place.as_ref().map(check_place::found)
    }

    /// The page test of the place in Settings (`check_place.rs`): the window is on the page of
    /// the server, which watches the position.
    pub fn place_in_settings(screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::Place {
                step: 0,
                asked_at: None,
            },
            place: Some(PlaceFacts::default()),
            ..Script::screenshot_only_with(screenshot)
        }
    }

    /// One step of the page test of the place: it is asked, and then waits until the window shows
    /// what it should ([`check_place::holds`]). After the last, the window settles for its
    /// screenshot, as the other checks do.
    pub(super) fn place_step(
        &mut self,
        step: usize,
        asked_at: Option<u64>,
        redraws: u64,
    ) -> Option<Action> {
        let plan = check_place::plan();
        let Some(current) = plan.get(step) else {
            return self.settle(redraws);
        };
        if asked_at.is_none() {
            self.stage = Stage::Place {
                step,
                asked_at: Some(redraws),
            };
            if let Some(action) = current.ask.clone() {
                return Some(action);
            }
        }
        let waited = redraws.saturating_sub(asked_at.unwrap_or(redraws));
        let facts = self.place.clone()?;
        if !check_place::holds(current, &facts, waited) {
            return None;
        }
        self.report.push(current.said.to_owned());
        self.stage = Stage::Place {
            step: step + 1,
            asked_at: None,
        };
        None
    }
}
