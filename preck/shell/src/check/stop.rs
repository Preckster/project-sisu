// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The steps of the check of stopping a load (`check_stop.rs`).

use super::*;

impl Script {
    /// The page test of stopping a load (`check_stop.rs`): the window is on its new tab page.
    pub fn stop(server: check_stop::Server, screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::Stop {
                step: 0,
                asked_at: None,
            },
            stop_plan: Some(server),
            ..Script::screenshot_only_with(screenshot)
        }
    }

    /// Tells the script what the window says of the load. Call it before [`Script::poll`].
    pub fn see_stop(&mut self, mut facts: check_stop::Facts) {
        facts.note_since(&self.stop_facts);
        self.stop_facts = facts;
    }

    /// What the window said when the page test last looked, for the message of a step that
    /// never came true.
    pub fn stop_seen(&self) -> Option<String> {
        let server = self.stop_plan.as_ref()?;
        let step = match self.stage {
            Stage::Stop { step, .. } => check_stop::plan(server).get(step).map(|step| step.said),
            _ => None,
        };
        Some(format!("step {step:?}, seen {:?}", self.stop_facts))
    }

    /// One step of the page test: it is asked, and then waits until the window shows what it
    /// should ([`check_stop::holds`]).
    pub(super) fn stop_step(
        &mut self,
        step: usize,
        asked_at: Option<u64>,
        redraws: u64,
    ) -> Option<Action> {
        let server = self.stop_plan.clone()?;
        let plan = check_stop::plan(&server);
        let Some(current) = plan.get(step) else {
            return self.settle(redraws);
        };
        let Some(since) = asked_at else {
            self.stage = Stage::Stop {
                step,
                asked_at: Some(redraws),
            };
            self.stop_facts.was_loading = false;
            self.stop_facts.said_loaded = false;
            return current.ask.clone();
        };
        let waited = redraws.saturating_sub(since);
        if !check_stop::holds(current, &server, &self.stop_facts, waited) {
            return None;
        }
        // The window is drawn a few times before a picture, so that the step is in it.
        let shot = current.shot.and_then(|word| self.tour_shot(word));
        if shot.is_some() && waited < SETTLE_REDRAWS {
            return None;
        }
        self.report.push(current.said.to_owned());
        if let Some(path) = shot {
            self.stage = Stage::StopShot { step };
            return Some(Action::Screenshot(path));
        }
        self.stage = Stage::Stop {
            step: step + 1,
            asked_at: None,
        };
        None
    }
}
