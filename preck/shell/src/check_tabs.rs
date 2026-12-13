// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of the tabs (`preck-shell --check-tabs`, and `--check-tabs-again` for the start
//! after it; rules TB4 to TB8 and TB11 of `docs/design/ux/tabs.md`).
//!
//! The first run opens three tabs on three pages with the keys that Firefox and Chrome share,
//! switches between them, closes one, opens it again, moves one, and finds that the tabs of the
//! next start have been written. The second run is that next start, with the setting "when the
//! browser starts: the tabs from last time", and finds all three, in the order they were left.
//! This file is the plan of both and what each step must show; [`crate::check::Script`] runs it,
//! and the window gives it what its tabs hold. Nothing here knows Iced or the engine, so the
//! tests of the plan run against a model of the tabs, with no window.

use crate::check::Action;
use crate::commands::{Key, Shortcut};

/// The three pages, by the name of their file, and what is in them. Both runs write them to the
/// same folder, so that the second finds the addresses that the first wrote.
pub const PAGES: [(&str, &str); 3] = [
    ("tab-one.html", include_str!("../tests/pages/tab-one.html")),
    ("tab-two.html", include_str!("../tests/pages/tab-two.html")),
    (
        "tab-three.html",
        include_str!("../tests/pages/tab-three.html"),
    ),
];

/// The title of each page, which does not change from run to run.
pub const TITLES: [&str; 3] = ["Tab one", "Tab two", "Tab three"];

/// What the window says of one of its tabs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TabFact {
    /// The address of the page of the web that the tab shows; none for a page of the window's own
    /// (the new tab page).
    pub url: Option<String>,
    pub title: Option<String>,
    pub loaded: bool,
}

/// One step: what is done, and what the window must then show.
#[derive(Clone, Debug)]
pub struct Step {
    /// What is done (a key of the commands table, or an address typed), if anything.
    pub ask: Option<Action>,
    /// The tabs, left to right: the page in each (0 to 2, in the order of [`PAGES`]) or none for
    /// the new tab page.
    pub tabs: Vec<Option<usize>>,
    /// The place of the tab that is shown.
    pub active: usize,
    /// Whether the addresses of these tabs must also have been written for the next start.
    pub kept: bool,
    /// What the report says when it worked.
    pub said: &'static str,
}

fn key(ctrl: bool, shift: bool, key: Key) -> Option<Action> {
    Some(Action::Key(Shortcut {
        ctrl,
        alt: false,
        shift,
        key,
    }))
}

fn step(ask: Option<Action>, tabs: &[Option<usize>], active: usize, said: &'static str) -> Step {
    Step {
        ask,
        tabs: tabs.to_vec(),
        active,
        kept: false,
        said,
    }
}

/// The steps, for the first run, or for the run after it (`again`). `pages` are the addresses of
/// the three pages.
pub fn plan(pages: &[String; 3], again: bool) -> Vec<Step> {
    let (one, two, three) = (Some(0), Some(1), Some(2));
    if again {
        // The tabs were left as page one, page three, page two, with the first shown.
        let mut first = step(
            None,
            &[one, three, two],
            0,
            "the three tabs came back at the start, each on its page and in the order they were left",
        );
        first.kept = true;
        return vec![
            first,
            step(
                key(true, false, Key::Char('9')),
                &[one, three, two],
                2,
                "Ctrl+9 went to the last tab",
            ),
            step(
                key(true, false, Key::Char('2')),
                &[one, three, two],
                1,
                "Ctrl+2 went to the second tab, which is page three",
            ),
        ];
    }
    let mut last = step(
        key(true, true, Key::PageDown),
        &[one, three, two],
        2,
        "Ctrl+Shift+Page Down moved the tab to the right, and the tabs were written for the next start",
    );
    last.kept = true;
    vec![
        step(None, &[one], 0, "the first tab loaded page one"),
        step(
            key(true, false, Key::Char('t')),
            &[one, None],
            1,
            "Ctrl+T opened a tab after the first, and showed its new tab page",
        ),
        step(
            Some(Action::TypeAddress(pages[1].clone())),
            &[one, two],
            1,
            "the second tab loaded page two, and the first tab still has page one",
        ),
        step(
            key(true, false, Key::Char('t')),
            &[one, two, None],
            2,
            "Ctrl+T opened a third tab",
        ),
        step(
            Some(Action::TypeAddress(pages[2].clone())),
            &[one, two, three],
            2,
            "three tabs on three pages",
        ),
        step(
            key(true, false, Key::Char('1')),
            &[one, two, three],
            0,
            "Ctrl+1 went to the first tab",
        ),
        step(
            key(true, false, Key::Tab),
            &[one, two, three],
            1,
            "Ctrl+Tab went to the next tab",
        ),
        step(
            key(true, false, Key::Char('9')),
            &[one, two, three],
            2,
            "Ctrl+9 went to the last tab",
        ),
        step(
            key(true, true, Key::Tab),
            &[one, two, three],
            1,
            "Ctrl+Shift+Tab went to the previous tab",
        ),
        step(
            key(true, false, Key::Char('w')),
            &[one, three],
            1,
            "Ctrl+W closed the tab, and the tab to its right is shown",
        ),
        step(
            key(true, true, Key::Char('t')),
            &[one, two, three],
            1,
            "Ctrl+Shift+T opened the closed tab again, in its place, on its page",
        ),
        last,
    ]
}

/// Whether the window shows what the step says: the tabs and their pages, which is shown, and,
/// if the step says so, that the tabs were written.
pub fn holds(
    step: &Step,
    pages: &[String; 3],
    tabs: &[TabFact],
    active: usize,
    remembered: &[String],
) -> bool {
    if tabs.len() != step.tabs.len() || active != step.active {
        return false;
    }
    let right_pages = step.tabs.iter().zip(tabs).all(|(want, fact)| match want {
        None => fact.url.is_none(),
        Some(page) => {
            fact.url.as_deref() == Some(pages[*page].as_str()) &&
                fact.loaded &&
                fact.title.as_deref() == Some(TITLES[*page])
        },
    });
    right_pages &&
        (!step.kept || {
            let wanted: Vec<&str> = step
                .tabs
                .iter()
                .flatten()
                .map(|page| pages[*page].as_str())
                .collect();
            remembered.iter().map(String::as_str).eq(wanted)
        })
}

/// What the window showed, in words, for the message of a step that never came true.
pub fn found(tabs: &[TabFact], active: usize, remembered: &[String]) -> String {
    let shown: Vec<String> = tabs
        .iter()
        .enumerate()
        .map(|(place, fact)| {
            format!(
                "{}{} {}{}",
                if place == active { "*" } else { "" },
                fact.url.as_deref().unwrap_or("(new tab page)"),
                fact.title.as_deref().unwrap_or("(no title)"),
                if fact.loaded { "" } else { " (loading)" }
            )
        })
        .collect();
    format!(
        "tabs: [{}]; written for the next start: [{}]",
        shown.join(", "),
        remembered.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::Script;
    use crate::commands::Command;
    use crate::focus::Focus;
    use crate::page::PageState;
    use crate::tab::{Content, Tab, Tabs};

    fn pages() -> [String; 3] {
        [
            "file:///t/tab-one.html".to_owned(),
            "file:///t/tab-two.html".to_owned(),
            "file:///t/tab-three.html".to_owned(),
        ]
    }

    /// A window made only of its list of tabs, which does what the commands of the tabs say.
    struct Model {
        tabs: Tabs,
        pages: [String; 3],
    }

    impl Model {
        fn new(pages: &[String; 3], addresses: &[&str]) -> Model {
            let mut tabs = Tabs::default();
            let mut model = Model {
                pages: pages.clone(),
                tabs: Tabs::default(),
            };
            for (place, address) in addresses.iter().enumerate() {
                let tab = model.web(address);
                if place == 0 {
                    *tabs.active_mut() = tab;
                } else {
                    tabs.open(tab);
                }
            }
            model.tabs = tabs;
            model
        }

        fn web(&self, address: &str) -> Tab {
            let title = self
                .pages
                .iter()
                .position(|page| page == address)
                .map(|page| TITLES[page].to_owned());
            Tab {
                content: Content::Web,
                address: address.to_owned(),
                page: PageState {
                    url: Some(address.to_owned()),
                    title,
                    loaded: true,
                    loads: 1,
                    ..PageState::default()
                },
                ..Tab::default()
            }
        }

        fn act(&mut self, action: &Action) {
            match action {
                Action::TypeAddress(address) => {
                    let tab = self.web(address);
                    *self.tabs.active_mut() = Tab {
                        id: self.tabs.active().id,
                        ..tab
                    };
                },
                Action::Key(shortcut) => match Command::for_shortcut(*shortcut) {
                    Some(Command::NewTab) => {
                        let place = self.tabs.open(Tab::default());
                        self.tabs.select(place);
                    },
                    Some(Command::CloseTab) => {
                        let place = self.tabs.active_index();
                        self.tabs.close(place);
                    },
                    Some(Command::NextTab) => {
                        let place = self.tabs.neighbour(1);
                        self.tabs.select(place);
                    },
                    Some(Command::PreviousTab) => {
                        let place = self.tabs.neighbour(-1);
                        self.tabs.select(place);
                    },
                    Some(Command::GoToTab(number)) => {
                        if let Some(place) = self.tabs.place_by_number(Some(number)) {
                            self.tabs.select(place);
                        }
                    },
                    Some(Command::GoToLastTab) => {
                        if let Some(place) = self.tabs.place_by_number(None) {
                            self.tabs.select(place);
                        }
                    },
                    Some(Command::ReopenTab) => {
                        if let Some(closed) = self.tabs.take_closed() {
                            let mut tab = self.web(&closed.address);
                            tab.id = 0;
                            let last = self.tabs.open(tab);
                            self.tabs.move_tab(last, closed.place.min(last));
                            let place = closed.place.min(last);
                            self.tabs.select(place);
                        }
                    },
                    Some(Command::MoveTabRight) => {
                        let from = self.tabs.active_index();
                        self.tabs.move_tab(from, from + 1);
                    },
                    Some(Command::MoveTabLeft) => {
                        let from = self.tabs.active_index();
                        if let Some(to) = from.checked_sub(1) {
                            self.tabs.move_tab(from, to);
                        }
                    },
                    other => panic!("the plan pressed a key that does nothing: {other:?}"),
                },
                other => panic!("the plan asked for {other:?}"),
            }
        }

        fn facts(&self) -> Vec<TabFact> {
            self.tabs
                .iter()
                .map(|tab| TabFact {
                    url: (tab.content == Content::Web)
                        .then(|| tab.page.url.clone())
                        .flatten(),
                    title: tab.page.title.clone(),
                    loaded: tab.page.loaded,
                })
                .collect()
        }

        fn written(&self) -> Vec<String> {
            self.tabs
                .iter()
                .filter(|tab| tab.content == Content::Web)
                .filter_map(Tab::closed_address)
                .collect()
        }
    }

    /// Runs the script against the model until it says it is done.
    fn run(again: bool, start: &[&str]) -> Result<Vec<String>, String> {
        let pages = pages();
        let mut model = Model::new(&pages, start);
        let mut script = Script::tabs(pages, again, None);
        for round in 0..200 {
            script.see_tabs(model.facts(), model.tabs.active_index(), model.written());
            let page = model.tabs.active().page.clone();
            match script.poll(&page, 1, 1000 + round, Focus::Page) {
                None => {},
                Some(Action::Finish(Ok(()))) => return Ok(script.report().to_vec()),
                Some(Action::Finish(Err(reason))) => return Err(reason),
                Some(action) => model.act(&action),
            }
        }
        Err("the script never finished".to_owned())
    }

    #[test]
    fn the_first_run_opens_three_tabs_switches_closes_reopens_and_moves() {
        let pages = pages();
        let report = run(false, &[&pages[0]]).expect("the plan runs to its end");
        assert_eq!(report.len(), plan(&pages, false).len());
        assert!(report[4].contains("three tabs on three pages"));
        assert!(report[10].contains("opened the closed tab again"));
    }

    #[test]
    fn the_second_run_finds_all_three_in_the_order_they_were_left() {
        let pages = pages();
        let report = run(true, &[&pages[0], &pages[2], &pages[1]]).expect("the plan runs");
        assert!(report[0].contains("came back"));
    }

    #[test]
    fn the_second_run_fails_if_only_one_tab_came_back() {
        let pages = pages();
        // The window kept to the first tab only, as it did before the tabs were many.
        let mut script = Script::tabs(pages.clone(), true, None);
        let model = Model::new(&pages, &[&pages[0]]);
        let mut answer = None;
        for _ in 0..3 {
            script.see_tabs(model.facts(), 0, model.written());
            answer = script.poll(&PageState::default(), 1, 1000, Focus::Page);
        }
        assert!(answer.is_none(), "it waits for the other two: {answer:?}");
    }

    #[test]
    fn a_step_holds_only_for_the_right_pages_in_the_right_places() {
        let pages = pages();
        let step = step(None, &[Some(0), Some(2)], 1, "x");
        let fact = |page: usize| TabFact {
            url: Some(pages[page].clone()),
            title: Some(TITLES[page].to_owned()),
            loaded: true,
        };
        assert!(holds(&step, &pages, &[fact(0), fact(2)], 1, &[]));
        assert!(!holds(&step, &pages, &[fact(2), fact(0)], 1, &[]), "order");
        assert!(!holds(&step, &pages, &[fact(0), fact(2)], 0, &[]), "shown");
        assert!(!holds(&step, &pages, &[fact(0)], 0, &[]), "count");
        let mut loading = fact(2);
        loading.loaded = false;
        assert!(!holds(&step, &pages, &[fact(0), loading], 1, &[]), "loaded");
        let kept = Step { kept: true, ..step };
        assert!(
            !holds(&kept, &pages, &[fact(0), fact(2)], 1, &[]),
            "written"
        );
        assert!(holds(
            &kept,
            &pages,
            &[fact(0), fact(2)],
            1,
            &[pages[0].clone(), pages[2].clone()]
        ));
    }
}
