// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of address in the accessibility tree.

use super::*;

#[test]
fn the_address_field_has_its_name_and_its_text() {
    let tree = read(&state(), &layout());
    let tree_state = tree.state();
    let address = tree_state
        .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
        .expect("the address field");
    assert_eq!(address.role(), Role::TextInput);
    assert_eq!(address.label().as_deref(), Some("Address"));
    assert_eq!(address.value().as_deref(), Some("http://example.org/"));
    assert!(address.supports_text_ranges());
    assert_eq!(address.document_range().text(), "http://example.org/");
}

#[test]
fn a_long_address_is_cut_into_runs() {
    // 450 characters, some of them two bytes long.
    let mut state = state();
    state.address = "é/".repeat(225);
    let tree = read(&state, &layout());
    let tree_state = tree.state();
    let address = tree_state
        .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
        .expect("the address field");
    assert_eq!(address.children().count(), 3);
    assert_eq!(address.document_range().text(), state.address);
}

#[test]
fn an_empty_address_is_still_a_field() {
    let mut state = state();
    state.address = String::new();
    let tree = read(&state, &layout());
    let tree_state = tree.state();
    let address = tree_state
        .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
        .expect("the address field");
    assert_eq!(address.document_range().text(), "");
}

/// The text that the tree says is selected in the address field, and whether the selection
/// is only a caret. `None` if the tree reports no caret.
fn selected(state: &State) -> Option<(String, bool)> {
    let tree = read(state, &layout());
    let tree_state = tree.state();
    let address = tree_state
        .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
        .expect("the address field");
    let range = address.text_selection()?;
    Some((range.text(), range.is_degenerate()))
}

/// The characters before the focus of the selection, which is where the caret is.
fn caret_after(state: &State) -> Option<String> {
    let tree = read(state, &layout());
    let tree_state = tree.state();
    let address = tree_state
        .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
        .expect("the address field");
    let focus = address.text_selection_focus()?;
    let mut range = address.document_range();
    range.set_end(focus);
    Some(range.text())
}

#[test]
fn the_address_field_says_where_its_caret_is_and_what_is_selected() {
    let mut state = state();
    // No caret known yet: the tree has none.
    assert_eq!(selected(&state), None);

    state.address = "https://example.org/third".to_owned();
    state.caret = Some(Caret {
        anchor: 8,
        focus: 15,
    });
    assert_eq!(selected(&state), Some(("example".to_owned(), false)));
    assert_eq!(caret_after(&state).as_deref(), Some("https://example"));

    // Only a caret, after the twentieth character.
    state.caret = Some(Caret::at(20));
    assert_eq!(selected(&state), Some((String::new(), true)));
    assert_eq!(caret_after(&state).as_deref(), Some("https://example.org/"));

    // Everything selected, as when the keyboard arrives in the field.
    state.caret = Some(Caret {
        anchor: 0,
        focus: 25,
    });
    assert_eq!(selected(&state).map(|(text, _)| text), Some(state.address));
}

#[test]
fn a_caret_at_the_end_or_in_an_empty_field_is_somewhere_a_reader_can_find() {
    let mut state = state();
    state.caret = Some(Caret::at(19));
    assert_eq!(caret_after(&state).as_deref(), Some("http://example.org/"));
    state.address = String::new();
    state.caret = Some(Caret::at(0));
    assert_eq!(selected(&state), Some((String::new(), true)));
    // A caret that is further than the text (the text was shortened under it) is brought
    // back to the end, and AccessKit's reader accepts the tree.
    state.address = "ab".to_owned();
    state.caret = Some(Caret::at(40));
    assert_eq!(caret_after(&state).as_deref(), Some("ab"));
}

#[test]
fn the_caret_is_found_in_a_long_address_that_is_in_several_runs() {
    let mut state = state();
    // 450 characters, some of them two bytes long: three runs.
    state.address = "é/".repeat(225);
    for place in [0, 199, 200, 201, 399, 400, 449, 450] {
        state.caret = Some(Caret::at(place));
        let before = caret_after(&state).expect("a caret");
        assert_eq!(field::length(&before), place, "caret at {place}");
    }
    state.caret = Some(Caret {
        anchor: 449,
        focus: 450,
    });
    assert_eq!(selected(&state), Some(("/".to_owned(), false)));
    // A selection that goes from the first run to the last.
    state.caret = Some(Caret {
        anchor: 150,
        focus: 420,
    });
    let (text, _) = selected(&state).expect("a selection");
    assert_eq!(field::length(&text), 270);
}

#[test]
fn an_accent_does_not_count_as_a_character_of_its_own() {
    let mut state = state();
    // "e", an accent, "x", "y": three characters, the first of three bytes.
    state.address = "e\u{301}xy".to_owned();
    state.caret = Some(Caret {
        anchor: 0,
        focus: 1,
    });
    assert_eq!(selected(&state), Some(("e\u{301}".to_owned(), false)));
    state.caret = Some(Caret::at(2));
    assert_eq!(caret_after(&state).as_deref(), Some("e\u{301}x"));
}

#[test]
fn a_caret_that_goes_backwards_is_kept_as_it_was() {
    // The end that moves is before the end that stays, as after Shift+Left.
    let mut state = state();
    state.address = "https://example.org/third".to_owned();
    state.caret = Some(Caret {
        anchor: 15,
        focus: 8,
    });
    let tree = read(&state, &layout());
    let tree_state = tree.state();
    let address = tree_state
        .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
        .expect("the address field");
    let anchor = address.text_selection_anchor().expect("an anchor");
    let focus = address.text_selection_focus().expect("a focus");
    assert_eq!(
        (
            anchor.to_global_utf16_index(),
            focus.to_global_utf16_index()
        ),
        (15, 8)
    );
}

#[test]
fn the_address_field_can_be_changed_from_outside_and_says_so() {
    let tree = read(&state(), &layout());
    let tree_state = tree.state();
    let address = tree_state
        .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
        .expect("the address field");
    let data = address.data();
    for action in [Action::Focus, Action::SetValue, Action::SetTextSelection] {
        assert!(data.supports_action(action), "{action:?}");
    }
    // The page and the buttons cannot be typed into.
    let page = tree_state
        .node_by_tree_local_id(PAGE, TreeId::ROOT)
        .expect("the page");
    assert!(!page.data().supports_action(Action::SetValue));
}

#[test]
fn a_place_in_the_text_is_turned_into_a_character_number_and_back() {
    for (length, character) in [
        (0, 0),
        (5, 3),
        (200, 200),
        (201, 200),
        (450, 449),
        (450, 450),
    ] {
        let position = text_position(character, length);
        assert_eq!(
            character_of(position),
            Some(character),
            "{character}/{length}"
        );
    }
    // A place after the end is the end.
    assert_eq!(character_of(text_position(99, 5)), Some(5));
    // A place that is not in the address field's text is none.
    let elsewhere = TextPosition {
        node: PAGE,
        character_index: 0,
    };
    assert_eq!(character_of(elsewhere), None);
    let selection = TextSelection {
        anchor: elsewhere,
        focus: text_position(1, 5),
    };
    assert_eq!(caret_asked(selection, 5), None);
    let selection = TextSelection {
        anchor: text_position(8, 25),
        focus: text_position(15, 25),
    };
    assert_eq!(
        caret_asked(selection, 25),
        Some(Caret {
            anchor: 8,
            focus: 15
        })
    );
    // And one that asks for more than there is.
    assert_eq!(
        caret_asked(selection, 10),
        Some(Caret {
            anchor: 8,
            focus: 10
        })
    );
}

#[test]
fn the_tree_with_a_caret_is_one_a_second_update_accepts() {
    let mut state = state();
    let mut tree = read(&state, &layout());
    state.address = "https://example.org/third".to_owned();
    for caret in [
        Caret::at(25),
        Caret::at(0),
        Caret {
            anchor: 8,
            focus: 15,
        },
    ] {
        state.caret = Some(caret);
        tree.update_and_process_changes(build(&state, &layout()), &mut NoChanges);
    }
    state.address = "x".to_owned();
    tree.update_and_process_changes(build(&state, &layout()), &mut NoChanges);
}
