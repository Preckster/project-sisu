// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Scrolling with the middle button (issue #1227): what the presses, moves and releases of the
//! pointer mean, how fast the page goes, and the sign that is shown. It needs no window and no
//! engine. The engine moves the page; the window (`app/autoscroll.rs`) passes this on.
//!
//! Points are in logical pixels of the page area.

use std::time::{Duration, Instant};

/// How far the pointer may be from the sign, sideways and up and down, without the page moving.
pub const STILL: f32 = 12.0;

/// The width and height of the sign, in logical pixels.
pub const SIGN_SIZE: f32 = 32.0;

/// How long after the button was let go the engine may still answer for a press.
pub const ANSWER_WAIT: Duration = Duration::from_millis(500);

/// Which ways the area can go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes {
    pub sideways: bool,
    pub up_and_down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    anchor: (f32, f32),
    pointer: (f32, f32),
    /// When the middle button was let go; `None` while it is down.
    released: Option<Instant>,
    /// The pointer left the still zone while it was held: letting go ends the scrolling.
    dragged: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    /// The middle button was pressed; the engine has not said that the page leaves it to us.
    Pressed(Press),
    Scrolling(Press, Axes),
}

/// `Button` names a button of the pointer, `Place` the tab and the page that a press was on,
/// `Id` the press itself, as the engine's answer names it.
#[derive(Debug)]
pub struct Autoscroll<Button, Place, Id> {
    state: State,
    /// The press that waits, or that began the scrolling.
    id: Option<Id>,
    /// Where the press that began this was.
    place: Option<Place>,
    /// The button whose press ended the scrolling: its release is nobody's either.
    swallowed: Option<Button>,
    /// Escape ended the scrolling and is still down.
    escape: bool,
}

impl<Button, Place, Id> Default for Autoscroll<Button, Place, Id> {
    fn default() -> Self {
        Autoscroll {
            state: State::Idle,
            id: None,
            place: None,
            swallowed: None,
            escape: false,
        }
    }
}

impl<Button: Copy + PartialEq, Place: PartialEq, Id: PartialEq> Autoscroll<Button, Place, Id> {
    /// A button went down or up over the page. Says whether it is taken here, so that neither
    /// the page nor the window does anything else with it: the click that ends the scrolling.
    pub fn takes(&mut self, button: Button, pressed: bool) -> bool {
        if pressed && self.is_scrolling() {
            self.end();
            self.swallowed = Some(button);
            return true;
        }
        if self.swallowed == Some(button) {
            self.swallowed = None;
            return !pressed;
        }
        false
    }

    /// The wheel turned. Says whether that ended the scrolling, which is all it then does.
    pub fn wheel(&mut self) -> bool {
        let was_scrolling = self.is_scrolling();
        self.end();
        was_scrolling
    }

    /// Escape went down, or was let go. Says whether it is taken here: it ends the scrolling
    /// and is then nobody else's, however often the window is told of it, until it is let go.
    pub fn escape(&mut self, released: bool) -> bool {
        if released {
            return std::mem::take(&mut self.escape);
        }
        if self.is_scrolling() {
            self.end();
            self.escape = true;
        }
        self.escape
    }

    /// The window shows `place` now. If the press was not there, the scrolling is over.
    pub fn now_at(&mut self, place: Option<Place>) {
        if !self.is_idle() && self.place != place {
            self.end();
        }
    }

    /// The middle button went down on the page. Not while scrolling: that press ends it.
    pub fn press(&mut self, at: (f32, f32), place: Option<Place>, id: Option<Id>) {
        self.place = place;
        self.id = id;
        self.state = State::Pressed(Press {
            anchor: at,
            pointer: at,
            released: None,
            dragged: false,
        });
    }

    /// The engine says that the page left the press `id` to the window. Where the sign goes,
    /// if that press waits for it. An answer for another press changes nothing; one that comes
    /// later than `ANSWER_WAIT` after the release ends the wait.
    pub fn answered(&mut self, id: Id, now: Instant) -> Option<(f32, f32)> {
        let State::Pressed(press) = self.state else {
            return None;
        };
        if self.id != Some(id) {
            return None;
        }
        if press
            .released
            .is_some_and(|at| now.saturating_duration_since(at) > ANSWER_WAIT)
        {
            self.state = State::Idle;
            return None;
        }
        Some(press.anchor)
    }

    /// The page left the press to the window, and this is what the area under it can do
    /// (`None`: nothing there can scroll).
    pub fn start(&mut self, axes: Option<Axes>) {
        if let State::Pressed(press) = self.state {
            self.state = match axes {
                Some(axes) => State::Scrolling(press, axes),
                None => State::Idle,
            };
        }
    }

    pub fn moved(&mut self, to: (f32, f32)) {
        if let State::Pressed(press) | State::Scrolling(press, _) = &mut self.state {
            press.pointer = to;
            let away =
                (to.0 - press.anchor.0).abs() > STILL || (to.1 - press.anchor.1).abs() > STILL;
            press.dragged |= press.released.is_none() && away;
        }
        // A press that still waits when the button is up and the pointer has gone is forgotten.
        if let State::Pressed(press) = self.state &&
            press.released.is_some() &&
            ((to.0 - press.anchor.0).abs() > STILL || (to.1 - press.anchor.1).abs() > STILL)
        {
            self.state = State::Idle;
        }
    }

    /// The middle button was let go. After a click the scrolling goes on; after a drag it
    /// is over.
    pub fn release(&mut self, now: Instant) {
        if let State::Pressed(press) | State::Scrolling(press, _) = &mut self.state {
            press.released = Some(now);
            if press.dragged {
                self.state = State::Idle;
            }
        }
    }

    /// Ends the scrolling, and forgets a press that waits.
    pub fn end(&mut self) {
        self.state = State::Idle;
    }

    pub fn is_idle(&self) -> bool {
        self.state == State::Idle
    }

    pub fn is_scrolling(&self) -> bool {
        matches!(self.state, State::Scrolling(..))
    }

    /// Where the sign is and what it shows, while scrolling.
    pub fn sign(&self) -> Option<((f32, f32), Axes)> {
        match self.state {
            State::Scrolling(press, axes) => Some((press.anchor, axes)),
            _ => None,
        }
    }

    /// How fast the page goes, in logical pixels a second; positive is right and down.
    pub fn speed(&self) -> (f32, f32) {
        let State::Scrolling(press, axes) = self.state else {
            return (0.0, 0.0);
        };
        let along = |allowed: bool, distance: f32| {
            if allowed { speed_at(distance) } else { 0.0 }
        };
        (
            along(axes.sideways, press.pointer.0 - press.anchor.0),
            along(axes.up_and_down, press.pointer.1 - press.anchor.1),
        )
    }
}

/// The speed for a pointer this far from the sign, along one way.
fn speed_at(distance: f32) -> f32 {
    let beyond = (distance.abs() - STILL).max(0.0);
    (8.0 * beyond + 0.04 * beyond * beyond).copysign(distance)
}

/// The colour of one point of the sign, from its middle, in logical pixels.
fn sign_colour(x: f32, y: f32, axes: Axes) -> [u8; 4] {
    const DARK: [u8; 4] = [32, 32, 32, 255];
    const LIGHT: [u8; 4] = [255, 255, 255, 235];
    let radius = x.hypot(y);
    if radius > SIGN_SIZE / 2.0 {
        return [0; 4];
    }
    // An arrowhead whose tip is 13 from the middle and whose base, 10 wide, is 8 from it.
    let arrow =
        |along: f32, across: f32| (8.0..=13.0).contains(&along) && across.abs() <= 13.0 - along;
    if radius > SIGN_SIZE / 2.0 - 1.5 ||
        radius <= 2.5 ||
        axes.up_and_down && arrow(y.abs(), x) ||
        axes.sideways && arrow(x.abs(), y)
    {
        DARK
    } else {
        LIGHT
    }
}

/// The picture of the sign for a window of this scale: its side in physical pixels, and its
/// pixels (red, green, blue, alpha).
pub fn sign_picture(scale: f32, axes: Axes) -> (u32, Vec<u8>) {
    let side = (SIGN_SIZE * scale).round().max(1.0) as u32;
    let from_middle = |pixel: u32| (pixel as f32 + 0.5) / scale - SIGN_SIZE / 2.0;
    let pixels = (0..side)
        .flat_map(|row| {
            (0..side)
                .flat_map(move |column| sign_colour(from_middle(column), from_middle(row), axes))
        })
        .collect();
    (side, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: Axes = Axes {
        sideways: true,
        up_and_down: true,
    };
    const DOWN: Axes = Axes {
        sideways: false,
        up_and_down: true,
    };

    /// Buttons and places are numbers here.
    type Scroll = Autoscroll<u8, u8, u8>;
    const MIDDLE: u8 = 2;
    const LEFT: u8 = 1;
    const HERE: Option<u8> = Some(7);
    const PRESS: u8 = 3;

    fn pressed() -> Scroll {
        let mut scroll = Scroll::default();
        scroll.press((100.0, 100.0), HERE, Some(PRESS));
        scroll
    }

    fn clicked(axes: Axes) -> Scroll {
        let mut scroll = pressed();
        scroll.release(Instant::now());
        scroll.start(Some(axes));
        scroll
    }

    #[test]
    fn a_click_ends_it_and_is_nobody_elses() {
        for button in [LEFT, MIDDLE] {
            let mut scroll = clicked(BOTH);
            assert!(scroll.takes(button, true));
            assert!(scroll.is_idle());
            assert!(scroll.takes(button, false));
            assert!(!scroll.takes(button, true));
            assert!(!scroll.takes(button, false));
        }
        // The release of the press that began it is the page's.
        let mut scroll = pressed();
        scroll.start(Some(BOTH));
        assert!(!scroll.takes(MIDDLE, false));
    }

    #[test]
    fn the_wheel_ends_it_and_does_no_more() {
        let mut scroll = clicked(BOTH);
        assert!(scroll.wheel());
        assert!(scroll.is_idle());
        assert!(!scroll.wheel());
        // A press that waits is forgotten, and the wheel is the page's.
        let mut scroll = pressed();
        assert!(!scroll.wheel());
        assert!(scroll.is_idle());
    }

    #[test]
    fn escape_ends_it_and_is_taken_until_it_is_let_go() {
        let mut scroll = clicked(BOTH);
        assert!(scroll.escape(false));
        assert!(scroll.is_idle());
        // The window hears of one press more than once.
        assert!(scroll.escape(false));
        assert!(scroll.escape(true));
        assert!(!scroll.escape(false));
        assert!(!scroll.escape(true));
    }

    #[test]
    fn another_tab_or_page_ends_it() {
        for now in [Some(8), None] {
            let mut scroll = clicked(BOTH);
            scroll.now_at(HERE);
            assert!(scroll.is_scrolling());
            scroll.now_at(now);
            assert!(scroll.is_idle());

            let mut scroll = pressed();
            scroll.now_at(now);
            scroll.start(Some(BOTH));
            assert!(scroll.is_idle());
        }
    }

    #[test]
    fn a_click_sets_the_sign_and_the_page_waits_in_the_still_zone() {
        let mut scroll = clicked(BOTH);
        assert_eq!(scroll.sign(), Some(((100.0, 100.0), BOTH)));
        scroll.moved((100.0 + STILL, 100.0 - STILL));
        assert_eq!(scroll.speed(), (0.0, 0.0));
        scroll.moved((100.0, 100.0 + STILL + 1.0));
        assert!(scroll.speed().1 > 0.0);
    }

    #[test]
    fn the_speed_grows_with_the_distance_and_follows_the_direction() {
        let mut scroll = clicked(BOTH);
        let mut at = |x: f32, y: f32| {
            scroll.moved((x, y));
            scroll.speed()
        };
        let near = at(100.0, 150.0).1;
        let far = at(100.0, 250.0).1;
        assert!(near > 0.0 && far > 2.0 * near, "{near} {far}");
        assert_eq!(at(100.0, -50.0).1, -far);
        assert!(at(250.0, 100.0).0 > 0.0);
        assert!(at(-50.0, 100.0).0 < 0.0);
        assert!(scroll.is_scrolling());
    }

    #[test]
    fn only_the_ways_of_the_area_are_gone() {
        let mut scroll = clicked(DOWN);
        scroll.moved((300.0, 300.0));
        assert_eq!(scroll.speed().0, 0.0);
        assert!(scroll.speed().1 > 0.0);
    }

    #[test]
    fn an_area_that_cannot_scroll_shows_no_sign() {
        let mut scroll = pressed();
        scroll.start(None);
        assert_eq!(scroll.sign(), None);
        assert!(scroll.is_idle());
    }

    #[test]
    fn nothing_starts_without_a_press() {
        let mut scroll = Scroll::default();
        scroll.start(Some(BOTH));
        assert!(scroll.is_idle());
    }

    #[test]
    fn holding_the_button_and_moving_scrolls_only_while_it_is_held() {
        let mut scroll = pressed();
        scroll.start(Some(BOTH));
        scroll.moved((100.0, 200.0));
        assert!(scroll.speed().1 > 0.0);
        // Back inside the still zone it is still a drag.
        scroll.moved((100.0, 101.0));
        scroll.release(Instant::now());
        assert!(scroll.is_idle());
    }

    #[test]
    fn only_the_press_that_waits_is_answered() {
        let mut scroll = pressed();
        assert_eq!(scroll.answered(PRESS - 1, Instant::now()), None);
        assert_eq!(scroll.answered(PRESS, Instant::now()), Some((100.0, 100.0)));
    }

    #[test]
    fn the_wait_for_an_answer_ends_soon_after_the_release() {
        let released = Instant::now();
        let mut scroll = pressed();
        scroll.release(released);
        assert!(scroll.answered(PRESS, released + ANSWER_WAIT).is_some());
        let late = released + ANSWER_WAIT + Duration::from_millis(1);
        assert_eq!(scroll.answered(PRESS, late), None);
        assert!(scroll.is_idle());

        // So does a pointer that leaves the sign's place after the release.
        let mut scroll = pressed();
        scroll.release(released);
        scroll.moved((100.0, 200.0));
        assert_eq!(scroll.answered(PRESS, released), None);
        assert!(scroll.is_idle());
    }

    #[test]
    fn a_drag_that_is_over_before_the_engine_answers_starts_nothing() {
        let mut scroll = pressed();
        scroll.moved((100.0, 200.0));
        scroll.release(Instant::now());
        scroll.start(Some(BOTH));
        assert!(scroll.is_idle());
    }

    #[test]
    fn a_hand_that_shakes_still_clicks() {
        let mut scroll = pressed();
        scroll.start(Some(BOTH));
        scroll.moved((104.0, 96.0));
        scroll.release(Instant::now());
        assert!(scroll.is_scrolling());
        scroll.moved((100.0, 200.0));
        scroll.release(Instant::now());
        assert!(scroll.is_scrolling());
        scroll.end();
        assert!(scroll.is_idle());
        assert_eq!(scroll.speed(), (0.0, 0.0));
    }

    /// Whether the sign for `axes` is dark `x`, `y` from its middle.
    fn dark(axes: Axes, x: i32, y: i32) -> bool {
        let (side, pixels) = sign_picture(1.0, axes);
        let index = ((16 + y) * side as i32 + 16 + x) as usize * 4;
        pixels[index] == 32 && pixels[index + 3] == 255
    }

    #[test]
    fn the_sign_has_an_arrow_for_each_way_the_area_can_go() {
        for (x, y) in [(0, -11), (0, 10)] {
            assert!(dark(BOTH, x, y) && dark(DOWN, x, y));
        }
        for (x, y) in [(-11, 0), (10, 0)] {
            assert!(dark(BOTH, x, y) && !dark(DOWN, x, y));
        }
        assert!(dark(DOWN, 0, 0));
        let (side, pixels) = sign_picture(1.5, BOTH);
        assert_eq!(side, 48);
        assert_eq!(pixels.len(), 48 * 48 * 4);
        assert_eq!(pixels[3], 0);
    }
}
