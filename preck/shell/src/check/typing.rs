// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The steps of the check of typing in the address field (`check_typing.rs`).

use std::time::Instant;

use super::*;
use crate::check_typing::{self, Facts as TypingFacts};

/// How long the window is left alone, so that anything put off has time to happen.
const PAUSE_SECONDS: u64 = 5;

/// The state of the run.
#[derive(Debug)]
pub(super) struct Run {
    steps: Vec<check_typing::Step>,
    facts: TypingFacts,
    tabs: Vec<Option<usize>>,
    shown: usize,
    pages: [String; 2],
    paused: Option<Instant>,
}

impl Script {
    /// The page test of typing, on the two pages at these addresses. `enter` is the control.
    pub fn typing(
        pages: [String; 2],
        enter: Option<&str>,
        screenshot: Option<PathBuf>,
    ) -> Self {
        let steps = check_typing::plan(&pages[1], enter);
        Script {
            stage: Stage::Typing {
                step: 0,
                asked: false,
            },
            typing: Some(Box::new(Run {
                steps,
                facts: TypingFacts::default(),
                tabs: Vec::new(),
                shown: 0,
                pages,
                paused: None,
            })),
            ..Script::screenshot_only_with(screenshot)
        }
    }

    /// Tells the script what the window says of the field and the panel, and of its tabs. Call
    /// it before [`Script::poll`].
    pub fn see_typing(&mut self, facts: TypingFacts, tabs: &[TabFact], shown: usize) {
        if let Some(run) = self.typing.as_mut() {
            run.facts = facts;
            run.shown = shown;
            run.tabs = tabs
                .iter()
                .map(|tab| {
                    run.pages
                        .iter()
                        .position(|page| tab.loaded && tab.url.as_ref() == Some(page))
                })
                .collect();
        }
    }

    /// What the window showed when the run last looked, for the message of a step that never
    /// came true.
    pub fn typing_seen(&self) -> Option<String> {
        self.typing.as_ref().map(|run| {
            let step = match self.stage {
                Stage::Typing { step, .. } => run.steps.get(step),
                _ => None,
            };
            format!(
                "{:?}, tab {} of {:?}, while waiting for {:?}",
                run.facts,
                run.shown,
                run.tabs,
                step.map(|step| &step.want)
            )
        })
    }

    pub(super) fn typing_step(&mut self, step: usize, asked: bool, redraws: u64) -> Option<Action> {
        let run = self.typing.as_mut()?;
        let Some(current) = run.steps.get(step) else {
            return self.settle(redraws);
        };
        if !asked {
            self.stage = Stage::Typing { step, asked: true };
            // A step is judged by what the window says after it was done.
            if let Some(action) = current.ask.clone() {
                if action == Action::Pause {
                    run.paused = Some(Instant::now());
                }
                return Some(action);
            }
        }
        if run
            .paused
            .is_some_and(|since| since.elapsed().as_secs() < PAUSE_SECONDS) ||
            !check_typing::holds(&current.want, &run.facts, &run.tabs, run.shown)
        {
            return None;
        }
        run.paused = None;
        self.report.extend(current.said.clone());
        self.stage = Stage::Typing {
            step: step + 1,
            asked: false,
        };
        None
    }
}
