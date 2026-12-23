// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The check box of the window's own pages (issue #500), drawn by the software renderer into a
//! picture in memory: its tick stays inside the area that scrolls, and it is there when the box
//! is in view. No window is opened.

use iced::advanced::graphics::Viewport;
use iced::advanced::layout::{Layout, Limits};
use iced::advanced::renderer::Style;
use iced::advanced::widget::Tree;
use iced::advanced::{Renderer as _, mouse};
use iced::widget::{Space, column, scrollable};
use iced::{Color, Element, Font, Pixels, Rectangle, Renderer, Size, Theme};
use preck_shell::check_box::check_box;
use preck_shell::look::{self, Colours, Role, Scheme, System, Variant};
use preck_shell::paint::Paint;

const SIDE: u32 = 200;
/// The height of the area that scrolls.
const AREA: f32 = 100.0;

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

    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(look::TEXT));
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
    renderer.draw(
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
