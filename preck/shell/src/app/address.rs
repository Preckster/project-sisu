// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The address bar: what is shown in it, what is typed into it, and the suggestions under it.

use super::*;
use crate::address::{Typed, read_typed, search_address};

/// How long typing must have paused before a screen reader is told (rule A5).
const ANNOUNCE_AFTER: Duration = Duration::from_millis(500);

impl App {
    /// The host of the page on screen, for the line under the toolbar: the lines that were closed
    /// are remembered by it. A page of the window's own has none.
    pub(super) fn line_host(&self) -> String {
        let tab = self.tabs.active();
        match tab.content {
            Content::Start(_) |
            Content::Settings |
            Content::Bookmarks |
            Content::History |
            Content::Report |
            Content::Downloads => String::new(),
            Content::Web => tab
                .page
                .url
                .as_deref()
                .and_then(line::host_of)
                .unwrap_or_default(),
        }
    }

    /// The address of the page on screen, which the site button speaks of. It is not what is
    /// typed in the address field: a person who is typing another address has not left the page.
    /// A page of the window's own has its own address.
    pub(super) fn page_address(&self) -> String {
        let tab = self.tabs.active();
        match tab.content {
            Content::Start(_) |
            Content::Settings |
            Content::Bookmarks |
            Content::History |
            Content::Report |
            Content::Downloads => tab.address.clone(),
            Content::Web => tab
                .page
                .url
                .clone()
                .filter(|url| url != "about:blank")
                .unwrap_or_else(|| tab.address.clone()),
        }
    }

    /// What the panel over the page says, if it is shown.
    pub(super) fn status_text(&self) -> Option<String> {
        let tab = self.tabs.active();
        if self.demo_panel {
            Some(strings::OVERLAY_DEMO.to_string())
        } else if let Some(problem) = &self.problem {
            Some(problem.clone())
        } else if self.panel_closed_by_page {
            Some(strings::PANEL_CLOSED_PAGE_CHANGED.to_string())
        } else if let Some(notice) = &tab.notice {
            Some(notice.clone())
        } else if let Some(said) = &self.downloads_said {
            Some(said.clone())
        } else if tab.content == Content::Web &&
            let Some(said) = self.load.said(&self.page_address())
        {
            // NG3: "Loading example.org" when a load starts and "Page loaded" when it ends.
            Some(said)
        } else {
            None
        }
    }

    /// Puts a whole new text in the address field, as a person does by selecting everything and
    /// typing: the text is the person's to send with Enter (nothing is loaded), the caret is at
    /// its end, and a line break, which a single line cannot hold, is left out.
    pub(super) fn set_address_from_outside(&mut self, value: &str) -> Task<Message> {
        let value = field::one_line(value);
        eprintln!(
            "preck-shell: an assistive tool put a text of {} characters in the address field",
            field::length(&value)
        );
        let tab = self.tabs.active_mut();
        tab.address = value;
        tab.address_edited = true;
        tab.notice = None;
        operation::move_cursor_to_end(ADDRESS_ID).chain(self.survey())
    }

    /// Moves the caret of the address field, or selects part of its text, where an assistive
    /// tool asked, and gives the field the keyboard, which it needs to show a caret. Iced puts the
    /// caret at the end of the text when a field takes the keyboard, so the keyboard comes first
    /// and the caret after it.
    pub(super) fn select_from_outside(&mut self, selection: TextSelection) -> Task<Message> {
        let length = field::length(&self.tabs.active().address);
        let Some(caret) = access::caret_asked(selection, length) else {
            return Task::none();
        };
        eprintln!(
            "preck-shell: an assistive tool moved the caret of the address field to {}..{}",
            caret.anchor, caret.focus
        );
        let keyboard = if self.focus == Focus::Address {
            Task::none()
        } else {
            self.focus = Focus::Address;
            operation::focus(ADDRESS_ID)
        };
        keyboard
            .chain(widget::operate(Select { caret }))
            .chain(self.survey())
    }

    /// The tabs that the panel may offer to switch to: those that show a page of the web, and
    /// never the one in front (rule G8).
    fn open_tabs(&self) -> Vec<OpenTab> {
        let front = self.tabs.active_index();
        self.tabs
            .iter()
            .enumerate()
            .filter(|(index, tab)| *index != front && tab.content == Content::Web)
            .filter_map(|(_, tab)| {
                let url = tab.page.url.clone().filter(|url| url != "about:blank")?;
                let url = crate::address::shown_address(&url);
                Some(OpenTab {
                    id: tab.id,
                    title: tab
                        .page
                        .title
                        .clone()
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| crate::bookmarks::suggest::resting_form(&url)),
                    url,
                    used: tab.used,
                })
            })
            .collect()
    }

    /// Opens, or makes again, the panel under the address field for this text (rule G3). All of
    /// it comes from this computer: nothing is sent (rule G2).
    pub(super) fn open_panel(&mut self, typed: &str) {
        let mut rows = address_suggest::suggest(
            &self.open_tabs(),
            &self.bookmarks.bookmarks,
            &self.history.history,
            typed,
            history::now(),
        );
        rows.truncate(suggest_view::rows_that_fit(self.window_height));
        self.suggestions = Suggestions::new(typed, rows);
        if self.suggestions.is_none() {
            self.close_panel_of_field();
        }
    }

    /// The panel closes, and what a screen reader was told of it is forgotten.
    pub(super) fn close_panel_of_field(&mut self) {
        self.suggestions = None;
        self.announced.clear();
        self.announced_as = None;
    }

    /// The text of the field was typed or pasted. The text is shown at once; the panel follows.
    pub(super) fn type_address(&mut self, typed: String) -> Task<Message> {
        self.open_panel(&typed);
        let tab = self.tabs.active_mut();
        tab.address = typed;
        tab.address_edited = true;
        tab.notice = None;
        self.typed_count += 1;
        let count = self.typed_count;
        Task::perform(
            async move { std::thread::sleep(ANNOUNCE_AFTER) },
            move |()| Message::TypingPaused(count),
        )
    }

    /// Typing has paused (rule A5): a screen reader is told the Enter line and the number of
    /// rows, unless it was told of a line of this kind with as many rows already.
    pub(super) fn typing_paused(&mut self, count: u64) {
        if count != self.typed_count {
            return;
        }
        let Some(panel) = &self.suggestions else {
            return;
        };
        let now = (
            std::mem::discriminant(&panel.enter_line()),
            panel.rows.len(),
        );
        if self.announced_as != Some(now) {
            self.announced = panel.announcement();
            self.announced_as = Some(now);
        }
    }

    pub(super) fn submit_address(&mut self) -> Task<Message> {
        // The row of the panel that is highlighted is what Enter goes to (section 7.1 of the
        // address field's specification). Any other Enter closes the panel.
        let chosen = self
            .suggestions
            .as_ref()
            .and_then(|panel| panel.chosen().cloned());
        self.close_panel_of_field();
        if let Some(row) = chosen {
            if let Some(place) = row.tab.and_then(|id| self.tabs.place_of(id)) {
                // The tab that was typed in shows its own page again.
                self.tabs.active_mut().restore_address();
                return Task::batch([self.show_tab(place), self.set_focus(Focus::Page)]);
            }
            self.tabs.active_mut().address = row.url;
        }
        // The address of the bookmarks page opens it, as the address of settings opens that.
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::bookmarks::ADDRESS)
        {
            // The tab that was typed in shows what it showed before, if another tab has the page.
            if let Some(place) = self.bookmarks_tab() &&
                place != self.tabs.active_index()
            {
                self.tabs.active_mut().restore_address();
            }
            return self.open_bookmarks(BookmarkOpenAt::Top);
        }
        // The address of the history page opens it in the same way (rule HI4).
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::history::ADDRESS)
        {
            if let Some(place) = self.history_tab() &&
                place != self.tabs.active_index()
            {
                self.tabs.active_mut().restore_address();
            }
            return self.open_history();
        }
        // The address of the report page opens a report about the browser (rule NR1): nothing is
        // loaded, and there is no tab behind it to report on.
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(REPORT_ADDRESS)
        {
            return self.open_report(report_rules::Kind::Browser);
        }
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::downloads::ADDRESS)
        {
            return self.open_downloads();
        }
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::settings::ADDRESS)
        {
            // There is one page of settings in a window: the tab that shows it is brought
            // forward, and this one shows what it showed before.
            if let Some(place) = self.settings_tab() &&
                place != self.tabs.active_index()
            {
                self.tabs.active_mut().restore_address();
                return Task::batch([self.show_tab(place), self.set_focus(Focus::Page)]);
            }
            self.show_settings(OpenAt::Menu);
            return Task::none();
        }
        let tab = self.tabs.active_mut();
        let (typed, url) = match read_typed(&tab.address) {
            // Enter does nothing with nothing (rule S1).
            Typed::Nothing => return Task::none(),
            Typed::Address { url, .. } => (tab.address.trim().to_owned(), url),
            Typed::Search(text) => {
                let url = search_address(&text);
                (url.to_string(), url)
            },
            Typed::Refused(error) => {
                tab.refuse_address(&error);
                return Task::none();
            },
        };
        // A name typed with no scheme is tried with encryption first, and is asked about when
        // nobody answers (NH2); one that the person agreed to open without encryption is loaded
        // with `http:` straight away (NH4).
        let url = self.notice.typed(&typed, url);
        tab.notice = None;
        tab.address = url.to_string();
        tab.address_edited = false;
        tab.content = Content::Web;
        tab.report = None;
        // The page of settings stays where it is if another tab shows it.
        self.refresh_settings();
        if let Some(engine) = &self.engine {
            engine.load(url);
        }
        Task::none()
    }

    /// Down and Up in the address field while the panel is open (section 7.1 of the address
    /// field's specification): the highlight moves, the text does not change.
    pub(super) fn move_suggestion(&mut self, down: bool) -> Task<Message> {
        let Some(panel) = self.suggestions.as_mut() else {
            return Task::none();
        };
        let count = panel.rows.len();
        if count == 0 {
            return Task::none();
        }
        panel.highlighted = match (panel.highlighted, down) {
            (None, true) => Some(0),
            (Some(row), true) if row + 1 < count => Some(row + 1),
            (Some(0) | None, false) | (Some(_), true) => None,
            (Some(row), false) => Some(row - 1),
        };
        Task::none()
    }

    /// A row of the panel was chosen with the pointer or an assistive tool: it does what Enter
    /// would do with it highlighted, and the keyboard is in the page (section 7.2).
    pub(super) fn open_suggestion(&mut self, index: usize) -> Task<Message> {
        match self.suggestions.as_mut() {
            Some(panel) if index < panel.rows.len() => panel.highlighted = Some(index),
            _ => return Task::none(),
        }
        let opened = self.submit_address();
        Task::batch([opened, self.set_focus(Focus::Page)])
    }
}
