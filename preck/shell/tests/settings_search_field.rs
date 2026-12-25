// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The search field and the switches of the settings page (issue #548): a long text stays in
//! one line, cut off at the edges of the field, with its end (where the caret is) in view; the
//! mouse and a finger press the field, and a switch and the rest of its row when they lift.
//! The parts are laid out as the window lays them out; no window is opened.

use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::widget::operation::{Operation, Scrollable};
use iced::advanced::widget::{Id, Tree};
use iced::advanced::{Shell, clipboard};
use iced::widget::column;
use iced::{Element, Event, Font, Pixels, Point, Rectangle, Renderer, Size, Vector, mouse, touch};
use preck_shell::look::{self, Colours, Scheme, System, Variant};
use preck_shell::paint::Paint;
use preck_shell::settings::describe::{Act, Item, Kind, Region};
use preck_shell::settings_view::{cards_of, search_field, switch};

fn paint() -> Paint {
    Paint::new(Colours::new(
        Scheme::Fjord,
        Variant::Light,
        &System::default(),
    ))
}

fn laid<M>(widget: &mut Element<'_, M>, width: f32) -> (Renderer, Tree, Node) {
    let renderer = preck_shell::drawing::processor_renderer(Font::DEFAULT, Pixels(look::TEXT));
    let mut tree = Tree::new(&*widget);
    let limits = Limits::new(Size::ZERO, Size::new(width, 1000.0));
    let node = widget.as_widget_mut().layout(&mut tree, &renderer, &limits);
    (renderer, tree, node)
}

/// The scrolling part of the field: its own place, that of what it holds, and how far what it
/// holds is moved to the left.
#[derive(Default)]
struct Line(Option<(Rectangle, Rectangle, Vector)>);

impl Operation for Line {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.0 = Some((bounds, content_bounds, translation));
    }
}

/// The height of the field, and the line in it.
fn laid_out(words: &str, width: f32) -> (f32, Rectangle, Rectangle, Vector) {
    let mut field: Element<'_, ()> = search_field(paint(), words.to_owned(), 1.0, ());
    let (renderer, mut tree, node) = laid(&mut field, width);
    let mut line = Line::default();
    field
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut line);
    let (bounds, content, translation) = line.0.expect("the text of the field scrolls");
    (node.size().height, bounds, content, translation)
}

/// Where each line of text is.
#[derive(Default)]
struct Words(Vec<(String, Rectangle)>);

impl Operation for Words {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.push((text.to_owned(), bounds));
    }
}

/// Where the line of text `words` is in a widget laid out 600 wide.
fn place<M>(widget: &mut Element<'_, M>, words: &str) -> Rectangle {
    let (renderer, mut tree, node) = laid(widget, 600.0);
    let mut found = Words::default();
    widget
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut found);
    found
        .0
        .iter()
        .find(|(text, _)| text == words)
        .unwrap_or_else(|| panic!("no {words:?} in {:?}", found.0))
        .1
}

/// How many messages the left button and a finger at `at` each send: by the press, and by the
/// press and the lift together.
fn pressed<M>(widget: &mut Element<'_, M>, at: Point) -> [(usize, usize); 2] {
    let id = touch::Finger(0);
    [
        [
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        [
            Event::Touch(touch::Event::FingerPressed { id, position: at }),
            Event::Touch(touch::Event::FingerLifted { id, position: at }),
        ],
    ]
    .map(|events| {
        let (renderer, mut tree, node) = laid(widget, 600.0);
        let mut sent = Vec::new();
        let [by_press, by_both] = events.map(|event| {
            let mut shell = Shell::new(&mut sent);
            widget.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                mouse::Cursor::Available(at),
                &renderer,
                &mut clipboard::Null,
                &mut shell,
                &Rectangle::with_size(Size::new(600.0, 1000.0)),
            );
            sent.len()
        });
        (by_press, by_both)
    })
}

#[test]
fn a_long_text_stays_on_one_line_inside_the_field_with_its_end_in_view() {
    let (_, _, one_line, _) = laid_out("a|", 300.0);
    for words in [
        "cookies_and_site_data_when_you_close_the_browser_and_all_the_rest|",
        "cookies and site data when you close the browser and all the rest|",
    ] {
        let (height, bounds, content, translation) = laid_out(words, 300.0);
        assert_eq!(height, look::TARGET, "{words}");
        assert_eq!(content.height, one_line.height, "{words}: it wrapped");
        // A lower line leaves marks on the screen.
        assert_eq!(content.height, look::TARGET, "{words}");
        assert!(
            content.width > bounds.width,
            "{words}: the text is too short"
        );
        assert!(bounds.x + bounds.width <= 300.0, "{words}: {bounds:?}");
        // The offset is in whole pixels.
        assert!(
            (translation.x - (content.width - bounds.width)).abs() < 1.0,
            "{words}: {translation:?}"
        );
    }
}

#[test]
fn a_short_text_is_not_moved() {
    let (_, _, _, translation) = laid_out("cookies|", 300.0);
    assert_eq!(translation.x, 0.0);
}

#[test]
fn the_mouse_and_a_finger_press_the_search_field_on_its_text() {
    let mut field: Element<'_, ()> = search_field(paint(), "cookies|".to_owned(), 1.0, ());
    let text = place(&mut field, "cookies|");
    assert_eq!(pressed(&mut field, text.center()), [(1, 1); 2]);
}

#[test]
fn a_switch_and_the_rest_of_its_row_are_pressed_when_the_press_lifts() {
    let items = [Item {
        depth: 1,
        region: Region::Main,
        kind: Kind::Switch { on: true },
        name: "Block ads".to_owned(),
        label: String::new(),
        description: Vec::new(),
        value: "On".to_owned(),
        stop: None,
        inside: None,
        act: Act::None,
        place: None,
        changed: false,
        fixed: false,
        disabled: false,
    }];
    let control = switch(
        paint(),
        true,
        "On".to_owned(),
        false,
        Act::None,
        "Block ads",
    );
    let rows = cards_of(paint(), &items, vec![Some(control)], |act| act, None);
    let mut card: Element<'_, Act> = column(rows).into();
    let name = place(&mut card, "Block ads");
    let word = place(&mut card, "On");
    assert_eq!(pressed(&mut card, name.center()), [(0, 1); 2], "the name");
    assert_eq!(pressed(&mut card, word.center()), [(0, 1); 2], "the word");
    // The switch stands after the word, the gap and the room of its ring.
    let left = word.x + word.width + look::GAP + look::RING_WIDTH + look::RING_GAP;
    let on_it = Point::new(left + look::SWITCH_HEIGHT, word.center_y());
    assert_eq!(pressed(&mut card, on_it), [(0, 1); 2], "the switch");
    let above = Point::new(on_it.x, word.center_y() - look::SWITCH_HEIGHT / 2.0 - 1.0);
    assert_eq!(pressed(&mut card, above), [(0, 1); 2], "above the switch");
}
