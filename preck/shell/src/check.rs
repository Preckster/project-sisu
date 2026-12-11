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

use crate::commands::{Command, Key, Shortcut};
use crate::focus::Focus;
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
    /// Press this key, as if a person had.
    Key(Shortcut),
    /// Save a screenshot of the window here.
    Screenshot(PathBuf),
    /// The script is over: `Ok` if every step did what it should.
    Finish(Result<(), String>),
}

/// One key press of the tour of the window's controls: the key, where it must put the keyboard,
/// and, if the window is to be photographed there, the word that goes into the file's name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TourStep {
    pub key: Shortcut,
    pub expect: Focus,
    pub shot: Option<&'static str>,
}

/// Tab through every control, from the page round to the page, with a screenshot at each; then
/// the other direction, and F6. It starts with the keyboard on the page, where a window opens.
/// The window must have both Back and Forward to give the keyboard to, which is why the script
/// goes to a third page and back first.
pub fn tour() -> Vec<TourStep> {
    let key = |shift, key| Shortcut {
        ctrl: false,
        alt: false,
        shift,
        key,
    };
    let tab = |expect, shot| TourStep {
        key: key(false, Key::Tab),
        expect,
        shot: Some(shot),
    };
    vec![
        tab(Focus::Tab(0), "tab"),
        tab(Focus::Button(Command::Back), "back"),
        tab(Focus::Button(Command::Forward), "forward"),
        tab(Focus::Button(Command::Reload), "reload"),
        tab(Focus::Address, "address"),
        tab(Focus::Page, "page"),
        TourStep {
            key: key(true, Key::Tab),
            expect: Focus::Address,
            shot: None,
        },
        TourStep {
            key: key(false, Key::F6),
            expect: Focus::Page,
            shot: None,
        },
        TourStep {
            key: key(false, Key::F6),
            expect: Focus::Address,
            shot: None,
        },
    ]
}

/// What a person calls the control, for the report.
fn describe(focus: Focus) -> String {
    match focus {
        Focus::Tab(_) => "the tab".to_owned(),
        Focus::Button(command) => format!("the {} button", command.label()),
        Focus::Address => "the address field".to_owned(),
        Focus::Page => "the page".to_owned(),
    }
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
    /// The first page's address was typed again, so that there are three pages in the history.
    /// Waiting for it.
    Again {
        loads: u64,
    },
    /// Went back from the third page, to the second, which has both Back and Forward.
    BackAgain {
        changes: u64,
    },
    /// The tour of the controls: this step is next (`pressed` is empty) or was pressed when the
    /// window had been drawn so many times.
    Tour {
        index: usize,
        pressed: Option<u64>,
    },
    /// A screenshot at this step of the tour was asked for.
    TourShot {
        index: usize,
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
            Stage::Again { .. } => "the first page to load again",
            Stage::BackAgain { .. } => "going back from the third page",
            Stage::Tour { .. } | Stage::TourShot { .. } => {
                "the keyboard to move through the controls"
            },
            Stage::Settle { .. } => "the window to show the page",
            Stage::Shot => "the screenshot",
            Stage::Done => "nothing",
        }
    }

    /// The screenshot was saved (or could not be). Says what to do next, if the script has
    /// something to say: the end, or, at a stop of the tour, nothing, and the next poll goes on.
    pub fn screenshot_taken(&mut self, result: Result<String, String>) -> Option<Action> {
        let tour = match self.stage {
            Stage::TourShot { index } => Some(index),
            _ => None,
        };
        match (result, tour) {
            (Ok(note), Some(index)) => {
                self.report.push(note);
                self.stage = Stage::Tour {
                    index: index + 1,
                    pressed: None,
                };
                None
            },
            (Ok(note), None) => {
                self.stage = Stage::Done;
                self.report.push(note);
                Some(Action::Finish(Ok(())))
            },
            (Err(error), _) => {
                self.stage = Stage::Done;
                Some(Action::Finish(Err(error)))
            },
        }
    }

    /// Where the screenshot at a stop of the tour is saved: beside the final one, with the word
    /// for the control added to its name (`shell.png` gives `shell-back.png`). There is none if no
    /// screenshot was asked for.
    fn tour_shot(&self, word: &str) -> Option<PathBuf> {
        let path = self.screenshot.as_ref()?;
        let stem = path.file_stem()?.to_string_lossy();
        let name = match path.extension() {
            Some(extension) => format!("{stem}-{word}.{}", extension.to_string_lossy()),
            None => format!("{stem}-{word}"),
        };
        Some(path.with_file_name(name))
    }

    /// Looks at what the engine reports (`page`), how many pictures of the page the window has
    /// been given (`frames`), how many times the window has been drawn (`redraws`) and which
    /// control has the keyboard (`focus`). Returns what to do, if the script has a next step.
    pub fn poll(
        &mut self,
        page: &PageState,
        frames: u64,
        redraws: u64,
        focus: Focus,
    ) -> Option<Action> {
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
                // The tour of the controls needs both Back and Forward to be possible, which
                // takes a third page in the history: the first page's address, typed again.
                let first = self.pages.as_ref().map(|pages| pages[0].clone())?;
                self.stage = Stage::Again { loads: page.loads };
                Some(Action::TypeAddress(first))
            },
            Stage::Again { loads } => {
                if !(page.loaded && page.loads > loads && at(0)) {
                    return None;
                }
                self.report
                    .push("the first page's address, typed again, loaded".to_string());
                self.stage = Stage::BackAgain {
                    changes: page.changes,
                };
                Some(Action::Back)
            },
            Stage::BackAgain { changes } => {
                if !(page.loaded && page.changes > changes && at(1)) {
                    return None;
                }
                if !(page.can_go_back && page.can_go_forward) {
                    return Some(
                        self.fail(
                            "on the second of three pages, Back and Forward should both work",
                        ),
                    );
                }
                self.report.push(
                    "back from the third page: both Back and Forward are possible".to_string(),
                );
                self.stage = Stage::Tour {
                    index: 0,
                    pressed: None,
                };
                None
            },
            Stage::Tour { index, pressed } => {
                let steps = tour();
                let Some(step) = steps.get(index).copied() else {
                    // The tour is over. The screenshot is to show the address field with the
                    // keyboard in it, and a panel of the window over the page.
                    self.stage = Stage::Settle { redraws };
                    return Some(Action::FocusAddress);
                };
                let Some(since) = pressed else {
                    self.stage = Stage::Tour {
                        index,
                        pressed: Some(redraws),
                    };
                    return Some(Action::Key(step.key));
                };
                if focus != step.expect {
                    return Some(self.fail(&format!(
                        "{} should have moved the keyboard to {}, but it is on {}",
                        step.key.describe(),
                        describe(step.expect),
                        describe(focus)
                    )));
                }
                // The window is drawn a few times with the keyboard in its new place before
                // the picture is taken, so that the ring is in it.
                let shot = step.shot.and_then(|word| self.tour_shot(word));
                if shot.is_some() && (frames == 0 || redraws < since + SETTLE_REDRAWS) {
                    return None;
                }
                self.report.push(format!(
                    "{} moved the keyboard to {}",
                    step.key.describe(),
                    describe(step.expect)
                ));
                match shot {
                    Some(path) => {
                        self.stage = Stage::TourShot { index };
                        Some(Action::Screenshot(path))
                    },
                    None => {
                        self.stage = Stage::Tour {
                            index: index + 1,
                            pressed: None,
                        };
                        None
                    },
                }
            },
            Stage::TourShot { .. } => None,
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
            Some(PathBuf::from("out/shot.png")),
        )
    }

    /// The script, asked with the keyboard on the page.
    fn ask(script: &mut Script, page: &PageState, frames: u64, redraws: u64) -> Option<Action> {
        script.poll(page, frames, redraws, Focus::Page)
    }

    /// Runs a script to the start of the tour of the controls, and returns the number of times
    /// the window has been drawn so far.
    fn to_the_tour(script: &mut Script) -> u64 {
        let mut first = page(ONE, "Page one 0.1", true, 1, 3);
        first.can_go_back = false;
        first.can_go_forward = false;
        assert_eq!(
            ask(script, &first, 1, 1),
            Some(Action::TypeAddress(TWO.to_string()))
        );
        let second = page(TWO, "Page two 0.2", true, 2, 7);
        assert_eq!(ask(script, &second, 1, 2), Some(Action::Back));
        let back = page(ONE, "Page one 0.3", true, 3, 9);
        assert_eq!(ask(script, &back, 1, 3), Some(Action::Forward));
        let forward = page(TWO, "Page two 0.4", true, 4, 11);
        assert_eq!(ask(script, &forward, 1, 4), Some(Action::Reload));
        let reloaded = page(TWO, "Page two 0.5", true, 5, 14);
        assert_eq!(
            ask(script, &reloaded, 1, 5),
            Some(Action::TypeAddress(ONE.to_string()))
        );
        let again = page(ONE, "Page one 0.6", true, 6, 17);
        assert_eq!(ask(script, &again, 1, 6), Some(Action::Back));
        let both = page(TWO, "Page two 0.7", true, 7, 20);
        assert_eq!(ask(script, &both, 1, 7), None);
        7
    }

    #[test]
    fn a_whole_run_passes() {
        let mut script = script();
        let nothing = PageState::default();
        assert_eq!(ask(&mut script, &nothing, 1, 0), None);

        // Still on the first page: nothing to do yet.
        let loading = page(ONE, "Page one", false, 0, 2);
        assert_eq!(ask(&mut script, &loading, 1, 0), None);

        let mut redraws = to_the_tour(&mut script);
        let both = page(TWO, "Page two 0.7", true, 7, 20);
        let steps = tour();
        let mut focus = Focus::Page;
        for (index, step) in steps.iter().enumerate() {
            // The script presses the key, and the window moves the keyboard.
            assert_eq!(
                script.poll(&both, 1, redraws, focus),
                Some(Action::Key(step.key)),
                "step {index}"
            );
            focus = step.expect;
            match step.shot {
                Some(word) => {
                    // The window is drawn a few times with the keyboard in its new place first.
                    assert_eq!(script.poll(&both, 1, redraws + 9, focus), None);
                    redraws += 10;
                    let path = PathBuf::from(format!("out/shot-{word}.png"));
                    assert_eq!(
                        script.poll(&both, 1, redraws, focus),
                        Some(Action::Screenshot(path))
                    );
                    assert_eq!(script.screenshot_taken(Ok("saved".to_string())), None);
                },
                None => assert_eq!(script.poll(&both, 1, redraws, focus), None),
            }
        }

        // The tour is over: the keyboard goes to the address field, and the panel is shown.
        assert_eq!(
            script.poll(&both, 1, redraws, focus),
            Some(Action::FocusAddress)
        );
        assert_eq!(script.poll(&both, 1, redraws, focus), None);
        assert_eq!(script.poll(&both, 1, redraws + 9, focus), None);
        assert_eq!(
            script.poll(&both, 1, redraws + 10, focus),
            Some(Action::Screenshot(PathBuf::from("out/shot.png")))
        );
        assert_eq!(
            script.screenshot_taken(Ok("saved".to_string())),
            Some(Action::Finish(Ok(())))
        );
        // Seven steps of the pages loading and going back and forth, nine moves of the keyboard
        // (six of them with a picture), and the last picture.
        assert_eq!(script.report().len(), 7 + 9 + 6 + 1);
    }

    #[test]
    fn the_tour_visits_every_control_and_the_pictures_are_named_for_them() {
        let steps = tour();
        let words: Vec<&str> = steps.iter().filter_map(|step| step.shot).collect();
        assert_eq!(
            words,
            ["tab", "back", "forward", "reload", "address", "page"]
        );
        // Every control that Tab stops at is in it once, before the keyboard comes round.
        let stops: Vec<Focus> = steps
            .iter()
            .filter(|step| step.shot.is_some())
            .map(|step| step.expect)
            .collect();
        let state = crate::access::State {
            tabs: vec!["Page".to_owned()],
            can_go_back: true,
            can_go_forward: true,
            can_reload: true,
            ..crate::access::State::default()
        };
        let mut order = Focus::order(&state);
        assert_eq!(stops, order);
        order.sort_by_key(|focus| format!("{focus:?}"));
        order.dedup();
        assert_eq!(order.len(), stops.len());
    }

    #[test]
    fn a_key_that_does_not_move_the_keyboard_to_the_right_control_fails() {
        let mut script = script();
        let mut redraws = to_the_tour(&mut script);
        let both = page(TWO, "Page two 0.7", true, 7, 20);
        let first = tour()[0];
        assert_eq!(
            script.poll(&both, 1, redraws, Focus::Page),
            Some(Action::Key(first.key))
        );
        redraws += 1;
        // Tab was pressed, and the keyboard is still on the page.
        match script.poll(&both, 1, redraws, Focus::Page) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains("Tab"), "{message}");
                assert!(message.contains("the tab"), "{message}");
                assert!(message.contains("the page"), "{message}");
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn without_a_screenshot_the_tour_still_checks_the_keys() {
        let mut script = Script::check(ONE.to_string(), TWO.to_string(), None);
        let mut redraws = to_the_tour(&mut script);
        let both = page(TWO, "Page two 0.7", true, 7, 20);
        let mut focus = Focus::Page;
        for step in tour() {
            assert_eq!(
                script.poll(&both, 1, redraws, focus),
                Some(Action::Key(step.key))
            );
            focus = step.expect;
            // No picture to wait for: the next step comes at once.
            assert_eq!(script.poll(&both, 1, redraws, focus), None);
            redraws += 1;
        }
        assert_eq!(
            script.poll(&both, 1, redraws, focus),
            Some(Action::FocusAddress)
        );
    }

    #[test]
    fn three_pages_in_the_history_are_needed_for_the_tour() {
        let mut script = script();
        let first = page(ONE, "Page one", true, 1, 3);
        assert!(ask(&mut script, &first, 1, 1).is_some());
        script.stage = Stage::BackAgain { changes: 3 };
        let mut only_back = page(TWO, "Page two", true, 5, 9);
        only_back.can_go_forward = false;
        match ask(&mut script, &only_back, 1, 2) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains("Back and Forward"), "{message}")
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn a_page_that_is_still_loading_is_waited_for() {
        let mut script = script();
        let loading = page(ONE, "Page one", false, 0, 2);
        assert_eq!(ask(&mut script, &loading, 1, 0), None);
    }

    #[test]
    fn a_reload_that_changes_nothing_fails() {
        let mut script = script();
        script.stage = Stage::Reload {
            loads: 4,
            title: Some("Page two 0.4".to_string()),
        };
        let same = page(TWO, "Page two 0.4", true, 5, 14);
        match ask(&mut script, &same, 1, 5) {
            Some(Action::Finish(Err(message))) => assert!(message.contains("title did not change")),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn a_crash_ends_the_script() {
        let mut script = script();
        let mut crashed = page(ONE, "Page one", true, 1, 3);
        crashed.crashed = Some("out of memory".to_string());
        match ask(&mut script, &crashed, 1, 1) {
            Some(Action::Finish(Err(message))) => assert!(message.contains("out of memory")),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn screenshot_only_takes_the_first_page_as_it_is() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png"));
        let any = page("https://example.org/", "Example", true, 1, 3);
        assert_eq!(ask(&mut script, &any, 1, 4), None);
        assert_eq!(ask(&mut script, &any, 1, 13), None);
        assert_eq!(
            ask(&mut script, &any, 1, 14),
            Some(Action::Screenshot(PathBuf::from("a.png")))
        );
        assert_eq!(
            script.screenshot_taken(Ok("saved".to_string())),
            Some(Action::Finish(Ok(())))
        );
    }

    #[test]
    fn the_screenshot_waits_for_a_first_picture_of_the_page() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png"));
        let any = page("https://example.org/", "Example", true, 1, 3);
        assert_eq!(ask(&mut script, &any, 0, 0), None);
        assert_eq!(ask(&mut script, &any, 0, 99), None);
        assert_eq!(
            ask(&mut script, &any, 1, 99),
            Some(Action::Screenshot(PathBuf::from("a.png")))
        );
    }

    #[test]
    fn a_screenshot_that_could_not_be_saved_ends_the_script() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png"));
        assert_eq!(
            script.screenshot_taken(Err("no room".to_string())),
            Some(Action::Finish(Err("no room".to_string())))
        );
    }
}
