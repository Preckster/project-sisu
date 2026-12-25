// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu of a group of tabs as data (rule GR4 of `docs/design/ux/tab-groups.md`): the name,
//! the colours and the entries, and where the keys take the keyboard among them.
//!
//! The window draws what [`GroupMenu::new`] makes and the accessibility tree is made from the
//! same. Nothing here knows about Iced or the engine.

use crate::menu::Move as Step;
use crate::tab::Tabs;
use crate::tab::group::{Colour, GroupId};

/// A control of the menu.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Stop {
    /// The field "Group name".
    Name,
    Colour(Colour),
    NewTab,
    Ungroup,
    Close,
}

/// The open menu of a group.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupMenu {
    /// The group that the menu is about.
    pub group: GroupId,
    /// The name as it is kept: empty for a group that is known by its colour.
    pub name: String,
    /// The colour that is marked.
    pub colour: Colour,
}

impl GroupMenu {
    /// The menu of a group; `None` when there is no such group.
    pub fn new(tabs: &Tabs, group: GroupId) -> Option<GroupMenu> {
        let found = tabs.group(group)?;
        Some(GroupMenu {
            group,
            name: found.name.clone(),
            colour: found.colour,
        })
    }

    /// The controls in the order drawn.
    pub fn stops(&self) -> Vec<Stop> {
        std::iter::once(Stop::Name)
            .chain(Colour::ALL.into_iter().map(Stop::Colour))
            .chain([Stop::NewTab, Stop::Ungroup, Stop::Close])
            .collect()
    }

    /// Where a key takes the keyboard from `here`, which is `None` when it is on no control (the
    /// menu was opened with the pointer). Down, Up and Tab come round.
    pub fn step(&self, here: Option<Stop>, to: Step) -> Option<Stop> {
        crate::tab_menu::step_in(&self.stops(), here, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> GroupMenu {
        let mut tabs = Tabs::default();
        let (group, _) = tabs.new_group(0).expect("a tab");
        GroupMenu::new(&tabs, group).expect("the group")
    }

    #[test]
    fn gr4_the_menu_has_the_name_the_six_colours_and_three_entries() {
        let menu = menu();
        assert_eq!((menu.name.as_str(), menu.colour), ("", Colour::Blue));
        assert_eq!(
            menu.stops(),
            [
                Stop::Name,
                Stop::Colour(Colour::Blue),
                Stop::Colour(Colour::Green),
                Stop::Colour(Colour::Orange),
                Stop::Colour(Colour::Purple),
                Stop::Colour(Colour::Pink),
                Stop::Colour(Colour::Teal),
                Stop::NewTab,
                Stop::Ungroup,
                Stop::Close,
            ]
        );
    }

    #[test]
    fn gr4_the_keys_come_round_and_a_group_that_is_gone_has_no_menu() {
        let menu = menu();
        assert_eq!(menu.step(None, Step::Down), Some(Stop::Name));
        assert_eq!(menu.step(Some(Stop::Name), Step::Up), Some(Stop::Close));
        assert_eq!(menu.step(Some(Stop::Close), Step::Tab), Some(Stop::Name));
        assert_eq!(GroupMenu::new(&Tabs::default(), menu.group), None);
    }
}
