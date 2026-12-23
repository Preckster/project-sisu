// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The search field of the settings page holds a long text in one line, cut off at its edges,
//! with the end of the text (where the caret is) in view (issue #548). The field is laid out as
//! the window lays it out; no window is opened.

use iced::advanced::layout::{Layout, Limits};
use iced::advanced::widget::operation::{Operation, Scrollable};
use iced::advanced::widget::{Id, Tree};
use iced::{Element, Font, Pixels, Rectangle, Renderer, Size, Vector};
use preck_shell::look::{self, Colours, Scheme, System, Variant};
use preck_shell::paint::Paint;
use preck_shell::settings_view::search_field;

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
    let paint = Paint::new(Colours::new(
        Scheme::Fjord,
        Variant::Light,
        &System::default(),
    ));
    let mut field: Element<'_, ()> = search_field(paint, words.to_owned(), 1.0).into();
    let renderer = Renderer::new(Font::DEFAULT, Pixels(look::TEXT));
    let mut tree = Tree::new(&field);
    let limits = Limits::new(Size::ZERO, Size::new(width, 1000.0));
    let node = field.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let mut line = Line::default();
    field
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut line);
    let (bounds, content, translation) = line.0.expect("the text of the field scrolls");
    (node.size().height, bounds, content, translation)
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
