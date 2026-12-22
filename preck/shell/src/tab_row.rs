// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the tabs of the row are, and what dragging one does (rules TB2 and TB7 of
//! `docs/design/ux/tabs.md`).
//!
//! The tabs share the room of the row, each as wide as the others, between a least and a most
//! width. When they would be narrower than the least, they keep it and the row scrolls. Each tab
//! stands in a cell: its face, and the room round it that its ring is drawn in (`tab_view.rs`).
//! The cells touch, so every point of the row is in a tab. This file has the sums: how wide, which
//! tab is under the pointer, how far to scroll to show one, and the drag. It has no window in it,
//! so its tests need neither Iced nor the engine.

/// How far the pointer has to move, in pixels, before a press on a tab is a drag and not a click.
pub const DRAG_AFTER: f32 = 4.0;

/// The row of tabs: how many there are, how much room it has, and the sizes the palette gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub count: usize,
    /// The width that the tabs have between them, without the button that opens a tab.
    pub room: f32,
    /// The room round the face of a tab, on each side: the ring is drawn in it.
    pub pad: f32,
    /// The least and the most that the face of a tab is wide.
    pub least: f32,
    pub most: f32,
}

impl Row {
    /// How wide the face of each tab is: the room shared, but not under the least or over the
    /// most.
    pub fn tab_width(&self) -> f32 {
        if self.count == 0 {
            return self.most;
        }
        let pads = 2.0 * self.pad * self.count as f32;
        ((self.room - pads) / self.count as f32).clamp(self.least, self.most)
    }

    /// How wide the cell of a tab is, which is how far from one tab's left edge to the next one's.
    pub fn cell(&self) -> f32 {
        self.tab_width() + 2.0 * self.pad
    }

    /// How wide all the tabs are.
    pub fn content_width(&self) -> f32 {
        self.cell() * self.count as f32
    }

    /// How much of the room the tabs take: all of them, until they fill it. The button that
    /// opens a tab stands after this (rule TB1).
    pub fn seen_width(&self) -> f32 {
        self.content_width().min(self.room)
    }

    /// Whether the tabs are wider than the room, so that the row scrolls.
    pub fn scrolls(&self) -> bool {
        self.content_width() > self.room + 0.5
    }

    /// The farthest that the row scrolls.
    pub fn farthest(&self) -> f32 {
        (self.content_width() - self.room).max(0.0)
    }

    /// The tab under a point `x` pixels from the left edge of the row as it is seen, when the row
    /// has been scrolled by `scroll`. Past the last tab there is none.
    pub fn tab_at(&self, x: f32, scroll: f32) -> Option<usize> {
        let at = x + scroll;
        if at < 0.0 || self.count == 0 {
            return None;
        }
        let index = (at / self.cell()).floor() as usize;
        (index < self.count).then_some(index)
    }

    /// The place that a tab dragged to `x` takes: the tab that is under it, or the nearest one
    /// where the pointer is past either end.
    pub fn place_at(&self, x: f32, scroll: f32) -> usize {
        if self.count == 0 {
            return 0;
        }
        let at = (x + scroll).max(0.0);
        ((at / self.cell()).floor() as usize).min(self.count - 1)
    }

    /// How far to scroll to have the tab with this number in view, moving as little as possible
    /// from where the row is now.
    pub fn reveal(&self, index: usize, scroll: f32) -> f32 {
        let left = index as f32 * self.cell();
        let right = left + self.cell();
        let wanted = if left < scroll {
            left
        } else if right > scroll + self.room {
            right - self.room
        } else {
            scroll
        };
        wanted.clamp(0.0, self.farthest())
    }
}

/// Which tab has its button that closes it: the one that is shown, the one that the pointer is
/// on, and the one that has the keyboard.
pub fn has_close(
    index: usize,
    shown: usize,
    pointed: Option<usize>,
    keyboard: Option<usize>,
) -> bool {
    index == shown || pointed == Some(index) || keyboard == Some(index)
}

/// Whether the thin line stands before the tab with this number: only between two tabs that are
/// flat on the band, so none beside the tab that is shown or the one the pointer is on.
pub fn line_before(index: usize, shown: usize, pointed: Option<usize>) -> bool {
    let flat = |at: usize| at != shown && pointed != Some(at);
    index > 0 && flat(index - 1) && flat(index)
}

/// A tab that is pressed and perhaps dragged: where it started, where it is now, and whether the
/// pointer has moved far enough for it to be a drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    /// The place the tab had when it was pressed, which Escape puts it back to.
    pub from: usize,
    /// The place it has now.
    pub at: usize,
    start: f32,
    moved: bool,
}

impl Drag {
    /// A tab in this place was pressed with the pointer at `x`.
    pub fn begin(index: usize, x: f32) -> Drag {
        Drag {
            from: index,
            at: index,
            start: x,
            moved: false,
        }
    }

    /// Whether it is a drag and not a click so far.
    pub fn is_moving(&self) -> bool {
        self.moved
    }

    /// The pointer is at `x`. Answers the place the tab was in and the place it takes, if it
    /// moves one.
    pub fn pointer(&mut self, row: &Row, x: f32, scroll: f32) -> Option<(usize, usize)> {
        if !self.moved {
            if (x - self.start).abs() < DRAG_AFTER {
                return None;
            }
            self.moved = true;
        }
        let place = row.place_at(x, scroll);
        if place == self.at {
            return None;
        }
        let before = self.at;
        self.at = place;
        Some((before, place))
    }
}

/// The left button and the tab it was pressed on, from the press to the release. It is what the
/// window keeps between the messages of the pointer, so that the rule is in one place: a drag
/// begins with a press on a tab, goes on only while the button is held, and ends with the release,
/// wherever it comes from. While no tab is held, the pointer moving along the row reorders nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    held: Option<Drag>,
}

impl Hand {
    /// The left button was pressed on the tab with this number, with the pointer at `x`.
    pub fn press(&mut self, index: usize, x: f32) {
        self.held = Some(Drag::begin(index, x));
    }

    /// The left button was let go, over the row or anywhere else.
    pub fn release(&mut self) {
        self.held = None;
    }

    /// Whether a tab is held now.
    pub fn is_down(&self) -> bool {
        self.held.is_some()
    }

    /// The pointer is at `x`. Answers the place the held tab was in and the place it takes, if it
    /// moves one; nothing at all when no tab is held.
    pub fn pointer(&mut self, row: &Row, x: f32, scroll: f32) -> Option<(usize, usize)> {
        self.held.as_mut()?.pointer(row, x, scroll)
    }

    /// Escape: the drag ends. Answers the place the tab has now and the place it was picked up
    /// from, if it was moved; a press that did not become a drag has nothing to put back.
    pub fn cancel(&mut self) -> Option<(usize, usize)> {
        let drag = self.held.take()?;
        drag.is_moving().then_some((drag.at, drag.from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of tabs whose faces are 96 to 220 wide, with 4 round each.
    fn row_of(count: usize, room: f32) -> Row {
        Row {
            count,
            room,
            pad: 4.0,
            least: 96.0,
            most: 220.0,
        }
    }

    #[test]
    fn a_few_tabs_are_as_wide_as_the_most_and_many_share_the_room() {
        assert_eq!(row_of(1, 1000.0).tab_width(), 220.0);
        assert_eq!(row_of(3, 1000.0).tab_width(), 220.0);
        assert_eq!(row_of(4, 1000.0).tab_width(), 220.0);
        // Six share what is left of 1000 after the room round each: (1000 - 48) / 6.
        assert!((row_of(6, 1000.0).tab_width() - 158.67).abs() < 0.01);
        // Ten would be 92, which is under the least.
        assert_eq!(row_of(10, 1000.0).tab_width(), 96.0);
        assert_eq!(row_of(50, 1000.0).tab_width(), 96.0);
        assert_eq!(row_of(0, 1000.0).tab_width(), 220.0);
    }

    #[test]
    fn the_button_that_opens_a_tab_follows_the_last_until_the_row_is_full() {
        assert_eq!(row_of(2, 1000.0).seen_width(), 456.0);
        assert_eq!(row_of(20, 1000.0).seen_width(), 1000.0);
    }

    #[test]
    fn the_close_button_is_on_the_shown_the_pointed_and_the_keyboard_tab() {
        let has: Vec<bool> = (0..4)
            .map(|at| has_close(at, 0, Some(2), Some(3)))
            .collect();
        assert_eq!(has, [true, false, true, true]);
        assert!(!has_close(1, 0, None, None));
    }

    #[test]
    fn the_line_stands_only_between_two_flat_tabs() {
        let lines = |shown, pointed| -> Vec<bool> {
            (0..5).map(|at| line_before(at, shown, pointed)).collect()
        };
        assert_eq!(lines(0, None), [false, false, true, true, true]);
        assert_eq!(lines(2, None), [false, true, false, false, true]);
        assert_eq!(lines(0, Some(3)), [false, false, true, false, false]);
    }

    #[test]
    fn the_row_scrolls_only_when_the_tabs_do_not_fit() {
        let few = row_of(3, 1000.0);
        assert!(!few.scrolls());
        assert_eq!(few.farthest(), 0.0);
        // Six fit exactly: nothing to scroll.
        assert!(!row_of(6, 1000.0).scrolls());
        let many = row_of(20, 1000.0);
        assert!(many.scrolls());
        assert!((many.content_width() - 20.0 * 104.0).abs() < 0.01);
        assert!((many.farthest() - 1080.0).abs() < 0.01);
    }

    #[test]
    fn every_point_of_the_row_is_in_a_tab_up_to_the_last() {
        let row = row_of(3, 1000.0);
        // The cells are 228 wide.
        assert_eq!(row.tab_at(0.0, 0.0), Some(0));
        assert_eq!(row.tab_at(227.0, 0.0), Some(0));
        assert_eq!(row.tab_at(228.0, 0.0), Some(1));
        assert_eq!(row.tab_at(2.0 * 228.0 + 10.0, 0.0), Some(2));
        // Past the last tab, and left of the first.
        assert_eq!(row.tab_at(700.0, 0.0), None);
        assert_eq!(row.tab_at(-1.0, 0.0), None);
        assert_eq!(row_of(0, 1000.0).tab_at(10.0, 0.0), None);
    }

    #[test]
    fn a_scrolled_row_is_read_from_where_it_is() {
        let row = row_of(20, 1000.0);
        // The cells are 104 wide. With 200 gone to the left, 10 pixels from the edge are at
        // 210, in the third tab.
        assert_eq!(row.tab_at(10.0, 200.0), Some(2));
        assert_eq!(row.place_at(10.0, 200.0), 2);
    }

    #[test]
    fn the_place_of_a_dragged_tab_is_never_off_the_row() {
        let row = row_of(3, 1000.0);
        assert_eq!(row.place_at(-50.0, 0.0), 0);
        assert_eq!(row.place_at(5000.0, 0.0), 2);
        assert_eq!(row.place_at(300.0, 0.0), 1);
    }

    #[test]
    fn a_tab_that_is_out_of_sight_is_scrolled_into_it_by_the_least_move() {
        let row = row_of(20, 1000.0);
        assert_eq!(row.reveal(0, 0.0), 0.0);
        // Tab 15 has its cell from 1560 to 1664: it comes to the right edge.
        assert_eq!(row.reveal(15, 0.0), 1664.0 - 1000.0);
        // Already in sight: no move.
        assert_eq!(row.reveal(2, 100.0), 100.0);
        // Left of what is in sight: its left edge comes to the left edge.
        assert_eq!(row.reveal(1, 500.0), 104.0);
        // Never past the end, or before the start.
        assert_eq!(row.reveal(19, 0.0), row.farthest());
        // With nothing to scroll, nothing moves.
        assert_eq!(row_of(2, 1000.0).reveal(1, 0.0), 0.0);
    }

    #[test]
    fn a_press_is_a_click_until_the_pointer_has_moved_far_enough() {
        let row = row_of(3, 1000.0);
        let mut drag = Drag::begin(0, 100.0);
        assert_eq!(drag.pointer(&row, 102.0, 0.0), None);
        assert!(!drag.is_moving());
        // Past the first cell: the tab takes the place of the second.
        assert_eq!(drag.pointer(&row, 240.0, 0.0), Some((0, 1)));
        assert!(drag.is_moving());
        // Within the same place: nothing.
        assert_eq!(drag.pointer(&row, 250.0, 0.0), None);
        assert_eq!(drag.pointer(&row, 470.0, 0.0), Some((1, 2)));
        // Back to the start: where it came from is kept for Escape.
        assert_eq!(drag.pointer(&row, 5.0, 0.0), Some((2, 0)));
        assert_eq!(drag.from, 0);
        assert_eq!(drag.at, 0);
    }

    #[test]
    fn a_press_and_a_release_with_no_movement_is_a_click_and_never_moves_a_tab() {
        let row = row_of(3, 1000.0);
        let mut hand = Hand::default();
        hand.press(0, 100.0);
        assert!(hand.is_down());
        hand.release();
        assert!(!hand.is_down());
        // The pointer then goes to the second tab, as the pointer of the pilot walk does: the
        // button is up, so nothing is dragged along.
        assert_eq!(hand.pointer(&row, 340.0, 0.0), None);
        assert_eq!(hand.pointer(&row, 700.0, 0.0), None);
        assert_eq!(hand.cancel(), None);
    }

    #[test]
    fn four_clicks_on_two_tabs_never_change_their_places() {
        // `tabs.txt` of the pilot walk: the pointer jumps to a tab, presses, lets go at once, and
        // jumps to the next. Every jump comes after a release.
        let row = row_of(2, 1000.0);
        let mut hand = Hand::default();
        for x in [100.0, 340.0, 100.0, 340.0] {
            assert_eq!(hand.pointer(&row, x, 0.0), None, "before the press at {x}");
            hand.press(row.place_at(x, 0.0), x);
            hand.release();
            assert_eq!(hand.pointer(&row, x, 0.0), None, "after the release at {x}");
        }
    }

    #[test]
    fn a_press_moved_less_than_the_threshold_and_let_go_is_a_click() {
        let row = row_of(3, 1000.0);
        let mut hand = Hand::default();
        hand.press(1, 300.0);
        assert_eq!(hand.pointer(&row, 300.0 + DRAG_AFTER - 1.0, 0.0), None);
        assert_eq!(hand.pointer(&row, 300.0 - DRAG_AFTER + 1.0, 0.0), None);
        assert_eq!(hand.cancel(), None);
    }

    #[test]
    fn a_tab_is_dragged_only_while_the_button_is_held() {
        let row = row_of(3, 1000.0);
        let mut hand = Hand::default();
        hand.press(0, 100.0);
        assert_eq!(hand.pointer(&row, 240.0, 0.0), Some((0, 1)));
        hand.release();
        // The place it was let go in is kept; the pointer moving on changes nothing.
        assert_eq!(hand.pointer(&row, 470.0, 0.0), None);
        assert_eq!(hand.pointer(&row, 5.0, 0.0), None);
        // Escape after the release has nothing to put back.
        assert_eq!(hand.cancel(), None);
    }

    #[test]
    fn escape_puts_back_a_tab_that_was_moved_and_only_that() {
        let row = row_of(3, 1000.0);
        let mut hand = Hand::default();
        hand.press(0, 100.0);
        assert_eq!(hand.pointer(&row, 470.0, 0.0), Some((0, 2)));
        assert_eq!(hand.cancel(), Some((2, 0)));
        assert!(!hand.is_down());
        // A press that was not moved has nothing to put back, and Escape ends it all the same.
        hand.press(1, 300.0);
        assert_eq!(hand.cancel(), None);
        assert!(!hand.is_down());
    }
}
