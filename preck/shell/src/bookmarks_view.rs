// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the bookmarks page, the star in the address field and the suggestions under it are drawn,
//! in Iced (issue #345; `docs/design/ux/bookmarks.md`). What is on the page is
//! `bookmarks/describe.rs`'s list of items (the same list the accessibility tree is made from),
//! and what a key or a click does is `bookmarks/page.rs`'s: this file draws, and sends the stop
//! that was pressed. Sizes and colours are the palette's (`look.rs`).

use iced::advanced::image::Handle;
use iced::advanced::widget::Id;
use iced::widget::{
    Column, Space, button, column, container, image, mouse_area, row, scrollable, text,
};
use iced::{Element, Fill, Length};

use crate::access::{Part, State};
use crate::bookmarks::describe::{Item, Kind, has_keyboard};
use crate::bookmarks::page::{Page, Stop};
use crate::fonts;
use crate::look::{self, Role};
use crate::paint::Paint;
use crate::strings::bookmarks as words;

/// The id of the scrolling part, so that the window can bring the stop that has the keyboard
/// into view.
pub const MAIN_ID: &str = "bookmarks-main";
pub const STAR_ID: &str = "star";
pub const SUGGESTIONS_ID: &str = "suggestions";

/// The side of the star's picture, in logical pixels.
const STAR_SIDE: f32 = look::STAR_SIDE;

/// The room the address field leaves at its right end for the star.
pub const STAR_ROOM: f32 = look::STAR_ROOM;

/// The id of the widget of an item, so that the window can ask where it is
/// (`Part::Bookmarks`).
pub fn item_id(index: usize) -> Id {
    Id::from(format!("bookmarks-item-{index}"))
}

pub fn suggestion_id(index: usize) -> Id {
    Id::from(format!("suggestion-{index}"))
}

/// Whether an item is drawn as a widget of its own (the others are only in the tree), and so has
/// a place that the window can find.
pub fn drawn(item: &Item) -> bool {
    !matches!(item.kind, Kind::Document | Kind::List | Kind::Group)
}

/// The parts whose place is asked for: the star, the items of the page, the suggestions.
pub fn wanted(state: &State, items: usize) -> Vec<(Id, Part)> {
    let mut parts = vec![(Id::new(STAR_ID), Part::Star)];
    parts.extend((0..items).map(|index| (item_id(index), Part::Bookmarks(index))));
    if let Some(list) = &state.suggestions {
        parts.push((Id::new(SUGGESTIONS_ID), Part::Suggestions));
        parts.extend(
            (0..list.rows.len()).map(|index| (suggestion_id(index), Part::Suggestion(index))),
        );
    }
    parts
}

/// What a picture of the star is made from: whether it is filled, its side in physical pixels,
/// and its colour.
pub type StarKey = (bool, u32, [u8; 3]);

pub fn star_key(paint: Paint, kept: bool, scale: f32) -> StarKey {
    let side = (STAR_SIDE * scale.max(1.0)).round() as u32;
    let colour = paint.colour(Role::Shape);
    let channel = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    (
        kept,
        side,
        [channel(colour.r), channel(colour.g), channel(colour.b)],
    )
}

/// The corners of a five-pointed star on the unit square, alternately outer and inner.
fn star_corners() -> [(f32, f32); 10] {
    let mut corners = [(0.0, 0.0); 10];
    for (index, corner) in corners.iter_mut().enumerate() {
        let radius = if index % 2 == 0 { 0.48 } else { 0.20 };
        let angle = std::f32::consts::PI * (index as f32) / 5.0 - std::f32::consts::FRAC_PI_2;
        *corner = (0.5 + radius * angle.cos(), 0.54 + radius * angle.sin());
    }
    corners
}

fn inside(point: (f32, f32), corners: &[(f32, f32); 10]) -> bool {
    let mut inside = false;
    for index in 0..corners.len() {
        let (a, b) = (corners[index], corners[(index + 1) % corners.len()]);
        if (a.1 > point.1) != (b.1 > point.1) &&
            point.0 < (b.0 - a.0) * (point.1 - a.1) / (b.1 - a.1) + a.0
        {
            inside = !inside;
        }
    }
    inside
}

fn near_edge(point: (f32, f32), corners: &[(f32, f32); 10], width: f32) -> bool {
    (0..corners.len()).any(|index| {
        let (from, to) = (corners[index], corners[(index + 1) % corners.len()]);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx * dx + dy * dy;
        let along = (((point.0 - from.0) * dx + (point.1 - from.1) * dy) / length).clamp(0.0, 1.0);
        let (x, y) = (from.0 + along * dx, from.1 + along * dy);
        ((point.0 - x).powi(2) + (point.1 - y).powi(2)).sqrt() <= width / 2.0
    })
}

/// The star as a picture: an outline, or filled when the page is kept. The words are never left
/// to the picture: the button's name changes too (rule BK1).
pub fn star_handle((kept, side, colour): StarKey) -> Handle {
    let corners = star_corners();
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for row in 0..side {
        for column in 0..side {
            let mut covered = 0u32;
            for sub_row in 0..4u32 {
                for sub_column in 0..4u32 {
                    let x = (column as f32 + (sub_column as f32 + 0.5) / 4.0) / side as f32;
                    let y = (row as f32 + (sub_row as f32 + 0.5) / 4.0) / side as f32;
                    let drawn = if kept {
                        inside((x, y), &corners)
                    } else {
                        near_edge((x, y), &corners, 0.11)
                    };
                    covered += u32::from(drawn);
                }
            }
            rgba.extend_from_slice(&[colour[0], colour[1], colour[2], (covered * 255 / 16) as u8]);
        }
    }
    Handle::from_rgba(side, side, rgba)
}

/// The star, laid over the right end of the address field. A page that cannot be kept has a star
/// that does nothing.
pub fn star<'a, M: Clone + 'a>(
    paint: Paint,
    handle: Handle,
    available: bool,
    focused: bool,
    press: M,
) -> Element<'a, M> {
    let picture = image(handle)
        .width(Length::Fixed(STAR_SIDE))
        .height(Length::Fixed(STAR_SIDE));
    let face = button(picture)
        .padding(look::GAP / 2.0)
        .style(paint.small_button())
        .on_press_maybe(available.then_some(press));
    container(
        container(
            container(face)
                .padding(look::RING_WIDTH + look::RING_GAP)
                .style(paint.ring(focused)),
        )
        .id(Id::new(STAR_ID)),
    )
    .width(Fill)
    .height(Fill)
    .align_right(Fill)
    .center_y(Fill)
    .padding(look::GAP / 2.0)
    .into()
}

/// The rows under the address field (rule BK11): the title, the address, and the kind in words,
/// each at least as high as a target.
pub fn suggestions<'a, M: Clone + 'a>(
    paint: Paint,
    highlighted: Option<usize>,
    rows: &'a [crate::suggest::Row],
    choose: fn(usize) -> M,
) -> Element<'a, M> {
    let mut column = column![].spacing(0);
    for (index, entry) in rows.iter().enumerate() {
        let lit = highlighted == Some(index);
        let font = if lit { fonts::BOLD } else { fonts::REGULAR };
        let mut line = row![
            text(entry.title.clone())
                .size(look::TEXT)
                .font(font)
                .width(Fill),
            text(entry.shown.clone()).size(look::SMALL_TEXT),
        ]
        .spacing(look::GAP * 2.0)
        .align_y(iced::Center);
        if entry.not_secure {
            line = line.push(text(words::NOT_SECURE).size(look::SMALL_TEXT));
        }
        line = line.push(text(entry.kind.words()).size(look::SMALL_TEXT));
        column = column.push(
            container(
                mouse_area(
                    container(line)
                        .width(Fill)
                        .height(look::TARGET)
                        .center_y(look::TARGET)
                        .padding(look::RING_WIDTH + look::RING_GAP)
                        .style(paint.ring(lit)),
                )
                .on_press(choose(index)),
            )
            .id(suggestion_id(index)),
        );
    }
    container(
        container(column)
            .padding(look::PANEL_PADDING)
            .style(paint.panel())
            .max_width(look::PAGE_COLUMN)
            .id(Id::new(SUGGESTIONS_ID)),
    )
    .width(Fill)
    .padding(iced::Padding {
        left: look::SUGGESTIONS_LEFT,
        ..iced::Padding::new(look::GAP)
    })
    .into()
}

/// A stop of the keyboard: a ring that is there, transparent, when the stop has no keyboard, so
/// that nothing moves when it does.
fn stop<'a, M: 'a>(paint: Paint, body: impl Into<Element<'a, M>>, focused: bool) -> Element<'a, M> {
    container(body)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
        .into()
}

fn indent(items: u8) -> f32 {
    f32::from(items) * look::GAP * 4.0
}

/// A field that holds text: the text and a bar where the caret is when the field has the
/// keyboard. The words of its name stand in an empty search field until the keyboard is there.
fn field<'a, M: Clone + 'a>(
    paint: Paint,
    item: &Item,
    keyboard: bool,
    press: M,
    name_when_empty: bool,
) -> Element<'a, M> {
    let shown = if item.value.is_empty() && !keyboard && name_when_empty {
        item.name.clone()
    } else {
        item.value.clone()
    };
    let caret = if keyboard { "|" } else { "" };
    let body = container(text(format!("{shown}{caret}")).size(look::TEXT))
        .padding(look::PANEL_PADDING)
        .width(Fill)
        .style(paint.panel());
    stop(paint, mouse_area(body).on_press(press), keyboard)
}

/// One item as a widget, or nothing for the items that are only in the tree.
fn entry<'a, M: Clone + 'a>(
    paint: Paint,
    page: &Page,
    index: usize,
    item: &'a Item,
    send: fn(Stop) -> M,
) -> Option<Element<'a, M>> {
    let keyboard = has_keyboard(page, item);
    let press = |stop: &Option<Stop>| send(stop.clone().unwrap_or(Stop::Search));
    let widget: Element<'a, M> = match item.kind {
        Kind::Document | Kind::List | Kind::Group | Kind::Row => return None,
        // Only the history page has boxes and choices.
        Kind::Radio | Kind::Check => return None,
        Kind::Heading => text(item.name.clone())
            .size(look::HEADING)
            .font(fonts::BOLD)
            .into(),
        Kind::Name => text(item.name.clone())
            .size(look::TEXT)
            .font(fonts::BOLD)
            .into(),
        Kind::Text => text(item.name.clone()).size(look::SMALL_TEXT).into(),
        Kind::Status => text(item.name.clone())
            .size(look::TEXT)
            .font(fonts::BOLD)
            .into(),
        Kind::Search => field(paint, item, keyboard, press(&item.stop), true),
        Kind::Field => {
            let label = text(item.name.clone()).size(look::SMALL_TEXT);
            column![
                label,
                field(paint, item, keyboard, press(&item.stop), false)
            ]
            .spacing(look::GAP / 2.0)
            .into()
        },
        Kind::Button => {
            let opens_a_page = matches!(item.stop, Some(Stop::Open(_)));
            let face = text(item.label.clone())
                .size(look::TEXT)
                .font(if opens_a_page {
                    fonts::BOLD
                } else {
                    fonts::REGULAR
                });
            stop(
                paint,
                button(face)
                    .height(look::TARGET)
                    .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                    .style(paint.button())
                    .on_press(press(&item.stop)),
                keyboard,
            )
        },
    };
    // A row of the list has nothing of its own to draw: its buttons and its address are drawn in
    // the line of the list, which `page` puts together.
    Some(
        container(row![Space::new().width(indent(item.indent)), widget])
            .id(item_id(index))
            .into(),
    )
}

/// The page: the heading, the search field, "New folder", the line of what was done, and the
/// list, which scrolls. A row of the list is one line: the name of the page (or of the folder),
/// its address, "Edit" and "Delete"; the form of an edit stands under the row.
pub fn page<'a, M: Clone + 'a>(
    paint: Paint,
    state: &'a Page,
    items: &'a [Item],
    send: fn(Stop) -> M,
) -> Element<'a, M> {
    let mut top = column![].spacing(look::GAP);
    let mut list = column![].spacing(look::GAP / 2.0);
    let mut in_list = false;
    let mut bar: Vec<Element<'a, M>> = Vec::new();
    let mut line: Vec<Element<'a, M>> = Vec::new();
    let flush = |list: Column<'a, M>, line: &mut Vec<Element<'a, M>>| {
        if line.is_empty() {
            list
        } else {
            list.push(
                row(std::mem::take(line))
                    .spacing(look::GAP)
                    .align_y(iced::Center),
            )
        }
    };
    for (index, item) in items.iter().enumerate() {
        if item.kind == Kind::List {
            in_list = true;
            top = flush(top, &mut bar);
        }
        if !in_list {
            if let Some(widget) = entry(paint, state, index, item, send) {
                // Buttons that follow one another stand side by side: "New folder", "Import"
                // and "Export", and the two of a form.
                if item.kind == Kind::Button {
                    bar.push(widget);
                } else {
                    top = flush(top, &mut bar).push(widget);
                }
            }
            continue;
        }
        // Inside the list a row starts a line, and what hangs from it (depth 3) is put in the
        // line; the form of an edit (depth 4) and the line that follows it start lines of their
        // own, under the row.
        if item.kind == Kind::Row {
            list = flush(list, &mut line);
            continue;
        }
        let Some(widget) = entry(paint, state, index, item, send) else {
            continue;
        };
        if item.depth <= 3 && item.kind != Kind::Group {
            line.push(widget);
        } else {
            list = flush(list, &mut line);
            list = list.push(widget);
        }
    }
    list = flush(list, &mut line);
    top = flush(top, &mut bar);
    let body = scrollable(
        container(list)
            .padding(look::PAGE_PADDING / 2.0)
            .max_width(look::PAGE_COLUMN * 1.5),
    )
    .id(MAIN_ID)
    .width(Fill)
    .height(Fill);
    container(column![top, body].spacing(look::GAP * 2.0))
        .padding(look::PAGE_PADDING)
        .width(Fill)
        .height(Fill)
        .into()
}
