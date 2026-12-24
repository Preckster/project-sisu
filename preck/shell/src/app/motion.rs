// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What comes and goes in the window, and how it is drawn on its way
//! (`docs/design/ux/motion.md`).

use iced::widget::container;

use super::*;
use crate::animate::{self, Origin};
use crate::motion;
use crate::surfaces::{self, Surface};

/// The keys of what goes start after those of what comes.
const GOING: u64 = 100;

/// What a thing that hangs in the window is doing.
#[derive(Clone, Copy)]
pub(super) enum Way {
    Coming,
    /// Closed, with the number under which it is kept.
    Going(u64),
}

impl App {
    /// Takes note of what is up, after a message.
    pub(super) fn follow_surfaces(&mut self) {
        let state = self.access_state();
        let up = surfaces::up(&state, self.suggestions.as_ref());
        self.surfaces
            .note(up, self.tabs.active().id, self.paint.motion());
    }

    /// `length`, or nothing with less motion.
    pub(super) fn length(&self, length: Duration) -> Duration {
        if self.paint.motion() {
            length
        } else {
            Duration::ZERO
        }
    }

    /// `content`, coming or going.
    pub(super) fn moving<'a>(
        &self,
        content: impl Into<Element<'a, Message>>,
        way: Way,
        from: Origin,
        kind: u64,
        come: Duration,
        go: Duration,
    ) -> Element<'a, Message> {
        match way {
            Way::Coming => animate::come(content, from, kind, self.length(come)),
            Way::Going(serial) => animate::go(
                content,
                from,
                GOING + serial,
                self.length(go),
                Message::Gone(serial),
            ),
        }
    }

    /// `content`, which hangs over the page, on its way.
    fn risen<'a>(
        &self,
        way: Way,
        kind: u64,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        self.moving(content, way, Origin::Above, kind, motion::COME, motion::GO)
    }

    /// A menu, a panel, a card or the suggestions, in its place over the page area. `focus` is
    /// where the keyboard is, for its ring; `inset` is the room from the edges of the page area.
    pub(super) fn hang(
        &self,
        surface: &Surface,
        focus: Focus,
        inset: iced::Padding,
        way: Way,
    ) -> Option<Element<'_, Message>> {
        let paint = self.paint;
        let scale = self.pixel_scale();
        let kind = surface.kind();
        let hung = match surface {
            // The panel hangs below the toolbar, at the right, under the button that opened it
            // (rule DL6).
            Surface::Downloads(screen) => container(self.risen(
                way,
                kind,
                download_view::panel(
                    paint,
                    screen,
                    match focus {
                        Focus::Download(index) => Some(index),
                        _ => None,
                    },
                    Message::DownloadsPanelPressed,
                ),
            ))
            .padding(look::GAP)
            .align_right(Fill)
            .align_top(Fill),
            // The panel hangs under the address field and does not stop the page (rules G3 and
            // BK11); a click on a line does what Enter would do with it.
            Surface::Suggestions(panel) => {
                let icons: Vec<_> = panel
                    .rows
                    .iter()
                    .map(|row| {
                        let place = self.tabs.place_of(row.tab?)?;
                        self.tabs.get(place)?.site_icon().cloned()
                    })
                    .collect();
                container(self.risen(
                    way,
                    kind,
                    suggest_view::panel(
                        paint,
                        panel,
                        &icons,
                        suggest_view::Place {
                            window_width: self.window_width,
                            scale,
                        },
                        Message::SuggestionPressed,
                        Message::Command(Command::GoToAddress),
                        Message::SuggestionsHeld,
                    ),
                ))
                .align_top(Fill)
            },
            // The panel hangs below the toolbar, and the button that opened it stays in view.
            Surface::Panel(open) => container(self.risen(
                way,
                kind,
                site_view::panel(paint, open, focus, Message::PanelPressed),
            ))
            .padding(look::GAP)
            .align_left(Fill)
            .align_top(Fill),
            // The question hangs from the site button, under the toolbar, and does not stop the
            // page: a click outside it reaches the page (rule PK9).
            Surface::Question(question) => container(self.risen(
                way,
                kind,
                question_view::card(
                    paint,
                    question,
                    focus,
                    Message::QuestionAnswer,
                    crate::toolbar::rows_are_stacked(self.window_width),
                ),
            ))
            .padding(look::GAP)
            .align_left(Fill)
            .align_top(Fill),
            // The card that shows a notification stands over the lower right corner of the page,
            // and does not stop the page: a click outside it reaches the page.
            Surface::Notification(shown) => container(self.risen(
                way,
                kind,
                notification_view::card(
                    paint,
                    shown,
                    focus == Focus::Notification,
                    Message::NotificationClose,
                ),
            ))
            .padding(look::GAP)
            .align_right(Fill)
            .align_bottom(Fill),
            // The menu hangs from its button at the right, below the toolbar, over the page and
            // whatever hangs over that (rule MN12).
            Surface::Menu(menu) => {
                // What hangs over the page is in from the window's edge.
                let width =
                    crate::menu::width(look::MENU_WIDTH, self.window_width, page_area::PAGE_INSET);
                container(self.risen(
                    way,
                    kind,
                    menu_view::menu(
                        paint,
                        menu,
                        match focus {
                            Focus::Menu(stop) => stop,
                            _ => None,
                        },
                        width,
                        scale,
                        Message::MenuPressed,
                        Message::InMenu,
                    ),
                ))
                .align_right(Fill)
                .align_top(Fill)
            },
            // These have places of their own in the window.
            Surface::TabMenu(_) | Surface::Find(_) | Surface::Sidebar(_) => return None,
        };
        Some(page_area::hung(hung, inset))
    }
}
