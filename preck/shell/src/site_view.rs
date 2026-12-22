// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the site button and its panel (sections 3, 5 and 8 of `docs/design/ux/site-button.md`).
//!
//! What is drawn is made from the same data that the accessibility tree is made from
//! ([`crate::site_button::Button`] and [`crate::panel::Panel`]), so that the two cannot say
//! different things. The shape is a picture made by [`crate::shapes`] in the colour that
//! `palette.toml` gives the role `shape`. Iced's buttons cannot hold the keyboard, so a ring is
//! drawn round the control that has it, as for every other control of the window.

use iced::advanced::image::Handle;
use iced::advanced::widget::Id;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, scrollable, text, tooltip,
};
use iced::{Element, Fill, Length};

use crate::focus::Focus;
use crate::look::{self, Role};
use crate::paint::Paint;
use crate::panel::{Control, Panel, Row};
use crate::site_button::{Button, Shape};
use crate::{fonts, shapes, strings};

/// The ids that the survey finds the places of the button and of the panel by.
pub const BUTTON_ID: &str = "site-button";
pub const PANEL_ID: &str = "site-panel";
pub const HEADING_ID: &str = "site-panel-heading";

/// The id of a control of the panel.
pub fn control_id(control: Control) -> Id {
    Id::from(control.id())
}

/// The side of the button's picture, in logical pixels (section 11.2 of the specification tests
/// 20, at 100%, 150% and 200%).
const SHAPE_SIDE: f32 = look::SHAPE_SIDE;

/// How wide the panel is, in logical pixels.
const PANEL_WIDTH: f32 = look::PANEL_WIDTH;

/// How tall the panel may be before it scrolls.
const PANEL_MAX_HEIGHT: f32 = look::PANEL_MAX_HEIGHT;

/// A ring round a control that has the keyboard, there and transparent when it does not.
fn ring<'a, M: 'a>(
    paint: Paint,
    control: impl Into<Element<'a, M>>,
    focused: bool,
) -> iced::widget::Container<'a, M> {
    container(control)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
}

/// What the picture of the shape is made from: the shape, its side in physical pixels, and its
/// colour. The window keeps the picture while this stays the same, so that Iced is not given a
/// new picture at every redraw.
pub type ShapeKey = (Shape, u32, [u8; 3]);

pub fn shape_key(paint: Paint, shape: Shape, scale: f32) -> ShapeKey {
    let side = (SHAPE_SIDE * scale.max(1.0)).round() as u32;
    let colour = paint.colour(Role::Shape);
    let channel = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    (
        shape,
        side,
        [channel(colour.r), channel(colour.g), channel(colour.b)],
    )
}

/// The shape as a picture of `side` physical pixels, in the colour of the palette.
pub fn shape_handle((shape, side, colour): ShapeKey) -> Handle {
    Handle::from_rgba(side, side, shapes::rgba(shape, side, colour))
}

fn shape_picture<'a, M: 'a>(handle: Handle) -> Element<'a, M> {
    image(handle)
        .width(Length::Fixed(SHAPE_SIDE))
        .height(Length::Fixed(SHAPE_SIDE))
        .into()
}

/// The site button: its shape, then the number or the words "Not secure" (rules SB1 to SB6). The
/// tooltip says what the button says to a screen reader (rule SA1).
pub fn site_button<'a, M: Clone + 'a>(
    paint: Paint,
    site: &Button,
    shape: Handle,
    focused: bool,
    press: M,
) -> Element<'a, M> {
    let mut face = row![shape_picture(shape)]
        .spacing(look::GAP)
        .align_y(iced::Center);
    if let Some(words) = site.words {
        face = face.push(text(words).size(look::SMALL_TEXT));
    } else if let Some(number) = &site.number {
        face = face.push(text(number.clone()).size(look::SMALL_TEXT));
    }
    ring(
        paint,
        container(tooltip(
            button(face)
                .height(look::TARGET)
                .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                .style(paint.small_button())
                .on_press(press),
            container(text(site.description.clone()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .max_width(PANEL_WIDTH)
                .style(paint.panel()),
            tooltip::Position::Bottom,
        ))
        .id(Id::new(BUTTON_ID)),
        focused,
    )
    .into()
}

/// One line of the panel's text, which wraps.
fn line<'a, M: 'a>(words: String) -> Element<'a, M> {
    text(words).size(look::SMALL_TEXT).width(Fill).into()
}

/// A control of the panel: a button with its words, and a ring when it has the keyboard.
fn control<'a, M: Clone + 'a>(
    paint: Paint,
    which: Control,
    face: Element<'a, M>,
    focus: Focus,
    press: fn(Control) -> M,
) -> Element<'a, M> {
    ring(
        paint,
        container(
            button(face)
                .height(look::TARGET)
                .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                .style(paint.button())
                .on_press(press(which)),
        )
        .id(control_id(which)),
        focus == Focus::Panel(which),
    )
    .into()
}

/// The panel, drawn from what [`Panel::new`] made.
pub fn panel<'a, M: Clone + 'a>(
    paint: Paint,
    panel: &Panel,
    focus: Focus,
    press: fn(Control) -> M,
) -> Element<'a, M> {
    let mut body = column![ring(
        paint,
        container(
            text(panel.heading.clone())
                .size(look::TEXT)
                .font(fonts::BOLD)
        )
        .id(Id::new(HEADING_ID)),
        focus == Focus::Heading,
    )]
    .spacing(look::GAP)
    .width(Fill);
    for words in &panel.under_heading {
        body = body.push(line(words.clone()));
    }
    for section in &panel.sections {
        let mut rows = column![].spacing(look::GAP).width(Fill);
        for row_of in &section.rows {
            rows = rows.push(match row_of {
                Row::Text(words) => line(words.clone()),
                Row::Title(words) => text(words.clone())
                    .size(look::SMALL_TEXT)
                    .font(fonts::BOLD)
                    .into(),
                Row::Switch { label, on, .. } => {
                    // The state is a word as well as a place: "On" or "Off" (rule SP5), so that
                    // colour is not the only sign of it.
                    let state = if *on {
                        strings::SWITCH_ON
                    } else {
                        strings::SWITCH_OFF
                    };
                    control(
                        paint,
                        Control::Switch,
                        row![
                            text(*label).size(look::SMALL_TEXT),
                            Space::new().width(Fill),
                            text(state).size(look::SMALL_TEXT).font(fonts::BOLD),
                        ]
                        .spacing(look::GAP)
                        .width(Fill)
                        .into(),
                        focus,
                        press,
                    )
                },
                Row::Button {
                    control: which,
                    beside,
                    label,
                    ..
                } => {
                    let face: Element<'a, M> = text(label.clone()).size(look::SMALL_TEXT).into();
                    let button = control(paint, *which, face, focus, press);
                    match beside {
                        Some(words) => row![button, line(words.clone())]
                            .spacing(look::GAP)
                            .align_y(iced::Center)
                            .into(),
                        None => button,
                    }
                },
                Row::Address {
                    kind,
                    address,
                    times,
                } => {
                    let mut words = format!("{kind}  {address}");
                    if let Some(times) = times {
                        words.push_str(&format!("  {times}"));
                    }
                    line(words)
                },
            });
        }
        body = body.push(rows);
    }
    // A click inside the panel is the panel's: it reaches nothing under it.
    mouse_area(
        container(scrollable(body).height(Length::Shrink))
            .id(Id::new(PANEL_ID))
            .padding(look::PANEL_PADDING)
            .width(Length::Fixed(PANEL_WIDTH))
            .max_height(PANEL_MAX_HEIGHT)
            .style(paint.panel()),
    )
    .into()
}
