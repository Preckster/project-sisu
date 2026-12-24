// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A page that scrolls, painted whole when its scroll bar comes or goes (issue #500).
//!
//! Iced's software renderer (0.14) paints again only what changed since the last frame, and does
//! not round that out to whole pixels. A scroll bar that begins or ends inside a pixel is drawn
//! into that pixel, but the pixel is not cleared when the bar goes: a short grey line stayed
//! where the top of the bar had been, for instance after a search that found nothing. Here the
//! whole area of the page, and one pixel round it, counts as changed in the frame where the bar
//! comes or goes. Not in any other: painting a whole page costs the software renderer hundreds
//! of milliseconds on a large screen.

use iced::advanced::renderer::{Quad, Style};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Layout, Renderer as _, Shell, Widget, clipboard, layout, mouse, overlay};
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, border};

/// `content`, an area that scrolls up and down, with all of its area painted again when its
/// scroll bar comes or goes.
pub fn repainted<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    Element::new(Repainted {
        content: content.into(),
    })
}

/// Everything but the drawing is the content's own: it has no tree of its own, so what finds
/// the content by its id, or keeps its place in a scroll, works as before.
struct Repainted<'a, M> {
    content: Element<'a, M>,
}

impl<M> Widget<M, Theme, Renderer> for Repainted<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        // A quad that shows nothing, and differs from the last one only when the bar comes or
        // goes. The renderer takes a changed quad's bounds, and a pixel round them, as what
        // to paint again. There is a bar when what scrolls is higher than the area.
        let scrolls = layout
            .children()
            .next()
            .is_some_and(|content| content.bounds().height > layout.bounds().height);
        let corner = if scrolls { 1.0 } else { 0.0 };
        renderer.fill_quad(
            Quad {
                bounds: layout.bounds(),
                border: border::rounded(corner),
                ..Quad::default()
            },
            Color::TRANSPARENT,
        );
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn clipboard::Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}
