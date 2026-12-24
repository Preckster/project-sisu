// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

/// Faces 96 to 220 wide, with 4 round each and 2 on a band.
fn sizes(room: f32) -> Sizes {
    Sizes {
        room,
        pad: 4.0,
        inside: 2.0,
        least: 96.0,
        most: 220.0,
    }
}

fn tab(index: usize, group: Option<GroupId>) -> Entry {
    Entry::Tab { index, group }
}

fn label(group: GroupId, folded: bool) -> Entry {
    Entry::Label {
        group,
        width: 60.0,
        folded,
    }
}

fn row_of(count: usize, room: f32) -> Strip {
    let entries: Vec<Entry> = (0..count).map(|index| tab(index, None)).collect();
    Strip::new(&entries, sizes(room))
}

/// Tab 0, group 1 with the tabs 1 and 2, group 2 folded with the tabs 3 and 4, tab 5.
fn grouped() -> Strip {
    Strip::new(
        &[
            tab(0, None),
            label(1, false),
            tab(1, Some(1)),
            tab(2, Some(1)),
            label(2, true),
            tab(5, None),
        ],
        sizes(2000.0),
    )
}

fn span(group: GroupId) -> Option<(usize, usize)> {
    (group == 2).then_some((3, 4))
}

#[test]
fn a_few_tabs_are_as_wide_as_the_most_and_many_share_the_room() {
    assert_eq!(row_of(1, 1000.0).tab_width, 220.0);
    assert_eq!(row_of(4, 1000.0).tab_width, 220.0);
    // Six share what is left of 1000 after the room round each: (1000 - 48) / 6.
    assert!((row_of(6, 1000.0).tab_width - 158.67).abs() < 0.01);
    // Ten would be 92, which is under the least.
    assert_eq!(row_of(10, 1000.0).tab_width, 96.0);
    assert_eq!(row_of(0, 1000.0).tab_width, 220.0);
}

#[test]
fn the_button_that_opens_a_tab_follows_the_last_until_the_row_is_full() {
    assert_eq!(row_of(2, 1000.0).seen_width(), 456.0);
    assert_eq!(row_of(20, 1000.0).seen_width(), 1000.0);
}

#[test]
fn the_row_scrolls_only_when_the_tabs_do_not_fit() {
    assert!(!row_of(3, 1000.0).scrolls());
    assert_eq!(row_of(3, 1000.0).farthest(), 0.0);
    assert!(!row_of(6, 1000.0).scrolls());
    let many = row_of(20, 1000.0);
    assert!(many.scrolls());
    assert!((many.farthest() - 1080.0).abs() < 0.01);
}

#[test]
fn every_point_of_the_row_is_in_a_tab_up_to_the_last() {
    let row = row_of(3, 1000.0);
    // The cells are 228 wide.
    assert_eq!(row.hit(0.0, 0.0), Some(Hit::Tab(0)));
    assert_eq!(row.hit(227.0, 0.0), Some(Hit::Tab(0)));
    assert_eq!(row.hit(228.0, 0.0), Some(Hit::Tab(1)));
    assert_eq!(row.hit(700.0, 0.0), None);
    assert_eq!(row.hit(-1.0, 0.0), None);
    assert_eq!(row_of(20, 1000.0).hit(10.0, 200.0), Some(Hit::Tab(2)));
}

#[test]
fn a_group_has_its_band_two_round_and_two_between() {
    let strip = grouped();
    let faces: Vec<(f32, f32)> = strip.items.iter().map(|p| (p.x, p.x + p.width)).collect();
    // Outside a group two faces are 8 apart; on a band 2.
    assert_eq!(faces[0], (4.0, 224.0));
    assert_eq!(faces[1], (234.0, 294.0));
    assert_eq!(faces[2], (296.0, 516.0));
    assert_eq!(faces[3], (518.0, 738.0));
    // The band's edge is as far from the tab beside it as two tabs are from each other, and so
    // is the folded label, which has no band.
    assert_eq!(
        strip.bands,
        vec![Band {
            group: 1,
            left: 232.0,
            right: 740.0
        }]
    );
    assert_eq!(faces[4], (748.0, 808.0));
    assert_eq!(faces[5], (816.0, 1036.0));
    assert_eq!(strip.content_width(), 1040.0);
    // The cells touch.
    for pair in strip.items.windows(2) {
        assert_eq!(pair[0].right, pair[1].left);
    }
}

#[test]
fn the_tabs_share_what_the_labels_and_the_bands_leave() {
    let strip = Strip::new(
        &[
            label(1, false),
            tab(0, Some(1)),
            tab(1, Some(1)),
            tab(2, None),
        ],
        sizes(600.0),
    );
    assert!((strip.content_width() - 600.0).abs() < 0.01);
    assert!(!strip.scrolls());
    // A group alone at the end of the row has its band's room there too.
    let end = Strip::new(
        &[tab(0, None), label(1, false), tab(1, Some(1))],
        sizes(2000.0),
    );
    assert_eq!(end.content_width(), end.bands[0].right + 4.0);
}

#[test]
fn a_label_is_hit_and_a_folded_tab_is_nowhere() {
    let strip = grouped();
    assert_eq!(strip.hit(240.0, 0.0), Some(Hit::Label(1)));
    assert_eq!(strip.hit(300.0, 0.0), Some(Hit::Tab(1)));
    assert_eq!(strip.hit(760.0, 0.0), Some(Hit::Label(2)));
    assert_eq!(strip.hit(820.0, 0.0), Some(Hit::Tab(5)));
}

#[test]
fn a_dragged_tab_passes_a_folded_group_whole_and_waits_on_an_open_label() {
    let strip = grouped();
    assert_eq!(strip.place_at(300.0, 0.0, 0, span), 1);
    assert_eq!(strip.place_at(240.0, 0.0, 0, span), 0);
    assert_eq!(strip.place_at(760.0, 0.0, 2, span), 4);
    assert_eq!(strip.place_at(760.0, 0.0, 5, span), 3);
    assert_eq!(strip.place_at(-50.0, 0.0, 5, span), 0);
    assert_eq!(strip.place_at(5000.0, 0.0, 0, span), 5);
}

#[test]
fn what_is_out_of_sight_is_scrolled_into_it_by_the_least_move() {
    let row = row_of(20, 1000.0);
    assert_eq!(row.reveal(Hit::Tab(0), 0.0), 0.0);
    assert_eq!(row.reveal(Hit::Tab(15), 0.0), 1664.0 - 1000.0);
    assert_eq!(row.reveal(Hit::Tab(2), 100.0), 100.0);
    assert_eq!(row.reveal(Hit::Tab(1), 500.0), 104.0);
    assert_eq!(row.reveal(Hit::Tab(19), 0.0), row.farthest());
    assert_eq!(row_of(2, 1000.0).reveal(Hit::Tab(1), 0.0), 0.0);
    let narrow = Strip::new(&[tab(0, None), label(1, true)], sizes(100.0));
    assert_eq!(narrow.reveal(Hit::Label(1), 0.0), narrow.farthest());
}

#[test]
fn a_group_has_one_label_and_a_folded_group_no_tabs() {
    let tabs = [None, Some(1), Some(1), Some(2), Some(2), None];
    let entries = entries(tabs.into_iter(), |group| Some((60.0, group == 2)));
    assert_eq!(
        entries,
        grouped().items.iter().map(|p| p.entry).collect::<Vec<_>>()
    );
}

#[test]
fn the_number_on_a_folded_label_is_never_cut_off() {
    let cut = |name: &str, count: &str| name.chars().take(8 - count.len()).collect::<String>();
    assert_eq!(label_words("Research", None, cut), "Research");
    assert_eq!(label_words("Research", Some(12), cut), "Resea 12");
}
