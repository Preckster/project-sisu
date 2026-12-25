// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::tab::Content;

/// A row of tabs named by one letter each; the first is shown.
fn tabs(names: &str) -> Tabs {
    let mut tabs = Tabs::default();
    for (at, name) in names.chars().enumerate() {
        if at > 0 {
            tabs.open(Tab::default());
        }
        let tab = tabs.get_mut(at).expect("the tab");
        tab.content = Content::Web;
        tab.address = name.to_string();
    }
    tabs
}

/// A group of the tabs with these names, which are moved together.
fn group(tabs: &mut Tabs, names: &str) -> GroupId {
    let mut id = None;
    for name in names.chars() {
        let at = place(tabs, name);
        match id {
            None => id = tabs.new_group(at).map(|(id, _)| id),
            Some(id) => {
                tabs.add_to_group(at, id);
            },
        }
    }
    id.expect("a group")
}

fn place(tabs: &Tabs, name: char) -> usize {
    tabs.iter()
        .position(|tab| tab.address == name.to_string())
        .expect("a tab of that name")
}

/// The row, with each group in brackets and a folded one in braces.
fn row(tabs: &Tabs) -> String {
    let mut said = String::new();
    let mut within: Option<GroupId> = None;
    let close = |id: GroupId| {
        if tabs.group(id).expect("group").folded {
            '}'
        } else {
            ']'
        }
    };
    for tab in tabs.iter() {
        if tab.group != within {
            if let Some(id) = within {
                said.push(close(id));
            }
            if let Some(id) = tab.group {
                said.push(if tabs.group(id).expect("group").folded {
                    '{'
                } else {
                    '['
                });
            }
            within = tab.group;
        }
        said.push_str(&tab.address);
    }
    if let Some(id) = within {
        said.push(close(id));
    }
    said
}

fn shown(tabs: &Tabs) -> &str {
    &tabs.active().address
}

/// The engine keeps its pages in a list of its own, which follows the moves that are answered.
fn follow(pages: &mut Vec<String>, moves: impl IntoIterator<Item = Move>) {
    for (from, to) in moves {
        let page = pages.remove(from);
        pages.insert(to, page);
    }
}

fn addresses(tabs: &Tabs) -> Vec<String> {
    tabs.iter().map(|tab| tab.address.clone()).collect()
}

#[test]
fn a_new_group_takes_a_colour_that_no_group_has_and_is_named_by_it() {
    let mut tabs = tabs("abcdefgh");
    let colours: Vec<Colour> = (0..7)
        .map(|at| {
            let (id, _) = tabs.new_group(at).expect("made");
            tabs.group(id).expect("group").colour
        })
        .collect();
    assert_eq!(
        colours,
        [
            Colour::Blue,
            Colour::Orange,
            Colour::Green,
            Colour::Purple,
            Colour::Pink,
            Colour::Teal,
            Colour::Blue,
        ]
    );
    let second = tabs.get(1).and_then(|tab| tab.group).expect("a group");
    assert_eq!(tabs.group(second).expect("group").label(), "Orange");
    tabs.rename_group(second, "Research");
    assert_eq!(tabs.group(second).expect("group").label(), "Research");
    tabs.colour_group(second, Colour::Teal);
    assert_eq!(tabs.group(second).expect("group").colour, Colour::Teal);
    let words: Vec<&str> = Colour::ALL.into_iter().map(Colour::word).collect();
    assert_eq!(words, ["Blue", "Green", "Orange", "Purple", "Pink", "Teal"]);
}

#[test]
fn a_name_has_no_tabs_or_line_breaks_and_at_most_64_characters() {
    assert_eq!(clean_name("a\tb\nc\r\u{2028}\u{2029}d\u{7}"), "abcd");
    assert_eq!(clean_name(&"å".repeat(70)), "å".repeat(64));
    assert_eq!(clean_name(""), "");
    let mut tabs = tabs("a");
    let id = group(&mut tabs, "a");
    tabs.rename_group(id, "one\ttwo");
    assert_eq!(tabs.group(id).expect("group").name, "onetwo");
}

#[test]
fn the_tabs_of_a_group_stand_side_by_side_and_a_group_with_no_tab_is_gone() {
    let mut tabs = tabs("abcde");
    let one = group(&mut tabs, "bd");
    assert_eq!(row(&tabs), "a[bd]ce");
    // From the right of the group and from the left of it, to its end.
    tabs.add_to_group(place(&tabs, 'e'), one);
    assert_eq!(row(&tabs), "a[bde]c");
    tabs.add_to_group(place(&tabs, 'a'), one);
    assert_eq!(row(&tabs), "[bdea]c");
    // Adding a tab that is there already moves nothing.
    assert_eq!(tabs.add_to_group(0, one), None);
    assert_eq!(row(&tabs), "[bdea]c");
    // Out of it, to just after it.
    assert_eq!(tabs.remove_from_group(place(&tabs, 'b')), Some((0, 3)));
    assert_eq!(row(&tabs), "[dea]bc");
    // A tab is in one group: a new group of a grouped tab takes it out first.
    let (two, _) = tabs.new_group(place(&tabs, 'e')).expect("made");
    assert_eq!(row(&tabs), "[da][e]bc");
    // The last tab of a group leaves, or closes: the group is gone.
    tabs.add_to_group(place(&tabs, 'e'), one);
    assert!(tabs.group(two).is_none());
    assert_eq!(row(&tabs), "[dae]bc");
    for name in ['d', 'a', 'e'] {
        tabs.close(place(&tabs, name));
    }
    assert!(tabs.group(one).is_none());
    assert_eq!(row(&tabs), "bc");
    let (three, _) = tabs.new_group(0).expect("made");
    assert_ne!(three, two);
    tabs.ungroup(three);
    assert!(tabs.group(three).is_none());
    assert_eq!(row(&tabs), "bc");
}

#[test]
fn the_keys_leave_a_group_and_join_one_before_they_move() {
    let mut tabs = tabs("abcd");
    group(&mut tabs, "bc");
    assert_eq!(row(&tabs), "a[bc]d");
    // Within the group the tabs change places.
    assert_eq!(tabs.step(1, 1), Some((1, 2)));
    assert_eq!(row(&tabs), "a[cb]d");
    // At the edge: out, without a move.
    assert_eq!(tabs.step(2, 1), None);
    assert_eq!(row(&tabs), "a[c]bd");
    // Beside it: in, without a move.
    assert_eq!(tabs.step(2, -1), None);
    assert_eq!(row(&tabs), "a[cb]d");
    // And at the other edge.
    assert_eq!(tabs.step(1, -1), None);
    assert_eq!(row(&tabs), "ac[b]d");
    assert_eq!(tabs.step(1, -1), Some((1, 0)));
    assert_eq!(row(&tabs), "ca[b]d");
    // The only tab of a group at the end of the row leaves it too, and at the end nothing moves.
    let mut end = self::tabs("ab");
    group(&mut end, "b");
    assert_eq!(end.step(1, 1), None);
    assert_eq!(row(&end), "ab");
    assert_eq!(end.step(1, 1), None);
    assert_eq!(row(&end), "ab");
    assert_eq!(end.step(0, -1), None);
}

#[test]
fn the_keys_pass_a_folded_group_whole() {
    let mut tabs = tabs("abcd");
    let id = group(&mut tabs, "bc");
    assert_eq!(tabs.toggle_folded(id), Ok(None));
    assert_eq!(tabs.step(0, 1), Some((0, 2)));
    assert_eq!(row(&tabs), "{bc}ad");
    assert_eq!(shown(&tabs), "a");
    assert_eq!(tabs.step(2, -1), Some((2, 0)));
    assert_eq!(row(&tabs), "a{bc}d");
}

#[test]
fn a_tab_put_between_the_tabs_of_a_group_joins_it() {
    // Rule GR6, what a move to a place does.
    let mut tabs = tabs("abcde");
    group(&mut tabs, "bc");
    tabs.move_tab(4, 2);
    assert_eq!(row(&tabs), "a[bec]d");
    // Within the group, to its edges, it stays.
    tabs.move_tab(2, 1);
    assert_eq!(row(&tabs), "a[ebc]d");
    tabs.move_tab(1, 3);
    assert_eq!(row(&tabs), "a[bce]d");
    // Away from the group it leaves, and beside a group a tab does not join it.
    tabs.move_tab(3, 4);
    assert_eq!(row(&tabs), "a[bc]de");
    tabs.move_tab(4, 0);
    assert_eq!(row(&tabs), "ea[bc]d");
    tabs.move_tab(0, 1);
    assert_eq!(row(&tabs), "ae[bc]d");
    // The only tab of a group, moved away, ends the group.
    let lone = group(&mut tabs, "d");
    tabs.move_tab(4, 0);
    assert!(tabs.group(lone).is_none());
}

#[test]
fn a_tab_that_goes_home_after_another_closed_splits_no_group() {
    // Rules GR1 and GR5: Escape after a tab closed during the drag.
    for (names, own, expected) in [
        ("axgh", "", "[gh]x"),
        ("axgh", "x", "[gh][x]"),
        ("acxb", "cx", "[cx]b"),
    ] {
        let mut tabs = tabs(names);
        let own = (!own.is_empty()).then(|| group(&mut tabs, own));
        if names == "axgh" {
            group(&mut tabs, "gh");
        }
        let from = place(&tabs, 'x');
        let was = own.and_then(|id| tabs.group(id).cloned());
        tabs.put(from, 3, None);
        tabs.close(0);
        tabs.put_home(place(&tabs, 'x'), from, was);
        assert_eq!(row(&tabs), expected);
    }
}

#[test]
fn a_group_moves_whole_and_passes_another_group_whole() {
    let mut tabs = tabs("abcde");
    let one = group(&mut tabs, "bc");
    let two = group(&mut tabs, "de");
    let mut pages = addresses(&tabs);
    follow(&mut pages, tabs.move_group(one, 1));
    assert_eq!(row(&tabs), "a[de][bc]");
    assert_eq!(pages, addresses(&tabs));
    assert_eq!(tabs.move_group(one, 1), []);
    follow(&mut pages, tabs.move_group(one, -1));
    assert_eq!(row(&tabs), "a[bc][de]");
    assert_eq!(pages, addresses(&tabs));
    follow(&mut pages, tabs.move_group(one, -1));
    assert_eq!(row(&tabs), "[bc]a[de]");
    assert_eq!(pages, addresses(&tabs));
    assert_eq!(shown(&tabs), "a");
    assert_eq!(tabs.move_group(one, -1), []);
    follow(&mut pages, tabs.move_group(two, -1));
    assert_eq!(row(&tabs), "[bc][de]a");
    assert_eq!(pages, addresses(&tabs));
    assert_eq!(shown(&tabs), "a");
}

#[test]
fn folding_the_group_of_the_shown_tab_says_which_tab_is_shown_instead() {
    let mut tabs = tabs("abcd");
    let first = group(&mut tabs, "ab");
    let second = group(&mut tabs, "c");
    tabs.toggle_folded(second).expect("folds");
    // Not one of a folded group: "d", though "c" is nearer.
    assert_eq!(tabs.toggle_folded(first), Ok(Some(3)));
    tabs.select(3);
    assert_eq!(row(&tabs), "{ab}{c}d");
    // It opens again, and shows nothing else.
    assert_eq!(tabs.toggle_folded(first), Ok(None));
    assert_eq!(row(&tabs), "[ab]{c}d");
    // Every tab in sight is in the group: it does not fold.
    let last = group(&mut tabs, "d");
    tabs.toggle_folded(first).expect("folds");
    assert_eq!(tabs.toggle_folded(last), Err(EveryTab));
    assert!(!tabs.group(last).expect("group").folded);
}

#[test]
fn whatever_shows_a_tab_of_a_folded_group_or_puts_the_shown_tab_in_one_opens_it() {
    // Rule GR9.
    let mut row_of = tabs("abc");
    let id = group(&mut row_of, "bc");
    row_of.toggle_folded(id).expect("folds");
    row_of.select(2);
    assert_eq!(row(&row_of), "a[bc]");
    row_of.select(0);
    row_of.toggle_folded(id).expect("folds");
    // A tab behind is added: the group stays folded.
    row_of.open(Tab {
        address: "d".to_string(),
        ..Tab::default()
    });
    row_of.add_to_group(3, id);
    assert_eq!(row(&row_of), "a{bcd}");
    // The shown tab is added: it opens.
    row_of.add_to_group(0, id);
    assert_eq!(row(&row_of), "[bcda]");
}

#[test]
fn keys_and_numbers_count_only_the_tabs_in_sight() {
    let mut tabs = tabs("abcde");
    let id = group(&mut tabs, "bc");
    tabs.toggle_folded(id).expect("folds");
    assert_eq!(tabs.neighbour(1), 3);
    assert_eq!(tabs.neighbour(-1), 4);
    tabs.select(3);
    assert_eq!(tabs.neighbour(-1), 0);
    assert_eq!(tabs.place_by_number(Some(2)), Some(3));
    assert_eq!(tabs.place_by_number(Some(3)), Some(4));
    assert_eq!(tabs.place_by_number(Some(4)), None);
    assert_eq!(tabs.place_by_number(None), Some(4));
}

#[test]
fn closing_the_shown_tab_shows_one_in_sight_and_opens_a_group_only_when_there_is_none() {
    let mut row_of = tabs("abcd");
    let id = group(&mut row_of, "bc");
    row_of.toggle_folded(id).expect("folds");
    // To the right of the closed one, past the folded group.
    row_of.close(0);
    assert_eq!(shown(&row_of), "d");
    assert_eq!(row(&row_of), "{bc}d");
    // None in sight is left: the group of the neighbour opens.
    row_of.close(2);
    assert_eq!(row(&row_of), "[bc]");
    assert_eq!(shown(&row_of), "c");
    // To the left when there is none to the right.
    let mut left = tabs("abc");
    let id = group(&mut left, "b");
    left.select(2);
    left.toggle_folded(id).expect("folds");
    left.close(2);
    assert_eq!(shown(&left), "a");
    assert_eq!(row(&left), "a{b}");
}

#[test]
fn a_new_tab_is_in_no_group() {
    // Rule GR10.
    let mut tabs = tabs("ab");
    let id = group(&mut tabs, "ab");
    let place = tabs.open(Tab {
        group: Some(id),
        address: "c".to_string(),
        ..Tab::default()
    });
    assert_eq!(tabs.get(place).expect("tab").group, None);
    assert_eq!(row(&tabs), "[ab]c");
}

/// Closes the tab, opens it again after the last, and puts it back.
fn close_and_reopen(tabs: &mut Tabs, name: char, then: impl FnOnce(&mut Tabs)) {
    tabs.close(place(tabs, name));
    then(tabs);
    let closed = tabs.take_closed().expect("closed");
    let last = tabs.open(Tab {
        content: Content::Web,
        address: name.to_string(),
        ..Tab::default()
    });
    tabs.select(last);
    let mut pages = addresses(tabs);
    let moved = tabs.put_back(last, closed.place, closed.group);
    follow(&mut pages, moved);
    assert_eq!(pages, addresses(tabs), "the moves that were answered");
    assert_eq!(shown(tabs), name.to_string());
}

#[test]
fn a_reopened_tab_comes_back_into_its_group_if_that_is_still_there() {
    // Rule GR10. The tabs have addresses that are pages of the web, so they are kept.
    let mut tabs = tabs("abcd");
    let id = group(&mut tabs, "bc");
    close_and_reopen(&mut tabs, 'b', |_| {});
    assert_eq!(row(&tabs), "a[bc]d");
    close_and_reopen(&mut tabs, 'c', |_| {});
    assert_eq!(row(&tabs), "a[bc]d");
    // The group has moved in the meantime: the tab is still put in it.
    close_and_reopen(&mut tabs, 'b', |tabs| {
        tabs.move_group(id, 1);
        tabs.select(0);
        tabs.toggle_folded(id).expect("folds");
    });
    // It is shown, so the group is open.
    assert_eq!(row(&tabs), "ad[bc]");
}

#[test]
fn a_reopened_tab_whose_group_is_gone_is_in_none_and_splits_none() {
    let mut row_of = tabs("abcd");
    let id = group(&mut row_of, "ab");
    close_and_reopen(&mut row_of, 'b', |tabs| {
        tabs.ungroup(id);
        group(tabs, "acd");
    });
    // Its old place is between two tabs of the new group: it goes after them.
    assert_eq!(row(&row_of), "[acd]b");
    // A tab that was in no group does not come back inside one either.
    let mut none = tabs("abc");
    close_and_reopen(&mut none, 'b', |tabs| {
        group(tabs, "ac");
    });
    assert_eq!(row(&none), "[ac]b");
}

#[test]
fn the_groups_of_last_time_are_made_again_and_the_shown_tabs_group_is_open() {
    let mut row_of = tabs("abcd");
    row_of.restore_groups(
        &[
            ("Shop".to_string(), Colour::Pink, true),
            (String::new(), Colour::Teal, true),
        ],
        &[Some(0), Some(0), None, Some(1)],
    );
    // The shown tab is the first: its group opens (rule GR9).
    assert_eq!(row(&row_of), "[ab]c{d}");
    let first = row_of.get(0).and_then(|tab| tab.group).expect("a group");
    let first = row_of.group(first).expect("group");
    assert_eq!((first.label(), first.colour), ("Shop", Colour::Pink));
    assert_eq!(row_of.tabs_of(first.id).len(), 2);
}
