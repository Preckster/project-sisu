// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The row of the find bar: the field, the count and the three buttons, so that the buttons can
//! be seen and clicked at every width of the window (issue #1144).
//!
//! The buttons are never squeezed. The field gives way first, from its full width down to the
//! least it may be; a window that is narrower still has the buttons under the field and the
//! count, in as many lines as they need. It is a widget of its own, and not two of Iced's rows,
//! so that the field stays the same widget at every width and keeps its text cursor and the
//! keyboard while the window is resized.

use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

use crate::look;

/// The row, made of the field, the count and the buttons.
pub struct FindRow<'a, Message> {
    /// The field, the count, then the buttons.
    children: Vec<Element<'a, Message>>,
}

/// The row of a find bar. The field and the count are asked to fill the width they are given.
pub fn find_row<'a, Message>(
    field: impl Into<Element<'a, Message>>,
    count: impl Into<Element<'a, Message>>,
    buttons: impl IntoIterator<Item = Element<'a, Message>>,
) -> FindRow<'a, Message> {
    let mut children = vec![field.into(), count.into()];
    children.extend(buttons);
    FindRow { children }
}

impl<'a, Message> From<FindRow<'a, Message>> for Element<'a, Message>
where
    Message: 'a,
{
    fn from(row: FindRow<'a, Message>) -> Self {
        Element::new(row)
    }
}

impl<Message> Widget<Message, Theme, Renderer> for FindRow<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let height = limits.max().height;
        let gap = look::GAP;
        let children = self.children.len();
        let mut lay = |index: usize, room: f32| {
            let room = layout::Limits::new(Size::ZERO, Size::new(room, height));
            self.children[index]
                .as_widget_mut()
                .layout(&mut tree.children[index], renderer, &room)
        };

        let buttons: Vec<layout::Node> = (2..children)
            .map(|index| lay(index, width))
            .collect();
        let buttons_width: f32 =
            buttons.iter().map(|node| node.size().width + gap).sum::<f32>() - gap;

        // Whether everything goes in one line with the field at its least.
        let one_line = width >=
            look::FIND_FIELD_LEAST + look::FIND_COUNT_WIDTH + buttons_width + 2.0 * gap;
        let count_room = (width - gap - look::FIND_FIELD_LEAST).max(0.0);
        let count_width = look::FIND_COUNT_WIDTH.min(count_room);
        let beside = if one_line { buttons_width + gap } else { 0.0 };
        let field_width = look::FIND_FIELD_WIDTH.min((width - gap - count_width - beside).max(0.0));

        let mut nodes = vec![lay(0, field_width), lay(1, count_width)];
        nodes.extend(buttons);

        // The lines: each is the range of its nodes. A node that does not fit starts one.
        let mut lines = Vec::new();
        let (mut first, mut x) = (0, 0.0);
        for index in 0..nodes.len() {
            let wide = nodes[index].size().width;
            let below = index == 2 && !one_line;
            if index > first && (below || x + wide > width + 0.5) {
                lines.push(first..index);
                (first, x) = (index, 0.0);
            }
            nodes[index].move_to_mut(Point::new(x, 0.0));
            x += wide + gap;
        }
        lines.push(first..nodes.len());

        let mut y = 0.0;
        for line in lines {
            let tall = nodes[line.clone()]
                .iter()
                .map(|node| node.size().height)
                .fold(0.0, f32::max);
            for node in &mut nodes[line] {
                let off = (tall - node.size().height) / 2.0;
                node.translate_mut(Vector::new(0.0, y + off));
            }
            y += tall + gap;
        }
        layout::Node::with_children(Size::new(width, y - gap), nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((child, state), layout)| {
                    child
                        .as_widget_mut()
                        .operate(state, layout, renderer, operation);
                });
        });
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
        for ((child, tree), layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, tree), layout)| {
                child
                    .as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for ((child, tree), layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
