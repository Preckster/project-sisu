// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A menu that hangs from a control, over whatever is round it (issue #549: the dots of a row).
//! The menu stands under the control with their right edges in line, or over it where there is no
//! room under. A press outside it closes it and reaches nothing else.
//!
//! The menu is laid out with the control as well as drawn over the page, so that the window can
//! ask where its entries are, as it does for every item of a page.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, touch};

/// `anchor`, with `menu` hanging from it. A press outside the menu sends `close`.
pub struct Popup<'a, Message> {
    anchor: Element<'a, Message>,
    menu: Element<'a, Message>,
    close: Message,
    gap: f32,
}

impl<'a, Message> Popup<'a, Message> {
    pub fn new(
        anchor: impl Into<Element<'a, Message>>,
        menu: impl Into<Element<'a, Message>>,
        close: Message,
        gap: f32,
    ) -> Popup<'a, Message> {
        Popup {
            anchor: anchor.into(),
            menu: menu.into(),
            close,
            gap,
        }
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Popup<'_, Message> {
    fn tag(&self) -> tree::Tag {
        struct Marker;
        tree::Tag::of::<Marker>()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.anchor), Tree::new(&self.menu)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.anchor, &self.menu]);
    }

    fn size(&self) -> Size<Length> {
        self.anchor.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let anchor = self
            .anchor
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = anchor.size();
        let menu = self.menu.as_widget_mut().layout(
            &mut tree.children[1],
            renderer,
            &layout::Limits::new(Size::ZERO, Size::INFINITE),
        );
        let at = Point::new(size.width - menu.size().width, size.height + self.gap);
        layout::Node::with_children(size, vec![anchor, menu.move_to(at)])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut children = layout.children();
        let (Some(anchor), Some(menu)) = (children.next(), children.next()) else {
            return;
        };
        self.anchor
            .as_widget_mut()
            .operate(&mut tree.children[0], anchor, renderer, operation);
        self.menu
            .as_widget_mut()
            .operate(&mut tree.children[1], menu, renderer, operation);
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
        if let Some(anchor) = layout.children().next() {
            self.anchor.as_widget_mut().update(
                &mut tree.children[0],
                event,
                anchor,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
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
        layout
            .children()
            .next()
            .map_or_else(Default::default, |anchor| {
                self.anchor.as_widget().mouse_interaction(
                    &tree.children[0],
                    anchor,
                    cursor,
                    viewport,
                    renderer,
                )
            })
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
        if let Some(anchor) = layout.children().next() {
            self.anchor.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                anchor,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let anchor = layout.children().next()?.bounds() + translation;
        Some(overlay::Element::new(Box::new(Hanging {
            menu: &mut self.menu,
            tree: &mut tree.children[1],
            close: self.close.clone(),
            anchor,
            gap: self.gap,
        })))
    }
}

/// The menu as it is drawn over the page.
struct Hanging<'a, 'b, Message> {
    menu: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    close: Message,
    anchor: Rectangle,
    gap: f32,
}

/// Where a menu of `size` goes: under the anchor, or over it when there is no room under and
/// there is room over, and never past the left edge of the window.
fn place(anchor: Rectangle, size: Size, bounds: Size, gap: f32) -> Point {
    let x = (anchor.x + anchor.width - size.width).max(0.0);
    let below = anchor.y + anchor.height + gap;
    let above = anchor.y - gap - size.height;
    let y = if below + size.height > bounds.height && above >= 0.0 {
        above
    } else {
        below
    };
    Point::new(x, y)
}

impl<Message: Clone> overlay::Overlay<Message, Theme, Renderer> for Hanging<'_, '_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let menu = self.menu.as_widget_mut().layout(
            self.tree,
            renderer,
            &layout::Limits::new(Size::ZERO, bounds),
        );
        let at = place(self.anchor, menu.size(), bounds, self.gap);
        menu.move_to(at)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.menu.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.menu
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();
        self.menu.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, shell, &bounds,
        );
        let pressed = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_)) |
                Event::Touch(touch::Event::FingerPressed { .. })
        );
        if pressed && !cursor.is_over(bounds) {
            shell.publish(self.close.clone());
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let inside = self.menu.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        );
        // Over the menu nothing under it is pointed at.
        if inside == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Idle
        } else {
            inside
        }
    }
}

impl<'a, Message: Clone + 'a> From<Popup<'a, Message>> for Element<'a, Message> {
    fn from(popup: Popup<'a, Message>) -> Self {
        Element::new(popup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size::new(600.0, 400.0);

    fn anchor(y: f32) -> Rectangle {
        Rectangle::new(Point::new(500.0, y), Size::new(30.0, 30.0))
    }

    #[test]
    fn a_menu_hangs_under_its_control_with_their_right_edges_in_line() {
        let at = place(anchor(100.0), Size::new(220.0, 80.0), WINDOW, 4.0);
        assert_eq!(at, Point::new(310.0, 134.0));
        // A menu wider than what is left of its control starts at the edge of the window.
        let at = place(anchor(100.0), Size::new(560.0, 80.0), WINDOW, 4.0);
        assert_eq!(at.x, 0.0);
    }

    #[test]
    fn a_menu_without_room_under_its_control_stands_over_it() {
        let at = place(anchor(360.0), Size::new(220.0, 80.0), WINDOW, 4.0);
        assert_eq!(at, Point::new(310.0, 276.0));
        // With room on neither side it stays under, where it starts.
        let at = place(anchor(40.0), Size::new(220.0, 390.0), WINDOW, 4.0);
        assert_eq!(at.y, 74.0);
    }
}
