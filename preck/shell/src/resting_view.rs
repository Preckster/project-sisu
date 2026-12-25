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
use iced::advanced::{Layout, Renderer as _, Widget, layout, mouse, renderer};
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

/// The faces of the three pieces of `address`.
fn faces(address: &Resting) -> [Font; 3] {
    let middle = if address.is_regular() {
        fonts::REGULAR
    } else {
        fonts::BOLD
    };
    [fonts::REGULAR, middle, fonts::REGULAR]
}

fn measured(shown: Shown, faces: [Font; 3]) -> Fitted {
    let Shown {
        before,
        strong,
        after,
    } = shown;
    let mut words = [before, strong, after].into_iter();
    Fitted {
        pieces: faces.map(|font| {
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
        let faces = faces(&self.address);
        let shown = self.address.cut(|shown| {
            width_of(&shown.before, faces[0]) +
                width_of(&shown.strong, faces[1]) +
                width_of(&shown.after, faces[2]) <=
                width
        });
        *tree.state.downcast_mut::<Fitted>() = measured(shown, faces);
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
        // A layer of its own: the clip of a text alone does not hold it, and no text may cover
        // what stands after the field. The software renderer puts no mask on a text whose own
        // clip lies inside the layer, so the text's clip is made a little larger than the layer.
        let loose = clip.expand(1.0);
        renderer.with_layer(clip, |renderer| {
            for (((word, width), font), colour) in
                pieces.iter().zip(faces(&self.address)).zip(colours)
            {
                if !word.is_empty() {
                    renderer.fill_text(
                        // A size without an end is lost in the renderer: all but the first
                        // letter goes missing.
                        run(word.clone(), font, Size::new(width.ceil(), height())),
                        Point::new(x, bounds.y),
                        colour,
                        loose,
                    );
                }
                x += width;
            }
        });
    }
}

impl<'a, M: 'a> From<RestingText> for Element<'a, M> {
    fn from(text: RestingText) -> Element<'a, M> {
        Element::new(text)
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use iced::advanced::graphics::text::font_system;

    use super::*;
    use crate::resting::resting;

    /// The window's own letters have their own widths, so the rule is tried with them: no
    /// address with a port is wider than its field, where the field would clip it. The field is
    /// measured in the window's own pixels, of which two of the screen's make one at a text size
    /// of 200%: the steps of half a pixel are each pixel of the screen there.
    #[test]
    fn a_port_is_never_clipped_in_a_narrow_field() {
        for bytes in [fonts::REGULAR_BYTES, fonts::BOLD_BYTES] {
            font_system()
                .write()
                .expect("the fonts")
                .load_font(Cow::Borrowed(bytes));
        }
        let long = format!("http://www.{}.test:65535/", "long-name-".repeat(6));
        for (address, port) in [
            ("http://localhost:8188/", ":8188"),
            (long.as_str(), ":65535"),
        ] {
            let address = resting(address);
            let faces = faces(&address);
            let total = |shown: &Shown| {
                measured(shown.clone(), faces)
                    .pieces
                    .iter()
                    .map(|(_, width)| width)
                    .sum::<f32>()
            };
            // From a field three marks wide, which holds more than the mark alone.
            let least = width_of("…", faces[1]) * 3.0;
            for half_pixels in (least * 2.0).ceil() as u32..=600 {
                let width = half_pixels as f32 / 2.0;
                let shown = address.cut(|shown| total(shown) <= width);
                assert!(total(&shown) <= width, "{width}: {shown:?}");
                assert!(
                    shown.after == port || shown.after.ends_with('…') || shown.strong.is_empty(),
                    "{width}: {shown:?}"
                );
            }
        }
    }

    #[test]
    fn a_page_of_ours_is_not_bold_and_a_site_name_is() {
        assert_eq!(faces(&resting("about:settings")), [fonts::REGULAR; 3]);
        assert_eq!(faces(&resting("https://example.org/"))[1], fonts::BOLD);
    }
}
