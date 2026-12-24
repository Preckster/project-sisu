// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a command of the window does (`docs/design/ux/commands.md`; the table is `commands.rs`).

use super::*;

impl App {
    /// Does what a command says. Buttons, keys and the self-check all come here.
    pub(super) fn run(&mut self, command: Command) -> Task<Message> {
        self.menu_gives_way(command);
        match command {
            Command::Back => {
                // On the report page, Back leaves it for the page it was opened from, and asks
                // the engine for nothing: the page is still there behind it.
                if self.tabs.active().content == Content::Report {
                    return self.close_report();
                }
                if self.tabs.active().content == Content::Downloads {
                    return self.close_downloads_page();
                }
                // On the page of settings, Back leaves it (rule EL9) for the page the tab was
                // on, which was there all the time.
                if self.tabs.active().content == Content::Settings {
                    return self.close_settings_page();
                }
                if let Some(engine) = &self.engine {
                    engine.go_back();
                }
            },
            Command::Forward => {
                if let Some(engine) = &self.engine {
                    engine.go_forward();
                }
            },
            Command::Reload => {
                if let Some(engine) = &self.engine {
                    engine.reload();
                }
            },
            Command::GoToAddress => return self.submit_address(),
            Command::FocusAddress |
            Command::NextControl |
            Command::PreviousControl |
            Command::SwitchPane => {
                // F6 and Ctrl+L close the panel and move on (section 9.1): the keyboard is not
                // taken back to the site button (rule SK3).
                if matches!(command, Command::FocusAddress | Command::SwitchPane) {
                    self.site.close_panel();
                }
                // These move the keyboard. Where it goes is `focus.rs`' to say.
                if let Some(next) = focus::after(command, &self.access_state()) {
                    if command == Command::NextControl &&
                        matches!(self.focus, Focus::Side(_)) &&
                        next == Focus::Page
                    {
                        let shown = self.start_page_from_sidebar();
                        return Task::batch([self.set_focus(next), shown]);
                    }
                    return self.set_focus(next);
                }
            },
            Command::PressFocused => match self.access_state().focus {
                Focus::Tab(index) => return self.show_tab(index),
                Focus::Group(id) => return self.toggle_group(id),
                Focus::Button(button) => return self.press(button),
                Focus::Stop(index) => return self.activate(index),
                Focus::Line(index) => return self.line_press(index),
                Focus::Site => return self.toggle_site_panel(),
                Focus::Star => return self.bookmark_this_page(),
                Focus::Panel(control) => return self.panel_press(control),
                Focus::Blocked => return self.blocked_press(),
                Focus::Notification => return self.close_notification(),
                Focus::Side(entry) => return self.press_side(entry),
                Focus::Downloads => return self.toggle_downloads(),
                Focus::MenuButton => return self.toggle_menu(true),
                Focus::Download(index) => return self.downloads_panel_press(index),
                Focus::Question(QuestionStop::Answer(answer)) => {
                    return self.answer_question(answer);
                },
                _ => {},
            },
            Command::ShowSiteInformation => return self.toggle_site_panel(),
            Command::OpenSettings => return self.open_settings(OpenAt::Menu),
            Command::OpenDownloads => return self.open_downloads(),
            Command::BookmarkPage => return self.bookmark_this_page(),
            Command::ShowBookmarks => return self.open_bookmarks(BookmarkOpenAt::Top),
            Command::ShowHistory => return self.open_history(),
            Command::ClearBrowsingData => return self.open_clearing(),
            Command::NewTab |
            Command::CloseTab |
            Command::NextTab |
            Command::PreviousTab |
            Command::ReopenTab |
            Command::MoveTabLeft |
            Command::MoveTabRight |
            Command::GoToTab(_) |
            Command::GoToLastTab => return self.run_tab_command(command),
            Command::Find => return self.find_open(),
            Command::FindNext => return self.find_step(true),
            Command::FindPrevious => return self.find_step(false),
            Command::FindClose => return self.find_close(),
            Command::ZoomIn | Command::ZoomOut | Command::ZoomReset => {
                return self.run_zoom_command(command);
            },
            Command::ToggleBlocking => {
                if self.site.turn(&self.page_address()) &&
                    let Some(engine) = &self.engine
                {
                    engine.reload();
                }
            },
            Command::Cancel => {
                // Escape closes the suggestions first, and keeps what was typed (rule G3).
                if self.suggestions.is_some() {
                    self.close_panel_of_field();
                    return Task::none();
                }
                // Escape while a tab is dragged puts it back where it was picked up (rule TB7).
                if let Some(back) = self.cancel_drag() {
                    return back;
                }
                // Escape in the question closes it without an answer (rule PK6); with the
                // keyboard in the page it is the page's, and the question stays.
                if matches!(self.access_state().focus, Focus::Question(_)) {
                    return self.close_question();
                }
                // Escape on the card that shows a notification closes it.
                if self.access_state().focus == Focus::Notification {
                    return self.close_notification();
                }
                // Escape closes the menu of a row of downloads first, then empties the search
                // field, then closes the downloads panel, with the keyboard back on the button
                // (rule DL6).
                if self.downloads_menu.is_some() {
                    return self.close_downloads_menu();
                }
                if self.clear_downloads_search() {
                    return Task::none();
                }
                if self.downloads_open {
                    return self.close_downloads_panel();
                }
                // Escape: from the list of what was blocked to the panel, and from the panel
                // out of it, with the keyboard on the control it came from (section 9.1).
                if self.site.is_open() {
                    return match self.site.escape() {
                        Some(control) => self.set_focus(Focus::Panel(control)),
                        None => self.set_focus(Focus::Site),
                    };
                }
                // In the line, Escape closes it and puts the keyboard in the page (NK5). On a
                // page of ours it does nothing, as on any page that is not loading.
                if matches!(self.access_state().focus, Focus::Line(_)) &&
                    self.notice.close_line(&self.line_host())
                {
                    return self.set_focus(Focus::Page);
                }
                let tab = self.tabs.active_mut();
                if tab.address_edited || tab.notice.is_some() {
                    tab.restore_address();
                }
            },
        }
        Task::none()
    }
}
