/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Rules of media elements that may give their player back, which a page cannot see.

use script::test::media_players::{
    HeldPicture, PlayerOrder, player_order, position_when_ended, seek_is_done_without_player,
};

#[test]
fn a_player_that_catches_up_is_not_told_to_play() {
    for (is_playing, potentially_playing) in [(false, true), (true, false)] {
        assert_eq!(
            player_order(true, is_playing, potentially_playing),
            PlayerOrder::Nothing
        );
    }
    assert_eq!(player_order(false, false, true), PlayerOrder::Play);
    assert_eq!(player_order(false, true, false), PlayerOrder::Pause);
    assert_eq!(player_order(false, true, true), PlayerOrder::Nothing);
    assert_eq!(player_order(false, false, false), PlayerOrder::Nothing);
}

#[test]
fn only_a_seek_to_the_start_of_a_stopped_player_is_done_without_it() {
    assert!(seek_is_done_without_player(true, true, false));
    // A looping element is started again by the seek.
    assert!(!seek_is_done_without_player(true, true, true));
    assert!(!seek_is_done_without_player(true, false, false));
    assert!(!seek_is_done_without_player(false, true, false));
}

#[test]
fn an_element_that_ended_is_at_its_duration() {
    assert_eq!(position_when_ended(1.9, 2.0), 2.0);
    assert_eq!(position_when_ended(1.9, f64::INFINITY), 1.9);
    assert_eq!(position_when_ended(1.9, f64::NAN), 1.9);
}

#[test]
fn a_picture_from_before_a_seek_is_not_shown() {
    let mut held = HeldPicture::default();
    assert_eq!(held.offer(1), Some(1));
    held.freeze();
    assert_eq!(held.offer(2), None);
    held.set_aside_pending();
    assert_eq!(held.thaw(), None);
    held.freeze();
    assert_eq!(held.offer(3), None);
    assert_eq!(held.thaw(), Some(3));
    assert_eq!(held.offer(4), Some(4));
}

#[test]
fn a_picture_that_was_set_aside_comes_back_when_the_seek_cannot_be_done() {
    let mut held = HeldPicture::default();
    held.freeze();
    held.offer(1);
    held.set_aside_pending();
    held.take_back_set_aside();
    assert_eq!(held.thaw(), Some(1));
    // A newer picture goes first.
    held.freeze();
    held.offer(2);
    held.set_aside_pending();
    held.offer(3);
    held.take_back_set_aside();
    assert_eq!(held.thaw(), Some(3));
    // What was set aside does not outlive the catching up.
    held.freeze();
    held.offer(4);
    held.set_aside_pending();
    assert_eq!(held.thaw(), None);
    held.freeze();
    held.take_back_set_aside();
    assert_eq!(held.thaw(), None);
}
