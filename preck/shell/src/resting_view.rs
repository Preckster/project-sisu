// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the address at rest ([`crate::resting`]) over the address field, whose own text is not
//! drawn then: Iced's text field has one colour and one weight. The widget takes no press, so a
//! press goes to the field under it.
//!
//! The site name is in the colour of the text and in the semibold face; the rest is in the
//! dimmer colour and the regular face (rule D7).

use iced::advanced::text::{Paragraph as _, Renderer as _, Shaping, Text, Wrapping};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Layout, Widget, layout, mouse, renderer};
use iced::alignment::Vertical;
use iced::widget::text::LineHeight;
use iced::{Color, Element, Fill, Font, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::resting::{Resting, Shown};
use crate::{fonts, look};

/// The height of the line of text, as the field under it has it.
fn height() -> f32 {
    f32::from(LineHeight::default().to_absolute(look::TEXT.into()))
}

fn run<C>(content: C, font: Font, bounds: Size) -> Text<C, Font> {
    Text {
        content,
        bounds,
        size: look::TEXT.into(),
        line_height: LineHeight::default(),
        font,
        align_x: iced::advanced::text::Alignment::Default,
        align_y: Vertical::Top,
        shaping: Shaping::default(),
        wrapping: Wrapping::None,
    }
}

fn width_of(content: &str, font: Font) -> f32 {
    let text = run(content, font, Size::INFINITE);
    <Renderer as iced::advanced::text::Renderer>::Paragraph::with_text(text).min_width()
}

/// The three pieces as far as they fit, and the width of each.
#[derive(Default)]
struct Fitted {
    pieces: [(String, f32); 3],
}

const FONTS: [Font; 3] = [fonts::REGULAR, fonts::BOLD, fonts::REGULAR];

fn measured(shown: Shown) -> Fitted {
    let Shown {
        before,
        strong,
        after,
    } = shown;
    let mut words = [before, strong, after].into_iter();
    Fitted {
        pieces: FONTS.map(|font| {
            let word = words.next().unwrap_or_default();
            let width = width_of(&word, font);
            (word, width)
        }),
    }
}

/// The address at rest, as wide as it is given.
pub struct RestingText {
    pub address: Resting,
    pub dim: Color,
}

impl<M> Widget<M, Theme, Renderer> for RestingText {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Fitted>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Fitted::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Length::Fixed(height()))
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let shown = self.address.cut(|shown| {
            width_of(&shown.before, FONTS[0]) +
                width_of(&shown.strong, FONTS[1]) +
                width_of(&shown.after, FONTS[2]) <=
                width
        });
        *tree.state.downcast_mut::<Fitted>() = measured(shown);
        layout::Node::new(Size::new(width, height()))
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let colours = [self.dim, style.text_color, self.dim];
        let mut x = bounds.x;
        let pieces = &tree.state.downcast_ref::<Fitted>().pieces;
        for (((word, width), font), colour) in pieces.iter().zip(FONTS).zip(colours) {
            if !word.is_empty() {
                renderer.fill_text(
                    // A size without an end is lost in the renderer: all but the first
                    // letter goes missing.
                    run(word.clone(), font, Size::new(width.ceil(), height())),
                    Point::new(x, bounds.y),
                    colour,
                    clip,
                );
            }
            x += width;
        }
    }
}

impl<'a, M: 'a> From<RestingText> for Element<'a, M> {
    fn from(text: RestingText) -> Element<'a, M> {
        Element::new(text)
    }
}
