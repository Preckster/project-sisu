// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The check box of the window's own pages: Iced's box, with our picture of the tick (issue
//! #500).
//!
//! Iced draws its tick as a glyph, and its software renderer (0.14) asks whether the widget's
//! viewport, not the glyph, lies within what is being drawn, before it cuts such a glyph. In a
//! scrolling area it always does, so nothing was cut: a box that lay across the lower edge left
//! its tick below the edge, and the tick stayed on the screen. A picture (`icons.rs`) is cut
//! like everything else. All else is Iced's check box: its size, its label, its colours, and
//! what a press does.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Layout, Shell, Widget, clipboard, layout, mouse, renderer};
use iced::widget::checkbox::{self, Checkbox};
use iced::widget::text::{IntoFragment, LineHeight, Shaping};
use iced::{Element, Event, Font, Length, Rectangle, Renderer, Size, Theme};

use crate::icons::{Icon, Picture};
use crate::look::{self, Role};
use crate::paint::Paint;

/// A box with its words. `scale` is the window's physical pixels to one logical pixel.
pub fn check_box<'a, M: 'a>(
    paint: Paint,
    scale: f32,
    ticked: bool,
    words: impl IntoFragment<'a>,
    toggle: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    let boxed = iced::widget::checkbox(ticked)
        .label(words)
        .size(look::SMALL_TARGET)
        .text_size(look::TEXT)
        .style(paint.checkbox())
        // A space: Iced draws nothing of its own in the box.
        .icon(checkbox::Icon {
            font: Font::DEFAULT,
            code_point: ' ',
            size: None,
            line_height: LineHeight::default(),
            shaping: Shaping::Basic,
        })
        .on_toggle(toggle);
    Element::new(Ticked {
        boxed,
        paint,
        tick: ticked.then(|| Picture::new(Icon::Tick, look::ICON_TICK, scale)),
    })
}

/// Iced's check box, and the tick over its box.
struct Ticked<'a, M> {
    boxed: Checkbox<'a, M>,
    paint: Paint,
    tick: Option<Picture>,
}

impl<M> Widget<M, Theme, Renderer> for Ticked<'_, M> {
    fn tag(&self) -> tree::Tag {
        Widget::<M, Theme, Renderer>::tag(&self.boxed)
    }

    fn state(&self) -> tree::State {
        Widget::<M, Theme, Renderer>::state(&self.boxed)
    }

    fn size(&self) -> Size<Length> {
        Widget::<M, Theme, Renderer>::size(&self.boxed)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        Widget::<M, Theme, Renderer>::layout(&mut self.boxed, tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        Widget::<M, Theme, Renderer>::operate(&mut self.boxed, tree, layout, renderer, operation);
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
        Widget::<M, Theme, Renderer>::update(
            &mut self.boxed,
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
        Widget::<M, Theme, Renderer>::mouse_interaction(
            &self.boxed,
            tree,
            layout,
            cursor,
            viewport,
            renderer,
        )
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
        Widget::<M, Theme, Renderer>::draw(
            &self.boxed,
            tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let (Some(tick), Some(boxed)) = (self.tick, layout.children().next()) else {
            return;
        };
        // In the middle of the box, on whole pixels of the screen or close to them.
        let bounds = boxed.bounds();
        let side = Widget::<M, Theme, Renderer>::size(&tick).width;
        let Length::Fixed(side) = side else {
            return;
        };
        let place = layout::Node::new(Size::new(side, side)).move_to((
            bounds.x + (bounds.width - side) / 2.0,
            bounds.y + (bounds.height - side) / 2.0,
        ));
        let style = renderer::Style {
            text_color: self.paint.colour(Role::CheckMark),
        };
        // The box's own `tree` may be handed to the picture: `Picture` keeps no state.
        Widget::<M, Theme, Renderer>::draw(
            &tick,
            tree,
            renderer,
            theme,
            &style,
            Layout::new(&place),
            cursor,
            viewport,
        );
    }
}
