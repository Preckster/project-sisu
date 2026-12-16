// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A see-through wrapper around Iced's text field that says where its caret is.
//!
//! Iced's text field keeps its caret to itself: what it offers to an `Operation` can move the
//! caret (`TextInput::move_cursor_to`, `select_range`) but cannot read it. A screen reader must
//! know where the caret is, to say the character or the word it has reached, and what is
//! selected. The wrapper is the field's own widget in every respect, with one addition: after the
//! field has answered an operation, the wrapper reads the caret from the field's state, which
//! Iced does make public (`text_input::State::cursor`), and offers it to the operation as well,
//! as a [`Caret`]. Nothing in Iced is changed.
//!
//! This is the part of piece 4 that is most tied to Iced's insides
//! (`docs/design/accessibility-route.md`, section 5.3): it depends on the type of the field's
//! state and on how Iced counts characters (grapheme clusters, as `field.rs` does). Both have to
//! be looked at again at each Iced release; the self-check (`preck-shell --check`) moves the caret
//! from outside and reads it back through this wrapper, so a release that changes either fails it.

use std::any::Any;

use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, text};
use iced::widget::text_input::{self, TextInput, cursor};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

use crate::field::Caret;

/// The state Iced's text field keeps, as the field itself names it.
type FieldState = text_input::State<<Renderer as text::Renderer>::Paragraph>;

pub struct Watched<'a, Message>
where
    Message: Clone,
{
    id: Id,
    value: String,
    field: TextInput<'a, Message>,
}

/// Wraps `field`, which shows `value` and has the name `id`. The caret that the field reports
/// is kept inside `value`, as Iced keeps it when it draws the field.
pub fn watched<'a, Message>(
    id: &'static str,
    value: &str,
    field: TextInput<'a, Message>,
) -> Watched<'a, Message>
where
    Message: Clone,
{
    Watched {
        id: Id::new(id),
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
            cursor::State::Index(index) => Caret::at(index),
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
