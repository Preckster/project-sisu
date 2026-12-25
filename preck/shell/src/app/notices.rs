// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pages of the window's own that tell of a failure, and the line under the toolbar.

use super::*;

impl App {
    /// The page of ours that stands in the place of the engine's page for a failed load, if the
    /// tab shows one: the engine's own page for it stays behind, hidden, as its blank page does
    /// behind the new tab page.
    pub(super) fn ours(&self) -> Option<notice::Screen> {
        let tab = self.tabs.active();
        if tab.content == Content::Web {
            self.notice.screen(&tab.page)
        } else {
            None
        }
    }

    /// Presses a button of the page of ours that stands in the place of the engine's page (a
    /// press with the keyboard, the mouse or an assistive tool).
    pub(super) fn notice_press(&mut self, index: usize) -> Task<Message> {
        let Some(screen) = self.ours() else {
            return Task::none();
        };
        // The page of a failure can stand a moment longer than its address is the tab's.
        let page = &self.tabs.active().page;
        let address = match &page.failure {
            Some(failure) if page.crashed.is_none() => failure.address.clone(),
            _ => page.url.clone().unwrap_or_default(),
        };
        match self.notice.press(&screen, index, &address) {
            // "Details" and "More" open in place, and the keyboard stays on the button (NK3).
            NoticePressed::Nothing => Task::none(),
            // The page is asked for again, as Reload asks. The keyboard goes to the page, which
            // is where it is when a page is loading; a page of ours that comes back again takes
            // it to its first button.
            NoticePressed::TryAgain => {
                if let Some(engine) = &self.engine {
                    engine.reload();
                }
                self.set_focus(Focus::Page)
            },
            NoticePressed::GoBack => {
                if self.tabs.active().page.can_go_back {
                    if let Some(engine) = &self.engine {
                        engine.go_back();
                    }
                    return self.set_focus(Focus::Page);
                }
                // A tab with no earlier page shows the page that a new tab starts with. The engine
                // stays on the address that failed, behind it, as it stays on its blank page.
                let opened = start_page::open(StartPage::NewTab);
                let tab = self.tabs.active_mut();
                tab.content = Content::Start(StartPage::NewTab);
                tab.address = opened.address;
                tab.address_edited = false;
                tab.notice = None;
                self.set_focus(Focus::Address)
            },
            NoticePressed::Report => self.open_report(report_rules::Kind::Site),
            NoticePressed::Load(url) => {
                let tab = self.tabs.active_mut();
                tab.address = crate::address::shown_address(url.as_str());
                tab.address_edited = false;
                tab.notice = None;
                if let Some(engine) = &self.engine {
                    engine.load(url);
                }
                self.set_focus(Focus::Page)
            },
        }
    }

    /// Presses a button of the line under the toolbar.
    pub(super) fn line_press(&mut self, index: usize) -> Task<Message> {
        match self.notice.press_line(&self.line_host(), index) {
            LinePressed::Nothing => Task::none(),
            // The address goes on the clipboard, and the line says "Copied." (NM9). The keyboard
            // stays on the button.
            LinePressed::Copy(address) => iced::clipboard::write(address),
            // A button that is gone cannot keep the keyboard: it goes to the page (NK5).
            LinePressed::Closed => self.set_focus(Focus::Page),
        }
    }

    /// Opens a pinned site of the new tab page, as if its address had been typed.
    pub(super) fn open_site(&mut self, index: usize) -> Task<Message> {
        if let Some(site) = self.pinned.get(index) {
            self.tabs.active_mut().address = site.address.clone();
            return self.submit_address();
        }
        Task::none()
    }
}
