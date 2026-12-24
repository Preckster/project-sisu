// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rows under the toolbar, laid out as in windows of many widths: no control ends outside
//! the window, and none is squeezed (issue #1106).

use std::borrow::Cow;

use iced::advanced::graphics::text::font_system;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::{Focusable, TextInput, focusable};
use iced::advanced::widget::{Id, Operation, Tree};
use iced::widget::column;
use iced::{Pixels, Rectangle};

use super::*;
use crate::app::view::gone_find_bar;
use crate::broken::line;
use crate::look::{Colours, Scheme, System, Variant};
use crate::notice::Row;
use crate::permission::{Answer, Kind, Question};
use crate::strings::broken::{LINE_REFUSED_ASKED, fill};
use crate::{notice_view, question_view};

/// The widths of the window in logical pixels: 480 pixels of screen with the text at 200%, 150%,
/// 125% and 100%, then 600 and 1000 the same way, and the widths where a shape changes.
const WIDTHS: [f32; 17] = [
    240.0, 300.0, 320.0, 359.0, 360.0, 384.0, 400.0, 479.0, 480.0, 500.0, 600.0, 639.0, 640.0,
    667.0, 720.0, 1000.0, 2000.0,
];

/// The places of everything that has an id.
#[derive(Default)]
struct Places(Vec<(Id, Rectangle)>);

impl Operation for Places {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(id) = id {
            self.0.push((id.clone(), bounds));
        }
    }

    fn text_input(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn TextInput) {
        if let Some(id) = id {
            self.0.push((id.clone(), bounds));
        }
    }
}

impl Places {
    fn of(&self, id: impl Into<Id>) -> Rectangle {
        let id = id.into();
        self.0
            .iter()
            .find(|(at, _)| *at == id)
            .unwrap_or_else(|| panic!("no place for {id:?}"))
            .1
    }
}

fn paint() -> Paint {
    Paint::new(Colours::new(
        Scheme::Fjord,
        Variant::Light,
        &System::default(),
    ))
}

/// Lays a row out with the room that the window has for what is under the toolbar.
fn laid_out(width: f32, element: Element<'_, Message>) -> Places {
    font_system()
        .write()
        .expect("the fonts")
        .load_font(Cow::Borrowed(crate::fonts::REGULAR_BYTES));
    let mut page: Element<'_, Message> = column![element].padding(look::GAP).width(Fill).into();
    let renderer = crate::drawing::processor_renderer(crate::fonts::REGULAR, Pixels(16.0));
    let mut tree = Tree::new(&page);
    // The window's edge, where it draws its own title bar.
    let room = Size::new(width - 2.0 * look::EDGE_WIDTH, 2000.0);
    let node =
        page.as_widget_mut()
            .layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, room));
    let mut places = Places::default();
    page.as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut places);
    places
}

/// The control is in the window, with the panel's room to its right.
fn inside(width: f32, place: Rectangle, what: &str) {
    let right = width - 2.0 * look::EDGE_WIDTH - look::GAP - look::PANEL_PADDING;
    assert!(
        place.x >= look::GAP && place.x + place.width <= right + 0.5,
        "{what} at {width}: {place:?} ends after {right}"
    );
}

fn bar(width: f32) -> Places {
    let facts = crate::find::Facts {
        query: "needle".to_owned(),
        count: "No matches".to_owned(),
    };
    laid_out(
        width,
        find_bar(paint(), &facts, Focus::Find, [true; 3], width, 1.0),
    )
}

#[test]
fn every_control_of_the_find_bar_is_in_the_window_and_whole() {
    let commands = [Command::FindPrevious, Command::FindNext, Command::FindClose];
    let wide = bar(2000.0);
    for width in WIDTHS {
        let places = bar(width);
        let field = places.of(Id::new(FIELD_ID));
        inside(width, field, "the field");
        assert!(field.width >= 80.0, "the field at {width}: {field:?}");
        for command in commands {
            let place = places.of(Id::new(command.name()));
            inside(width, place, command.name());
            // With words, as wide as where there is all the room; a sign, a square.
            let natural = if find_shape(width) == FindShape::Words {
                wide.of(Id::new(command.name())).width
            } else {
                look::TARGET
            };
            assert!(
                (place.width - natural).abs() < 0.5 && (place.height - look::TARGET).abs() < 0.5,
                "{} at {width}: {place:?}, not {natural} wide",
                command.name()
            );
        }
        // One row, or two in the narrowest windows: no words wrapped.
        let height = places.of(Id::new(BAR_ID)).height;
        let rows = if find_shape(width) == FindShape::TwoRows {
            2.0
        } else {
            1.0
        };
        let most = 2.0 * look::BAR_BLOCK + rows * 48.0;
        assert!(height <= most, "the bar at {width} is {height} high");
        if rows == 1.0 {
            for command in commands {
                let place = places.of(Id::new(command.name()));
                seven_above_and_below(places.of(Id::new(BAR_ID)), place, width);
            }
        }
    }
}

/// Sketch 9's room round the controls of the line, which the find bar has as well: the same
/// above as below.
fn seven_above_and_below(row: Rectangle, control: Rectangle, width: f32) {
    let above = control.y - row.y;
    let below = row.y + row.height - control.y - control.height;
    assert!(
        (above - 7.0).abs() < 0.5 && (below - 7.0).abs() < 0.5,
        "at {width}: {above} above and {below} below"
    );
}

/// The bar that is going lies where the open one stood (issue #1223).
#[test]
fn the_going_find_bar_has_the_places_of_the_open_one() {
    let facts = crate::find::Facts {
        query: "needle".to_owned(),
        count: "No matches".to_owned(),
    };
    for width in WIDTHS {
        let open = bar(width);
        let going = find_bar(paint(), &facts, Focus::Find, [true; 3], width, 1.0);
        let going = laid_out(width, gone_find_bar(paint(), going, |bar| bar));
        for id in [BAR_ID, FIELD_ID] {
            let (open, going) = (open.of(Id::new(id)), going.of(Id::new(id)));
            assert_eq!(open, going, "{id} at {width}");
        }
    }
}

#[test]
fn the_field_gets_narrower_before_the_words_give_way() {
    let field = |width| bar(width).of(Id::new(FIELD_ID)).width;
    // Sketch 12's field, with the ring round it.
    let face = look::FIND_FIELD_WIDTH - 2.0 * (look::RING_WIDTH + look::RING_GAP);
    for width in [720.0, 1000.0, 2000.0] {
        assert!(
            (field(width) - face).abs() < 0.5,
            "at {width}: {}",
            field(width)
        );
    }
    assert!(field(2000.0) > field(660.0));
    assert!(field(660.0) >= 100.0);
    let sign = |width| bar(width).of(Id::new(Command::FindNext.name())).width;
    assert!(sign(640.0) > look::TARGET);
    assert!((sign(639.0) - look::TARGET).abs() < 0.5);
}

#[test]
fn the_line_under_the_toolbar_is_in_the_window() {
    let shown = Row {
        sentence: fill(
            LINE_REFUSED_ASKED,
            &[("site", "a-rather-long-name.example")],
        ),
        buttons: vec![line::Button::Copy, line::Button::Close],
        copied: true,
    };
    for width in WIDTHS {
        let stacked = crate::toolbar::rows_are_stacked(width);
        let places = laid_out(
            width,
            notice_view::line(paint(), &shown, None, |_| Message::CloseMenu, stacked, 1.0),
        );
        for index in 0..2 {
            let place = places.of(Id::from(format!("line-button-{index}")));
            inside(width, place, "a button of the line");
            assert!(
                place.width >= look::TARGET && (place.height - look::TARGET).abs() < 0.5,
                "button {index} at {width}: {place:?}"
            );
        }
        // A sentence that is squeezed to a few letters makes the line very high.
        let height = places.of(Id::new("line")).height;
        // In the narrowest windows the buttons are under each other, below the sentence.
        let most = if width < 360.0 { 320.0 } else { 180.0 };
        assert!(height < most, "the line at {width} is {height} high");
        // Where the sentence is on one row, the room is that of the sketch.
        if width >= 1000.0 {
            for index in 0..2 {
                let place = places.of(Id::from(format!("line-button-{index}")));
                seven_above_and_below(places.of(Id::new("line")), place, width);
            }
        }
    }
}

#[test]
fn the_question_of_a_site_is_in_the_window() {
    let question = Question::new(&[Kind::Location], "a-rather-long-name.example", false, None);
    for width in WIDTHS {
        let stacked = crate::toolbar::rows_are_stacked(width);
        let places = laid_out(
            width,
            question_view::card(
                paint(),
                &question,
                1.0,
                Focus::Page,
                |_| Message::CloseMenu,
                stacked,
            ),
        );
        let card = places.of(Id::new(question_view::QUESTION_ID));
        assert!(
            card.x + card.width <= width - 2.0 * look::EDGE_WIDTH - look::GAP + 0.5 &&
                card.width <= look::QUESTION_WIDTH,
            "the question at {width}: {card:?}"
        );
        for answer in Answer::ALL {
            let place = places.of(question_view::answer_id(answer));
            inside(width, place, "an answer");
            // Wide enough for its words on one line: "Allow this time" is the longest.
            assert!(place.width >= 110.0, "{answer:?} at {width}: {place:?}");
        }
    }
}

/// Whether a field of the tree has the keyboard.
#[derive(Default)]
struct Focused(bool);

impl Operation for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if id == Some(&Id::new(FIELD_ID)) {
            self.0 = state.is_focused();
        }
    }
}

/// The window is made wider or narrower while the keyboard is in the field.
#[test]
fn the_field_keeps_the_keyboard_when_the_shape_of_the_bar_changes() {
    let facts = crate::find::Facts {
        query: "needle".to_owned(),
        count: "No matches".to_owned(),
    };
    let bar = |width| find_bar(paint(), &facts, Focus::Find, [true; 3], width, 1.0);
    let renderer = crate::drawing::processor_renderer(crate::fonts::REGULAR, Pixels(16.0));
    let limits = layout::Limits::new(Size::ZERO, Size::new(1000.0, 2000.0));
    for (from, to) in [(400.0, 300.0), (300.0, 400.0), (700.0, 600.0)] {
        let mut before = bar(from);
        let mut tree = Tree::new(&before);
        let node = before.as_widget_mut().layout(&mut tree, &renderer, &limits);
        before.as_widget_mut().operate(
            &mut tree,
            Layout::new(&node),
            &renderer,
            &mut focusable::focus::<()>(Id::new(FIELD_ID)),
        );

        let mut after = bar(to);
        tree.diff(after.as_widget());
        let node = after.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let mut focused = Focused::default();
        after
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut focused);
        assert!(focused.0, "the keyboard is lost from {from} to {to}");
    }
}
