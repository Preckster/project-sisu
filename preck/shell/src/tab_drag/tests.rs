// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::group_row::{Sizes, entries};
use crate::tab::group::Colour;
use crate::tab::{Tab, TabId, Tabs};

const SIZES: Sizes = Sizes {
    room: 4000.0,
    pad: 4.0,
    inside: 2.0,
    least: 96.0,
    most: 220.0,
};

fn lay_out(tabs: &Tabs) -> Strip {
    Strip::new(
        &entries(tabs.iter().map(|tab| tab.group), |id| {
            tabs.group(id).map(|group| (60.0, group.folded))
        }),
        SIZES,
    )
}

/// A list of tabs, and the numbers that they had in the order they were opened.
struct Row {
    tabs: Tabs,
    ids: Vec<TabId>,
}

impl Row {
    fn new(count: usize) -> Row {
        let mut tabs = Tabs::default();
        for _ in 1..count {
            tabs.open(Tab::default());
        }
        let ids = tabs.iter().map(|tab| tab.id).collect();
        Row { tabs, ids }
    }

    fn group(&mut self, places: std::ops::RangeInclusive<usize>) -> GroupId {
        let (id, _) = self.tabs.new_group(*places.start()).expect("a tab");
        for place in places.skip(1) {
            self.tabs.add_to_group(place, id);
        }
        id
    }

    /// The tabs as they stand, by the order they were opened in, and the group of each.
    fn state(&self) -> Vec<(usize, Option<GroupId>)> {
        self.tabs
            .iter()
            .map(|tab| {
                let number = self.ids.iter().position(|id| *id == tab.id).expect("ours");
                (number, tab.group)
            })
            .collect()
    }

    fn face(&self, hit: Hit) -> (f32, f32) {
        lay_out(&self.tabs)
            .items
            .iter()
            .find(|placed| match placed.entry {
                Entry::Tab { index, .. } => hit == Hit::Tab(index),
                Entry::Label { group, .. } => hit == Hit::Label(group),
            })
            .map(|placed| (placed.x, placed.width))
            .expect("in sight")
    }

    /// The point this far across a face.
    fn at(&self, hit: Hit, part: f32) -> f32 {
        let (x, width) = self.face(hit);
        x + width * part
    }

    /// Drags the tab with this number to `at`, until it moves no more.
    fn drag(&mut self, number: usize, at: f32) -> Option<Hit> {
        for _ in 0..16 {
            let from = self.tabs.place_of(self.ids[number]).expect("a tab");
            let own = self.tabs.get(from).and_then(|tab| tab.group);
            let tabs = &self.tabs;
            match pull(&lay_out(tabs), at, from, own, |id| tabs.span(id)) {
                Pull::Stay => return None,
                Pull::Onto(hit) => return Some(hit),
                Pull::Put { place, group } => {
                    self.tabs.put(from, place, group);
                },
            }
        }
        panic!("the row never settles at {at}: {:?}", self.state());
    }

    fn side_by_side(&self) {
        let groups: Vec<Option<GroupId>> = self.tabs.iter().map(|tab| tab.group).collect();
        for (at, group) in groups.iter().enumerate() {
            if let Some(group) = group {
                let (first, last) = self.tabs.span(*group).expect("has tabs");
                assert!(
                    groups[first..=last]
                        .iter()
                        .all(|other| *other == Some(*group)),
                    "{at}: {groups:?}"
                );
            }
        }
    }
}

#[test]
fn gr5_the_middle_half_is_onto_and_only_the_far_quarter_swaps() {
    let mut row = Row::new(3);
    let start = row.state();
    // Rightward, from the first tab over the second.
    for part in [0.0, 0.24] {
        assert_eq!(row.drag(0, row.at(Hit::Tab(1), part)), None);
    }
    for part in [0.26, 0.5, 0.74] {
        assert_eq!(row.drag(0, row.at(Hit::Tab(1), part)), Some(Hit::Tab(1)));
    }
    assert_eq!(row.state(), start, "nothing has moved");
    assert_eq!(row.drag(0, row.at(Hit::Tab(1), 0.76)), None);
    assert_eq!(row.state(), [(1, None), (0, None), (2, None)]);
    // And leftward, the same from the other side.
    assert_eq!(row.drag(0, row.at(Hit::Tab(0), 0.76)), None);
    assert_eq!(row.drag(0, row.at(Hit::Tab(0), 0.3)), Some(Hit::Tab(0)));
    assert_eq!(row.drag(0, row.at(Hit::Tab(0), 0.2)), None);
    assert_eq!(row.state(), start);
}

#[test]
fn gr6_an_open_group_is_joined_between_its_label_and_its_first_tab() {
    let mut row = Row::new(3);
    let group = row.group(1..=2);
    let start = row.state();
    // A drag that does not wait is on the label and may be marked, but changes nothing.
    assert_eq!(row.drag(0, row.at(Hit::Label(group), 0.1)), None);
    assert_eq!(
        row.drag(0, row.at(Hit::Label(group), 0.5)),
        Some(Hit::Label(group))
    );
    assert_eq!(row.state(), start);
    // Past the label it is in the group, in the same place in the list.
    assert_eq!(row.drag(0, row.at(Hit::Label(group), 0.8)), None);
    assert_eq!(
        row.state(),
        [(0, Some(group)), (1, Some(group)), (2, Some(group))]
    );
}

#[test]
fn gr6_a_tab_leaves_its_group_at_the_outer_edge_of_the_band() {
    let mut row = Row::new(4);
    let group = row.group(1..=2);
    let band = lay_out(&row.tabs).bands[0];
    // Within the band it stays.
    assert_eq!(row.drag(2, band.right - 1.0), None);
    assert_eq!(row.state()[2], (2, Some(group)));
    // At the edge it leaves, and stands right beside the group.
    row.drag(2, band.right);
    assert_eq!(
        row.state(),
        [(0, None), (1, Some(group)), (2, None), (3, None)]
    );
    // The first of the group leaves before the label.
    let band = lay_out(&row.tabs).bands[0];
    row.drag(1, band.left - 1.0);
    assert_eq!(row.state(), [(0, None), (1, None), (2, None), (3, None)]);
}

#[test]
fn gr6_a_tab_put_between_two_tabs_of_a_group_joins_it() {
    let mut row = Row::new(3);
    let group = row.group(0..=1);
    // From the right, into the far quarter of the last tab of the group.
    row.drag(2, row.at(Hit::Tab(1), 0.2));
    assert_eq!(
        row.state(),
        [(0, Some(group)), (2, Some(group)), (1, Some(group))]
    );
}

#[test]
fn gr5_a_tab_of_the_same_group_is_not_marked() {
    let mut row = Row::new(3);
    row.group(0..=2);
    assert_eq!(row.drag(0, row.at(Hit::Tab(1), 0.5)), None);
}

#[test]
fn gr5_a_folded_group_is_marked_on_its_label_and_passed_whole() {
    let mut row = Row::new(4);
    let group = row.group(1..=2);
    // The shown tab is the first, so the group folds.
    row.tabs.toggle_folded(group).expect("folds");
    assert_eq!(
        row.drag(0, row.at(Hit::Label(group), 0.5)),
        Some(Hit::Label(group))
    );
    row.drag(0, row.at(Hit::Label(group), 0.8));
    assert_eq!(
        row.state(),
        [(1, Some(group)), (2, Some(group)), (0, None), (3, None)]
    );
    row.drag(0, row.at(Hit::Label(group), 0.2));
    assert_eq!(
        row.state(),
        [(0, None), (1, Some(group)), (2, Some(group)), (3, None)]
    );
}

/// Wherever the pointer jumps, the row settles (no tab goes to and fro under a still pointer)
/// and the tabs of every group stay side by side.
#[test]
fn any_drag_settles_and_keeps_the_groups_together() {
    let mut seed: u32 = 1;
    let mut random = |most: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as usize % most
    };
    for _ in 0..400 {
        let mut row = Row::new(8);
        row.group(1..=3);
        let folded = row.group(4..=4);
        row.tabs.toggle_folded(folded).expect("folds");
        row.group(6..=7);
        for _ in 0..20 {
            let shown: Vec<usize> = lay_out(&row.tabs)
                .items
                .iter()
                .filter_map(|placed| match placed.entry {
                    Entry::Tab { index, .. } => Some(index),
                    Entry::Label { .. } => None,
                })
                .collect();
            let place = shown[random(shown.len())];
            let id = row.tabs.get(place).expect("a tab").id;
            let number = row.ids.iter().position(|other| *other == id).expect("ours");
            let width = lay_out(&row.tabs).content_width() as usize;
            row.drag(number, random(width + 200) as f32 - 100.0);
            row.side_by_side();
        }
    }
}

#[test]
fn gr7_a_group_passes_what_stands_beside_it_at_its_middle() {
    let mut row = Row::new(5);
    let group = row.group(1..=1);
    let other = row.group(2..=3);
    row.tabs.colour_group(other, Colour::Teal);
    let strip = lay_out(&row.tabs);
    let left = row.at(Hit::Tab(0), 0.5);
    let band = strip.bands.iter().find(|band| band.group == other).unwrap();
    let right = (band.left + band.right) / 2.0;
    assert_eq!(group_step(&strip, left + 1.0, group), 0);
    assert_eq!(group_step(&strip, left - 1.0, group), -1);
    assert_eq!(group_step(&strip, right - 1.0, group), 0);
    assert_eq!(group_step(&strip, right + 1.0, group), 1);
}
