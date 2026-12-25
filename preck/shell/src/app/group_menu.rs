// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window does with the menu of a group of tabs (rule GR4 of
//! `docs/design/ux/tab-groups.md`): opening it, the keys inside it, and what its controls do.
//! What is in it is [`crate::group_menu`]'s to say. It is kept, and closed, as the menu of a tab
//! is (`tab_menu.rs`).

use super::tab_menu::About;
use super::*;
use crate::group_menu::{GroupMenu, Stop};
use crate::group_row::Hit;
use crate::menu::Move as Step;
use crate::tab::group::GroupId;
use crate::{group_menu_view, strings};

impl App {
    /// The menu of a group, while one is open.
    pub(super) fn group_menu_data(&self) -> Option<GroupMenu> {
        let open = self.tab_menu?;
        match open.about {
            About::Group(group) if open.shown == self.tabs.active().id => {
                GroupMenu::new(&self.tabs, group)
            },
            _ => None,
        }
    }

    /// Opens the menu of a group. Opened from the keyboard it has the keyboard in the name, and
    /// with the pointer on nothing.
    pub(super) fn open_group_menu(&mut self, group: GroupId, from_keyboard: bool) -> Task<Message> {
        if self.tabs.group(group).is_none() {
            return Task::none();
        }
        self.keep_open(About::Group(group));
        let seen = self.reveal_in_row(Hit::Label(group));
        let here = from_keyboard.then_some(Stop::Name);
        seen.chain(self.set_focus(Focus::GroupMenu(here)))
    }

    /// The name was typed into, or set by an assistive tool: it takes effect at once.
    pub(super) fn group_named(&mut self, name: &str) -> Task<Message> {
        if let Some(menu) = self.group_menu_data() {
            self.tabs.rename_group(menu.group, name);
        }
        Task::none()
    }

    /// Whether Iced's field of the name has the keyboard now, after a click.
    pub(super) fn group_name_probe(&self) -> Task<Message> {
        if self.group_menu_data().is_some() {
            operation::is_focused(group_menu_view::NAME_ID).map(Message::GroupNameFocused)
        } else {
            Task::none()
        }
    }

    /// The answer to [`App::group_name_probe`].
    pub(super) fn group_name_focused(&mut self, focused: bool) {
        if self.group_menu_data().is_none() {
            return;
        }
        if focused {
            self.focus = Focus::GroupMenu(Some(Stop::Name));
        } else if self.focus == Focus::GroupMenu(Some(Stop::Name)) {
            self.focus = Focus::GroupMenu(None);
        }
    }

    /// A control was pressed: with the pointer, a key or an assistive tool.
    pub(super) fn group_menu_press(&mut self, stop: Stop) -> Task<Message> {
        let (Some(open), Some(menu)) = (self.tab_menu, self.group_menu_data()) else {
            return Task::none();
        };
        let id = menu.group;
        let Some(name) = self.tabs.group(id).map(|group| group.label().to_owned()) else {
            return Task::none();
        };
        match stop {
            Stop::Name => self.set_focus(Focus::GroupMenu(Some(Stop::Name))),
            // The menu stays, and so does the keyboard.
            Stop::Colour(colour) => {
                self.tabs.colour_group(id, colour);
                Task::none()
            },
            Stop::NewTab => {
                self.tab_menu = None;
                // A new tab has the keyboard in the address field (rule TB4).
                self.focus = Focus::Address;
                let count = self.tabs.len();
                let opened = self.open_tab(None, true);
                let joined = self.join_new_tab(count, id);
                opened.chain(joined)
            },
            Stop::Ungroup => {
                let first = self.tabs.span(id).map(|(first, _)| first);
                let back = match (self.before_tab_menu(open), first) {
                    // The label goes: the keyboard is on the first tab that was behind it.
                    (Focus::Group(group), Some(first)) if group == id => Focus::Tab(first),
                    (back, _) => back,
                };
                self.tab_menu = None;
                self.tabs.ungroup(id);
                self.tabs_said = Some(strings::group_ungrouped(&name));
                self.set_focus(back)
            },
            Stop::Close => self.close_group(id, &name),
        }
    }

    /// The tab that "New tab in group" has opened, if it did (`before` is how many tabs there
    /// were), goes to the group's end (rule GR10).
    pub(super) fn join_new_tab(&mut self, before: usize, id: GroupId) -> Task<Message> {
        if self.tabs.len() <= before {
            return Task::none();
        }
        let moved = self
            .tabs
            .add_to_group(self.tabs.active_index(), id)
            .map_or_else(Task::none, |(from, to)| self.follow_move(from, to));
        let seen = self.reveal_in_row(Hit::Tab(self.tabs.active_index()));
        Task::batch([moved, seen])
    }

    /// Closes the tabs of a group, each as if it were closed alone (rule GR4).
    fn close_group(&mut self, id: GroupId, name: &str) -> Task<Message> {
        let Some(open) = self.tab_menu else {
            return Task::none();
        };
        // A keyboard that was in the row goes to the shown tab.
        let in_row = matches!(open.back, Focus::Tab(_) | Focus::Group(_));
        let back = self.before_tab_menu(open);
        self.tab_menu = None;
        self.focus = back;
        let (show, tabs) = self.tabs.closing(id);
        let shown = self.tabs.active().id;
        let mut done = show.map_or_else(Task::none, |index| self.show_tab(index));
        for tab in tabs {
            if let Some(index) = self.tabs.place_of(tab) {
                done = done.chain(self.close_tab(index));
            }
        }
        self.tabs_said = Some(strings::group_closed(name));
        // Showing another tab has put the keyboard where the coming page wants it.
        let target = if in_row {
            Focus::Tab(self.tabs.active_index())
        } else if self.tabs.active().id != shown {
            self.focus
        } else {
            back
        };
        done.chain(self.set_focus(target))
    }

    /// The keys that the open menu of a group takes for itself. In the name the field has the
    /// keys that edit text.
    pub(super) fn group_menu_key(
        &mut self,
        menu: &GroupMenu,
        shortcut: Shortcut,
    ) -> Option<Task<Message>> {
        let Focus::GroupMenu(here) = self.access_state().focus else {
            return None;
        };
        if shortcut.ctrl || shortcut.alt {
            return None;
        }
        let named = here == Some(Stop::Name);
        let to = match (shortcut.shift, shortcut.key) {
            (_, Key::Home | Key::End | Key::Space | Key::Left | Key::Right | Key::Delete)
                if named =>
            {
                return Some(Task::none());
            },
            (false, Key::Down) => Step::Down,
            (false, Key::Up) => Step::Up,
            (false, Key::Home) => Step::First,
            (false, Key::End) => Step::Last,
            (false, Key::Tab) => Step::Tab,
            (true, Key::Tab) => Step::ShiftTab,
            // The name has taken effect as it was typed: Enter ends the menu.
            (false, Key::Enter) if named => return Some(self.close_tab_menu()),
            (false, Key::Enter | Key::Space) => {
                return Some(match here {
                    Some(stop) => self.group_menu_press(stop),
                    None => Task::none(),
                });
            },
            (false, Key::Escape) => return Some(self.close_tab_menu()),
            _ => return None,
        };
        let next = menu.step(here, to);
        let moved = self.set_focus(Focus::GroupMenu(next));
        // A menu that is taller than the window scrolls to what has the keyboard.
        Some(match next {
            Some(stop) => {
                let id = group_menu_view::stop_id(stop);
                moved.chain(widget::operate(reveal::Reveal::new(
                    id.clone(),
                    id,
                    widget::Id::new(group_menu_view::SCROLL_ID),
                )))
            },
            None => moved,
        })
    }
}

#[cfg(test)]
mod tests;
