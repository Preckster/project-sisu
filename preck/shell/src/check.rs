// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The self-check: a fixed script that the window runs on itself.
//!
//! `preck-shell --check` opens the window as usual, then does what a person would do: it waits for
//! the first test page, types the address of the second into the address bar and submits it, goes
//! back, goes forward and reloads. After each step it looks at what the engine reports and
//! compares it with what the step should have caused. It ends with a screenshot of the window
//! (if asked for one) and an exit code.
//!
//! This file holds the script, as a state machine that is told what the engine reports and
//! answers with what to do next. It knows nothing of Iced or Servo, so its own tests need neither.

use std::path::PathBuf;

use crate::page::PageState;

/// The two test pages, written to a temporary directory by the program for the check.
pub const PAGE_ONE: &str = include_str!("../tests/pages/one.html");
pub const PAGE_TWO: &str = include_str!("../tests/pages/two.html");

/// What the window should do next.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// Put this text in the address bar and press Enter.
    TypeAddress(String),
    Back,
    Forward,
    Reload,
    /// Put the focus in the address field, as Ctrl+L does, and show the panel over the page.
    FocusAddress,
    /// Save a screenshot of the window here.
    Screenshot(PathBuf),
    /// The script is over: `Ok` if every step did what it should.
    Finish(Result<(), String>),
}

#[derive(Debug)]
enum Stage {
    /// Waiting for the page the window was started with.
    FirstLoad,
    /// The address was typed. Waiting for the second page.
    Typed {
        loads: u64,
    },
    Back {
        changes: u64,
    },
    Forward {
        changes: u64,
    },
    Reload {
        loads: u64,
        title: Option<String>,
    },
    /// Everything was checked. Waiting a few redraws of the window, so that it shows the page.
    Settle {
        redraws: u64,
    },
    /// The screenshot was asked for.
    Shot,
    Done,
}

/// How many times the window must have been drawn, after the last step, before the screenshot
/// is taken.
const SETTLE_REDRAWS: u64 = 10;

/// The script. Call [`Script::poll`] after every change; do what it says, if it says anything.
#[derive(Debug)]
pub struct Script {
    stage: Stage,
    /// The addresses of the two test pages, or `None` to only wait for the first load and take
    /// the screenshot, whatever the page is.
    pages: Option<[String; 2]>,
    screenshot: Option<PathBuf>,
    report: Vec<String>,
}

impl Script {
    /// The whole check, on the two test pages.
    pub fn check(page_one: String, page_two: String, screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::FirstLoad,
            pages: Some([page_one, page_two]),
            screenshot,
            report: Vec::new(),
        }
    }

    /// Only a screenshot of whatever page the window was started with, once it has loaded.
    pub fn screenshot_only(path: PathBuf) -> Self {
        Script {
            stage: Stage::FirstLoad,
            pages: None,
            screenshot: Some(path),
            report: Vec::new(),
        }
    }

    /// What the steps have shown so far, one line per step, for the program to print.
    pub fn report(&self) -> &[String] {
        &self.report
    }

    /// The name of the step that is waiting, for a message when it never finishes.
    pub fn waiting_for(&self) -> &'static str {
        match self.stage {
            Stage::FirstLoad => "the first page to load",
            Stage::Typed { .. } => "the typed address to load",
            Stage::Back { .. } => "going back",
            Stage::Forward { .. } => "going forward",
            Stage::Reload { .. } => "the reload",
            Stage::Settle { .. } => "the window to show the page",
            Stage::Shot => "the screenshot",
            Stage::Done => "nothing",
        }
    }

    /// The screenshot was saved (or could not be).
    pub fn screenshot_taken(&mut self, result: Result<String, String>) -> Action {
        self.stage = Stage::Done;
        match result {
            Ok(note) => {
                self.report.push(note);
                Action::Finish(Ok(()))
            },
            Err(error) => Action::Finish(Err(error)),
        }
    }

    /// Looks at what the engine reports (`page`), how many pictures of the page the window has
    /// been given (`frames`) and how many times the window has been drawn (`redraws`). Returns
    /// what to do, if the script has a next step.
    pub fn poll(&mut self, page: &PageState, frames: u64, redraws: u64) -> Option<Action> {
        if let Some(reason) = &page.crashed {
            self.stage = Stage::Done;
            return Some(Action::Finish(Err(format!("the page crashed: {reason}"))));
        }

        let url = page.url.as_deref();
        let at = |index: usize| {
            self.pages
                .as_ref()
                .is_some_and(|pages| url == Some(pages[index].as_str()))
        };

        match self.stage {
            Stage::FirstLoad => {
                let ready = page.loaded && page.loads > 0 && url.is_some();
                let on_page_one = self.pages.is_none() || at(0);
                if !(ready && on_page_one) {
                    return None;
                }
                self.report.push(format!(
                    "the first page loaded: {}",
                    page.title.as_deref().unwrap_or("(no title)")
                ));
                match &self.pages {
                    Some(pages) => {
                        self.stage = Stage::Typed { loads: page.loads };
                        Some(Action::TypeAddress(pages[1].clone()))
                    },
                    None => self.settle(redraws),
                }
            },
            Stage::Typed { loads } => {
                if !(page.loaded && page.loads > loads && at(1)) {
                    return None;
                }
                if !page.can_go_back {
                    return Some(
                        self.fail("the typed address loaded, but there is nothing to go back to"),
                    );
                }
                self.report.push(format!(
                    "the typed address loaded: {}",
                    page.title.as_deref().unwrap_or("(no title)")
                ));
                self.stage = Stage::Back {
                    changes: page.changes,
                };
                Some(Action::Back)
            },
            Stage::Back { changes } => {
                if !(page.loaded && page.changes > changes && at(0)) {
                    return None;
                }
                if !page.can_go_forward {
                    return Some(self.fail("back worked, but forward is not possible afterwards"));
                }
                self.report
                    .push("back returned to the first page".to_string());
                self.stage = Stage::Forward {
                    changes: page.changes,
                };
                Some(Action::Forward)
            },
            Stage::Forward { changes } => {
                if !(page.loaded && page.changes > changes && at(1)) {
                    return None;
                }
                if !page.can_go_back {
                    return Some(self.fail("forward worked, but back is not possible afterwards"));
                }
                self.report
                    .push("forward returned to the second page".to_string());
                self.stage = Stage::Reload {
                    loads: page.loads,
                    title: page.title.clone(),
                };
                Some(Action::Reload)
            },
            Stage::Reload { loads, ref title } => {
                // The test pages put a new random number in their title each time they run, so
                // a reload shows as a new title as well as a new load.
                if !(page.loaded && page.loads > loads && at(1)) {
                    return None;
                }
                if page.title == *title {
                    return Some(self.fail(
                        "the page loaded again after the reload, but its title did not change",
                    ));
                }
                self.report.push(format!(
                    "reload ran the page again: {}",
                    page.title.as_deref().unwrap_or("(no title)")
                ));
                // The screenshot is to show the address field with the focus in it, and a panel
                // of the window over the page.
                self.stage = Stage::Settle { redraws };
                Some(Action::FocusAddress)
            },
            Stage::Settle { redraws: since } => {
                if frames == 0 || redraws < since + SETTLE_REDRAWS {
                    return None;
                }
                match self.screenshot.clone() {
                    Some(path) => {
                        self.stage = Stage::Shot;
                        Some(Action::Screenshot(path))
                    },
                    None => {
                        self.stage = Stage::Done;
                        Some(Action::Finish(Ok(())))
                    },
                }
            },
            Stage::Shot | Stage::Done => None,
        }
    }

    fn settle(&mut self, redraws: u64) -> Option<Action> {
        self.stage = Stage::Settle { redraws };
        None
    }

    fn fail(&mut self, message: &str) -> Action {
        self.stage = Stage::Done;
        Action::Finish(Err(message.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "file:///tmp/one.html";
    const TWO: &str = "file:///tmp/two.html";

    fn page(url: &str, title: &str, loaded: bool, loads: u64, changes: u64) -> PageState {
        PageState {
            url: Some(url.to_string()),
            title: Some(title.to_string()),
            loaded,
            loads,
            changes,
            can_go_back: true,
            can_go_forward: true,
            crashed: None,
        }
    }

    fn script() -> Script {
        Script::check(
            ONE.to_string(),
            TWO.to_string(),
            Some(PathBuf::from("shot.png")),
        )
    }

    #[test]
    fn a_whole_run_passes() {
        let mut script = script();
        let nothing = PageState::default();
        assert_eq!(script.poll(&nothing, 1, 0), None);

        let mut first = page(ONE, "Page one 0.1", true, 1, 3);
        first.can_go_back = false;
        first.can_go_forward = false;
        assert_eq!(
            script.poll(&first, 1, 1),
            Some(Action::TypeAddress(TWO.to_string()))
        );

        // Still on the first page: nothing to do yet.
        assert_eq!(script.poll(&first, 1, 1), None);

        let second = page(TWO, "Page two 0.2", true, 2, 7);
        assert_eq!(script.poll(&second, 1, 2), Some(Action::Back));

        let back = page(ONE, "Page one 0.3", true, 3, 9);
        assert_eq!(script.poll(&back, 1, 3), Some(Action::Forward));

        let forward = page(TWO, "Page two 0.4", true, 4, 11);
        assert_eq!(script.poll(&forward, 1, 4), Some(Action::Reload));

        let reloaded = page(TWO, "Page two 0.5", true, 5, 14);
        assert_eq!(script.poll(&reloaded, 1, 5), Some(Action::FocusAddress));
        assert_eq!(script.poll(&reloaded, 1, 5), None);
        assert_eq!(script.poll(&reloaded, 1, 14), None);
        assert_eq!(
            script.poll(&reloaded, 1, 15),
            Some(Action::Screenshot(PathBuf::from("shot.png")))
        );
        assert_eq!(
            script.screenshot_taken(Ok("saved".to_string())),
            Action::Finish(Ok(()))
        );
        assert_eq!(script.report().len(), 6);
    }

    #[test]
    fn a_page_that_is_still_loading_is_waited_for() {
        let mut script = script();
        let loading = page(ONE, "Page one", false, 0, 2);
        assert_eq!(script.poll(&loading, 1, 0), None);
    }

    #[test]
    fn a_reload_that_changes_nothing_fails() {
        let mut script = script();
        script.stage = Stage::Reload {
            loads: 4,
            title: Some("Page two 0.4".to_string()),
        };
        let same = page(TWO, "Page two 0.4", true, 5, 14);
        match script.poll(&same, 1, 5) {
            Some(Action::Finish(Err(message))) => assert!(message.contains("title did not change")),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn a_crash_ends_the_script() {
        let mut script = script();
        let mut crashed = page(ONE, "Page one", true, 1, 3);
        crashed.crashed = Some("out of memory".to_string());
        match script.poll(&crashed, 1, 1) {
            Some(Action::Finish(Err(message))) => assert!(message.contains("out of memory")),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn screenshot_only_takes_the_first_page_as_it_is() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png"));
        let any = page("https://example.org/", "Example", true, 1, 3);
        assert_eq!(script.poll(&any, 1, 4), None);
        assert_eq!(script.poll(&any, 1, 13), None);
        assert_eq!(
            script.poll(&any, 1, 14),
            Some(Action::Screenshot(PathBuf::from("a.png")))
        );
    }

    #[test]
    fn the_screenshot_waits_for_a_first_picture_of_the_page() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png"));
        let any = page("https://example.org/", "Example", true, 1, 3);
        assert_eq!(script.poll(&any, 0, 0), None);
        assert_eq!(script.poll(&any, 0, 99), None);
        assert_eq!(
            script.poll(&any, 1, 99),
            Some(Action::Screenshot(PathBuf::from("a.png")))
        );
    }
}
