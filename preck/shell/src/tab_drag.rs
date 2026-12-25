// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a tab or a group that is dragged along the row goes (rules GR5 to GR7 of
//! `docs/design/ux/tab-groups.md`). It reads the row as `group_row.rs` laid it out and answers
//! one change at a time. It has no window in it.

use std::time::Duration;

use crate::group_row::{Entry, Hit, Placed, Strip};
use crate::tab::group::GroupId;

/// How long a dragged tab is held on another tab or a label before that one is marked.
pub const HOLD: Duration = Duration::from_millis(500);

/// What a dragged tab does where the pointer is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pull {
    /// It stays as it is.
    Stay,
    /// It takes this place in the list, in this group.
    Put {
        place: usize,
        group: Option<GroupId>,
    },
    /// It is on the middle half of another tab or of a label. Held there, it joins that.
    Onto(Hit),
}

/// Whether `at` is on the middle half of a face, or has passed into its far quarter, seen from
/// the side that the drag comes from.
fn part_of(placed: &Placed, at: f32, rightward: bool) -> (bool, bool) {
    let near = placed.x + placed.width / 4.0;
    let far = placed.x + placed.width * 3.0 / 4.0;
    let passed = if rightward { at >= far } else { at < near };
    (at >= near && at < far, passed)
}

fn band_holds(strip: &Strip, group: GroupId, at: f32) -> bool {
    strip
        .bands
        .iter()
        .any(|band| band.group == group && at >= band.left && at < band.right)
}

fn under(strip: &Strip, at: f32) -> Option<&Placed> {
    strip
        .items
        .iter()
        .find(|placed| at >= placed.left && at < placed.right)
        .or(strip.items.last())
}

/// What the tab in the place `from`, in the group `own`, does with the pointer at `at`, counted
/// from the left edge of the whole row. `span` answers the first and the last place of the tabs
/// of a group.
pub fn pull(
    strip: &Strip,
    at: f32,
    from: usize,
    own: Option<GroupId>,
    span: impl Fn(GroupId) -> Option<(usize, usize)>,
) -> Pull {
    let at = at.max(0.0);
    // Past the outer edge of its own band the tab leaves the group (rule GR6). It is then just
    // before or just after the group, and the next move of the pointer takes it on from there.
    if let Some(own) = own &&
        let Some(band) = strip.bands.iter().find(|band| band.group == own) &&
        (at < band.left || at >= band.right) &&
        let Some((first, last)) = span(own)
    {
        return Pull::Put {
            place: if at < band.left { first } else { last },
            group: None,
        };
    }
    let Some(placed) = under(strip, at) else {
        return Pull::Stay;
    };
    match placed.entry {
        Entry::Tab { index, .. } if index == from => Pull::Stay,
        Entry::Tab { index, group } => {
            let (middle, passed) = part_of(placed, at, index > from);
            if passed {
                Pull::Put {
                    place: index,
                    group: group.filter(|group| band_holds(strip, *group, at)),
                }
            } else if middle && (group.is_none() || group != own) {
                Pull::Onto(Hit::Tab(index))
            } else {
                Pull::Stay
            }
        },
        Entry::Label { group, folded, .. } => {
            let Some((first, last)) = span(group) else {
                return Pull::Stay;
            };
            // Its own label: the tab is the first of its group.
            if own == Some(group) {
                return if from == first {
                    Pull::Stay
                } else {
                    Pull::Put {
                        place: first,
                        group: own,
                    }
                };
            }
            let rightward = from < first;
            let (middle, passed) = part_of(placed, at, rightward);
            if passed {
                // A folded group is passed whole. An open one is entered between its label and
                // its first tab, from the left, and left behind to the left of the label.
                let place = match (rightward, folded) {
                    (true, true) => last,
                    (true, false) => first - 1,
                    (false, _) => first,
                };
                let group = (rightward && !folded).then_some(group);
                if place == from && group == own {
                    Pull::Stay
                } else {
                    Pull::Put { place, group }
                }
            } else if middle {
                Pull::Onto(Hit::Label(group))
            } else {
                Pull::Stay
            }
        },
    }
}

/// Which way the group whose label is dragged moves with the pointer at `at`: -1, 1 or not at
/// all. It moves when the pointer passes the middle of what stands beside it, which is a tab in
/// no group or another group whole (rule GR7).
pub fn group_step(strip: &Strip, at: f32, dragged: GroupId) -> isize {
    let of = |placed: &Placed| match placed.entry {
        Entry::Label { group, .. } => Some(group),
        Entry::Tab { group, .. } => group,
    };
    let middle = |placed: &Placed| match of(placed)
        .and_then(|group| strip.bands.iter().find(|band| band.group == group))
    {
        Some(band) => (band.left + band.right) / 2.0,
        None => placed.x + placed.width / 2.0,
    };
    let own = |placed: &Placed| of(placed) == Some(dragged);
    let Some(first) = strip.items.iter().position(own) else {
        return 0;
    };
    let last = strip.items.iter().rposition(own).unwrap_or(first);
    if first
        .checked_sub(1)
        .is_some_and(|left| at < middle(&strip.items[left]))
    {
        -1
    } else if strip
        .items
        .get(last + 1)
        .is_some_and(|right| at > middle(right))
    {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests;
