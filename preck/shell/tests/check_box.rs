// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the software renderer left on the screen (issue #500), drawn by it into a picture in
//! memory: the tick of a check box stays inside the area that scrolls, and it is there when the
//! box is in view; and a scroll bar that goes leaves nothing behind. No window is opened.

use iced::advanced::graphics::{Viewport, damage};
use iced::advanced::layout::{Layout, Limits};
use iced::advanced::renderer::Style;
use iced::advanced::widget::Tree;
use iced::advanced::{Renderer as _, mouse};
use iced::widget::{Space, column, container, scrollable};
use iced::{Color, Element, Font, Pixels, Rectangle, Renderer, Size, Theme};
use preck_shell::check_box::check_box;
use preck_shell::drawing::processor_renderer;
use preck_shell::look::{self, Colours, Role, Scheme, System, Variant};
use preck_shell::paint::Paint;
use preck_shell::repaint::repainted;

const SIDE: u32 = 200;
/// The height of the area that scrolls.
const AREA: f32 = 100.0;

/// The software renderer inside the window's renderer.
fn software(renderer: &mut Renderer) -> &mut iced_tiny_skia::Renderer {
    match renderer {
        iced_renderer::fallback::Renderer::Secondary(renderer) => renderer,
        iced_renderer::fallback::Renderer::Primary(_) => panic!("not the software renderer"),
    }
}

fn paint() -> Paint {
    Paint::new(Colours::new(
        Scheme::Fjord,
        Variant::Light,
        &System::default(),
    ))
}

/// The rows of the picture that have a pixel in the colour of the tick, when the box starts
/// `above` pixels below the top of an area that scrolls and is `AREA` high.
fn rows_of_the_tick(ticked: bool, above: f32) -> Vec<u32> {
    let paint = paint();
    let page = column![
        Space::new().height(above),
        check_box(paint, 1.0, ticked, "Keep", |_| ()),
        Space::new().height(AREA),
    ];
    let mut element: Element<'_, ()> = scrollable(page).width(SIDE as f32).height(AREA).into();

    let mut renderer = processor_renderer(Font::DEFAULT, Pixels(look::TEXT));
    let mut tree = Tree::new(&element);
    let whole = Size::new(SIDE as f32, SIDE as f32);
    let node =
        element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, whole));
    let bounds = Rectangle::with_size(whole);
    renderer.reset(bounds);
    element.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Light,
        &Style {
            text_color: Color::BLACK,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &bounds,
    );

    let mut pixels = tiny_skia::Pixmap::new(SIDE, SIDE).unwrap();
    let mut mask = tiny_skia::Mask::new(SIDE, SIDE).unwrap();
    let viewport = Viewport::with_physical_size(Size::new(SIDE, SIDE), 1.0);
    software(&mut renderer).draw(
        &mut pixels.as_mut(),
        &mut mask,
        &viewport,
        &[bounds],
        Color::BLACK,
    );

    // The software renderer writes blue where `tiny_skia` has red.
    let [red, green, blue, _] = paint.colour(Role::CheckMark).into_rgba8();
    (0..SIDE)
        .filter(|&y| {
            (0..SIDE).any(|x| {
                let pixel = pixels.pixel(x, y).unwrap();
                [pixel.blue(), pixel.green(), pixel.red()] == [red, green, blue]
            })
        })
        .collect()
}

#[test]
fn a_box_in_view_has_its_tick_in_its_middle() {
    let rows = rows_of_the_tick(true, 20.0);
    let middle = 20.0 + look::SMALL_TARGET / 2.0;
    let (first, last) = (rows[0] as f32, rows[rows.len() - 1] as f32);
    assert!(first > 20.0 && last < 20.0 + look::SMALL_TARGET, "{rows:?}");
    assert!(((first + last) / 2.0 - middle).abs() <= 1.5, "{rows:?}");
}

#[test]
fn a_box_that_is_not_ticked_has_no_tick() {
    assert_eq!(rows_of_the_tick(false, 20.0), Vec::<u32>::new());
}

#[test]
fn a_tick_is_cut_at_the_lower_edge_of_the_area_that_scrolls() {
    // The box lies across the edge, with the edge at several places in it; then wholly below.
    for above in [95.0, 92.0, 88.0, 84.0, 80.0, 101.0] {
        let below: Vec<u32> = rows_of_the_tick(true, AREA.min(above))
            .into_iter()
            .filter(|&row| row as f32 >= AREA)
            .collect();
        assert_eq!(below, Vec::<u32>::new(), "the box starts at {above}");
    }
}

/// A frame of a page whose area that scrolls begins `above` pixels down, and has `content`
/// pixels in it: more than `AREA` of them, and there is a scroll bar.
fn frame(renderer: &mut Renderer, above: f32, content: f32) -> Vec<iced_tiny_skia::Layer> {
    let area = scrollable(Space::new().width(SIDE as f32 / 2.0).height(content))
        .width(SIDE as f32 - 20.0)
        .height(AREA);
    let page = column![Space::new().height(above), repainted(area)];
    let mut element: Element<'_, ()> = container(page).into();

    let mut tree = Tree::new(&element);
    let whole = Size::new(SIDE as f32, SIDE as f32);
    let node = element
        .as_widget_mut()
        .layout(&mut tree, renderer, &Limits::new(Size::ZERO, whole));
    let bounds = Rectangle::with_size(whole);
    renderer.reset(bounds);
    element.as_widget().draw(
        &tree,
        renderer,
        &Theme::Light,
        &Style {
            text_color: Color::BLACK,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &bounds,
    );
    software(renderer).layers().to_vec()
}

/// What the window paints again for the second of two frames.
/// As `iced_tiny_skia::window::compositor::present` finds it.
fn changed(first: &[iced_tiny_skia::Layer], second: &[iced_tiny_skia::Layer]) -> Vec<Rectangle> {
    damage::group(
        damage::diff(
            first,
            second,
            |layer| vec![layer.bounds],
            iced_tiny_skia::Layer::damage,
        ),
        Rectangle::with_size(Size::new(SIDE as f32, SIDE as f32)),
    )
}

/// The picture after a frame with `before` pixels of content and then one with `after`, painted
/// as the window paints it (only what changed), and the second frame painted whole.
fn painted_over(above: f32, before: f32, after: f32) -> (Vec<u8>, Vec<u8>) {
    let mut renderer = processor_renderer(Font::DEFAULT, Pixels(look::TEXT));
    let viewport = Viewport::with_physical_size(Size::new(SIDE, SIDE), 1.0);
    let bounds = Rectangle::with_size(Size::new(SIDE as f32, SIDE as f32));
    let mut mask = tiny_skia::Mask::new(SIDE, SIDE).unwrap();
    let mut screen = tiny_skia::Pixmap::new(SIDE, SIDE).unwrap();
    let mut fresh = tiny_skia::Pixmap::new(SIDE, SIDE).unwrap();

    let first = frame(&mut renderer, above, before);
    software(&mut renderer).draw(
        &mut screen.as_mut(),
        &mut mask,
        &viewport,
        &[bounds],
        Color::WHITE,
    );
    let second = frame(&mut renderer, above, after);
    software(&mut renderer).draw(
        &mut screen.as_mut(),
        &mut mask,
        &viewport,
        &changed(&first, &second),
        Color::WHITE,
    );
    software(&mut renderer).draw(
        &mut fresh.as_mut(),
        &mut mask,
        &viewport,
        &[bounds],
        Color::WHITE,
    );
    (screen.take(), fresh.take())
}

/// How many bytes of the picture differ from one painted whole.
fn left_over(above: f32, before: f32, after: f32) -> usize {
    let (screen, fresh) = painted_over(above, before, after);
    screen.iter().zip(&fresh).filter(|(a, b)| a != b).count()
}

#[test]
fn a_scroll_bar_that_goes_leaves_nothing_behind() {
    for above in [10.0, 10.25, 10.6, 10.75] {
        let left = left_over(above, AREA * 3.0, AREA / 2.0);
        assert_eq!(left, 0, "the area begins at {above}");
    }
}

#[test]
fn a_scroll_bar_that_comes_is_painted() {
    for above in [10.0, 10.25, 10.6, 10.75] {
        let left = left_over(above, AREA / 2.0, AREA * 3.0);
        assert_eq!(left, 0, "the area begins at {above}");
    }
}

/// Painting a whole page is slow: a frame like the one before it paints nothing, with a
/// scroll bar and without one.
#[test]
fn a_page_that_has_not_changed_is_not_painted_again() {
    let mut renderer = processor_renderer(Font::DEFAULT, Pixels(look::TEXT));
    for content in [AREA * 3.0, AREA / 2.0] {
        let first = frame(&mut renderer, 10.25, content);
        let second = frame(&mut renderer, 10.25, content);
        assert_eq!(changed(&first, &second), Vec::new(), "{content}");
    }
}
