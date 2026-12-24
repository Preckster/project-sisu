// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window does with downloads (`docs/design/ux/downloads.md`, rules DL1 to DL8): takes
//! the files that the engine hands over, opens and closes the panel, presses the buttons of the
//! panel and of the page, and opens the page `about:downloads`. The list itself, and the files,
//! are the manager's (`download_manager.rs`).

use super::*;
use crate::check_downloads;
use crate::download_page::{Bar as DownloadBar, Screen as DownloadScreen, Stop as DownloadStop};

impl App {
    /// The button and, while it is open, the panel: what the window shows of downloads in its
    /// toolbar (rule DL5). None before the first download of the window.
    pub(super) fn downloads_bar(&self) -> Option<DownloadBar> {
        DownloadBar::of(&self.downloads.list, self.downloads_open)
    }

    /// The page of all downloads, while the tab that is shown has it.
    pub(super) fn downloads_screen(&self) -> Option<DownloadScreen> {
        (self.tabs.active().content == Content::Downloads)
            .then(|| DownloadScreen::page(&self.downloads.list))
    }

    /// Takes the files that the engine has handed over since the last call, and moves the
    /// transfers on. Answers whether the window must be drawn again.
    pub(super) fn pump_downloads(&mut self) {
        if let Some(engine) = &self.engine {
            for offered in engine.take_downloads() {
                let view = offered.view;
                self.downloads.accept(offered);
                // The tab stays on its page (rule DL1): what an address that turned out to be a
                // file left in the field goes.
                if let Some(tab) = self.tabs.get_mut(view) {
                    tab.after_no_page();
                }
            }
        }
        self.downloads.tick();
        // The announcements for a screen reader are the line at the foot of the page, which the
        // tree reads as the status.
        if let Some(said) = self.downloads.take_said().pop() {
            self.downloads_said = Some(said);
        }
    }

    /// The button was pressed (or Enter or Space on it): the panel opens, or closes if it was
    /// open (rule DL6).
    pub(super) fn toggle_downloads(&mut self) -> Task<Message> {
        self.site.close_panel();
        if self.downloads_open {
            self.downloads_open = false;
            return self.set_focus(Focus::Downloads);
        }
        self.downloads_open = true;
        self.downloads_said = None;
        self.set_focus(Focus::Download(0))
    }

    /// Closes the panel, with the keyboard back on the button, if it was in the panel (rule DL6).
    pub(super) fn close_downloads_panel(&mut self) -> Task<Message> {
        self.downloads_open = false;
        match self.access_state().focus {
            Focus::Download(_) | Focus::Downloads => self.set_focus(Focus::Downloads),
            _ => Task::none(),
        }
    }

    /// Does what the stop with this number says, on the screen it belongs to. A button of a row
    /// does what the row's state allows (`Manager::press`); "Show all downloads" opens the
    /// page; "Clear the list" empties the list.
    fn press_downloads_stop(&mut self, screen: &DownloadScreen, index: usize) -> Task<Message> {
        let Some(stop) = screen.stops().get(index).copied() else {
            return Task::none();
        };
        match stop {
            DownloadStop::ShowAll => self.open_downloads(),
            DownloadStop::Clear => {
                self.downloads.clear();
                Task::none()
            },
            DownloadStop::Row { .. } => {
                if let (Some((id, action)), Some(engine)) =
                    (screen.action_of(stop), self.engine.as_ref())
                {
                    self.downloads.press(engine, id, action);
                }
                Task::none()
            },
        }
    }

    /// A button of the open panel was pressed, by its number.
    pub(super) fn downloads_panel_press(&mut self, index: usize) -> Task<Message> {
        let Some(screen) = self.downloads_bar().and_then(|bar| bar.panel) else {
            return Task::none();
        };
        let moved = self.set_focus(Focus::Download(index));
        Task::batch([moved, self.press_downloads_stop(&screen, index)])
    }

    /// A button of the page was pressed, by its number.
    pub(super) fn downloads_page_press(&mut self, index: usize) -> Task<Message> {
        let Some(screen) = self.downloads_screen() else {
            return Task::none();
        };
        self.press_downloads_stop(&screen, index)
    }

    /// The place of the tab that shows the page of downloads, if one does.
    fn downloads_tab(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.content == Content::Downloads)
    }

    /// The command "Downloads" (Ctrl+J), and "Show all downloads": the page is shown in this
    /// tab, or the tab that already shows it is brought forward (rule DL7). The engine is asked
    /// for nothing.
    pub(super) fn open_downloads(&mut self) -> Task<Message> {
        // A proxy server that was typed is taken before its page is left.
        self.take_settings_draft();
        self.site.close_panel();
        self.downloads_open = false;
        self.downloads_said = None;
        if let Some(place) = self.downloads_tab() &&
            place != self.tabs.active_index()
        {
            return Task::batch([self.show_tab(place), self.set_focus(Focus::Page)]);
        }
        if self.tabs.active().content != Content::Downloads {
            let tab = self.tabs.active_mut();
            if tab.content != Content::Downloads {
                tab.return_to = tab.content;
            }
            tab.content = Content::Downloads;
            tab.address = crate::strings::downloads::ADDRESS.to_string();
            tab.address_edited = false;
            tab.notice = None;
        }
        let first = self
            .downloads_screen()
            .and_then(|screen| (!screen.stops().is_empty()).then_some(0));
        self.set_focus(first.map_or(Focus::Page, Focus::Stop))
    }

    /// Leaves the page of downloads for the page it was opened from (Back, as on the report
    /// page); nothing is asked of the engine.
    pub(super) fn close_downloads_page(&mut self) -> Task<Message> {
        let tab = self.tabs.active_mut();
        let back = match tab.return_to {
            Content::Downloads | Content::Report => Content::default(),
            other => other,
        };
        tab.content = back;
        tab.restore_address();
        if back == Content::Settings && self.settings.is_none() {
            self.show_settings(OpenAt::Menu);
        }
        self.set_focus(Focus::Page)
    }
}

impl App {
    /// Starts the page test of downloads (`check_downloads.rs`): a server of its own on the
    /// loopback address, whose page is the first the window loads, and the folder the files go
    /// to, which the command line gave.
    pub(super) fn start_downloads_check(&mut self) -> Result<(), String> {
        let folder = self
            .options
            .downloads_folder
            .clone()
            .ok_or("the page test of downloads needs a folder for the files")?;
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("the folder of the files could not be made: {error}"))?;
        // A run starts from nothing: what an earlier run left of its file, and of its list, is
        // taken away, so that the file has its own name.
        for name in [
            check_downloads::FILE_NAME.to_string(),
            format!("{}.part", check_downloads::FILE_NAME),
        ] {
            let _ = std::fs::remove_file(folder.join(name));
        }
        self.downloads.clear();
        let server = check_downloads::serve()
            .map_err(|error| format!("the server of the test could not start: {error}"))?;
        self.script = Some(Script::downloads(
            server.clone(),
            folder,
            self.options.screenshot.clone(),
        ));
        self.options.address = Some(server.page);
        Ok(())
    }

    /// What the window says of downloads, for the page test.
    pub(super) fn downloads_facts(&self) -> check_downloads::Facts {
        let bar = self.downloads_bar();
        let page = self.downloads_screen();
        check_downloads::Facts {
            title: self.tabs.active().page.title.clone(),
            button: bar.is_some(),
            panel_open: bar.as_ref().is_some_and(|bar| bar.panel.is_some()),
            panel_rows: bar
                .as_ref()
                .and_then(|bar| bar.panel.as_ref())
                .map_or(0, |panel| panel.rows.len()),
            on_page: page.is_some(),
            page_rows: page.as_ref().map_or(0, |page| page.rows.len()),
            rows: self
                .downloads
                .list
                .all()
                .map(|row| check_downloads::RowFact {
                    name: row.name.clone(),
                    finished: row.state == crate::download::State::Finished,
                    received: row.received,
                })
                .collect(),
            button_name: bar.map(|bar| bar.name),
            focus: Some(self.access_state().focus),
            field_is_page: {
                let tab = self.tabs.active();
                !tab.address_edited && tab.page.url.as_deref() == Some(tab.address.as_str())
            },
        }
    }
}
