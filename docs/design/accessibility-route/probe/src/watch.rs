// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A see-through wrapper around Iced's text field that says where its caret is.
//!
//! Iced's text field keeps its caret to itself: what it offers to an [`Operation`] can move the
//! caret but cannot read it. A screen reader needs to know where the caret is, to say the
//! character or the word it has moved to. The wrapper is the field's own widget in every
//! respect, with one addition: after the field has answered an operation, the wrapper reads the
//! caret from the field's state, which Iced does make public, and offers it to the operation as
//! well. Nothing in Iced is changed.

use std::any::Any;

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, text};
use iced::widget::text_input::{self, TextInput, cursor};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

/// Where the caret of a text field is, in characters from the start of the text. With a
/// selection, `anchor` is the end that stays and `focus` the end that moves; without one, they
/// are equal.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Caret {
    pub anchor: usize,
    pub focus: usize,
}

/// The state Iced's text field keeps, as the field itself names it.
type FieldState = text_input::State<<Renderer as text::Renderer>::Paragraph>;

pub struct Watched<'a, Message>
where
    Message: Clone,
{
    id: iced::advanced::widget::Id,
    value: String,
    field: TextInput<'a, Message>,
}

/// Wraps `field`, which shows `value` and has the name `id`.
pub fn watched<'a, Message>(
    id: &'static str,
    value: &str,
    field: TextInput<'a, Message>,
) -> Watched<'a, Message>
where
    Message: Clone,
{
    Watched {
        id: iced::advanced::widget::Id::new(id),
        value: value.to_owned(),
        field: field.id(id),
    }
}

impl<'a, Message> Widget<Message, Theme, Renderer> for Watched<'a, Message>
where
    Message: Clone,
{
    fn size(&self) -> Size<Length> {
        Widget::size(&self.field)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        Widget::layout(&mut self.field, tree, renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        Widget::draw(
            &self.field,
            tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn tag(&self) -> tree::Tag {
        Widget::tag(&self.field)
    }

    fn state(&self) -> tree::State {
        Widget::state(&self.field)
    }

    fn children(&self) -> Vec<Tree> {
        Widget::children(&self.field)
    }

    fn diff(&self, tree: &mut Tree) {
        Widget::diff(&self.field, tree);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        Widget::operate(&mut self.field, tree, layout, renderer, operation);

        let state = tree.state.downcast_ref::<FieldState>();
        let value = text_input::Value::new(&self.value);
        let mut caret = match state.cursor().state(&value) {
            cursor::State::Index(index) => Caret {
                anchor: index,
                focus: index,
            },
            cursor::State::Selection { start, end } => Caret {
                anchor: start,
                focus: end,
            },
        };
        operation.custom(Some(&self.id), layout.bounds(), &mut caret as &mut dyn Any);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        Widget::update(
            &mut self.field,
            tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        Widget::mouse_interaction(&self.field, tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        Widget::overlay(
            &mut self.field,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message> From<Watched<'a, Message>> for Element<'a, Message>
where
    Message: Clone + 'a,
{
    fn from(watched: Watched<'a, Message>) -> Self {
        Element::new(watched)
    }
}

/// The length in bytes of each character of `text`, as Iced's text field counts characters
/// (grapheme clusters). The caret's position is a count of these.
pub fn character_lengths(text: &str) -> Vec<u8> {
    let value = text_input::Value::new(text);
    let mut lengths = Vec::with_capacity(value.len());
    let mut before = 0;
    for index in 1..=value.len() {
        let until = value.until(index).to_string().len();
        lengths.push(u8::try_from(until - before).unwrap_or(u8::MAX));
        before = until;
    }
    lengths
}
