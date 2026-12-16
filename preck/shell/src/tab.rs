// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tab, and the list of them.
//!
//! The page, its address, its title, whether it is loading and whether back and forward are
//! possible belong to a tab, not to the window. The window holds a list of tabs that is one long
//! for now, and the toolbar shows the active one. Nothing here assumes a tab has a width.

use crate::page::PageState;
use crate::report_page::ReportPage;
use crate::start_page::StartPage;

/// What a tab shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Content {
    /// One of the window's own pages. The engine is not asked for anything.
    Start(StartPage),
    /// A page of the web, drawn by the engine.
    Web,
    /// The report page (`about:report`, section 9 of `docs/design/ux/broken-site.md`), drawn by
    /// the window like the two above (`report_view.rs`). The engine is not asked for anything,
    /// and the page it was on stays behind it, as the blank page does behind the new tab page.
    Report,
    /// The settings page (`about:settings`), drawn by the window like the pages above
    /// (`settings_view.rs`). The engine is not asked for anything.
    Settings,
    /// The bookmarks page (`about:bookmarks`, `docs/design/ux/bookmarks.md`, rule BK5), drawn by
    /// the window like the settings page (`bookmarks_view.rs`). The engine is not asked for
    /// anything.
    Bookmarks,
}

impl Default for Content {
    /// A tab with no address shows the new tab page.
    fn default() -> Self {
        Content::Start(StartPage::NewTab)
    }
}

/// One page, and what is in the address field for it.
#[derive(Clone, Debug, Default)]
pub struct Tab {
    pub content: Content,
    pub page: PageState,
    /// What is in the address field.
    pub address: String,
    /// Whether the person has changed the text of the field since the page set it.
    pub address_edited: bool,
    /// A message for the status panel: an address that was refused.
    pub notice: Option<String>,
    /// The report, while the tab shows the report page. It lives and dies with the page (rule
    /// NR13): nothing keeps it.
    pub report: Option<ReportPage>,
    /// What the tab shows again when the report page is left with Back: the page it was opened
    /// from.
    pub return_to: Content,
}

/// The address the field shows on the report page: it has the address that a person types to
/// reach a report about the browser (rule NR1).
pub const REPORT_ADDRESS: &str = "about:report";

impl Tab {
    /// The text for the tab's label: the page's title, or a name for a tab with none.
    pub fn label(&self, empty: &str) -> String {
        match self.content {
            Content::Start(page) => page.tab_label(empty),
            Content::Settings => crate::strings::settings::TITLE.to_string(),
            Content::Bookmarks => crate::strings::bookmarks::TITLE.to_string(),
            // The heading of the page is the tab's title (NA5).
            Content::Report => match &self.report {
                Some(report) => report.screen().heading.to_string(),
                None => empty.to_string(),
            },
            Content::Web => match self.page.title.as_deref() {
                Some(title) if !title.is_empty() => title.to_string(),
                _ => empty.to_string(),
            },
        }
    }

    /// Puts the page's own address back in the field.
    pub fn restore_address(&mut self) {
        self.address = match self.content {
            Content::Web => self.page.url.clone().unwrap_or_default(),
            // The engine's own blank page is not an address a person typed or was given.
            Content::Start(_) => String::new(),
            Content::Report => REPORT_ADDRESS.to_string(),
            // Rule EL9: the address field shows `about:settings` for every category.
            Content::Settings => crate::strings::settings::ADDRESS.to_string(),
            Content::Bookmarks => crate::strings::bookmarks::ADDRESS.to_string(),
        };
        self.address_edited = false;
        self.notice = None;
    }
}

/// The tabs of a window. There is always at least one, and one is active.
#[derive(Clone, Debug)]
pub struct Tabs {
    list: Vec<Tab>,
    active: usize,
}

impl Default for Tabs {
    fn default() -> Self {
        Tabs {
            list: vec![Tab::default()],
            active: 0,
        }
    }
}

impl Tabs {
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Always false: there is always a tab.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn active(&self) -> &Tab {
        self.list
            .get(self.active)
            .expect("the list always has its active tab")
    }

    /// The number of the active tab in the list, counted from 0.
    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        self.list
            .get_mut(self.active)
            .expect("the list always has its active tab")
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tab> {
        self.list.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_one_active_tab_from_the_start() {
        let mut tabs = Tabs::default();
        assert_eq!(tabs.len(), 1);
        assert!(!tabs.is_empty());
        tabs.active_mut().address = "https://example.org/".to_string();
        assert_eq!(tabs.active().address, "https://example.org/");
        assert_eq!(tabs.active_index(), 0);
    }

    #[test]
    fn the_label_is_the_title_or_a_name() {
        let mut tab = Tab {
            content: Content::Web,
            ..Tab::default()
        };
        assert_eq!(tab.label("New tab"), "New tab");
        tab.page.title = Some("Page one".to_string());
        assert_eq!(tab.label("New tab"), "Page one");
    }

    #[test]
    fn a_tab_starts_on_the_new_tab_page() {
        let tab = Tab::default();
        assert_eq!(tab.content, Content::Start(StartPage::NewTab));
        assert_eq!(tab.label("New tab"), "New tab");
        assert!(tab.address.is_empty());
    }

    #[test]
    fn a_start_page_keeps_its_own_label_whatever_the_engine_says() {
        let mut tab = Tab {
            content: Content::Start(StartPage::Welcome),
            ..Tab::default()
        };
        tab.page.title = Some("about:blank".to_string());
        assert_eq!(tab.label("New tab"), crate::strings::WELCOME_TAB);
    }

    #[test]
    fn restoring_puts_the_pages_address_back() {
        let mut tab = Tab {
            content: Content::Web,
            ..Tab::default()
        };
        tab.page.url = Some("https://example.org/".to_string());
        tab.address = "exam".to_string();
        tab.address_edited = true;
        tab.notice = Some("old".to_string());
        tab.restore_address();
        assert_eq!(tab.address, "https://example.org/");
        assert!(!tab.address_edited);
        assert!(tab.notice.is_none());
    }

    #[test]
    fn restoring_on_a_start_page_empties_the_field() {
        let mut tab = Tab::default();
        tab.page.url = Some("about:blank".to_string());
        tab.address = "exam".to_string();
        tab.address_edited = true;
        tab.restore_address();
        assert_eq!(tab.address, "");
    }
}
