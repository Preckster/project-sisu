// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A menu that hangs from a control, over whatever is round it (issue #549: the dots of a row).
//! The menu stands under the control with their right edges in line, or over it where there is no
//! room under. A press outside it closes it and reaches nothing else.
//!
//! The window asks where the entries are, as it does for every item of a page, and reads the
//! places of what is in a part that scrolls as if it had not scrolled. So the menu answers once,
//! from where it is drawn, with the scroll added back. A turn of the wheel outside the menu
//! closes it too, so that it does not go with its row over what stands above the page.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, touch};

/// `anchor`, with `menu` hanging from it. A press or a turn of the wheel outside the menu sends
/// `close`.
pub struct Popup<'a, Message> {
    anchor: Element<'a, Message>,
    menu: Element<'a, Message>,
    close: Message,
    gap: f32,
    reach: f32,
}

impl<'a, Message> Popup<'a, Message> {
    pub fn new(
        anchor: impl Into<Element<'a, Message>>,
        menu: impl Into<Element<'a, Message>>,
        close: Message,
        gap: f32,
        reach: f32,
    ) -> Popup<'a, Message> {
        Popup {
            anchor: anchor.into(),
            menu: menu.into(),
            close,
            gap,
            reach,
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
        layout::Node::with_children(anchor.size(), vec![anchor])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        // The menu answers from the overlay alone.
        if let Some(anchor) = layout.children().next() {
            self.anchor
                .as_widget_mut()
                .operate(&mut tree.children[0], anchor, renderer, operation);
        }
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
            reach: self.reach,
            translation,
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
    reach: f32,
    /// How far the page has moved what is in it: minus its scroll.
    translation: Vector,
}

/// Where a menu of `size` goes: under the anchor, or over it when there is no room under and
/// there is room over. Its right edge is `reach` past the anchor's, and it is never past an edge
/// of the window.
fn place(anchor: Rectangle, size: Size, bounds: Size, gap: f32, reach: f32) -> Point {
    let right = (anchor.x + anchor.width + reach).min(bounds.width);
    let x = (right - size.width).max(0.0);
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
        let at = place(self.anchor, menu.size(), bounds, self.gap, self.reach);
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
        let drawn = layout.bounds();
        let node = self.menu.as_widget_mut().layout(
            self.tree,
            renderer,
            &layout::Limits::new(Size::ZERO, drawn.size()),
        );
        let in_page = node.move_to(drawn.position() - self.translation);
        self.menu
            .as_widget_mut()
            .operate(self.tree, Layout::new(&in_page), renderer, operation);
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
        if matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. })) {
            if cursor.is_over(bounds) {
                // Nothing under the menu turns with it.
                shell.capture_event();
            } else {
                // The page turns as it would have.
                shell.publish(self.close.clone());
            }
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
    use iced::{Font, Pixels};

    use super::*;

    const WINDOW: Size = Size::new(600.0, 400.0);

    fn anchor(y: f32) -> Rectangle {
        Rectangle::new(Point::new(500.0, y), Size::new(30.0, 30.0))
    }

    #[test]
    fn a_menu_hangs_under_its_control_with_their_right_edges_in_line() {
        let at = place(anchor(100.0), Size::new(220.0, 80.0), WINDOW, 4.0, 0.0);
        assert_eq!(at, Point::new(310.0, 134.0));
        // Past its control by what is asked, and not past the window.
        let at = place(anchor(100.0), Size::new(220.0, 80.0), WINDOW, 4.0, 15.0);
        assert_eq!(at.x, 325.0);
        let at = place(anchor(100.0), Size::new(220.0, 80.0), WINDOW, 4.0, 200.0);
        assert_eq!(at.x, 380.0);
        // A menu wider than what is left of its control starts at the edge of the window.
        let at = place(anchor(100.0), Size::new(560.0, 80.0), WINDOW, 4.0, 0.0);
        assert_eq!(at.x, 0.0);
    }

    /// What a turn of the wheel does with the pointer at `at`: what was sent, and whether the
    /// page under the menu gets it.
    fn wheel(at: Point) -> (Vec<u8>, bool) {
        use iced::advanced::overlay::Overlay as _;
        use iced::widget::Space;

        let renderer = crate::drawing::processor_renderer(Font::DEFAULT, Pixels(16.0));
        let mut menu: Element<'_, u8> = Space::new().width(220.0).height(80.0).into();
        let mut tree = Tree::new(&menu);
        let mut hanging = Hanging {
            menu: &mut menu,
            tree: &mut tree,
            close: 7,
            anchor: anchor(100.0),
            gap: 4.0,
            reach: 0.0,
            translation: Vector::ZERO,
        };
        let node = hanging.layout(&renderer, WINDOW);
        let mut sent = Vec::new();
        let mut shell = Shell::new(&mut sent);
        let turn = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
        });
        hanging.update(
            &turn,
            Layout::new(&node),
            mouse::Cursor::Available(at),
            &renderer,
            &mut iced::advanced::clipboard::Null,
            &mut shell,
        );
        let passed = !shell.is_event_captured();
        (sent, passed)
    }

    #[test]
    fn a_turn_of_the_wheel_outside_the_menu_closes_it() {
        assert_eq!(wheel(Point::new(20.0, 20.0)), (vec![7], true));
        assert_eq!(wheel(Point::new(400.0, 150.0)), (vec![], false));
    }

    #[test]
    fn a_menu_without_room_under_its_control_stands_over_it() {
        let at = place(anchor(360.0), Size::new(220.0, 80.0), WINDOW, 4.0, 0.0);
        assert_eq!(at, Point::new(310.0, 276.0));
        // With room on neither side it stays under, where it starts.
        let at = place(anchor(40.0), Size::new(220.0, 390.0), WINDOW, 4.0, 0.0);
        assert_eq!(at.y, 74.0);
    }
}
