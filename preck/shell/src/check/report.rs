// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The steps of the check of the report page.

use super::*;

impl Script {
    /// Tells the script what the report page shows, if the window shows it. Call it before
    /// [`Script::poll`].
    pub fn see_report(&mut self, report: Option<Screen>) {
        self.report_page = report;
    }

    /// What the steps have shown so far, one line per step, for the program to print.
    pub fn report(&self) -> &[String] {
        &self.report
    }

    /// One step of the work on the report page. Each waits until the window shows what the step
    /// before it should have caused, and fails if the page is not there. The steps are the ones of
    /// a person who chooses with an arrow key, writes a description, goes by Tab to the report's
    /// text and to "Copy the report", presses it with Space, and leaves with Back. None of them
    /// may cause a request: [`Script::network`] looks at that at every poll.
    pub(super) fn report_step(
        &mut self,
        step: usize,
        focus: Focus,
        redraws: u64,
    ) -> Option<Action> {
        let Some(screen) = self.report_page.clone() else {
            if step < 6 {
                return Some(self.fail(&format!(
                    "the report page went away at step {step} of working on it"
                )));
            }
            // Back: the page the report was opened from is shown again, with the keyboard in the
            // address field as the new tab page has it.
            if self.shown != Some(StartPage::NewTab) || focus != Focus::Address {
                return None;
            }
            self.report.push(
                "the report page was worked on (an arrow key, a description, Tab, Space on the button \
                 that copies) and left with Back; the engine was still asked for about:blank only"
                    .to_string(),
            );
            return self.settle(redraws);
        };
        let at = |stop: ReportStop| screen.stops.iter().position(|other| *other == stop);
        match step {
            0 => {
                if !screen.problems.iter().any(|(_, chosen)| *chosen) {
                    return None;
                }
                self.stage = Stage::Report { step: 1 };
                Some(Action::Key(press(Key::Tab)))
            },
            1 => {
                if Some(focus) != at(ReportStop::Describe).map(Focus::Stop) {
                    return None;
                }
                self.stage = Stage::Report { step: 2 };
                Some(Action::ReportDescribe(REPORT_DESCRIPTION.to_string()))
            },
            2 => {
                if screen.description != REPORT_DESCRIPTION ||
                    !screen
                        .text
                        .contains(&format!("Description: {REPORT_DESCRIPTION}"))
                {
                    return None;
                }
                self.stage = Stage::Report { step: 3 };
                Some(Action::Key(press(Key::Tab)))
            },
            3 => {
                if Some(focus) != at(ReportStop::Text).map(Focus::Stop) {
                    return None;
                }
                self.stage = Stage::Report { step: 4 };
                Some(Action::Key(press(Key::Tab)))
            },
            4 => {
                if Some(focus) != at(ReportStop::Copy).map(Focus::Stop) {
                    return None;
                }
                self.stage = Stage::Report { step: 5 };
                Some(Action::Key(press(Key::Space)))
            },
            5 => {
                if !screen.copied {
                    return None;
                }
                self.stage = Stage::Report { step: 6 };
                Some(Action::Back)
            },
            _ => None,
        }
    }
}
