// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sidebar of Bookmarks, History, Downloads and Settings (`sidebar.rs`): what it shows, what
//! a press does, and how Tab goes between it and the page.
//!
//! The sidebar is before the page in the order of Tab. The pages of Settings, bookmarks and
//! history have stops of their own that Tab goes round; where the round would start again, it
//! goes through the sidebar instead.

use super::focus_keys::focus_task;
use super::*;
use crate::sidebar::{Current, Entry, Sidebar};

impl App {
    /// The sidebar, if the tab shows one of the four pages that have it.
    pub(super) fn sidebar(&self) -> Option<Sidebar> {
        let current = match self.tabs.active().content {
            Content::Bookmarks => Current::Bookmarks,
            Content::History => Current::History,
            Content::Downloads => Current::Downloads,
            // The view of a profile that is older than the checks is a page of its own.
            Content::Settings => match &self.settings {
                Some(page) if !page.new_view => Current::Settings,
                _ => return None,
            },
            Content::Web | Content::Start(_) | Content::Report => return None,
        };
        Some(Sidebar {
            current,
            bookmarks: self.bookmarks.bookmarks.count(),
            downloads: self.downloads.list.len(),
            version: self.loaded.facts().version,
        })
    }

    /// The column of the sidebar shows the row that the keyboard has come to.
    pub(super) fn side_focus_task(&self, focus: Focus) -> Option<Task<Message>> {
        let Focus::Side(entry) = focus else {
            return None;
        };
        let entries = self.sidebar()?.entries();
        let at = entries.iter().position(|other| *other == entry)?;
        let ratio = at as f32 / (entries.len() - 1).max(1) as f32;
        Some(Task::batch([
            focus_task(focus),
            operation::snap_to(
                sidebar_view::SIDE_ID,
                iced::widget::scrollable::RelativeOffset { x: 0.0, y: ratio },
            ),
        ]))
    }

    /// A press on an entry of the sidebar, by the pointer, a key or an assistive tool: the page
    /// it names is shown, with the keyboard on it.
    pub(super) fn press_side(&mut self, entry: Entry) -> Task<Message> {
        self.site.close_panel();
        if self.sidebar().is_some_and(|side| side.is_current(entry)) {
            return self.set_focus(Focus::Page);
        }
        match entry {
            Entry::Bookmarks => self.open_bookmarks(BookmarkOpenAt::Top),
            Entry::History => self.open_history(),
            Entry::Downloads => self.open_downloads(),
            Entry::Category(cat) => {
                let opened = self.open_settings(OpenAt::Menu);
                if let Some(page) = self.settings.as_mut() {
                    page.show_category(cat);
                }
                Task::batch([opened, self.settings_changed()])
            },
        }
    }

    /// Whether the page has stops of its own that Tab goes round, and whether the one that has
    /// the keyboard is the last (`backwards`: the first) of them.
    fn at_end_of_page(&self, backwards: bool) -> bool {
        fn at_end<S: PartialEq>(stops: &[S], focus: &S, backwards: bool) -> bool {
            let end = if backwards {
                stops.first()
            } else {
                stops.last()
            };
            end == Some(focus)
        }
        match self.tabs.active().content {
            // A question holds the keyboard (rule EO6).
            Content::Settings => self.settings.as_ref().is_some_and(|page| {
                page.question.is_none() && at_end(&page.stops(), &page.focus, backwards)
            }),
            Content::Bookmarks => at_end(&self.bookmarks.stops(), &self.bookmarks.focus, backwards),
            Content::History => at_end(&self.history.stops(), &self.history.focus, backwards),
            Content::Web | Content::Start(_) | Content::Report | Content::Downloads => false,
        }
    }

    /// Tab, or Shift+Tab, on a page with a sidebar: from the last stop of the page (or back from
    /// the first) it goes to the sidebar. `None` for every other place, where the page's own
    /// round or the window's goes on.
    pub(super) fn tab_to_sidebar(&mut self, backwards: bool) -> Option<Task<Message>> {
        if self.focus != Focus::Page || !self.at_end_of_page(backwards) {
            return None;
        }
        let entries = self.sidebar()?.entries();
        let entry = if backwards {
            entries.last()
        } else {
            entries.first()
        };
        Some(self.set_focus(Focus::Side(*entry?)))
    }

    /// The keyboard came from the sidebar into the page by Tab: it starts at the page's first
    /// stop.
    pub(super) fn start_page_from_sidebar(&mut self) {
        match self.tabs.active().content {
            Content::Settings => {
                if let Some(page) = self.settings.as_mut() &&
                    let Some(first) = page.stops().first().copied()
                {
                    page.focus_stop(first);
                    self.refresh_settings();
                }
            },
            Content::Bookmarks => {
                if let Some(first) = self.bookmarks.stops().first().cloned() {
                    self.bookmarks.focus = first;
                    self.refresh_bookmarks();
                }
            },
            Content::History => {
                if let Some(first) = self.history.stops().first().cloned() {
                    self.history.focus = first;
                    self.refresh_history();
                }
            },
            Content::Web | Content::Start(_) | Content::Report | Content::Downloads => {},
        }
    }
}
