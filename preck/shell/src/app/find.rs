// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window does with the find bar (`docs/design/ux/find-and-zoom.md`, rules FP1 to FP9):
//! opening it, typing into it, stepping through the matches, closing it, and drawing it.
//!
//! The bar as a machine ([`crate::find::bar::Bar`]) and the script that searches the page
//! ([`crate::find::script`]) have no window in them. This file is the glue: it sends the machine's
//! questions to the engine, gives the machine the answers, keeps the keyboard where the rules say,
//! and draws the row between the line and the page.

use iced::widget::column;

use super::view::icon_button;
use super::*;
use crate::find::Ask;
use crate::find::bar::Bar;
use crate::icons::{Icon, Picture};
use crate::toolbar::{FindShape, find_shape};

/// The id of the text field in Iced, so that the keyboard can be given to it.
pub(super) const FIELD_ID: &str = "find-field";
/// The id of the row, for the place the tree reports.
const BAR_ID: &str = "find-bar";
/// How wide the field and the count are drawn.
const FIELD_WIDTH: f32 = look::FIND_FIELD_WIDTH;
const COUNT_WIDTH: f32 = look::FIND_COUNT_WIDTH;

/// What the window keeps of the find bar.
#[derive(Default)]
pub(super) struct FindState {
    pub(super) bar: Bar,
    /// The tab and the page it showed when the bar was opened, without the part after `#`. The
    /// bar belongs to the window, not to a tab (rule FP8): it closes when another tab is shown
    /// and when the tab goes to another document.
    at: Option<(TabId, Option<String>)>,
}

/// The address without what comes after a `#`: a jump inside the page is the same document.
fn without_fragment(address: &Option<String>) -> Option<String> {
    address
        .as_deref()
        .map(|address| address.split('#').next().unwrap_or(address).to_owned())
}

impl App {
    /// Whether the page that is shown is one the engine can search: a page of the web, and not
    /// one of the window's own pages, which Iced draws and the engine knows nothing of.
    pub(super) fn page_can_be_searched(&self) -> bool {
        self.engine.is_some() && self.tabs.active().content == Content::Web && self.ours().is_none()
    }

    /// Sends a question of the bar to the engine, if there is one.
    fn find_ask(&self, ask: Option<Ask>) {
        if let (Some(ask), Some(engine)) = (ask, &self.engine) {
            engine.find(&ask);
        }
    }

    /// Remembers which page the bar was opened on (rule FP8).
    fn find_remember_page(&mut self) {
        let tab = self.tabs.active();
        self.find.at = Some((tab.id, without_fragment(&tab.page.url)));
    }

    /// Ctrl+F (rule FP1): the bar opens, with the keyboard in its field and the text of the last
    /// time selected; if it is open already, the keyboard goes to the field.
    pub(super) fn find_open(&mut self) -> Task<Message> {
        if !self.page_can_be_searched() {
            return Task::none();
        }
        self.site.close_panel();
        if !self.find.bar.is_open() {
            let ask = self.find.bar.open();
            self.find_ask(ask);
            self.find_remember_page();
        }
        self.set_focus(Focus::Find)
    }

    /// The next match or the previous one (rule FP5). With the bar closed it opens, and the
    /// keyboard goes to its field; with it open the keyboard stays where it is.
    pub(super) fn find_step(&mut self, forward: bool) -> Task<Message> {
        if !self.page_can_be_searched() {
            return Task::none();
        }
        let was_open = self.find.bar.is_open();
        let ask = self.find.bar.step(forward);
        self.find_ask(ask);
        if was_open {
            return Task::none();
        }
        self.site.close_panel();
        self.find_remember_page();
        self.set_focus(Focus::Find)
    }

    /// Closes the bar, and the keyboard goes to the page (rule FP6). The match stays selected.
    pub(super) fn find_close(&mut self) -> Task<Message> {
        if !self.find.bar.is_open() {
            return Task::none();
        }
        self.find.bar.close();
        self.find.at = None;
        if matches!(
            self.focus,
            Focus::Find |
                Focus::Button(Command::FindPrevious | Command::FindNext | Command::FindClose)
        ) {
            self.set_focus(Focus::Page)
        } else {
            Task::none()
        }
    }

    /// The text of the field was changed: the page is searched again, from the top (rule FP5).
    pub(super) fn find_edited(&mut self, text: String) -> Task<Message> {
        let ask = self.find.bar.edit(text);
        self.find_ask(ask);
        Task::none()
    }

    /// The keys that the field of the bar has for itself (rules FP5 and FP6): Enter goes to the
    /// next match, Shift+Enter to the previous, and Escape closes the bar.
    pub(super) fn find_key(&mut self, shortcut: Shortcut) -> Option<Task<Message>> {
        if self.focus != Focus::Find || shortcut.ctrl || shortcut.alt {
            return None;
        }
        match (shortcut.shift, shortcut.key) {
            (false, Key::Enter) => Some(self.find_step(true)),
            (true, Key::Enter) => Some(self.find_step(false)),
            (false, Key::Escape) => Some(self.find_close()),
            _ => None,
        }
    }

    /// Whether Iced's field has the keyboard now, after a click: the window's own idea of where
    /// the keyboard is follows (as for the address field).
    pub(super) fn find_probe(&self) -> Task<Message> {
        if self.find.bar.is_open() {
            operation::is_focused(FIELD_ID).map(Message::FindFocused)
        } else {
            Task::none()
        }
    }

    /// The answer to [`App::find_probe`].
    pub(super) fn find_focused(&mut self, focused: bool) {
        if focused && self.find.bar.is_open() {
            self.site.close_panel();
            self.focus = Focus::Find;
        } else if !focused && self.focus == Focus::Find {
            self.focus = Focus::Page;
        }
    }

    /// Takes what the page answered, and closes the bar when the tab shows another tab or another
    /// document (rule FP8). Called after every message.
    pub(super) fn find_follow(&mut self) {
        if let Some(engine) = &self.engine {
            for (id, answer) in engine.take_found() {
                self.find.bar.arrived(id, answer);
            }
        }
        if !self.find.bar.is_open() {
            return;
        }
        let tab = self.tabs.active();
        let now = (tab.id, without_fragment(&tab.page.url));
        if self.find.at.as_ref() != Some(&now) {
            self.find.bar.close();
            self.find.at = None;
        }
    }

    /// The parts of the bar whose place the tree reports, with the id each has in Iced.
    pub(super) fn find_parts(&self, state: &access::State) -> Vec<(widget::Id, Part)> {
        let mut parts = Vec::new();
        if state.find.is_some() {
            parts.push((widget::Id::new(BAR_ID), Part::Find));
            parts.push((widget::Id::new(FIELD_ID), Part::FindField));
            for command in [Command::FindPrevious, Command::FindNext, Command::FindClose] {
                parts.push((widget::Id::new(command.name()), Part::FindButton(command)));
            }
        }
        if state.zoom.is_some() {
            parts.push((widget::Id::new(super::zoom::INDICATOR_ID), Part::Zoom));
        }
        parts
    }

    /// The row between the line and the page, while the bar is open (rules FP2 and FP3).
    pub(super) fn find_row<'a>(&'a self, state: &access::State) -> Option<Element<'a, Message>> {
        let facts = state.find.as_ref()?;
        Some(find_bar(
            self.paint,
            facts,
            state.focus,
            [Command::FindPrevious, Command::FindNext, Command::FindClose]
                .map(|command| state.enabled(command)),
            self.window_width,
            self.pixel_scale(),
        ))
    }
}

/// The bar: the field, the count and the three buttons, in the shape that fits a window of
/// `window_width` logical pixels (rule FP3). `enabled` says it of "Previous match", "Next match"
/// and "Close find bar".
fn find_bar<'a>(
    paint: Paint,
    facts: &crate::find::Facts,
    focus: Focus,
    enabled: [bool; 3],
    window_width: f32,
    scale: f32,
) -> Element<'a, Message> {
    let shape = find_shape(window_width);
    // Iced does not apply a greatest width to what fills a row, so where the row has the room
    // the field is given its width. Below that it takes what is left.
    let field_width = if window_width < look::FIND_FIELD_FULL_FROM {
        Fill
    } else {
        iced::Length::Fixed(FIELD_WIDTH)
    };
    let field = field_ring(
        paint,
        text_input(strings::find::PLACEHOLDER, &facts.query)
            .id(widget::Id::new(FIELD_ID))
            .on_input(Message::FindEdited)
            .size(look::TEXT)
            .padding(look::GAP)
            .style(paint.field()),
        focus == Focus::Find,
    )
    .width(field_width);
    let count = text(facts.count.clone())
        .size(look::TEXT)
        .width(match shape {
            FindShape::Words => iced::Length::Fixed(COUNT_WIDTH),
            FindShape::Signs | FindShape::TwoRows => iced::Length::Shrink,
        });
    let buttons = [
        (Command::FindPrevious, Icon::PreviousMatch, enabled[0]),
        (Command::FindNext, Icon::NextMatch, enabled[1]),
        (Command::FindClose, Icon::CloseFind, enabled[2]),
    ]
    .map(|(command, icon, enabled)| {
        let focused = focus == Focus::Button(command);
        if shape == FindShape::Words {
            command_button(paint, command, enabled, focused)
        } else {
            // The sign stands for the words. The name in the accessibility tree and in the
            // tooltip stays the command's.
            icon_button(
                paint,
                command,
                Picture::new(icon, look::ICON_FIND, scale),
                enabled,
                focused,
            )
        }
    });
    let items = row![field, count]
        .spacing(look::BAR_GAP)
        .align_y(iced::Center);
    // Iced keeps the field's keyboard and cursor by its place in the tree, so the field is at
    // the same place in every shape: in the first row of a column.
    let items = if shape == FindShape::TwoRows {
        column![items, row(buttons).spacing(look::BAR_GAP)]
    } else {
        column![items.extend(buttons)]
    };
    container(items.spacing(look::GAP))
        .padding(iced::Padding {
            top: look::BAR_BLOCK,
            right: look::BAR_LEFT,
            bottom: look::BAR_BLOCK,
            left: look::BAR_LEFT,
        })
        .width(Fill)
        .id(widget::Id::new(BAR_ID))
        .into()
}

#[cfg(test)]
mod tests;
