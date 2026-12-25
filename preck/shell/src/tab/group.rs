// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Groups of tabs (`docs/design/ux/tab-groups.md`, rules GR1, GR2 and GR6 to GR10).
//!
//! The tabs of a group stand side by side in the list, and the shown tab is never in a folded
//! group: every change here keeps both. A change that moves tabs answers the moves, each the
//! place a tab was in and the place it took, so that the engine's pages can follow.

use super::{Tab, TabId, Tabs};
use crate::strings;

/// The number of a group of tabs: it is never given to another group of the window.
pub type GroupId = u32;

/// A tab that moved: the place it was in and the place it took.
pub type Move = (usize, usize);

/// The most characters a group's name has (rule GR2).
pub const NAME_MOST: usize = 64;

/// The six colours of a group (rule GR2), in the order of the group's menu.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Colour {
    Blue,
    Green,
    Orange,
    Purple,
    Pink,
    Teal,
}

impl Colour {
    pub const ALL: [Colour; 6] = [
        Colour::Blue,
        Colour::Green,
        Colour::Orange,
        Colour::Purple,
        Colour::Pink,
        Colour::Teal,
    ];

    /// The order in which new groups take the colours.
    const NEW: [Colour; 6] = [
        Colour::Blue,
        Colour::Orange,
        Colour::Green,
        Colour::Purple,
        Colour::Pink,
        Colour::Teal,
    ];

    /// The colour's name in words.
    pub fn word(self) -> &'static str {
        match self {
            Colour::Blue => strings::GROUP_BLUE,
            Colour::Green => strings::GROUP_GREEN,
            Colour::Orange => strings::GROUP_ORANGE,
            Colour::Purple => strings::GROUP_PURPLE,
            Colour::Pink => strings::GROUP_PINK,
            Colour::Teal => strings::GROUP_TEAL,
        }
    }
}

/// A group of tabs: what it is called and how it looks. Which tabs are in it is said by the tabs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    pub colour: Colour,
    pub folded: bool,
}

impl Group {
    /// What stands on the group's label: its name, or its colour's name when it has none.
    pub fn label(&self) -> &str {
        if self.name.is_empty() {
            self.colour.word()
        } else {
            &self.name
        }
    }
}

/// A name as a group keeps it: no tabs, line breaks or other control characters, and not longer
/// than [`NAME_MOST`].
pub fn clean_name(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}'))
        .take(NAME_MOST)
        .collect()
}

impl Tabs {
    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    fn group_mut(&mut self, id: GroupId) -> Option<&mut Group> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    /// The group of the tab in this place.
    fn group_at(&self, index: usize) -> Option<GroupId> {
        self.list.get(index).and_then(|tab| tab.group)
    }

    fn folded(&self, tab: &Tab) -> bool {
        tab.group
            .and_then(|id| self.group(id))
            .is_some_and(|group| group.folded)
    }

    /// The places of the tabs that are in sight: those in no folded group (rule GR9).
    pub(super) fn in_sight(&self) -> Vec<usize> {
        (0..self.list.len())
            .filter(|index| !self.folded(&self.list[*index]))
            .collect()
    }

    /// The first and the last place of the tabs of a group, if it has a tab.
    pub fn span(&self, id: GroupId) -> Option<(usize, usize)> {
        let of = |tab: &Tab| tab.group == Some(id);
        Some((
            self.list.iter().position(of)?,
            self.list.iter().rposition(of)?,
        ))
    }

    /// Opens the group of the shown tab, if it is folded (rule GR9).
    pub(super) fn open_shown_group(&mut self) {
        if let Some(id) = self.active().group &&
            let Some(group) = self.group_mut(id)
        {
            group.folded = false;
        }
    }

    /// Forgets the groups that no tab is in (rule GR1).
    pub(super) fn drop_empty_groups(&mut self) {
        let list = &self.list;
        self.groups
            .retain(|group| list.iter().any(|tab| tab.group == Some(group.id)));
    }

    /// The group that a tab is in after it was put in this place (rule GR6): between two tabs of
    /// a group it joins it, beside a tab of its own group it stays, and anywhere else it is in
    /// none.
    pub(super) fn group_where_put(&self, index: usize) -> Option<GroupId> {
        let left = index.checked_sub(1).and_then(|at| self.group_at(at));
        let right = self.group_at(index + 1);
        if left.is_some() && left == right {
            return left;
        }
        self.group_at(index)
            .filter(|own| left == Some(*own) || right == Some(*own))
    }

    fn add_group(&mut self, name: &str, colour: Colour, folded: bool) -> GroupId {
        let id = self.next_group;
        self.next_group += 1;
        self.groups.push(Group {
            id,
            name: clean_name(name),
            colour,
            folded,
        });
        id
    }

    /// Makes a group of the tab in this place (rule GR3), with no name and a colour that no other
    /// group has, if there is one (rule GR2). A tab that was in a group leaves it first. Answers
    /// the group and the move, if the tab moved.
    pub fn new_group(&mut self, index: usize) -> Option<(GroupId, Option<Move>)> {
        let tab = self.list.get(index)?.id;
        let moved = self.remove_from_group(index);
        let index = self.place_of(tab)?;
        let colour = Colour::NEW
            .into_iter()
            .find(|colour| self.groups.iter().all(|group| group.colour != *colour))
            .unwrap_or(Colour::Blue);
        let id = self.add_group("", colour, false);
        self.list[index].group = Some(id);
        Some((id, moved))
    }

    /// Puts the tab in this place at the end of a group (rule GR3). The shown tab opens a folded
    /// group (rule GR9). Answers the move, if the tab moved.
    pub fn add_to_group(&mut self, index: usize, id: GroupId) -> Option<Move> {
        if index >= self.list.len() || self.group_at(index) == Some(id) {
            return None;
        }
        let (_, last) = self.span(id)?;
        let to = if index < last { last } else { last + 1 };
        self.list[index].group = Some(id);
        let moved = self.shift(index, to).then_some((index, to));
        self.drop_empty_groups();
        self.open_shown_group();
        moved
    }

    /// Takes the tab in this place out of its group and puts it just after the group (rule GR3).
    pub fn remove_from_group(&mut self, index: usize) -> Option<Move> {
        let (_, last) = self.span(self.group_at(index)?)?;
        self.list[index].group = None;
        let moved = self.shift(index, last).then_some((index, last));
        self.drop_empty_groups();
        moved
    }

    /// Puts the tab in the place `from` into the place `to` and into `group`, as a drag does
    /// (rules GR5 and GR6). The caller keeps the tabs of a group side by side. Answers the move,
    /// if the tab moved.
    pub fn put(&mut self, from: usize, to: usize, group: Option<GroupId>) -> Option<Move> {
        if from >= self.list.len() || to >= self.list.len() {
            return None;
        }
        let moved = self.shift(from, to).then_some((from, to));
        self.list[to].group = group;
        self.drop_empty_groups();
        self.open_shown_group();
        moved
    }

    /// Puts a dragged tab back into the place it was picked up from, and into the group it was
    /// in, which is made again if the drag had taken its last tab away (rule GR5). A tab that was
    /// closed during the drag has moved the old place: the tab still does not end up inside a
    /// group that is not its own, nor away from the rest of its group.
    pub fn put_home(&mut self, from: usize, to: usize, group: Option<Group>) -> Option<Move> {
        let id = group.as_ref().map(|group| group.id);
        if let Some(group) = group &&
            self.group(group.id).is_none()
        {
            self.groups.push(group);
        }
        let moved = self.put_back(from, to, id);
        self.drop_empty_groups();
        moved
    }

    /// The tabs stay, the group goes (rule GR4).
    pub fn ungroup(&mut self, id: GroupId) {
        for tab in &mut self.list {
            if tab.group == Some(id) {
                tab.group = None;
            }
        }
        self.drop_empty_groups();
    }

    pub fn rename_group(&mut self, id: GroupId, name: &str) {
        if let Some(group) = self.group_mut(id) {
            group.name = clean_name(name);
        }
    }

    pub fn colour_group(&mut self, id: GroupId, colour: Colour) {
        if let Some(group) = self.group_mut(id) {
            group.colour = colour;
        }
    }

    /// Moves the tab in this place one step to the left (`by` is -1) or the right (`by` is 1), as
    /// the keys do (rules TB7 and GR6): at the edge of its group a tab first leaves it without
    /// changing place, beside an open group it first joins it without changing place, and a
    /// folded group is passed over whole. Answers the move, if the tab moved.
    pub fn step(&mut self, index: usize, by: isize) -> Option<Move> {
        let own = self.list.get(index)?.group;
        let next = index
            .checked_add_signed(by)
            .filter(|next| *next < self.list.len());
        let other = next.and_then(|next| self.group_at(next));
        if own.is_some() && other != own {
            self.list[index].group = None;
            self.drop_empty_groups();
            return None;
        }
        let mut to = next?;
        if own.is_none() &&
            let Some(id) = other
        {
            if !self.group(id)?.folded {
                self.list[index].group = Some(id);
                return None;
            }
            let (first, last) = self.span(id)?;
            to = if by < 0 { first } else { last };
        }
        self.shift(index, to).then_some((index, to))
    }

    /// Moves a whole group one step (rule GR7): past one tab, or past another group whole.
    pub fn move_group(&mut self, id: GroupId, by: isize) -> Vec<Move> {
        let Some((first, last)) = self.span(id) else {
            return Vec::new();
        };
        let next = if by < 0 {
            first.checked_sub(1)
        } else {
            Some(last + 1).filter(|next| *next < self.list.len())
        };
        let Some(next) = next else {
            return Vec::new();
        };
        let past = match self.group_at(next).and_then(|other| self.span(other)) {
            Some((start, end)) => end - start + 1,
            None => 1,
        };
        // What is passed is moved to the other side of the group, one tab at a time, in the
        // order it has.
        (0..past)
            .map(|at| {
                let (from, to) = if by < 0 {
                    (first - past, last)
                } else {
                    (last + 1 + at, first + at)
                };
                self.shift(from, to);
                (from, to)
            })
            .collect()
    }

    /// Folds or opens a group (rule GR8). When the shown tab is in the group that folds, the
    /// answer has the place of the tab that is to be shown in its stead, which the caller must
    /// show at once (rule GR9). `Err` when every tab in sight is in the group: it does not fold.
    pub fn toggle_folded(&mut self, id: GroupId) -> Result<Option<usize>, EveryTab> {
        let Some(folded) = self.group(id).map(|group| group.folded) else {
            return Ok(None);
        };
        let mut show = None;
        if !folded && self.active().group == Some(id) {
            show = Some(
                self.in_sight()
                    .into_iter()
                    .find(|index| self.group_at(*index) != Some(id))
                    .ok_or(EveryTab)?,
            );
        }
        if let Some(group) = self.group_mut(id) {
            group.folded = !folded;
        }
        Ok(show)
    }

    /// Puts the tab in this place, one that was closed and has been opened again after the last,
    /// where it was (rules TB8 and GR10): back into its group if that is still there, and into
    /// no group, and not between the tabs of one, if it is gone. Answers the move, if the tab
    /// moved.
    pub fn put_back(&mut self, index: usize, place: usize, group: Option<GroupId>) -> Option<Move> {
        let tab = self.list.get_mut(index)?;
        let group = group.filter(|id| self.groups.iter().any(|group| group.id == *id));
        tab.group = None;
        let mut to = place.min(self.list.len() - 1);
        if let Some(id) = group &&
            let Some((first, last)) = self.span(id)
        {
            to = to.clamp(first, last + 1);
        }
        let moved = self.shift(index, to).then_some((index, to));
        self.list[to].group = group;
        // Between two tabs of another group: just after that group.
        let around = to.checked_sub(1).and_then(|at| self.group_at(at));
        if around != group &&
            around == self.group_at(to + 1) &&
            let Some((_, last)) = around.and_then(|id| self.span(id))
        {
            self.shift(to, last);
            self.open_shown_group();
            return (index != last).then_some((index, last));
        }
        self.open_shown_group();
        moved
    }

    /// Makes the groups of the tabs of last time, when all their tabs are open again (rule GR11).
    /// `tabs` says for each tab in the list which of `groups` it is in. The group of the shown
    /// tab is opened.
    pub fn restore_groups(&mut self, groups: &[(String, Colour, bool)], tabs: &[Option<usize>]) {
        let ids: Vec<GroupId> = groups
            .iter()
            .map(|(name, colour, folded)| self.add_group(name, *colour, *folded))
            .collect();
        for (tab, group) in self.list.iter_mut().zip(tabs) {
            tab.group = group.and_then(|at| ids.get(at).copied());
        }
        self.drop_empty_groups();
        self.open_shown_group();
    }

    /// How a group closes (rules TB5 and GR4): the place of the tab to show first, when the
    /// shown tab is in the group and a tab is not, and then the tabs to close, in order. A tab
    /// of the group is never shown on the way, which would load one that was not loaded; when
    /// every tab is in the group, the shown one is last, and closing it closes the window.
    pub fn closing(&self, id: GroupId) -> (Option<usize>, Vec<TabId>) {
        let mut tabs = self.tabs_of(id);
        let shown = self.active().id;
        let Some((first, last)) = self.span(id).filter(|_| tabs.contains(&shown)) else {
            return (None, tabs);
        };
        let outside = |index: &usize| !(first..=last).contains(index);
        let sight = self.in_sight();
        // The one to the right, or else the one to the left, those in sight before others.
        let next = sight
            .iter()
            .copied()
            .find(|index| *index > last)
            .or_else(|| sight.iter().copied().rfind(outside))
            .or_else(|| (last + 1 < self.list.len()).then_some(last + 1))
            .or_else(|| first.checked_sub(1));
        if next.is_none() {
            tabs.retain(|tab| *tab != shown);
            tabs.push(shown);
        }
        (next, tabs)
    }

    /// The tabs of a group, by number (rule GR4, "Close group").
    pub fn tabs_of(&self, id: GroupId) -> Vec<TabId> {
        self.list
            .iter()
            .filter(|tab| tab.group == Some(id))
            .map(|tab| tab.id)
            .collect()
    }
}

/// A group that cannot fold, because no tab outside it is in sight (rule GR8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EveryTab;

#[cfg(test)]
mod tests;
