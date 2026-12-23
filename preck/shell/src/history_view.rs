// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the history page is drawn, in Iced (issue #358; `docs/design/ux/history.md`). What is on
//! the page is `history/describe.rs`'s list of items (the same list the accessibility tree is
//! made from), and what a key or a click does is `history/page.rs`'s: this file draws, and sends
//! the stop that was pressed. Sizes and colours are the palette's (`look.rs`).

use iced::advanced::widget::Id;
use iced::widget::{
    Column, Space, button, checkbox, column, container, mouse_area, row, scrollable, text,
};
use iced::{Element, Fill};

use crate::access::{Part, State};
use crate::bookmarks::describe::Kind;
use crate::history::describe::{Item, has_keyboard};
use crate::history::page::{Page, Stop};
use crate::paint::Paint;
use crate::settings_view::caret_line;
use crate::{fonts, look, sidebar_view, tap};

/// The id of the scrolling part, so that the window can bring the stop that has the keyboard
/// into view.
pub const MAIN_ID: &str = "history-main";

/// The id of the widget of an item, so that the window can ask where it is (`Part::History`).
pub fn item_id(index: usize) -> Id {
    Id::from(format!("history-item-{index}"))
}

/// The parts whose place is asked for: the items of the page.
pub fn wanted(_state: &State, items: usize) -> Vec<(Id, Part)> {
    (0..items)
        .map(|index| (item_id(index), Part::History(index)))
        .collect()
}

/// A stop of the keyboard: a ring that is there, transparent, when the stop has no keyboard, so
/// that nothing moves when it does.
fn stop<'a, M: 'a>(paint: Paint, body: impl Into<Element<'a, M>>, focused: bool) -> Element<'a, M> {
    container(body)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
        .into()
}

/// The search field: the text and a bar where the caret is when the field has the keyboard. The
/// words of its name stand in it while it is empty and has not got the keyboard.
fn field<'a, M: Clone + 'static>(
    paint: Paint,
    item: &Item,
    keyboard: bool,
    press: M,
) -> Element<'a, M> {
    let shown = if item.value.is_empty() && !keyboard {
        item.name.clone()
    } else {
        item.value.clone()
    };
    let caret = if keyboard { "|" } else { "" };
    let body = container(caret_line(format!("{shown}{caret}")))
        .padding([0.0, look::PANEL_PADDING])
        .width(Fill)
        .style(paint.panel());
    container(mouse_area(body).on_press(press))
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.field_ring(keyboard))
        .into()
}

/// One item as a widget, or nothing for the items that are only in the tree.
fn entry<'a, M: Clone + 'static>(
    paint: Paint,
    page: &Page,
    index: usize,
    item: &'a Item,
    send: fn(Stop) -> M,
    active: bool,
) -> Option<Element<'a, M>> {
    let keyboard = active && has_keyboard(page, item);
    let press = |stop: &Option<Stop>| send(stop.clone().unwrap_or(Stop::Search));
    let widget: Element<'a, M> = match item.kind {
        Kind::Document | Kind::List | Kind::Row => return None,
        Kind::Group => text(item.name.clone())
            .size(look::TEXT)
            .font(fonts::BOLD)
            .into(),
        // A choice of one among several, and a box: the same widget as the settings page draws.
        Kind::Radio | Kind::Check => {
            let send_stop = send(item.stop.clone().unwrap_or(Stop::Search));
            stop(
                paint,
                checkbox(item.checked)
                    .label(item.label.clone())
                    .size(look::SMALL_TARGET)
                    .text_size(look::TEXT)
                    .style(paint.checkbox())
                    .on_toggle(move |_| send_stop.clone()),
                keyboard,
            )
        },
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
        Kind::Search | Kind::Field => field(paint, item, keyboard, press(&item.stop)),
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
    Some(container(widget).id(item_id(index)).into())
}

/// The page: the heading, the search field, the line of what was done, and the list, which
/// scrolls. A row of the list is one line: the name of the page, its address, how long ago, and
/// the two buttons.
pub fn page<'a, M: Clone + 'static>(
    paint: Paint,
    state: &'a Page,
    items: &'a [Item],
    send: fn(Stop) -> M,
    active: bool,
    rows: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut top = column![].spacing(look::GAP);
    let mut list = column![].spacing(look::GAP / 2.0);
    let mut in_list = false;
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
            continue;
        }
        if !in_list {
            if let Some(widget) = entry(paint, state, index, item, send, active) {
                // What hangs from the form's groups is drawn a step in.
                let widget: Element<'a, M> = if item.depth > 1 {
                    row![
                        Space::new().width(look::GAP * item.depth as f32 * 2.0),
                        widget
                    ]
                    .into()
                } else {
                    widget
                };
                top = top.push(widget);
            }
            continue;
        }
        // Inside the list a row starts a line, and what hangs from it is put in the line.
        if item.kind == Kind::Row {
            list = flush(list, &mut line);
            continue;
        }
        if let Some(widget) = entry(paint, state, index, item, send, active) {
            line.push(widget);
        }
    }
    list = flush(list, &mut line);
    // The whole page scrolls, so that a form that is taller than the window can be reached.
    let page = column![
        top,
        container(list)
            .padding(look::PAGE_PADDING / 2.0)
            .max_width(look::PAGE_COLUMN * 1.5)
    ]
    .spacing(look::GAP * 2.0);
    if let Some(rows) = rows {
        let page = container(page).padding(look::PAGE_PADDING).width(Fill);
        return sidebar_view::narrow_page(MAIN_ID, rows, page);
    }
    let body = scrollable(tap::area(page, None))
        .id(MAIN_ID)
        .width(Fill)
        .height(Fill);
    container(body)
        .padding(look::PAGE_PADDING)
        .width(Fill)
        .height(Fill)
        .into()
}
