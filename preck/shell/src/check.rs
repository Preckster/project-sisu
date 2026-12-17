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

use crate::check_downloads::{self, Facts as DownloadFacts};
use crate::check_place::{self, Facts as PlaceFacts};
use crate::check_tabs::{self, TabFact};
use crate::commands::{Command, Key, Shortcut};
use crate::field::{self, Caret};
use crate::focus::Focus;
use crate::page::PageState;
use crate::page_tree::{FORBIDDEN, PageFacts};
use crate::report_page::{Screen, Stop as ReportStop};
use crate::start_page::{self, StartPage};
use crate::tab::REPORT_ADDRESS;

/// A key as a person presses it, with nothing held down with it.
fn press(key: Key) -> Shortcut {
    Shortcut {
        ctrl: false,
        alt: false,
        shift: false,
        key,
    }
}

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
    /// Put this text in the description of the report page, as an assistive tool does through
    /// UI Automation (`SetValue` on the field).
    ReportDescribe(String),
    /// Ask for the address field's whole text to be replaced, as an assistive tool does through
    /// UI Automation (`SetValue`), by the window's own handler of such a request.
    AccessSetValue(String),
    /// Ask for the address field's caret and selection to be put here, as an assistive tool does
    /// (`SetTextSelection`).
    AccessSelect(Caret),
    /// An assistive tool asks for the window's tree for the first time. The window then has the
    /// engine build the tree of the page, and joins it on (issue #119).
    AssistiveToolAsks,
    /// An assistive tool asks for the keyboard to be put on the link of the page's tree with
    /// this name.
    AccessFocusLink(String),
    /// An assistive tool presses the link of the page's tree with this name.
    AccessPressLink(String),
    /// Open Settings at the place, in the tab that shows the page, as the button beside the site
    /// button will (rule LQ3 of `docs/design/location.md`).
    OpenSettingsAtPlace,
    /// Type this text into the field that Settings has open, as a person's keys do.
    TypeText(String),
    /// The Down arrow on Settings, as a person's key does (the arrow keys of Settings come from
    /// the window's own reading of the keyboard, not from a command's shortcut).
    SettingsDown,
    /// Save a screenshot of the window here.
    Screenshot(PathBuf),
    /// The script is over: `Ok` if every step did what it should.
    Finish(Result<(), String>),
}

/// One thing that an assistive tool does to the address field in the check, and what the field
/// must show afterwards.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Edit {
    pub ask: Action,
    /// The text the field must hold.
    pub address: String,
    /// Where the caret must be, if that is known.
    pub caret: Option<Caret>,
    /// The control that must have the keyboard.
    pub focus: Focus,
    /// What the report says when it worked.
    pub said: String,
}

/// A text put in the address field from outside.
pub const SET_FROM_OUTSIDE: &str = "https://example.org/set-from-outside";

/// A text with a letter and its accent, which Iced's text field counts as one character and the
/// tree must too: the caret after it is after 11 characters, not 12.
pub const WITH_AN_ACCENT: &str = "e\u{301}xample.org";

/// What an assistive tool does to the address field, in order, after the tour of the keyboard:
/// the keyboard is first sent to the page (F6), so that the tool has to bring it back; it puts in
/// a text, which does not move the keyboard; selects part of it, which does (the field must have
/// the keyboard to show a caret); selects it the other way round; puts the caret in the middle;
/// puts in a text with an accent; and last the person presses Escape, which puts the page's own
/// address back. `restored` is that address.
pub fn edits(restored: &str) -> Vec<Edit> {
    let select = |anchor, focus| Edit {
        ask: Action::AccessSelect(Caret { anchor, focus }),
        address: SET_FROM_OUTSIDE.to_owned(),
        caret: Some(Caret { anchor, focus }),
        focus: Focus::Address,
        said: if anchor == focus {
            format!("an assistive tool put the caret of the address field after character {focus}")
        } else {
            format!(
                "an assistive tool selected characters {anchor} to {focus} of the address \
                 field ({:?}), and the field reported it",
                field::slice(SET_FROM_OUTSIDE, anchor.min(focus), anchor.max(focus))
            )
        },
    };
    let key = |key| {
        Action::Key(Shortcut {
            ctrl: false,
            alt: false,
            shift: false,
            key,
        })
    };
    vec![
        Edit {
            ask: key(Key::F6),
            address: restored.to_owned(),
            caret: None,
            focus: Focus::Page,
            said: "F6 moved the keyboard to the page, away from the address field".to_owned(),
        },
        Edit {
            ask: Action::AccessSetValue(SET_FROM_OUTSIDE.to_owned()),
            address: SET_FROM_OUTSIDE.to_owned(),
            caret: Some(Caret::at(field::length(SET_FROM_OUTSIDE))),
            focus: Focus::Page,
            said: format!(
                "an assistive tool put a text of {} characters in the address field, the caret \
                 went to its end, and the keyboard stayed on the page",
                field::length(SET_FROM_OUTSIDE)
            ),
        },
        select(8, 15),
        select(15, 8),
        select(20, 20),
        Edit {
            ask: Action::AccessSetValue(WITH_AN_ACCENT.to_owned()),
            address: WITH_AN_ACCENT.to_owned(),
            caret: Some(Caret::at(field::length(WITH_AN_ACCENT))),
            focus: Focus::Address,
            said: format!(
                "an assistive tool put in a text with an accented letter, and the caret at its \
                 end is after character {} (the letter and its accent are one)",
                field::length(WITH_AN_ACCENT)
            ),
        },
        Edit {
            ask: key(Key::Escape),
            address: restored.to_owned(),
            caret: None,
            focus: Focus::Address,
            said: "Escape put the page's own address back in the field".to_owned(),
        },
    ]
}

/// How many redraws of the window an edit may take to show in the field before the check fails.
const EDIT_PATIENCE: u64 = 300;

/// What the check looks for in the page's tree, on the second test page (`tests/pages/two.html`):
/// its heading, and the link that leads back to the first page.
pub const JOIN_HEADING: &str = "Page two";
pub const JOIN_LINK: &str = "Go to page one";

/// How many redraws of the window the page's tree may take to show what it should, once an
/// assistive tool has asked, before the check fails.
const JOIN_PATIENCE: u64 = 300;

/// What the window itself knows, which the script cannot read from the engine: what it asked
/// the engine for, and which of its own pages it is showing.
#[derive(Clone, Copy, Debug)]
pub struct Observed<'a> {
    /// Every address the engine was told to load, in order, the first one included.
    pub requested: &'a [String],
    /// The window's own page that fills the tab, if one does.
    pub shown: Option<StartPage>,
    /// How many tree updates of the page the engine has sent. It sends none until an assistive
    /// tool asks (issue #119).
    pub tree_updates: u64,
    /// Whether an assistive tool has asked for the page's tree.
    pub tree_asked: bool,
    /// What a reader of the window's tree finds of the page, once it is joined on.
    pub tree: Option<&'a PageFacts>,
}

/// The only address the engine may be asked for, or report, while the window's own pages are open.
const BLANK: &str = "about:blank";

/// What the check writes as the description on the report page.
pub const REPORT_DESCRIPTION: &str = "The outline in the settings is as thin as before.";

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
        tab(Focus::Button(Command::NewTab), "new-tab"),
        tab(Focus::Button(Command::Back), "back"),
        tab(Focus::Button(Command::Forward), "forward"),
        tab(Focus::Button(Command::Reload), "reload"),
        tab(Focus::Site, "site"),
        tab(Focus::Address, "address"),
        tab(Focus::Star, "star"),
        tab(Focus::Page, "page"),
        TourStep {
            key: key(true, Key::Tab),
            expect: Focus::Star,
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
        // The site button's panel (section 11.3 of `docs/design/ux/site-button.md`): from the
        // address field Shift+Tab reaches the button in one press, Enter opens the panel with
        // the keyboard on its heading (and the window is photographed so), Tab stays in the panel
        // (these pages are not from a site, so it has no control to go to, and stays on the
        // heading), Escape closes it with the keyboard back on the button, and Tab goes on to
        // the address field. The page never sees one of these keys.
        TourStep {
            key: key(true, Key::Tab),
            expect: Focus::Site,
            shot: None,
        },
        TourStep {
            key: key(false, Key::Enter),
            expect: Focus::Heading,
            shot: Some("panel"),
        },
        TourStep {
            key: key(false, Key::Tab),
            expect: Focus::Heading,
            shot: None,
        },
        TourStep {
            key: key(false, Key::Escape),
            expect: Focus::Site,
            shot: None,
        },
        TourStep {
            key: key(false, Key::Tab),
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
        Focus::Star => "the star in the address field".to_owned(),
        Focus::Site => "the site button".to_owned(),
        Focus::Heading => "the heading of the site panel".to_owned(),
        Focus::Panel(_) => "a control of the site panel".to_owned(),
        Focus::Page => "the page".to_owned(),
        Focus::Stop(_) => "a stop of the window's own page".to_owned(),
        Focus::Line(_) => "a button of the line under the toolbar".to_owned(),
        Focus::Blocked => "the label beside the site button".to_owned(),
        Focus::Question(_) => "the question of a site".to_owned(),
        Focus::Notification => "the button of a notification".to_owned(),
        Focus::Find => "the field of the find bar".to_owned(),
        Focus::Downloads => "the downloads button".to_owned(),
        Focus::Download(_) => "a button of the downloads panel".to_owned(),
    }
}

#[derive(Debug)]
enum Stage {
    /// The welcome page is open. Waiting for it to be drawn, then Tab, until Continue (the last
    /// stop) has the keyboard.
    Welcome,
    /// Tab was pressed this many times, and the keyboard is to be on the stop of that number. The
    /// last stop is "Continue", and Space presses it.
    Tabbing {
        pressed: usize,
    },
    /// Continue was pressed. Waiting for the new tab page, then a few redraws of it.
    Continued {
        since: Option<u64>,
    },
    /// The address of the report page was typed on the new tab page. Waiting for the page, with
    /// the keyboard on its first stop (rule NK2).
    ReportOpen,
    /// The report page is open and is being worked on, as a person works on it: this step is
    /// next (see [`REPORT_STEPS`]).
    Report {
        step: usize,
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
    /// What an assistive tool does to the address field ([`edits`]): this step is next
    /// (`asked` is empty) or was asked when the window had been drawn so many times.
    Edit {
        index: usize,
        asked: Option<u64>,
    },
    /// The page's tree is looked at before any assistive tool has asked: the engine must have
    /// built none (issue #119).
    NoTreeYet,
    /// An assistive tool asked for the tree when the window had been drawn so many times.
    /// Waiting for the page's headings and links to be in it.
    TreeAsked {
        since: u64,
    },
    /// An assistive tool asked for the keyboard to be put on the link. Waiting for the window
    /// to say that the page has it and for the reader's focus to be the link.
    LinkFocused {
        since: u64,
    },
    /// An assistive tool pressed the link. Waiting for the address to change to where the link
    /// leads.
    LinkPressed {
        since: u64,
    },
    /// Everything was checked. Waiting a few redraws of the window, so that it shows the page.
    Settle {
        redraws: u64,
    },
    /// The screenshot was asked for.
    Shot,
    Done,
    /// A picture of the window was asked for in the middle of the page test of downloads, and
    /// the next step waits for it.
    DownloadsShot {
        step: usize,
    },
    /// The page test of downloads (`check_downloads.rs`), with the same two states as `Tabs`.
    Downloads {
        step: usize,
        asked: bool,
    },
    /// The page test of the tabs (`check_tabs.rs`): this step is next (`asked` is false) or was
    /// asked and the window has not yet shown what it should.
    Tabs {
        step: usize,
        asked: bool,
    },
    /// The page test of the place in Settings (`check_place.rs`): this step is next, or was asked
    /// when the window had been drawn `asked_at` times and has not yet shown what it should.
    Place {
        step: usize,
        asked_at: Option<u64>,
    },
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
    /// What the address field holds and where its caret is, as the window last saw it.
    field: Option<(String, Option<Caret>)>,
    /// What the window reported last (see [`Script::observe`]).
    requested: Vec<String>,
    shown: Option<StartPage>,
    /// Whether the engine may be asked for nothing but the blank page (see
    /// [`Script::start_pages`]).
    blank_only: bool,
    /// How many tree updates of the page the engine had sent when it was last looked at.
    tree_updates: u64,
    /// Whether an assistive tool had already asked for the page's tree.
    tree_asked: bool,
    /// What a reader of the window's tree finds of the page, once it is joined on.
    tree: Option<PageFacts>,
    /// The report page, if the window shows it (`report_page.rs`), as it was last seen.
    report_page: Option<Screen>,
    /// The addresses of the three pages of the page test of the tabs, and whether this is the run
    /// after the first (`check_tabs.rs`).
    tab_pages: Option<[String; 3]>,
    tabs_again: bool,
    /// The page test of downloads (`check_downloads.rs`): where its server is and the folder the
    /// files go to, and what the window said of downloads when it last looked.
    download_plan: Option<(check_downloads::Server, PathBuf)>,
    downloads: DownloadFacts,
    /// What the window says of the place in Settings, while the page test of it runs
    /// (`check_place.rs`).
    place: Option<PlaceFacts>,
    /// What the window says of its tabs, which is shown, and the addresses written for the next
    /// start, as it last saw them.
    tabs: Vec<TabFact>,
    active_tab: usize,
    remembered: Vec<String>,
    /// Whether the picture waits until a notification is shown (`--after-notification`), and
    /// whether the window showed one when it was last looked at.
    wait_for_notification: bool,
    notification_shown: bool,
}

impl Script {
    /// The whole check, on the two test pages.
    pub fn check(page_one: String, page_two: String, screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::FirstLoad,
            pages: Some([page_one, page_two]),
            screenshot,
            report: Vec::new(),
            field: None,
            requested: Vec::new(),
            shown: None,
            blank_only: false,
            tree_updates: 0,
            tree_asked: false,
            tree: None,
            report_page: None,
            tab_pages: None,
            tabs_again: false,
            download_plan: None,
            downloads: DownloadFacts::default(),
            place: None,
            tabs: Vec::new(),
            active_tab: 0,
            remembered: Vec::new(),
            wait_for_notification: false,
            notification_shown: false,
        }
    }

    /// Only a screenshot of whatever page the window was started with, once it has loaded.
    pub fn screenshot_only(path: PathBuf) -> Self {
        Script {
            stage: Stage::FirstLoad,
            pages: None,
            screenshot: Some(path),
            report: Vec::new(),
            field: None,
            requested: Vec::new(),
            shown: None,
            blank_only: false,
            tree_updates: 0,
            tree_asked: false,
            tree: None,
            report_page: None,
            tab_pages: None,
            tabs_again: false,
            download_plan: None,
            downloads: DownloadFacts::default(),
            place: None,
            tabs: Vec::new(),
            active_tab: 0,
            remembered: Vec::new(),
            wait_for_notification: false,
            notification_shown: false,
        }
    }

    /// The check of issue #78 that opening the window's own pages causes no network request. The
    /// welcome page is open; the script presses Tab and Space, as a person would, to reach
    /// and press "Continue", which leads to the new tab page. At every step the engine must have
    /// been asked for `about:blank` and nothing else, and must report nothing else.
    pub fn start_pages(screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::Welcome,
            pages: None,
            screenshot,
            report: Vec::new(),
            field: None,
            requested: Vec::new(),
            shown: None,
            blank_only: true,
            tree_updates: 0,
            tree_asked: false,
            tree: None,
            report_page: None,
            tab_pages: None,
            tabs_again: false,
            download_plan: None,
            downloads: DownloadFacts::default(),
            place: None,
            tabs: Vec::new(),
            active_tab: 0,
            remembered: Vec::new(),
            wait_for_notification: false,
            notification_shown: false,
        }
    }

    /// The page test of the tabs (`check_tabs.rs`), on the three pages at these addresses. `again`
    /// is the run after the first one, at the start with the tabs of last time.
    pub fn tabs(pages: [String; 3], again: bool, screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::Tabs {
                step: 0,
                asked: false,
            },
            tab_pages: Some(pages),
            tabs_again: again,
            ..Script::screenshot_only_with(screenshot)
        }
    }

    /// A script with nothing in it yet, for the others to start from.
    fn screenshot_only_with(screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::FirstLoad,
            pages: None,
            screenshot,
            report: Vec::new(),
            field: None,
            requested: Vec::new(),
            shown: None,
            blank_only: false,
            tree_updates: 0,
            tree_asked: false,
            tree: None,
            report_page: None,
            tab_pages: None,
            tabs_again: false,
            download_plan: None,
            downloads: DownloadFacts::default(),
            place: None,
            tabs: Vec::new(),
            active_tab: 0,
            remembered: Vec::new(),
            wait_for_notification: false,
            notification_shown: false,
        }
    }

    /// The page test of downloads (`check_downloads.rs`): the window is on the page of the server,
    /// and the files go to `folder`.
    pub fn downloads(
        server: check_downloads::Server,
        folder: PathBuf,
        screenshot: Option<PathBuf>,
    ) -> Self {
        Script {
            stage: Stage::Downloads {
                step: 0,
                asked: false,
            },
            download_plan: Some((server, folder)),
            ..Script::screenshot_only_with(screenshot)
        }
    }

    /// Tells the script what the window says of downloads. Call it before [`Script::poll`].
    pub fn see_downloads(&mut self, facts: DownloadFacts) {
        self.downloads = facts;
    }

    /// What the window said of downloads when the page test last looked, for the message of a
    /// step that never came true.
    pub fn downloads_seen(&self) -> Option<String> {
        self.download_plan
            .as_ref()
            .map(|_| check_downloads::found(&self.downloads))
    }

    /// One step of the page test of downloads: it is asked, and then waits until the window shows
    /// what it should ([`check_downloads::holds`]). After the last, the window settles for its
    /// screenshot, as the other checks do.
    fn downloads_step(&mut self, step: usize, asked: bool, redraws: u64) -> Option<Action> {
        let (server, folder) = self.download_plan.clone()?;
        let plan = check_downloads::plan(&server);
        let Some(current) = plan.get(step) else {
            return self.settle(redraws);
        };
        if !asked {
            self.stage = Stage::Downloads { step, asked: true };
            if let Some(action) = current.ask.clone() {
                return Some(action);
            }
        }
        if !check_downloads::holds(current, &self.downloads, &folder) {
            return None;
        }
        self.report.push(current.said.to_owned());
        // A picture of the window at this step, beside the final one, if one was asked for.
        if let Some(path) = current.shot.and_then(|word| self.tour_shot(word)) {
            self.stage = Stage::DownloadsShot { step };
            return Some(Action::Screenshot(path));
        }
        self.stage = Stage::Downloads {
            step: step + 1,
            asked: false,
        };
        None
    }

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
    fn place_step(&mut self, step: usize, asked_at: Option<u64>, redraws: u64) -> Option<Action> {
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

    /// Tells the script what the window says of its tabs, which is shown, and the addresses that
    /// were written for the next start. Call it before [`Script::poll`].
    pub fn see_tabs(&mut self, tabs: Vec<TabFact>, active: usize, remembered: Vec<String>) {
        self.tabs = tabs;
        self.active_tab = active;
        self.remembered = remembered;
    }

    /// Tells the script what the window knows. Call it before every [`Script::poll`].
    pub fn observe(&mut self, observed: Observed<'_>) {
        self.requested = observed.requested.to_vec();
        self.shown = observed.shown;
        self.tree_updates = observed.tree_updates;
        self.tree_asked = observed.tree_asked;
        self.tree = observed.tree.cloned();
    }

    /// Tells the script what the address field holds and where its caret is. Call it before
    /// [`Script::poll`]. The caret is `None` until the window has looked at its field.
    pub fn see_field(&mut self, address: &str, caret: Option<Caret>) {
        self.field = Some((address.to_owned(), caret));
    }

    /// Tells the script what the report page shows, if the window shows it. Call it before
    /// [`Script::poll`].
    pub fn see_report(&mut self, report: Option<Screen>) {
        self.report_page = report;
    }

    /// The picture is taken only once a notification is shown (`--after-notification`, issue
    /// #333): the page makes one a moment after it loads, and the picture is to show the card.
    #[must_use]
    pub fn after_notification(mut self) -> Self {
        self.wait_for_notification = true;
        self
    }

    /// Tells the script whether the window shows a notification now. Call it before
    /// [`Script::poll`].
    pub fn see_notification(&mut self, shown: bool) {
        self.notification_shown = self.notification_shown || shown;
    }

    /// What the steps have shown so far, one line per step, for the program to print.
    pub fn report(&self) -> &[String] {
        &self.report
    }

    /// What the window said of its tabs when the page test of the tabs last looked, for the
    /// message of a step that never came true.
    pub fn tabs_seen(&self) -> Option<String> {
        self.tab_pages
            .as_ref()
            .map(|_| check_tabs::found(&self.tabs, self.active_tab, &self.remembered))
    }

    /// The name of the step that is waiting, for a message when it never finishes.
    pub fn waiting_for(&self) -> &'static str {
        match self.stage {
            Stage::FirstLoad if self.wait_for_notification && !self.notification_shown => {
                "a notification to be shown"
            },
            Stage::FirstLoad => "the first page to load",
            Stage::Typed { .. } => "the typed address to load",
            Stage::Back { .. } => "going back",
            Stage::Forward { .. } => "going forward",
            Stage::Reload { .. } => "the reload",
            Stage::Welcome => "the welcome page to be drawn",
            Stage::Tabbing { .. } => "the keyboard to reach Continue",
            Stage::Continued { .. } => "Continue to lead to the new tab page",
            Stage::ReportOpen => "the report page to open",
            Stage::Report { .. } => "the report page to answer what was done on it",
            Stage::Again { .. } => "the first page to load again",
            Stage::BackAgain { .. } => "going back from the third page",
            Stage::Tour { .. } | Stage::TourShot { .. } => {
                "the keyboard to move through the controls"
            },
            Stage::Edit { .. } => "the address field to show what an assistive tool asked of it",
            Stage::NoTreeYet | Stage::TreeAsked { .. } => {
                "the page's headings and links to be in the window's tree"
            },
            Stage::LinkFocused { .. } => "the keyboard to be on the page's link",
            Stage::LinkPressed { .. } => "the page's link to lead to the other page",
            Stage::Settle { .. } => "the window to show the page",
            Stage::Shot => "the screenshot",
            Stage::Tabs { .. } => "the tabs to show what the last step did to them",
            Stage::Downloads { .. } | Stage::DownloadsShot { .. } => {
                "downloads to show what the last step did to them"
            },
            Stage::Place { .. } => "the place in Settings to show what the last step did to it",
            Stage::Done => "nothing",
        }
    }

    /// The screenshot was saved (or could not be). Says what to do next, if the script has
    /// something to say: the end, or, at a stop of the tour, nothing, and the next poll goes on.
    pub fn screenshot_taken(&mut self, result: Result<String, String>) -> Option<Action> {
        // A picture in the middle of the page test of downloads: it goes on with the next step.
        if let Stage::DownloadsShot { step } = self.stage {
            return match result {
                Ok(note) => {
                    self.report.push(note);
                    self.stage = Stage::Downloads {
                        step: step + 1,
                        asked: false,
                    };
                    None
                },
                Err(error) => {
                    self.stage = Stage::Done;
                    Some(Action::Finish(Err(error)))
                },
            };
        }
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
                // The engine's own page for a load that failed is replaced by the window's once
                // the window has read it, a moment after the load completes (`notice.rs`): the
                // picture of such a page waits for that.
                let unread = page.failure.is_none() &&
                    matches!(
                        page.title.as_deref(),
                        Some("Error loading page" | "Certificate error")
                    );
                let ready = page.loaded && page.loads > 0 && url.is_some() && !unread;
                let on_page_one = self.pages.is_none() || at(0);
                if !(ready && on_page_one) {
                    return None;
                }
                // The picture of a notification waits until the window shows one.
                if self.wait_for_notification && !self.notification_shown {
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
            Stage::Welcome => {
                let drawn = frames > 0 && page.loaded && page.loads > 0;
                if !(drawn && self.shown == Some(StartPage::Welcome) && redraws >= SETTLE_REDRAWS) {
                    return None;
                }
                self.report.push(
                    "the welcome page opened; the engine was asked for about:blank only"
                        .to_string(),
                );
                self.stage = Stage::Tabbing { pressed: 1 };
                Some(Action::Key(press(Key::Tab)))
            },
            Stage::Tabbing { pressed } => {
                // The page is the one with the keyboard when it opens; each Tab goes on to the
                // next stop, and the last of them is "Continue".
                let last = start_page::stops(StartPage::Welcome, 0).len();
                if focus != Focus::Stop(pressed - 1) {
                    return None;
                }
                if pressed < last {
                    self.stage = Stage::Tabbing {
                        pressed: pressed + 1,
                    };
                    return Some(Action::Key(press(Key::Tab)));
                }
                self.stage = Stage::Continued { since: None };
                Some(Action::Key(press(Key::Space)))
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
                    "Continue (Tab, Tab, Tab, Space) opened the new tab page; the engine was \
                     still asked for about:blank only"
                        .to_string(),
                );
                // The check goes on to the report page (issue #291, rule NT2): its address is
                // typed on the new tab page, it is worked on as a person works on it, and left.
                // The engine must be asked for nothing, and report nothing, through all of it.
                self.stage = Stage::ReportOpen;
                Some(Action::TypeAddress(REPORT_ADDRESS.to_string()))
            },
            Stage::ReportOpen => {
                self.report_page.as_ref()?;
                if focus != Focus::Stop(0) {
                    return Some(self.fail(
                        "the report page opened, but the keyboard is not on its first stop \
                         (rule NK2)",
                    ));
                }
                self.report.push(
                    "the report page opened with the keyboard on \"What goes wrong?\"; the \
                     engine was still asked for about:blank only"
                        .to_string(),
                );
                self.stage = Stage::Report { step: 0 };
                Some(Action::Key(press(Key::Down)))
            },
            Stage::Report { step } => self.report_step(step, focus, redraws),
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
                    // The tour is over. The address field has the keyboard now, and an
                    // assistive tool is to work on its text.
                    self.stage = Stage::Edit {
                        index: 0,
                        asked: None,
                    };
                    return None;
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
            Stage::TourShot { .. } | Stage::DownloadsShot { .. } => None,
            Stage::Edit { index, asked } => {
                let restored = page.url.clone().unwrap_or_default();
                let steps = edits(&restored);
                let Some(step) = steps.get(index) else {
                    // The edits are over. The page's tree is looked at next, before any
                    // assistive tool has asked for it.
                    self.stage = Stage::NoTreeYet;
                    return None;
                };
                let Some(since) = asked else {
                    self.stage = Stage::Edit {
                        index,
                        asked: Some(redraws),
                    };
                    return Some(step.ask.clone());
                };
                let (address, caret) = self.field.clone().unwrap_or_default();
                let there = address == step.address &&
                    step.caret.is_none_or(|wanted| caret == Some(wanted)) &&
                    (focus == step.focus);
                if !there {
                    if redraws >= since + EDIT_PATIENCE {
                        return Some(self.fail(&format!(
                            "what an assistive tool asked of the address field did not show \
                             ({} redraws later): expected {} characters with the caret at {:?} \
                             and the keyboard on {}, found {} characters with the caret at \
                             {:?} and the keyboard on {}",
                            EDIT_PATIENCE,
                            field::length(&step.address),
                            step.caret,
                            describe(step.focus),
                            field::length(&address),
                            caret,
                            describe(focus)
                        )));
                    }
                    return None;
                }
                self.report.push(step.said.clone());
                self.stage = Stage::Edit {
                    index: index + 1,
                    asked: None,
                };
                None
            },
            Stage::NoTreeYet => {
                // Issue #119: with no assistive tool, the page's tree is not built.
                if self.tree_asked {
                    return Some(self.fail(
                        "an assistive tool asked for the window's tree before the check did, so \
                         the check cannot show that the page's tree is not built without one",
                    ));
                }
                if self.tree_updates != 0 {
                    return Some(self.fail(&format!(
                        "no assistive tool asked, and the engine built {} tree updates of the \
                         page",
                        self.tree_updates
                    )));
                }
                self.report.push(
                    "no assistive tool had asked, and the engine had built no tree of the page \
                     (0 updates)"
                        .to_owned(),
                );
                self.stage = Stage::TreeAsked { since: redraws };
                Some(Action::AssistiveToolAsks)
            },
            Stage::TreeAsked { since } => {
                let Some(tree) = self.tree.clone() else {
                    return self.wait_for_tree(since, redraws, "no tree of the page");
                };
                let found = tree.headings.iter().any(|heading| heading == JOIN_HEADING) &&
                    tree.links.iter().any(|link| link.name == JOIN_LINK);
                if !found {
                    return self.wait_for_tree(
                        since,
                        redraws,
                        &format!(
                            "headings {:?} and links {:?}",
                            tree.headings,
                            tree.links.iter().map(|link| &link.name).collect::<Vec<_>>()
                        ),
                    );
                }
                if !tree.breaches.is_empty() {
                    return Some(self.fail(&format!(
                        "what must not reach an assistive tool is in the tree: {}",
                        tree.breaches.join("; ")
                    )));
                }
                self.report.push(format!(
                    "an assistive tool asked, and the engine built the page's tree: the window's \
                     tree holds its {} headings ({}) and its {} links ({}), {} nodes in all, and \
                     none of {} is in any node",
                    tree.headings.len(),
                    tree.headings.join(", "),
                    tree.links.len(),
                    tree.links
                        .iter()
                        .map(|link| link.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    tree.kept,
                    FORBIDDEN.join(", ")
                ));
                self.stage = Stage::LinkFocused { since: redraws };
                Some(Action::AccessFocusLink(JOIN_LINK.to_owned()))
            },
            Stage::LinkFocused { since } => {
                let on_the_link = focus == Focus::Page &&
                    self.tree.as_ref().is_some_and(|tree| {
                        tree.focused_link
                            .as_ref()
                            .is_some_and(|link| link.name == JOIN_LINK)
                    });
                if !on_the_link {
                    return self.wait_for_tree(
                        since,
                        redraws,
                        &format!(
                            "the keyboard on {} (the reader says: {:?})",
                            describe(focus),
                            self.tree.as_ref().and_then(|tree| tree.focused.clone())
                        ),
                    );
                }
                self.report.push(format!(
                    "an assistive tool asked for the keyboard on the link {JOIN_LINK:?} of the \
                     page: the window says the page has it, and the reader's focus is that link"
                ));
                self.stage = Stage::LinkPressed { since: redraws };
                Some(Action::AccessPressLink(JOIN_LINK.to_owned()))
            },
            Stage::LinkPressed { since } => {
                let there = self
                    .pages
                    .as_ref()
                    .is_some_and(|pages| url == Some(pages[0].as_str()) && page.loaded);
                if !there {
                    return self.wait_for_tree(
                        since,
                        redraws,
                        &format!("the address {:?} instead of the other page's", url),
                    );
                }
                if let Some(tree) = &self.tree &&
                    !tree.breaches.is_empty()
                {
                    return Some(self.fail(&format!(
                        "what must not reach an assistive tool is in the tree: {}",
                        tree.breaches.join("; ")
                    )));
                }
                self.report.push(format!(
                    "an assistive tool pressed the link {JOIN_LINK:?}: the press reached the \
                     page, and the address changed to {}",
                    url.unwrap_or_default()
                ));
                // The screenshot is to show the address field with the keyboard in it, and a
                // panel of the window over the page.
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
            Stage::Tabs { step, asked } => self.tabs_step(step, asked, redraws),
            Stage::Downloads { step, asked } => self.downloads_step(step, asked, redraws),
            Stage::Place { step, asked_at } => self.place_step(step, asked_at, redraws),
        }
    }

    /// One step of the page test of the tabs: it is asked, and then waits until the window shows
    /// what it should ([`check_tabs::holds`]). After the last, the window settles for its
    /// screenshot, as the other checks do.
    fn tabs_step(&mut self, step: usize, asked: bool, redraws: u64) -> Option<Action> {
        let pages = self.tab_pages.clone()?;
        let plan = check_tabs::plan(&pages, self.tabs_again);
        let Some(current) = plan.get(step) else {
            return self.settle(redraws);
        };
        if !asked {
            self.stage = Stage::Tabs { step, asked: true };
            if let Some(action) = current.ask.clone() {
                return Some(action);
            }
        }
        if !check_tabs::holds(
            current,
            &pages,
            &self.tabs,
            self.active_tab,
            &self.remembered,
        ) {
            return None;
        }
        self.report.push(current.said.to_owned());
        self.stage = Stage::Tabs {
            step: step + 1,
            asked: false,
        };
        None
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

    /// One step of the work on the report page. Each waits until the window shows what the step
    /// before it should have caused, and fails if the page is not there. The steps are the ones of
    /// a person who chooses with an arrow key, writes a description, goes by Tab to the report's
    /// text and to "Copy the report", presses it with Space, and leaves with Back. None of them
    /// may cause a request: [`Script::network`] looks at that at every poll.
    fn report_step(&mut self, step: usize, focus: Focus, redraws: u64) -> Option<Action> {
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

    fn fail(&mut self, message: &str) -> Action {
        self.stage = Stage::Done;
        Action::Finish(Err(message.to_string()))
    }

    /// Waits for the page's tree to show what the check looks for, for [`JOIN_PATIENCE`]
    /// redraws after `since`, and then fails and says what was found instead.
    fn wait_for_tree(&mut self, since: u64, redraws: u64, found: &str) -> Option<Action> {
        if redraws < since + JOIN_PATIENCE {
            return None;
        }
        Some(self.fail(&format!(
            "the page's tree did not show what an assistive tool asked of it ({JOIN_PATIENCE} \
             redraws later): found {found}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{NodeId, TreeId};

    use super::*;
    use crate::broken::report::Facts;
    use crate::page_tree::Link;
    use crate::report_page::ReportPage;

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
            failure: None,
            reading_failure: false,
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

        // The tour is over: an assistive tool works on the address field, and then the keyboard
        // goes to the field and the panel is shown.
        let focus = through_the_edits(&mut script, &both, redraws, focus);
        assert_eq!(focus, Focus::Address);

        // The page's tree is joined on, and an assistive tool uses it. The window ends with the
        // keyboard in the address field and the panel shown.
        let focus = through_the_join(&mut script, redraws);
        assert_eq!(focus, Focus::Page);
        let ended_on = page(ONE, "Page one 0.8", true, 8, 24);
        assert_eq!(
            script.poll(&ended_on, 1, redraws, Focus::Address),
            Some(Action::FocusAddress)
        );
        let focus = Focus::Address;
        let both = ended_on;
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
        // Seven steps of the pages loading and going back and forth, seventeen moves of the keyboard
        // (ten of them with a picture), seven edits of the address field, four of the page's
        // tree, and the last picture.
        assert_eq!(script.report().len(), 7 + 17 + 10 + 7 + 4 + 1);
    }

    /// What the reader of the window's tree finds on the second test page.
    fn found_on_page_two(focused_link: bool) -> PageFacts {
        let link = Link {
            name: JOIN_LINK.to_owned(),
            tree: TreeId::ROOT,
            node: NodeId(3),
        };
        PageFacts {
            headings: vec![
                JOIN_HEADING.to_owned(),
                "What stays out of reach".to_owned(),
            ],
            links: vec![link.clone()],
            kept: 12,
            focused: focused_link.then(|| format!("Link {JOIN_LINK:?}")),
            focused_link: focused_link.then_some(link),
            breaches: Vec::new(),
        }
    }

    fn observe_tree(script: &mut Script, updates: u64, asked: bool, tree: Option<&PageFacts>) {
        script.observe(Observed {
            requested: &[],
            shown: None,
            tree_updates: updates,
            tree_asked: asked,
            tree,
        });
    }

    /// Plays what the check does with the page's tree, from the end of the edits: the engine has
    /// built nothing, an assistive tool asks, the reader finds the heading and the link, the
    /// keyboard is put on the link, and the link is pressed. Returns where the window says the
    /// keyboard is at the end of it.
    fn through_the_join(script: &mut Script, redraws: u64) -> Focus {
        let on_two = page(TWO, "Page two 0.7", true, 7, 20);
        // The first poll after the edits only notices that they are over.
        assert_eq!(script.poll(&on_two, 1, redraws, Focus::Address), None);
        observe_tree(script, 0, false, None);
        assert_eq!(
            script.poll(&on_two, 1, redraws, Focus::Address),
            Some(Action::AssistiveToolAsks)
        );
        // The engine has not sent the tree yet: the script waits.
        assert_eq!(script.poll(&on_two, 1, redraws + 1, Focus::Address), None);
        let found = found_on_page_two(false);
        observe_tree(script, 3, true, Some(&found));
        assert_eq!(
            script.poll(&on_two, 1, redraws + 2, Focus::Address),
            Some(Action::AccessFocusLink(JOIN_LINK.to_owned()))
        );
        // The window has not moved the keyboard yet; then it has, and the reader agrees.
        assert_eq!(script.poll(&on_two, 1, redraws + 3, Focus::Address), None);
        let on_link = found_on_page_two(true);
        observe_tree(script, 4, true, Some(&on_link));
        assert_eq!(
            script.poll(&on_two, 1, redraws + 4, Focus::Page),
            Some(Action::AccessPressLink(JOIN_LINK.to_owned()))
        );
        // The page has not moved on yet.
        assert_eq!(script.poll(&on_two, 1, redraws + 5, Focus::Page), None);
        Focus::Page
    }

    /// Plays what an assistive tool does to the address field, as the check asks for it: each
    /// edit is asked for once, waited for while the field still shows the old text, and reported
    /// when the field shows the new one. The keyboard starts on the address field; it ends where
    /// the last edit leaves it, which is returned.
    fn through_the_edits(
        script: &mut Script,
        page: &PageState,
        redraws: u64,
        mut focus: Focus,
    ) -> Focus {
        let restored = page.url.clone().unwrap_or_default();
        let mut before = ("an older text".to_owned(), None);
        for (index, edit) in edits(&restored).into_iter().enumerate() {
            // The first poll after the tour only notices that the tour is over.
            let mut asked = script.poll(page, 1, redraws, focus);
            if asked.is_none() {
                asked = script.poll(page, 1, redraws, focus);
            }
            assert_eq!(asked, Some(edit.ask.clone()), "edit {index}");
            // The field has not changed yet: the script waits.
            script.see_field(&before.0, before.1);
            assert_eq!(
                script.poll(page, 1, redraws + 1, focus),
                None,
                "edit {index}"
            );
            let caret = edit.caret.or(Some(Caret::at(5)));
            focus = edit.focus;
            script.see_field(&edit.address, caret);
            assert_eq!(
                script.poll(page, 1, redraws + 2, focus),
                None,
                "edit {index}"
            );
            before = (edit.address, caret);
        }
        focus
    }

    #[test]
    fn the_edits_of_an_assistive_tool_cover_a_text_a_selection_both_ways_a_caret_and_an_accent() {
        let steps = edits("file:///page");
        assert_eq!(steps.len(), 7);
        // The keyboard is sent to the page first, so that an assistive tool has to bring it back.
        assert_eq!(steps[0].focus, Focus::Page);
        // A text put in from outside leaves the keyboard where it was, and the caret goes to
        // its end.
        assert_eq!(
            steps[1].ask,
            Action::AccessSetValue(SET_FROM_OUTSIDE.to_owned())
        );
        assert_eq!(steps[1].focus, Focus::Page);
        assert_eq!(steps[1].caret, Some(Caret::at(36)));
        // The selection is asked for both ways round, and then as a caret only.
        let asked: Vec<Caret> = steps
            .iter()
            .filter_map(|step| match step.ask {
                Action::AccessSelect(caret) => Some(caret),
                _ => None,
            })
            .collect();
        assert_eq!(
            asked,
            [
                Caret {
                    anchor: 8,
                    focus: 15
                },
                Caret {
                    anchor: 15,
                    focus: 8
                },
                Caret::at(20)
            ]
        );
        for step in &steps[2..5] {
            assert_eq!(
                step.caret,
                Some(match step.ask {
                    Action::AccessSelect(caret) => caret,
                    _ => unreachable!(),
                })
            );
            // Asking for a caret brings the keyboard to the field, from where it was.
            assert_eq!(step.focus, Focus::Address);
        }
        // A letter with its accent is one character: the caret at the end is after 11, and the
        // text has 12 code points.
        assert_eq!(steps[5].caret, Some(Caret::at(11)));
        assert_eq!(WITH_AN_ACCENT.chars().count(), 12);
        // Escape puts the page's own address back.
        assert_eq!(steps[6].address, "file:///page");
        // No step starts from a field that already shows what it wants, or the wait would end
        // before the window had done anything.
        for pair in steps.windows(2) {
            assert!(
                pair[0].address != pair[1].address ||
                    pair[0].caret != pair[1].caret ||
                    pair[0].focus != pair[1].focus,
                "{:?} and {:?} would look the same",
                pair[0].ask,
                pair[1].ask
            );
        }
    }

    #[test]
    fn a_page_tree_that_was_built_for_nobody_fails_the_check() {
        let mut script = script();
        script.stage = Stage::NoTreeYet;
        observe_tree(&mut script, 5, false, None);
        let two = page(TWO, "Page two", true, 7, 20);
        match script.poll(&two, 1, 10, Focus::Address) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains("built 5 tree updates"), "{message}")
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn a_tool_that_asked_before_the_check_leaves_nothing_to_show() {
        let mut script = script();
        script.stage = Stage::NoTreeYet;
        observe_tree(&mut script, 0, true, None);
        let two = page(TWO, "Page two", true, 7, 20);
        assert!(matches!(
            script.poll(&two, 1, 10, Focus::Address),
            Some(Action::Finish(Err(_)))
        ));
    }

    #[test]
    fn a_forbidden_word_in_the_page_tree_fails_whatever_else_is_found() {
        let mut script = script();
        script.stage = Stage::TreeAsked { since: 0 };
        let mut found = found_on_page_two(false);
        found.breaches = vec!["\"secret\" is in the node Password".to_owned()];
        observe_tree(&mut script, 3, true, Some(&found));
        let two = page(TWO, "Page two", true, 7, 20);
        match script.poll(&two, 1, 1, Focus::Page) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains("secret"), "{message}")
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn a_page_tree_without_the_heading_and_the_link_fails_after_a_wait() {
        let mut script = script();
        script.stage = Stage::TreeAsked { since: 0 };
        let mut found = found_on_page_two(false);
        found.links.clear();
        observe_tree(&mut script, 3, true, Some(&found));
        let two = page(TWO, "Page two", true, 7, 20);
        assert_eq!(script.poll(&two, 1, JOIN_PATIENCE - 1, Focus::Page), None);
        match script.poll(&two, 1, JOIN_PATIENCE, Focus::Page) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains(JOIN_HEADING), "{message}")
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn a_keyboard_that_does_not_reach_the_link_or_a_press_that_leads_nowhere_fails() {
        let two = page(TWO, "Page two", true, 7, 20);
        // The window says the page has the keyboard, but the reader's focus is not the link.
        let mut script = script();
        script.stage = Stage::LinkFocused { since: 0 };
        let found = found_on_page_two(false);
        observe_tree(&mut script, 3, true, Some(&found));
        assert_eq!(script.poll(&two, 1, JOIN_PATIENCE - 1, Focus::Page), None);
        assert!(matches!(
            script.poll(&two, 1, JOIN_PATIENCE, Focus::Page),
            Some(Action::Finish(Err(_)))
        ));
        // The link is pressed, and the page stays where it was.
        let mut script = script_for_the_press();
        assert_eq!(script.poll(&two, 1, JOIN_PATIENCE - 1, Focus::Page), None);
        assert!(matches!(
            script.poll(&two, 1, JOIN_PATIENCE, Focus::Page),
            Some(Action::Finish(Err(_)))
        ));
    }

    fn script_for_the_press() -> Script {
        let mut script = script();
        script.stage = Stage::LinkPressed { since: 0 };
        script
    }

    #[test]
    fn an_edit_that_never_shows_in_the_field_fails_and_says_what_was_found() {
        let mut script = script();
        let mut redraws = to_the_tour(&mut script);
        let both = page(TWO, "Page two 0.7", true, 7, 20);
        let mut focus = Focus::Page;
        for step in tour() {
            assert_eq!(
                script.poll(&both, 1, redraws, focus),
                Some(Action::Key(step.key))
            );
            focus = step.expect;
            if step.shot.is_some() {
                script.poll(&both, 1, redraws + 9, focus);
                redraws += 10;
                script.poll(&both, 1, redraws, focus);
                script.screenshot_taken(Ok("saved".to_string()));
            } else {
                script.poll(&both, 1, redraws, focus);
            }
        }
        let first = edits(TWO).remove(0);
        let mut asked = script.poll(&both, 1, redraws, focus);
        if asked.is_none() {
            asked = script.poll(&both, 1, redraws, focus);
        }
        assert_eq!(asked, Some(first.ask));
        // The field still holds the old text, with the caret at its start, and keeps doing so.
        script.see_field("old text", Some(Caret::at(0)));
        assert_eq!(script.poll(&both, 1, redraws + 299, focus), None);
        match script.poll(&both, 1, redraws + 300, focus) {
            Some(Action::Finish(Err(message))) => {
                assert!(message.contains("address field"), "{message}");
                let expected = format!("expected {} characters", field::length(TWO));
                assert!(message.contains(&expected), "{message}");
                assert!(message.contains("found 8 characters"), "{message}");
                assert!(message.contains("the keyboard on the page"), "{message}");
            },
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn the_caret_in_the_wrong_place_is_not_taken_for_the_right_one() {
        let mut script = script();
        // The third edit: characters 8 to 15 are to be selected.
        script.stage = Stage::Edit {
            index: 2,
            asked: None,
        };
        let both = page(TWO, "Page two 0.7", true, 7, 20);
        assert_eq!(
            script.poll(&both, 1, 0, Focus::Address),
            Some(Action::AccessSelect(Caret {
                anchor: 8,
                focus: 15
            }))
        );
        // Selected the other way round, which is another selection.
        script.see_field(
            SET_FROM_OUTSIDE,
            Some(Caret {
                anchor: 15,
                focus: 8,
            }),
        );
        assert_eq!(script.poll(&both, 1, 1, Focus::Address), None);
        assert_eq!(script.report().len(), 0);
        // The right selection, but the keyboard is somewhere else.
        script.see_field(
            SET_FROM_OUTSIDE,
            Some(Caret {
                anchor: 8,
                focus: 15,
            }),
        );
        assert_eq!(script.poll(&both, 1, 2, Focus::Page), None);
        assert_eq!(script.report().len(), 0);
        assert_eq!(script.poll(&both, 1, 3, Focus::Address), None);
        assert_eq!(script.report().len(), 1);
    }

    #[test]
    fn the_tour_visits_every_control_and_the_pictures_are_named_for_them() {
        let steps = tour();
        let words: Vec<&str> = steps.iter().filter_map(|step| step.shot).collect();
        assert_eq!(
            words,
            [
                "tab", "new-tab", "back", "forward", "reload", "site", "address", "star", "page",
                "panel"
            ]
        );
        // Every control that Tab stops at is in it once, before the keyboard comes round.
        let stops: Vec<Focus> = steps
            .iter()
            .filter(|step| step.shot.is_some() && step.expect != Focus::Heading)
            .map(|step| step.expect)
            .collect();
        let state = crate::access::State {
            tabs: vec!["Page".to_owned()],
            can_go_back: true,
            can_go_forward: true,
            can_reload: true,
            star: crate::access::Star {
                available: true,
                kept: false,
            },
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
        // The tour is over; the first thing an assistive tool does to the address field is next.
        let mut next = script.poll(&both, 1, redraws, focus);
        if next.is_none() {
            next = script.poll(&both, 1, redraws, focus);
        }
        assert_eq!(next, Some(edits(TWO).remove(0).ask));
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
    fn the_picture_after_a_notification_waits_until_one_is_shown() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png")).after_notification();
        let any = page(
            "http://127.0.0.1:8731/n.html",
            "Notification page",
            true,
            1,
            3,
        );
        // The page has loaded and has been drawn for long enough, but shows nothing yet.
        for redraws in [4, 14, 40] {
            assert_eq!(ask(&mut script, &any, 1, redraws), None);
            assert_eq!(script.waiting_for(), "a notification to be shown");
        }
        // The notification appears: the picture follows once the window has been drawn with it.
        script.see_notification(true);
        assert_eq!(ask(&mut script, &any, 1, 41), None);
        assert_eq!(ask(&mut script, &any, 1, 50), None);
        assert_eq!(
            ask(&mut script, &any, 1, 51),
            Some(Action::Screenshot(PathBuf::from("a.png")))
        );
        // A notification that was closed again in the meantime has been seen all the same.
        script.see_notification(false);
        assert!(script.notification_shown);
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

    const BLANK_PAGE: &str = "about:blank";

    fn blank() -> PageState {
        page(BLANK_PAGE, "", true, 1, 3)
    }

    fn blank_request() -> Vec<String> {
        vec![BLANK_PAGE.to_string()]
    }
    fn observe_nothing_shown(script: &mut Script, requested: &[String]) {
        script.observe(Observed {
            requested,
            shown: None,
            tree_updates: 0,
            tree_asked: false,
            tree: None,
        });
    }

    fn observe(script: &mut Script, requested: &[String], shown: StartPage) {
        script.observe(Observed {
            requested,
            shown: Some(shown),
            tree_updates: 0,
            tree_asked: false,
            tree: None,
        });
    }

    #[test]
    fn the_start_page_check_passes_when_the_engine_is_asked_for_nothing() {
        let mut script = Script::start_pages(Some(PathBuf::from("shot.png")));
        let asked = blank_request();

        // The window is still being drawn.
        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(script.poll(&blank(), 1, 3, Focus::Page), None);

        // Tab, three times, each time to the next stop; the last of them is Continue.
        let tab = Some(Action::Key(press(Key::Tab)));
        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(
            script.poll(&blank(), 1, SETTLE_REDRAWS, Focus::Page),
            tab.clone()
        );
        // The key has not moved the keyboard yet: the script waits.
        assert_eq!(script.poll(&blank(), 1, 11, Focus::Page), None);
        assert_eq!(script.poll(&blank(), 1, 11, Focus::Stop(0)), tab.clone());
        assert_eq!(script.poll(&blank(), 1, 11, Focus::Stop(0)), None);
        assert_eq!(script.poll(&blank(), 1, 11, Focus::Stop(1)), tab);
        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(
            script.poll(&blank(), 1, 11, Focus::Stop(2)),
            Some(Action::Key(press(Key::Space)))
        );

        // Continue has not shown the new tab page yet.
        observe(&mut script, &asked, StartPage::Welcome);
        assert_eq!(script.poll(&blank(), 1, 12, Focus::Address), None);

        observe(&mut script, &asked, StartPage::NewTab);
        assert_eq!(script.poll(&blank(), 1, 13, Focus::Address), None);
        observe(&mut script, &asked, StartPage::NewTab);
        assert_eq!(
            script.poll(&blank(), 1, 13 + SETTLE_REDRAWS, Focus::Address),
            Some(Action::TypeAddress("about:report".to_string()))
        );

        // The report page is not there yet, and then it is, with the keyboard on its first stop.
        let mut report = ReportPage::new(Facts::browser("1.4.2", "windows-x86_64"));
        script.see_report(None);
        observe_nothing_shown(&mut script, &asked);
        assert_eq!(script.poll(&blank(), 1, 30, Focus::Address), None);
        script.see_report(Some(report.screen()));
        assert_eq!(
            script.poll(&blank(), 1, 31, Focus::Stop(0)),
            Some(Action::Key(press(Key::Down)))
        );
        // Nothing is chosen yet: the script waits for the choice.
        assert_eq!(script.poll(&blank(), 1, 32, Focus::Stop(0)), None);
        report.step_problem(1);
        script.see_report(Some(report.screen()));
        assert_eq!(
            script.poll(&blank(), 1, 33, Focus::Stop(0)),
            Some(Action::Key(press(Key::Tab)))
        );
        assert_eq!(script.poll(&blank(), 1, 34, Focus::Stop(0)), None);
        assert_eq!(
            script.poll(&blank(), 1, 35, Focus::Stop(1)),
            Some(Action::ReportDescribe(REPORT_DESCRIPTION.to_string()))
        );
        assert_eq!(script.poll(&blank(), 1, 36, Focus::Stop(1)), None);
        report.describe(REPORT_DESCRIPTION);
        script.see_report(Some(report.screen()));
        assert_eq!(
            script.poll(&blank(), 1, 37, Focus::Stop(1)),
            Some(Action::Key(press(Key::Tab)))
        );
        // Tab, Tab: the report's text, then "Copy the report", which Space presses.
        assert_eq!(
            script.poll(&blank(), 1, 38, Focus::Stop(2)),
            Some(Action::Key(press(Key::Tab)))
        );
        assert_eq!(
            script.poll(&blank(), 1, 39, Focus::Stop(3)),
            Some(Action::Key(press(Key::Space)))
        );
        assert_eq!(script.poll(&blank(), 1, 40, Focus::Stop(3)), None);
        let copy = report
            .screen()
            .stops
            .iter()
            .position(|stop| *stop == ReportStop::Copy)
            .unwrap();
        report.press(copy);
        script.see_report(Some(report.screen()));
        assert_eq!(
            script.poll(&blank(), 1, 41, Focus::Stop(3)),
            Some(Action::Back)
        );

        // Back leaves it, and the new tab page is there with the keyboard in the address field.
        script.see_report(Some(report.screen()));
        assert_eq!(script.poll(&blank(), 1, 42, Focus::Stop(3)), None);
        script.see_report(None);
        observe(&mut script, &asked, StartPage::NewTab);
        assert_eq!(script.poll(&blank(), 1, 43, Focus::Address), None);
        observe(&mut script, &asked, StartPage::NewTab);
        assert_eq!(
            script.poll(&blank(), 1, 43 + SETTLE_REDRAWS, Focus::Address),
            Some(Action::Screenshot(PathBuf::from("shot.png")))
        );
        assert_eq!(
            script.screenshot_taken(Ok("saved".to_string())),
            Some(Action::Finish(Ok(())))
        );
        assert_eq!(script.report().len(), 5);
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
        match script.poll(&blank(), 1, 0, Focus::Page) {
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
        script.poll(&blank(), 1, SETTLE_REDRAWS, Focus::Page);
        for stop in 0..3 {
            script.poll(&blank(), 1, 11, Focus::Stop(stop));
        }
        let asked = vec![BLANK_PAGE.to_string(), "https://example.org/".to_string()];
        observe(&mut script, &asked, StartPage::NewTab);
        assert!(matches!(
            script.poll(&blank(), 1, 12, Focus::Address),
            Some(Action::Finish(Err(_)))
        ));
    }

    #[test]
    fn the_start_page_check_fails_when_the_engine_reports_another_address() {
        let mut script = Script::start_pages(None);
        let asked = blank_request();
        observe(&mut script, &asked, StartPage::Welcome);
        let elsewhere = page("https://example.org/", "Example", true, 1, 3);
        match script.poll(&elsewhere, 1, 0, Focus::Page) {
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
            script.poll(&blank(), 1, 21, Focus::Page),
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
            tree_updates: 0,
            tree_asked: false,
            tree: None,
        });
        let any = page("https://example.org/", "Example", true, 1, 3);
        assert_eq!(script.poll(&any, 1, 4, Focus::Page), None);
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
    fn the_screenshot_waits_for_the_window_to_read_the_engines_page_for_a_failed_load() {
        let mut script = Script::screenshot_only(PathBuf::from("a.png"));
        let mut failed = page("http://127.0.0.1:25/", "Error loading page", true, 1, 3);
        assert_eq!(ask(&mut script, &failed, 1, 4), None);
        assert_eq!(ask(&mut script, &failed, 1, 99), None);
        failed.failure = Some(crate::page::LoadFailure {
            kind: crate::page::LoadFailureKind::Error,
            reason: "Request attempted on bad port".to_owned(),
            address: "http://127.0.0.1:25/".to_owned(),
        });
        assert_eq!(ask(&mut script, &failed, 1, 100), None);
        assert_eq!(
            ask(&mut script, &failed, 1, 110),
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
