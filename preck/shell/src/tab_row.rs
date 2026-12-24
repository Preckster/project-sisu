// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What dragging a tab of the row does, which tab has its close button and where the thin lines
//! are (rules TB3 and TB7 of `docs/design/ux/tabs.md`). Where the tabs are is `group_row.rs`'s
//! to say. It has no window in it, so its tests need neither Iced nor the engine.

/// How far the pointer has to move, in pixels, before a press on a tab is a drag and not a click.
pub const DRAG_AFTER: f32 = 4.0;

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

/// Whether the thin line stands before the tab in the place `index`: only between two tabs that
/// are flat on the band, so none beside the tab that is shown or the one the pointer is on.
/// `before` is the tab that stands right before it in the row, if one does and neither of the two
/// is in a group (rule GR12 of `tab-groups.md`).
pub fn line_before(
    before: Option<usize>,
    index: usize,
    shown: usize,
    pointed: Option<usize>,
) -> bool {
    let flat = |at: usize| at != shown && pointed != Some(at);
    before.is_some_and(|before| flat(before) && flat(index))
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

    /// The pointer is at `x`, and `place` answers the place that the tab in a place takes there.
    /// Answers the place the tab was in and the place it takes, if it moves one.
    pub fn pointer(
        &mut self,
        x: f32,
        place: impl FnOnce(usize) -> usize,
    ) -> Option<(usize, usize)> {
        if !self.moved {
            if (x - self.start).abs() < DRAG_AFTER {
                return None;
            }
            self.moved = true;
        }
        let place = place(self.at);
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
    pub fn pointer(
        &mut self,
        x: f32,
        place: impl FnOnce(usize) -> usize,
    ) -> Option<(usize, usize)> {
        self.held.as_mut()?.pointer(x, place)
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

    /// The place that `x` is in, in a row of this many cells of 228.
    fn row_of(count: usize) -> impl Fn(f32) -> usize {
        move |x| ((x.max(0.0) / 228.0) as usize).min(count - 1)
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
            (0..5)
                .map(|at: usize| line_before(at.checked_sub(1), at, shown, pointed))
                .collect()
        };
        assert_eq!(lines(0, None), [false, false, true, true, true]);
        assert_eq!(lines(2, None), [false, true, false, false, true]);
        assert_eq!(lines(0, Some(3)), [false, false, true, false, false]);
        // None where no tab stands right before: a group or a label does.
        assert!(!line_before(None, 2, 0, None));
    }

    #[test]
    fn a_press_is_a_click_until_the_pointer_has_moved_far_enough() {
        let row = row_of(3);
        let mut drag = Drag::begin(0, 100.0);
        assert_eq!(drag.pointer(102.0, |_| row(102.0)), None);
        assert!(!drag.is_moving());
        // Past the first cell: the tab takes the place of the second.
        assert_eq!(drag.pointer(240.0, |_| row(240.0)), Some((0, 1)));
        assert!(drag.is_moving());
        // Within the same place: nothing.
        assert_eq!(drag.pointer(250.0, |_| row(250.0)), None);
        assert_eq!(drag.pointer(470.0, |_| row(470.0)), Some((1, 2)));
        // Back to the start: where it came from is kept for Escape.
        assert_eq!(drag.pointer(5.0, |_| row(5.0)), Some((2, 0)));
        assert_eq!(drag.from, 0);
        assert_eq!(drag.at, 0);
    }

    #[test]
    fn a_press_and_a_release_with_no_movement_is_a_click_and_never_moves_a_tab() {
        let row = row_of(3);
        let mut hand = Hand::default();
        hand.press(0, 100.0);
        assert!(hand.is_down());
        hand.release();
        assert!(!hand.is_down());
        // The pointer then goes to the second tab, as the pointer of the pilot walk does: the
        // button is up, so nothing is dragged along.
        assert_eq!(hand.pointer(340.0, |_| row(340.0)), None);
        assert_eq!(hand.pointer(700.0, |_| row(700.0)), None);
        assert_eq!(hand.cancel(), None);
    }

    #[test]
    fn four_clicks_on_two_tabs_never_change_their_places() {
        // `tabs.txt` of the pilot walk: the pointer jumps to a tab, presses, lets go at once, and
        // jumps to the next. Every jump comes after a release.
        let row = row_of(2);
        let mut hand = Hand::default();
        for x in [100.0, 340.0, 100.0, 340.0] {
            assert_eq!(hand.pointer(x, |_| row(x)), None, "before the press at {x}");
            hand.press(row(x), x);
            hand.release();
            assert_eq!(
                hand.pointer(x, |_| row(x)),
                None,
                "after the release at {x}"
            );
        }
    }

    #[test]
    fn a_press_moved_less_than_the_threshold_and_let_go_is_a_click() {
        let row = row_of(3);
        let mut hand = Hand::default();
        hand.press(1, 300.0);
        assert_eq!(
            hand.pointer(300.0 + DRAG_AFTER - 1.0, |_| row(300.0 + DRAG_AFTER - 1.0)),
            None
        );
        assert_eq!(
            hand.pointer(300.0 - DRAG_AFTER + 1.0, |_| row(300.0 - DRAG_AFTER + 1.0)),
            None
        );
        assert_eq!(hand.cancel(), None);
    }

    #[test]
    fn a_tab_is_dragged_only_while_the_button_is_held() {
        let row = row_of(3);
        let mut hand = Hand::default();
        hand.press(0, 100.0);
        assert_eq!(hand.pointer(240.0, |_| row(240.0)), Some((0, 1)));
        hand.release();
        // The place it was let go in is kept; the pointer moving on changes nothing.
        assert_eq!(hand.pointer(470.0, |_| row(470.0)), None);
        assert_eq!(hand.pointer(5.0, |_| row(5.0)), None);
        // Escape after the release has nothing to put back.
        assert_eq!(hand.cancel(), None);
    }

    #[test]
    fn escape_puts_back_a_tab_that_was_moved_and_only_that() {
        let row = row_of(3);
        let mut hand = Hand::default();
        hand.press(0, 100.0);
        assert_eq!(hand.pointer(470.0, |_| row(470.0)), Some((0, 2)));
        assert_eq!(hand.cancel(), Some((2, 0)));
        assert!(!hand.is_down());
        // A press that was not moved has nothing to put back, and Escape ends it all the same.
        hand.press(1, 300.0);
        assert_eq!(hand.cancel(), None);
        assert!(!hand.is_down());
    }
}
