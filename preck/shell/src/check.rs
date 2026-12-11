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
use crate::start_page::StartPage;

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
    /// Press a key of the window's own pages, as the person would.
    Press(Press),
    /// Save a screenshot of the window here.
    Screenshot(PathBuf),
    /// The script is over: `Ok` if every step did what it should.
    Finish(Result<(), String>),
}

/// The keys of the window's own pages that the script presses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Press {
    /// Shift+Tab.
    Previous,
    /// Space.
    Space,
}

/// What the window itself knows, which the script cannot read from the engine: what it asked
/// the engine for, and which of its own pages it is showing.
#[derive(Clone, Copy, Debug)]
pub struct Observed<'a> {
    /// Every address the engine was told to load, in order, the first one included.
    pub requested: &'a [String],
    /// The window's own page that fills the tab, if one does.
    pub shown: Option<StartPage>,
}

/// The only address the engine may be asked for, or report, while the window's own pages are open.
const BLANK: &str = "about:blank";

#[derive(Debug)]
enum Stage {
    /// The welcome page is open. Waiting for it to be drawn, then Shift+Tab to the last stop.
    Welcome,
    /// The keyboard is on "Continue" (the last stop). Space presses it.
    OnContinue,
    /// Continue was pressed. Waiting for the new tab page, then a few redraws of it.
    Continued {
        since: Option<u64>,
    },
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
    /// What the window reported last (see [`Script::observe`]).
    requested: Vec<String>,
    shown: Option<StartPage>,
    /// Whether the engine may be asked for nothing but the blank page (see
    /// [`Script::start_pages`]).
    blank_only: bool,
}

impl Script {
    /// The whole check, on the two test pages.
    pub fn check(page_one: String, page_two: String, screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::FirstLoad,
            pages: Some([page_one, page_two]),
            screenshot,
            report: Vec::new(),
            requested: Vec::new(),
            shown: None,
            blank_only: false,
        }
    }

    /// Only a screenshot of whatever page the window was started with, once it has loaded.
    pub fn screenshot_only(path: PathBuf) -> Self {
        Script {
            stage: Stage::FirstLoad,
            pages: None,
            screenshot: Some(path),
            report: Vec::new(),
            requested: Vec::new(),
            shown: None,
            blank_only: false,
        }
    }

    /// The check of issue #78 that opening the window's own pages causes no network request. The
    /// welcome page is open; the script presses Shift+Tab and Space, as a person would, to reach
    /// and press "Continue", which leads to the new tab page. At every step the engine must have
    /// been asked for `about:blank` and nothing else, and must report nothing else.
    pub fn start_pages(screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::Welcome,
            pages: None,
            screenshot,
            report: Vec::new(),
            requested: Vec::new(),
            shown: None,
            blank_only: true,
        }
    }

    /// Tells the script what the window knows. Call it before every [`Script::poll`].
    pub fn observe(&mut self, observed: Observed<'_>) {
        self.requested = observed.requested.to_vec();
        self.shown = observed.shown;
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
            Stage::Welcome => "the welcome page to be drawn",
            Stage::OnContinue => "the keyboard to reach Continue",
            Stage::Continued { .. } => "Continue to lead to the new tab page",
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

        if let Some(reason) = self.network(page) {
            self.stage = Stage::Done;
            return Some(Action::Finish(Err(reason)));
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
            Stage::Welcome => {
                let drawn = frames > 0 && page.loaded && page.loads > 0;
                if !(drawn && self.shown == Some(StartPage::Welcome) && redraws >= SETTLE_REDRAWS) {
                    return None;
                }
                self.report.push(
                    "the welcome page opened; the engine was asked for about:blank only"
                        .to_string(),
                );
                self.stage = Stage::OnContinue;
                Some(Action::Press(Press::Previous))
            },
            Stage::OnContinue => {
                self.stage = Stage::Continued { since: None };
                Some(Action::Press(Press::Space))
            },
            Stage::Continued { since } => {
                if self.shown != Some(StartPage::NewTab) {
                    return None;
                }
                let since = since.unwrap_or(redraws);
                if redraws < since + SETTLE_REDRAWS {
                    self.stage = Stage::Continued { since: Some(since) };
                    return None;
                }
                self.report.push(
                    "Continue (Shift+Tab, Space) opened the new tab page; the engine was still \
                     asked for about:blank only"
                        .to_string(),
                );
                self.stage = Stage::Settle { redraws };
                None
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

    /// Why the run must fail, if the engine was asked for, or reports, anything but the blank
    /// page. The window's own pages are drawn by the window; the engine's blank page stands
    /// behind them. Only a script made by [`Script::start_pages`] has this rule.
    fn network(&self, page: &PageState) -> Option<String> {
        if !self.blank_only || matches!(self.stage, Stage::Done) {
            return None;
        }
        if let Some(address) = self.requested.iter().find(|address| *address != BLANK) {
            return Some(format!(
                "the engine was asked to load {address}; opening a page of the window must \
                 ask it for {BLANK} only"
            ));
        }
        match page.url.as_deref() {
            Some(url) if url != BLANK => Some(format!(
                "the engine reports the address {url}; opening a page of the window must \
                 leave it on {BLANK}"
            )),
            _ => None,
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

    const BLANK_PAGE: &str = "about:blank";

    fn blank() -> PageState {
        page(BLANK_PAGE, "", true, 1, 3)
    }

    fn blank_request() -> Vec<String> {
        vec![BLANK_PAGE.to_string()]
    }

    fn observe(script: &mut Script, requested: &[String], shown: StartPage) {
        script.observe(Observed {
            requested,
            shown: Some(shown),
        });
    }

    #[test]
    fn the_start_page_check_passes_when_the_engine_is_asked_for_nothing() {
        let mut script = Script::start_pages(Some(PathBuf::from("shot.png")));
        let asked = blank_request();

        // The window is still being drawn.
        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(script.poll(&blank(), 1, 3), None);

        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(
            script.poll(&blank(), 1, SETTLE_REDRAWS),
            Some(Action::Press(Press::Previous))
        );
        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(
            script.poll(&blank(), 1, 11),
            Some(Action::Press(Press::Space))
        );

        // Continue has not shown the new tab page yet.
        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(script.poll(&blank(), 1, 12), None);

        observe(&mut script, &asked, StartPage::NewTab);
        assert_eq!(script.poll(&blank(), 1, 13), None);
        observe(&mut script, &asked, StartPage::NewTab);
        assert_eq!(script.poll(&blank(), 1, 13 + SETTLE_REDRAWS), None);
        observe(&mut script, &asked, StartPage::NewTab);
        assert_eq!(
            script.poll(&blank(), 1, 13 + 2 * SETTLE_REDRAWS),
            Some(Action::Screenshot(PathBuf::from("shot.png")))
        );
        assert_eq!(
            script.screenshot_taken(Ok("saved".to_string())),
            Action::Finish(Ok(()))
        );
        assert_eq!(script.report().len(), 3);
    }

    #[test]
    fn the_start_page_check_fails_when_the_engine_is_asked_for_an_address() {
        // The opening of the welcome page loads an address (a request to the internet).
        let mut script = Script::start_pages(None);
        let asked = vec![
            BLANK_PAGE.to_string(),
            "http://127.0.0.1:18093/".to_string(),
        ];
        observe(&mut script, &asked, StartPage::Welcome);
        match script.poll(&blank(), 1, 0) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains("http://127.0.0.1:18093/"), "{message}")
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn the_start_page_check_fails_when_the_new_tab_page_asks_for_an_address() {
        // Continue passes, and then the new tab page is opened with a load.
        let mut script = Script::start_pages(None);
        let asked = blank_request();
        observe(&mut script, &asked, StartPage::Welcome);
        script.poll(&blank(), 1, SETTLE_REDRAWS);
        script.poll(&blank(), 1, 11);
        let asked = vec![BLANK_PAGE.to_string(), "https://example.org/".to_string()];
        observe(&mut script, &asked, StartPage::NewTab);
        assert!(matches!(
            script.poll(&blank(), 1, 12),
            Some(Action::Finish(Err(_)))
        ));
    }

    #[test]
    fn the_start_page_check_fails_when_the_engine_reports_another_address() {
        let mut script = Script::start_pages(None);
        let asked = blank_request();
        observe(&mut script, &asked, StartPage::Welcome);
        let elsewhere = page("https://example.org/", "Example", true, 1, 3);
        match script.poll(&elsewhere, 1, 0) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains("https://example.org/"), "{message}")
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn the_start_page_check_keeps_watching_while_it_waits_for_the_screenshot() {
        let mut script = Script::start_pages(None);
        script.stage = Stage::Settle { redraws: 20 };
        let asked = vec!["http://example.org/".to_string()];
        observe(&mut script, &asked, StartPage::NewTab);
        assert!(matches!(
            script.poll(&blank(), 1, 21),
            Some(Action::Finish(Err(_)))
        ));
    }

    #[test]
    fn the_other_scripts_may_load_any_address() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png"));
        let asked = vec!["https://example.org/".to_string()];
        script.observe(Observed {
            requested: &asked,
            shown: None,
        });
        let any = page("https://example.org/", "Example", true, 1, 3);
        assert_eq!(script.poll(&any, 1, 4), None);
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
