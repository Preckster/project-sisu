// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window does with the history (`docs/design/ux/history.md`, rules HI1 to HI7): hands
//! the pages that finished loading to the list, writes the list to the profile, opens the page
//! `about:history`, and passes its keys and clicks on to the page as a machine
//! (`history/page.rs`). Nothing of this asks the engine for anything.

use super::*;
use crate::history::clear::{Data, Request};
use crate::sidebar::Stands;
use crate::tab::Visited;

impl App {
    /// Brings the history page forward, or shows it in this tab, with the form that clears
    /// browsing data open (rule CL1): what the command Ctrl+Shift+Delete and the button "Clear
    /// data" of Settings do.
    pub(super) fn open_clearing(&mut self) -> Task<Message> {
        self.site.close_panel();
        self.history.now = history::now();
        if let Some(place) = self.history_tab() &&
            place != self.tabs.active_index()
        {
            self.history.open_clearing();
            self.suggestions = None;
            let shown = self.show_tab(place);
            self.refresh_history();
            return Task::batch([shown, self.set_focus(Focus::Page)]);
        }
        self.show_history();
        self.history.open_clearing();
        self.refresh_history();
        self.set_focus(Focus::Page)
    }

    /// Does what the form asked for besides the history, which the page cleared itself (rule
    /// CL2): the cookies and site data and the cache through the engine, the pages of closed tabs
    /// that the engine keeps, the list of downloads, and the answers given to sites. Nothing is
    /// sent (rule CL5).
    fn carry_out_clearing(&mut self, request: Request) {
        if let Some(engine) = &self.engine {
            // Whatever the range: the list does not keep the time of a visit.
            if request.has(Data::History) {
                engine.forget_closed_tabs();
            }
            if request.has(Data::Cookies) {
                engine.clear_cookies_and_site_data();
            }
            if request.has(Data::Cache) {
                engine.clear_cache();
            }
        }
        if request.has(Data::Downloads) {
            self.downloads.clear_since(request.since);
        }
        if request.has(Data::Answers) {
            self.forget_the_answers();
        }
    }

    /// Takes away every answer that was given to a site, and what was taken back and not
    /// answered since (the list "Your answers to sites" of Settings), and lets the permissions
    /// and the page of Settings, if one is open, know.
    fn forget_the_answers(&mut self) {
        let mut profile = self.loaded.profile.clone();
        profile.lists.answers.clear();
        profile.lists.taken_back.clear();
        self.apply_profile(&profile);
        if let Some(page) = self.settings.as_mut() {
            page.profile.lists.answers.clear();
            page.profile.lists.taken_back.clear();
            page.revision += 1;
        }
    }

    /// The history page is told the time before it takes a key, so that "Last hour" is the hour
    /// before the key and not before the page was last drawn.
    fn history_clock(&mut self) {
        self.history.now = history::now();
    }

    /// Whether a tab shows the history page and the keyboard is on the page.
    pub(super) fn history_has_the_keyboard(&self) -> bool {
        self.tabs.active().content == Content::History && self.focus == Focus::Page
    }

    /// Shows the history page in this tab (rule HI4).
    pub(super) fn show_history(&mut self) {
        self.history.open();
        let tab = self.tabs.active_mut();
        tab.content = Content::History;
        tab.address = strings::history::ADDRESS.to_string();
        tab.address_edited = false;
        tab.notice = None;
        self.suggestions = None;
        self.refresh_history();
    }

    /// The command "History": the page is shown, with the keyboard on it.
    pub(super) fn open_history(&mut self) -> Task<Message> {
        self.site.close_panel();
        // There is one history page in a window, as there is one page of settings: a tab that
        // shows it is brought forward.
        if let Some(place) = self.history_tab() &&
            place != self.tabs.active_index()
        {
            self.history.open();
            self.suggestions = None;
            return Task::batch([self.show_tab(place), self.set_focus(Focus::Page)]);
        }
        self.show_history();
        self.set_focus(Focus::Page)
    }

    /// The place of the tab that shows the history page, if one does.
    pub(super) fn history_tab(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.content == Content::History)
    }

    /// Makes the list of what the page shows again, or lets go of it when no tab shows the page.
    pub(super) fn refresh_history(&mut self) {
        self.history.now = history::now();
        self.history.zone = jiff::tz::TimeZone::system();
        self.history_items = if self.tabs.active().content == Content::History {
            history_describe::describe(&self.history)
        } else {
            Vec::new()
        };
    }

    pub(super) fn history_for_tree(&self) -> Option<access::HistoryTree> {
        if self.tabs.active().content != Content::History {
            return None;
        }
        Some(access::HistoryTree {
            items: self.history_items.clone(),
            keyboard: history_describe::keyboard_index(&self.history, &self.history_items),
        })
    }

    /// Writes the history if it changed, and says so if it could not be written.
    pub(super) fn save_history(&mut self) {
        if let Err(error) = history::write_changes(&mut self.history, self.history_store.as_ref()) {
            eprintln!("preck-shell: the history could not be written: {error}");
            self.tabs.active_mut().notice = Some(strings::history::NOT_KEPT.to_owned());
        }
    }

    /// The page that a tab finished loading, or the title it set later, goes to the list (rule
    /// HI1). Nothing is added while the setting is off (rule HI3).
    pub(super) fn note_visits(&mut self, visited: Vec<Visited>) {
        if visited.is_empty() {
            return;
        }
        let now = history::now();
        for visit in visited {
            match visit {
                Visited::Visit { url, title } => {
                    self.history.visit(&url, title.as_deref(), now);
                },
                Visited::Retitled { url, title } => self.history.retitle(&url, &title),
            }
        }
        self.save_history();
    }

    /// The setting `history.keep` changed, or was read (rule HI3).
    pub(super) fn apply_history_setting(&mut self) {
        self.history.keeping = settings_window::keeps_history(&self.loaded.profile, &self.context);
    }

    /// Shift+Delete on a highlighted row of the address field's suggestions that is a page of the
    /// history takes it out of the list, and the row goes (rule HI7). Answers whether it did.
    pub(super) fn forget_highlighted_suggestion(&mut self) -> bool {
        let Some((rows, highlighted)) = self.suggestions.as_mut() else {
            return false;
        };
        let Some(index) = *highlighted else {
            return false;
        };
        let Some(row) = rows.get(index).filter(|row| row.can_forget()) else {
            return false;
        };
        let url = row.url.clone();
        rows.remove(index);
        *highlighted = (!rows.is_empty()).then(|| index.min(rows.len() - 1));
        if rows.is_empty() {
            self.suggestions = None;
        }
        self.history.forget(&url);
        self.save_history();
        true
    }

    /// A key that the history page used, or `None` for one that it did not (Escape with nothing
    /// to do is the window's).
    pub(super) fn history_key(&mut self, key: HistoryKey) -> Option<Task<Message>> {
        self.history_clock();
        self.history.press(key).then(|| self.history_changed())
    }

    /// Up, Down, typing and Backspace, for the history page.
    pub(super) fn history_input(&mut self, input: SettingsInput) -> Task<Message> {
        self.history_clock();
        match input {
            SettingsInput::Key(SettingsKey::Up) => {
                self.history.press(HistoryKey::Up);
            },
            SettingsInput::Key(SettingsKey::Down) => {
                self.history.press(HistoryKey::Down);
            },
            SettingsInput::Key(_) => return Task::none(),
            SettingsInput::Text(typed) => self.history.text(&typed),
            SettingsInput::Backspace => self.history.backspace(),
        }
        self.history_changed()
    }

    /// A stop of the page was pressed with the pointer or an assistive tool.
    pub(super) fn history_act(&mut self, stop: HistoryStop) -> Task<Message> {
        self.site.close_panel();
        self.history_clock();
        let moved = self.set_focus(Focus::Page);
        self.history.click(stop);
        Task::batch([moved, self.history_changed()])
    }

    /// A press outside the menu of a row closes it.
    pub(super) fn close_history_menu(&mut self) -> Task<Message> {
        self.history.close_menu();
        self.refresh_history();
        Task::none()
    }

    /// The menu of a row closes when the keyboard leaves the page another way than by the
    /// page's own keys and presses: to the address field, or to another tab.
    pub(super) fn leave_row_menus(&mut self) {
        if self.bookmarks.menu.is_some() {
            self.bookmarks.close_menu();
            self.refresh_bookmarks();
        }
        if self.history.menu.is_some() {
            self.history.close_menu();
            self.refresh_history();
        }
    }

    /// What the page changed: the history is written when it changed, a page that was pressed is
    /// opened, and the list shows the stop that has the keyboard.
    fn history_changed(&mut self) -> Task<Message> {
        self.save_history();
        if let Some(request) = self.history.take_clear() {
            self.carry_out_clearing(request);
        }
        if let Some(address) = self.history.take_open() {
            self.tabs.active_mut().address = address;
            let opened = self.submit_address();
            return Task::batch([opened, self.set_focus(Focus::Page)]);
        }
        if let Some(address) = self.history.take_new_tab() {
            let opened = match url::Url::parse(&address) {
                Ok(url) => self.open_tab(Some(url), true),
                Err(_) => Task::none(),
            };
            self.refresh_history();
            return opened;
        }
        self.refresh_history();
        self.reveal_history_keyboard()
    }

    /// The stop of the history page that has the keyboard is brought into view.
    pub(super) fn reveal_history_keyboard(&self) -> Task<Message> {
        // The bar with "Undo" stands still under the page, so there is nothing to scroll to.
        if self.history.focus == HistoryStop::Undo {
            return Task::none();
        }
        match self
            .history_items
            .iter()
            .position(|item| history_describe::has_keyboard(&self.history, item))
        {
            Some(at) => {
                let id = history_view::item_id(at);
                self.reveal(Stands::Main, id.clone(), id)
            },
            None => Task::none(),
        }
    }

    /// Something an assistive tool asked of an item of the history page.
    pub(super) fn history_node_action(&mut self, request: &ActionRequest) -> Task<Message> {
        let Some(stop) = access::history_item_of(request.target_node)
            .and_then(|index| self.history_items.get(index))
            .and_then(|item| item.stop.clone())
        else {
            return Task::none();
        };
        self.history_clock();
        eprintln!(
            "preck-shell: an assistive tool asked {:?} of {stop:?} on the history page",
            request.action
        );
        match request.action {
            AccessAction::Click => self.history_act(stop),
            _ => {
                if self.history.stops().contains(&stop) {
                    self.history.focus = stop;
                    self.history.close_menu_if_left();
                }
                let moved = self.set_focus(Focus::Page);
                Task::batch([moved, self.history_changed()])
            },
        }
    }
}
