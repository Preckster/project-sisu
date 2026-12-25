/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Two rules of media elements that gave their player back, which a page cannot see.

use script::test::media_players::{player_follows_element, seek_is_done_without_player};

#[test]
fn a_player_that_catches_up_is_not_told_to_play() {
    assert!(!player_follows_element(true));
    assert!(player_follows_element(false));
}

#[test]
fn only_a_seek_to_the_start_of_a_stopped_player_is_done_without_it() {
    assert!(seek_is_done_without_player(true, true, false));
    // A looping element is started again by the seek.
    assert!(!seek_is_done_without_player(true, true, true));
    assert!(!seek_is_done_without_player(true, false, false));
    assert!(!seek_is_done_without_player(false, true, false));
}
