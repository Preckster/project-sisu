// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the pages of a list share (issue #549; sketch 8 of `docs/design/ux/main-window.md`): the
//! search field, the head of the page, cards of rows, the buttons of a row and its menu, and the
//! bar at the bottom that offers "Undo". Sizes and colours are the palette's (`look.rs`).

use iced::widget::{Space, button, center, column, container, row, text};
use iced::{Element, Fill};

use crate::icons::{Icon, Picture};
use crate::paint::Paint;
use crate::{fonts, look, settings_view, sidebar_view};

/// The search field over the head, with its ring. The words of its name stand in it while it is
/// empty and has not got the keyboard.
pub fn search<'a, M: Clone + 'static>(
    paint: Paint,
    name: &str,
    value: &str,
    keyboard: bool,
    scale: f32,
    press: M,
) -> Element<'a, M> {
    let shown = if value.is_empty() && !keyboard {
        name
    } else {
        value
    };
    let caret = if keyboard { "|" } else { "" };
    let field = settings_view::search_field(paint, format!("{shown}{caret}"), scale, press);
    // A text field keeps its ring after a press too (issue #730).
    container(field)
        .padding(look::RING_WIDTH)
        .style(paint.field_ring(keyboard))
        .into()
}

/// The title of the page and the sentence under it, with the page's buttons at the right, or
/// under them in a narrow window.
pub fn head<'a, M: 'a>(
    title: impl Into<Element<'a, M>>,
    sentence: impl Into<Element<'a, M>>,
    buttons: Vec<Element<'a, M>>,
    narrow: bool,
) -> Element<'a, M> {
    let words = column![title.into(), sentence.into()]
        .spacing(look::LINE_GAP)
        .width(Fill);
    let buttons = row(buttons).spacing(look::LINE_GAP).wrap();
    if narrow {
        column![words, buttons].spacing(look::GAP).into()
    } else {
        row![words, container(buttons)]
            .spacing(look::LIST_ROW_GAP)
            .align_y(iced::Bottom)
            .into()
    }
}

/// A button with a picture and words, as the head of a page has them.
pub fn button_with<'a, M: Clone + 'a>(
    paint: Paint,
    icon: Icon,
    words: String,
    scale: f32,
    keyboard: bool,
    press: M,
) -> Element<'a, M> {
    let face = row![
        Picture::new(icon, look::ICON_FIELD, scale),
        text(words).size(look::TEXT)
    ]
    .spacing(look::SIDE_NARROW_GAP)
    .align_y(iced::Center);
    let face = button(container(face).center_y(Fill))
        .height(look::LIST_BUTTON)
        .padding([0.0, look::BUTTON_SIDE])
        .style(paint.button())
        .on_press(press);
    sidebar_view::ringed(paint, face, keyboard)
}

/// A button of a row that is a picture alone. Its name is in the tree.
pub fn icon_button<'a, M: Clone + 'a>(
    paint: Paint,
    icon: Icon,
    scale: f32,
    keyboard: bool,
    press: M,
) -> Element<'a, M> {
    icon_button_sized(paint, icon, look::LIST_BUTTON_ICON, scale, keyboard, press)
}

/// The same with a picture of another size.
pub fn icon_button_sized<'a, M: Clone + 'a>(
    paint: Paint,
    icon: Icon,
    size: f32,
    scale: f32,
    keyboard: bool,
    press: M,
) -> Element<'a, M> {
    let picture = container(Picture::new(icon, size, scale)).style(paint.quiet(true));
    let face = button(center(picture))
        .width(look::LIST_BUTTON)
        .height(look::LIST_BUTTON)
        .padding(0)
        .style(paint.tool_button(look::BUTTON_RADIUS))
        .on_press(press);
    sidebar_view::ringed(paint, face, keyboard)
}

/// The square with a picture at the start of a row.
pub fn tile<'a, M: 'a>(paint: Paint, icon: Icon, scale: f32) -> Element<'a, M> {
    container(Picture::new(icon, look::LIST_TILE_ICON, scale))
        .center_x(look::LIST_TILE)
        .center_y(look::LIST_TILE)
        .style(paint.tile())
        .into()
}

/// A card of rows, with a line between two rows.
pub fn card<'a, M: 'a>(paint: Paint, rows: Vec<Element<'a, M>>) -> Element<'a, M> {
    let mut card = column![];
    for (number, line) in rows.into_iter().enumerate() {
        if number > 0 {
            card = card.push(
                container(Space::new())
                    .width(Fill)
                    .height(look::EDGE_WIDTH)
                    .style(paint.rule()),
            );
        }
        card = card.push(line);
    }
    // The room of the line, so that the lines between the rows do not cover it.
    container(card)
        .padding(look::EDGE_WIDTH)
        .width(Fill)
        .style(paint.panel())
        .into()
}

/// One entry of the menu of a row.
pub fn menu_entry<'a, M: Clone + 'a>(
    paint: Paint,
    icon: Icon,
    words: String,
    scale: f32,
    keyboard: bool,
    press: M,
) -> Element<'a, M> {
    let face = row![
        container(Picture::new(icon, look::MENU_ICON, scale)).style(paint.quiet(true)),
        text(words).size(look::TEXT)
    ]
    .spacing(look::LIST_MENU_GAP)
    .align_y(iced::Center);
    button(container(face).center_y(Fill))
        .width(Fill)
        .height(look::MENU_ROW)
        .padding([0.0, look::MENU_ROW_SIDE])
        .style(paint.menu_row(keyboard))
        .on_press(press)
        .into()
}

/// The menu of a row, round its entries.
pub fn menu<'a, M: 'a>(paint: Paint, entries: Vec<Element<'a, M>>) -> Element<'a, M> {
    container(column(entries))
        .padding(look::MENU_PADDING)
        .width(look::LIST_MENU_WIDTH)
        .style(paint.menu())
        .into()
}

/// The bar at the bottom of a page that says what was just done, with "Undo" where it can be
/// taken back.
pub fn bar<'a, M: 'a>(
    paint: Paint,
    words: impl Into<Element<'a, M>>,
    undo: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut line = row![container(words).width(Fill)]
        .spacing(look::LIST_ROW_GAP)
        .align_y(iced::Center);
    line = line.extend(undo);
    container(line)
        .padding([look::LIST_BAR_PAD, look::LIST_ROW_GAP])
        .width(Fill)
        .style(paint.bar())
        .into()
}

/// "Undo" on that bar.
pub fn undo<'a, M: Clone + 'a>(
    paint: Paint,
    words: String,
    keyboard: bool,
    press: M,
) -> Element<'a, M> {
    let face = button(container(text(words).size(look::TEXT).font(fonts::BOLD)).center_y(Fill))
        .height(look::LIST_BUTTON)
        .padding([0.0, look::BUTTON_SIDE])
        .style(paint.bar_button())
        .on_press(press);
    container(face)
        .padding(look::RING_WIDTH)
        .style(paint.bar_ring(keyboard))
        .into()
}
