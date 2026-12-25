// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The steps of the check of the tabs (`check_tabs.rs`).

use super::*;

impl Script {
    /// The page test of the tabs (`check_tabs.rs`), on the three pages at these addresses.
    pub fn tabs(pages: [String; 3], run: check_tabs::Run, screenshot: Option<PathBuf>) -> Self {
        Script {
            stage: Stage::Tabs {
                step: 0,
                asked: false,
            },
            tab_pages: Some(pages),
            tabs_run: run,
            ..Script::screenshot_only_with(screenshot)
        }
    }

    /// Tells the script what the window says of its tabs, which is shown, and the addresses that
    /// were written for the next start. Call it before [`Script::poll`].
    pub fn see_tabs(&mut self, tabs: Vec<TabFact>, active: usize, remembered: Vec<String>) {
        self.tabs = tabs;
        self.active_tab = active;
        self.remembered = remembered;
    }

    /// What the panel over the page says, for the same test. Call it before [`Script::poll`].
    pub fn see_panel(&mut self, panel: Option<String>) {
        self.panel = panel;
    }

    /// What the window said of its tabs when the page test of the tabs last looked, for the
    /// message of a step that never came true.
    pub fn tabs_seen(&self) -> Option<String> {
        self.tab_pages
            .as_ref()
            .map(|_| check_tabs::found(&self.tabs, self.active_tab, &self.remembered))
    }

    /// One step of the page test of the tabs: it is asked, and then waits until the window shows
    /// what it should ([`check_tabs::holds`]). After the last, the window settles for its
    /// screenshot, as the other checks do.
    pub(super) fn tabs_step(&mut self, step: usize, asked: bool, redraws: u64) -> Option<Action> {
        let pages = self.tab_pages.clone()?;
        let plan = check_tabs::plan(&pages, self.tabs_run);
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
            self.panel.as_deref(),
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
}
