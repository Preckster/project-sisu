// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finger and mouse events given to a scrolling part with rows in it, as the window gives them.

use iced::advanced::clipboard;
use iced::widget::{Space, button, column, row, scrollable, stack, toggler};
use iced::{Font, Pixels, Theme};

use super::*;

#[derive(Clone, Debug, PartialEq)]
enum Said {
    Row,
    Button,
    Switch,
    Scrolled(f32),
}

type Page = Element<'static, Said, Theme, iced::Renderer>;

/// A page 200 by 100 that scrolls, with a row 200 by 60 over 400 pixels of nothing. The row has
/// a button at its left (0 to 50) and a switch after it, and is inside an area of the whole list
/// besides, as the rows of Settings are.
fn page() -> Page {
    let line = row![
        button(Space::new())
            .width(50)
            .height(60)
            .on_press(Said::Button),
        toggler(false).size(20).on_toggle(|_| Said::Switch),
        Space::new().width(Length::Fill).height(60),
    ];
    let list = column![
        area(line, Some(Said::Row)),
        Space::new().width(200).height(400)
    ];
    scrollable(area(list, None))
        .width(200)
        .height(100)
        .on_scroll(|viewport| Said::Scrolled(viewport.absolute_offset().y))
        .into()
}

struct Window {
    page: Page,
    tree: Tree,
    renderer: iced::Renderer,
    node: layout::Node,
    cursor: mouse::Cursor,
    said: Vec<Said>,
}

impl Window {
    fn new() -> Window {
        Window::of(page())
    }

    fn of(mut page: Page) -> Window {
        let renderer = iced::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&page);
        let limits = layout::Limits::new(Size::ZERO, Size::new(200.0, 100.0));
        let node = page.as_widget_mut().layout(&mut tree, &renderer, &limits);
        Window {
            page,
            tree,
            renderer,
            node,
            cursor: mouse::Cursor::Unavailable,
            said: Vec::new(),
        }
    }

    fn give(&mut self, event: Event) {
        let mut shell = Shell::new(&mut self.said);
        self.page.as_widget_mut().update(
            &mut self.tree,
            &event,
            Layout::new(&self.node),
            self.cursor,
            &self.renderer,
            &mut clipboard::Null,
            &mut shell,
            &Rectangle::with_size(Size::new(200.0, 100.0)),
        );
    }

    fn finger(&mut self, id: u64, what: fn(Finger, Point) -> touch::Event, x: f32, y: f32) {
        let position = Point::new(x, y);
        self.cursor = mouse::Cursor::Available(position);
        self.give(Event::Touch(what(Finger(id), position)));
    }

    fn down(&mut self, id: u64, x: f32, y: f32) {
        self.finger(
            id,
            |id, position| touch::Event::FingerPressed { id, position },
            x,
            y,
        );
    }

    fn to(&mut self, id: u64, x: f32, y: f32) {
        self.finger(
            id,
            |id, position| touch::Event::FingerMoved { id, position },
            x,
            y,
        );
    }

    fn up(&mut self, id: u64, x: f32, y: f32) {
        self.finger(
            id,
            |id, position| touch::Event::FingerLifted { id, position },
            x,
            y,
        );
    }

    fn mouse(&mut self, event: mouse::Event, x: f32, y: f32) {
        self.cursor = mouse::Cursor::Available(Point::new(x, y));
        self.give(Event::Mouse(event));
    }

    /// What was said, without where the page stands.
    fn acts(&self) -> Vec<Said> {
        self.said
            .iter()
            .filter(|said| !matches!(said, Said::Scrolled(_)))
            .cloned()
            .collect()
    }

    fn scrolled(&self) -> f32 {
        self.said
            .iter()
            .rev()
            .find_map(|said| match said {
                Said::Scrolled(y) => Some(*y),
                _ => None,
            })
            .unwrap_or(0.0)
    }
}

/// The middle of the button, of the switch and of the bare part of the row.
const PLACES: [(f32, Said); 3] = [
    (25.0, Said::Button),
    (60.0, Said::Switch),
    (150.0, Said::Row),
];

#[test]
fn a_tap_acts_once_and_only_when_the_finger_lifts() {
    for (x, said) in PLACES {
        let mut window = Window::new();
        window.down(1, x, 10.0);
        assert_eq!(window.acts(), [], "nothing at the press at {x}");
        window.to(1, x + 3.0, 12.0);
        window.up(1, x + 3.0, 12.0);
        assert_eq!(window.acts(), [said], "at {x}");
    }
}

#[test]
fn a_swipe_scrolls_and_acts_on_nothing() {
    for (x, _) in PLACES {
        let mut window = Window::new();
        window.down(1, x, 50.0);
        window.to(1, x, 30.0);
        window.to(1, x, 10.0);
        window.up(1, x, 10.0);
        assert_eq!(window.scrolled(), 40.0, "from {x}");
        assert_eq!(window.acts(), [], "from {x}");
    }
}

#[test]
fn a_finger_that_comes_back_after_a_swipe_acts_on_nothing() {
    for (x, _) in PLACES {
        let mut window = Window::new();
        window.down(1, x, 40.0);
        window.to(1, x, 20.0);
        window.to(1, x, 40.0);
        window.up(1, x, 40.0);
        assert_eq!(window.acts(), [], "from {x}");
    }
}

#[test]
fn a_finger_that_leaves_the_row_acts_on_nothing() {
    for (x, _) in PLACES {
        let mut window = Window::new();
        // Three pixels, over the lower edge of the row.
        window.down(1, x, 58.0);
        window.to(1, x, 61.0);
        window.up(1, x, 61.0);
        assert_eq!(window.acts(), [], "from {x}");
    }
}

#[test]
fn a_press_that_leaves_the_button_does_not_turn_the_row() {
    let mut window = Window::new();
    window.down(1, 48.0, 10.0);
    window.to(1, 52.0, 10.0);
    window.up(1, 52.0, 10.0);
    assert_eq!(window.acts(), []);
}

#[test]
fn two_fingers_act_on_nothing_and_the_next_tap_acts() {
    let mut window = Window::new();
    window.down(1, 150.0, 10.0);
    window.down(2, 25.0, 10.0);
    window.up(2, 25.0, 10.0);
    window.up(1, 150.0, 10.0);
    assert_eq!(window.acts(), []);
    // The other way round, and the second outside the row.
    window.down(1, 25.0, 10.0);
    window.down(2, 150.0, 80.0);
    window.up(1, 25.0, 10.0);
    window.up(2, 150.0, 80.0);
    assert_eq!(window.acts(), []);
    window.down(3, 150.0, 10.0);
    window.up(3, 150.0, 10.0);
    assert_eq!(window.acts(), [Said::Row]);
}

/// While it is pressed, a button in a layer above keeps the lift of any finger, and the area
/// under it never hears of it.
#[test]
fn a_lift_that_a_layer_above_keeps_does_not_leave_a_finger_down() {
    let row = area(Space::new().width(200).height(60), Some(Said::Row));
    let card = button(Space::new())
        .width(50)
        .height(30)
        .on_press(Said::Button);
    let layers = stack![
        scrollable(row).width(200).height(100),
        column![
            Space::new().height(70),
            row![Space::new().width(150), card]
        ],
    ];
    let mut window = Window::of(layers.into());
    window.down(1, 50.0, 10.0);
    window.down(2, 175.0, 85.0);
    window.up(1, 50.0, 10.0);
    window.up(2, 175.0, 85.0);
    window.said.clear();
    for id in 3..6 {
        window.down(id, 50.0, 10.0);
        window.up(id, 50.0, 10.0);
    }
    assert_eq!(window.acts(), [Said::Row, Said::Row, Said::Row]);
}

#[test]
fn a_finger_that_the_system_takes_away_is_no_longer_down() {
    let mut window = Window::new();
    window.down(1, 25.0, 10.0);
    window.finger(
        1,
        |id, position| touch::Event::FingerLost { id, position },
        25.0,
        10.0,
    );
    window.down(2, 150.0, 10.0);
    window.up(2, 150.0, 10.0);
    assert_eq!(window.acts(), [Said::Row]);
}

#[test]
fn the_mouse_acts_when_the_button_lifts_over_where_it_went_down() {
    let pressed = mouse::Event::ButtonPressed(mouse::Button::Left);
    let released = mouse::Event::ButtonReleased(mouse::Button::Left);
    let moved = |x, y| mouse::Event::CursorMoved {
        position: Point::new(x, y),
    };
    for (x, said) in PLACES {
        let mut window = Window::new();
        window.mouse(pressed, x, 10.0);
        assert_eq!(window.acts(), [], "nothing at the press at {x}");
        window.mouse(released, x, 10.0);
        assert_eq!(window.acts(), [said], "at {x}");
        window.mouse(pressed, x, 10.0);
        window.mouse(moved(x, 30.0), x, 30.0);
        window.mouse(released, x, 30.0);
        assert_eq!(window.acts().len(), 1, "after a drag from {x}");
    }
}
