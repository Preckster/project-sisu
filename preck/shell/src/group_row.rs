// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the labels, the tabs and the bands of the groups are in the row of tabs (rules TB2 of
//! `docs/design/ux/tabs.md` and GR12 of `docs/design/ux/tab-groups.md`).
//!
//! The row is the tabs in sight and the labels of the groups. The labels are as wide as their
//! words; the tabs share what is left, between a least and a most width. When they would be
//! narrower than the least, they keep it and the row scrolls. Each thing stands in a cell: its
//! face and the room beside it. The cells touch, so every point of the row is in one. An open
//! group has a band behind its label and its tabs. This file has the sums and no window.

use crate::tab::group::GroupId;

/// What stands in the row, left to right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    /// The label of a group, with the width of its face.
    Label {
        group: GroupId,
        width: f32,
        folded: bool,
    },
    /// A tab in sight, by its place in the list, and the group it is in.
    Tab {
        index: usize,
        group: Option<GroupId>,
    },
}

impl Entry {
    /// The open group whose band this stands on.
    fn band(&self) -> Option<GroupId> {
        match *self {
            Entry::Label {
                group,
                folded: false,
                ..
            } => Some(group),
            Entry::Label { .. } => None,
            Entry::Tab { group, .. } => group,
        }
    }
}

/// The room and the sizes that the row is laid out with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The width that the row has, without the button that opens a tab.
    pub room: f32,
    /// The room round a face, on each side, outside the groups: the ring is drawn in it.
    pub pad: f32,
    /// The room between a band's edge and what is on it, and between two things on it.
    pub inside: f32,
    /// The least and the most that the face of a tab is wide.
    pub least: f32,
    pub most: f32,
}

/// Something of the row, placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub entry: Entry,
    /// The cell, from the left edge of the whole row.
    pub left: f32,
    pub right: f32,
    /// The left edge of the face, and its width.
    pub x: f32,
    pub width: f32,
}

/// The band of an open group, from edge to edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub group: GroupId,
    pub left: f32,
    pub right: f32,
}

/// What a point of the row is in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hit {
    Tab(usize),
    Label(GroupId),
}

/// The row, laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub items: Vec<Placed>,
    pub bands: Vec<Band>,
    /// The width of the face of each tab.
    pub tab_width: f32,
    content: f32,
    room: f32,
}

impl Strip {
    pub fn new(entries: &[Entry], sizes: Sizes) -> Strip {
        let Sizes {
            room,
            pad,
            inside,
            least,
            most,
        } = sizes;
        // The room left of a face and right of it.
        let beside: Vec<(f32, f32)> = (0..entries.len())
            .map(|at| {
                let band = entries[at].band();
                if band.is_none() {
                    return (pad, pad);
                }
                let first = at == 0 || entries[at - 1].band() != band;
                let last = entries.get(at + 1).and_then(Entry::band) != band;
                (
                    if first { pad + inside } else { inside },
                    if last { inside + pad } else { 0.0 },
                )
            })
            .collect();
        let tabs = entries
            .iter()
            .filter(|entry| matches!(entry, Entry::Tab { .. }))
            .count();
        let taken: f32 = beside.iter().map(|(left, right)| left + right).sum::<f32>() +
            entries
                .iter()
                .map(|entry| match entry {
                    Entry::Label { width, .. } => *width,
                    Entry::Tab { .. } => 0.0,
                })
                .sum::<f32>();
        let tab_width = if tabs == 0 {
            most
        } else {
            ((room - taken) / tabs as f32).clamp(least, most)
        };

        let mut items = Vec::with_capacity(entries.len());
        let mut bands: Vec<Band> = Vec::new();
        let mut at = 0.0;
        for (entry, (before, after)) in entries.iter().zip(beside) {
            let width = match entry {
                Entry::Label { width, .. } => *width,
                Entry::Tab { .. } => tab_width,
            };
            let placed = Placed {
                entry: *entry,
                left: at,
                x: at + before,
                width,
                right: at + before + width + after,
            };
            if let Some(group) = entry.band() {
                let right = placed.x + width + inside;
                match bands.last_mut() {
                    Some(band) if band.group == group => band.right = right,
                    _ => bands.push(Band {
                        group,
                        left: placed.x - inside,
                        right,
                    }),
                }
            }
            at = placed.right;
            items.push(placed);
        }
        Strip {
            items,
            bands,
            tab_width,
            content: at,
            room,
        }
    }

    /// The width that the row has.
    pub fn room(&self) -> f32 {
        self.room
    }

    /// How wide all of it is.
    pub fn content_width(&self) -> f32 {
        self.content
    }

    /// How much of the room it takes: all of it, once the row is full. The button that opens a
    /// tab stands after this (rule TB1).
    pub fn seen_width(&self) -> f32 {
        self.content.min(self.room)
    }

    /// Whether the row is wider than the room, so that it scrolls.
    pub fn scrolls(&self) -> bool {
        self.content > self.room + 0.5
    }

    /// The farthest that the row scrolls.
    pub fn farthest(&self) -> f32 {
        (self.content - self.room).max(0.0)
    }

    fn placed_at(&self, at: f32) -> Option<&Placed> {
        self.items
            .iter()
            .find(|placed| at >= placed.left && at < placed.right)
    }

    /// What is under a point `x` pixels from the left edge of the row as it is seen, when the row
    /// has been scrolled by `scroll`. Past the last thing there is nothing.
    pub fn hit(&self, x: f32, scroll: f32) -> Option<Hit> {
        self.placed_at(x + scroll).map(|placed| match placed.entry {
            Entry::Label { group, .. } => Hit::Label(group),
            Entry::Tab { index, .. } => Hit::Tab(index),
        })
    }

    /// The place in the list that the tab in the place `from`, dragged to `x`, takes: that of
    /// the tab under the pointer, or of the nearest one past either end. Over the label of an
    /// open group it stays where it is. A folded group is passed whole: `span` answers the
    /// first and the last place of its tabs.
    pub fn place_at(
        &self,
        x: f32,
        scroll: f32,
        from: usize,
        span: impl Fn(GroupId) -> Option<(usize, usize)>,
    ) -> usize {
        let at = (x + scroll).max(0.0);
        let Some(placed) = self.placed_at(at).or(self.items.last()) else {
            return from;
        };
        match placed.entry {
            Entry::Tab { index, .. } => index,
            Entry::Label {
                group,
                folded: true,
                ..
            } => match span(group) {
                Some((first, last)) if from < first => last,
                Some((first, last)) if from > last => first,
                _ => from,
            },
            Entry::Label { .. } => from,
        }
    }

    /// How far to scroll to have a thing in view, moving as little as possible from where the
    /// row is now.
    pub fn reveal(&self, hit: Hit, scroll: f32) -> f32 {
        let found = self.items.iter().find(|placed| match placed.entry {
            Entry::Label { group, .. } => hit == Hit::Label(group),
            Entry::Tab { index, .. } => hit == Hit::Tab(index),
        });
        let Some(placed) = found else {
            return scroll.clamp(0.0, self.farthest());
        };
        let wanted = if placed.left < scroll {
            placed.left
        } else if placed.right > scroll + self.room {
            placed.right - self.room
        } else {
            scroll
        };
        wanted.clamp(0.0, self.farthest())
    }
}

/// What stands in the row, from the group of each tab in the list. `label` answers the width of
/// a group's label and whether the group is folded; the tabs of a folded group are not in sight.
pub fn entries(
    tabs: impl Iterator<Item = Option<GroupId>>,
    label: impl Fn(GroupId) -> Option<(f32, bool)>,
) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut before = None;
    for (index, group) in tabs.enumerate() {
        let found = group.and_then(|group| Some((group, label(group)?)));
        if let Some((group, (width, folded))) = found &&
            before != Some(group)
        {
            entries.push(Entry::Label {
                group,
                width,
                folded,
            });
        }
        before = group;
        if !found.is_some_and(|(_, (_, folded))| folded) {
            entries.push(Entry::Tab {
                index,
                group: found.map(|(group, _)| group),
            });
        }
    }
    entries
}

/// What a folded label says: the name, and the number of the tabs. `cut` shortens the name to
/// the room that the number leaves, so that the number is never cut off (rule GR12).
pub fn label_words(
    name: &str,
    folded: Option<usize>,
    cut: impl FnOnce(&str, &str) -> String,
) -> String {
    let count = folded.map_or_else(String::new, |count| format!(" {count}"));
    format!("{}{count}", cut(name, &count))
}

#[cfg(test)]
mod tests;
