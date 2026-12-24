// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the sidebar of `sidebar.rs`, in a column at the left of the page or, in a narrow
//! window, as rows above it. Sizes and colours are the palette's (`look.rs`).

use std::time::Duration;

use iced::widget::{Id, Space, button, column, container, row, scrollable, text};
use iced::{Element, Fill, Padding};

use crate::animate::{self, Origin};
use crate::icons::Picture;
use crate::paint::Paint;
use crate::repaint::repainted;
use crate::sidebar::{Entry, LIBRARY, Sidebar};
use crate::strings::sidebar as words;
use crate::{fonts, look, surfaces, tap};

/// The id of the scrolling column of the wide sidebar, so that the window can bring the row with
/// the keyboard into view in a low window.
pub const SIDE_ID: &str = "side-column";

/// The id of the widget of an entry, so that the window can ask where it is (`Part::Side`).
pub fn entry_id(entry: Entry) -> Id {
    Id::from(format!("side-entry-{}", entry.number()))
}

/// A row of the sidebar, without its ring: the icon, the words and, in a wide window, the count
/// at the end. The row of the page that is shown has the face of the band and bold words.
#[allow(clippy::too_many_arguments)]
pub fn face<'a, M: Clone + 'static>(
    paint: Paint,
    entry: Entry,
    name: String,
    trailing: Option<String>,
    selected: bool,
    narrow: bool,
    scale: f32,
    press: M,
) -> Element<'a, M> {
    let (icon_size, gap, pad, height) = if narrow {
        (
            look::SIDE_NARROW_ICON,
            look::SIDE_NARROW_GAP,
            look::SIDE_NARROW_PAD,
            look::SIDE_NARROW_ROW,
        )
    } else {
        (
            look::SIDE_ICON,
            look::SIDE_GAP,
            look::SIDE_PAD,
            look::SIDE_ROW,
        )
    };
    let font = if selected {
        fonts::BOLD
    } else {
        fonts::REGULAR
    };
    let icon =
        container(Picture::new(entry.icon(), icon_size, scale)).style(paint.quiet(!selected));
    let words = text(name)
        .size(look::TEXT)
        .font(font)
        .wrapping(iced::widget::text::Wrapping::None);
    let mut line = row![icon, words].spacing(gap).align_y(iced::Center);
    if !narrow {
        line = line.push(Space::new().width(Fill));
        if let Some(trailing) = trailing {
            line = line.push(
                container(text(trailing).size(look::SMALL_TEXT).font(fonts::REGULAR))
                    .style(paint.quiet(true)),
            );
        }
    }
    let line = container(line).height(Fill).center_y(Fill);
    let line = if narrow { line } else { line.width(Fill) };
    let face = button(line)
        .height(height)
        .padding([0.0, pad])
        .on_press(press);
    let face = if narrow { face } else { face.width(Fill) };
    crate::animate::button(paint, face, paint.category(selected), true)
}

/// A row with its ring, which is there, transparent, when the row has not the keyboard. The
/// ring stands round the row with no room between, so that the rows stay close together.
pub fn ringed<'a, M: 'a>(
    paint: Paint,
    body: impl Into<Element<'a, M>>,
    focused: bool,
) -> Element<'a, M> {
    container(body)
        .padding(look::RING_WIDTH)
        .style(paint.ring(focused))
        .into()
}

/// One row of the sidebar as a widget.
pub fn entry<'a, M: Clone + 'static>(
    paint: Paint,
    sidebar: &Sidebar,
    entry: Entry,
    focused: Option<Entry>,
    narrow: bool,
    scale: f32,
    send: fn(Entry) -> M,
) -> Element<'a, M> {
    container(ringed(
        paint,
        face(
            paint,
            entry,
            entry.name().to_owned(),
            sidebar.trailing(entry),
            sidebar.is_current(entry),
            narrow,
            scale,
            send(entry),
        ),
        focused == Some(entry),
    ))
    .id(entry_id(entry))
    .into()
}

/// The heading over a group of rows, in the wide sidebar.
pub fn heading<'a, M: 'a>(paint: Paint, words: &'static str, first: bool) -> Element<'a, M> {
    container(text(words).size(look::SMALL_TEXT).font(fonts::BOLD))
        .style(paint.quiet(true))
        .padding(Padding {
            top: if first {
                look::LINE_GAP * 2.0
            } else {
                look::SIDE_HEADING_TOP
            },
            bottom: look::LINE_GAP * 2.0,
            left: look::SIDE_PAD + look::RING_WIDTH,
            right: look::SIDE_PAD,
        })
        .into()
}

/// The rows of the Library, under their heading in a wide window, and in one row that wraps in
/// a narrow one.
pub fn library<'a, M: Clone + 'static>(
    paint: Paint,
    sidebar: &Sidebar,
    focused: Option<Entry>,
    narrow: bool,
    scale: f32,
    send: fn(Entry) -> M,
) -> Vec<Element<'a, M>> {
    let rows = LIBRARY.map(|which| entry(paint, sidebar, which, focused, narrow, scale, send));
    if narrow {
        vec![row(rows).spacing(look::LINE_GAP).wrap().into()]
    } else {
        std::iter::once(heading(paint, words::LIBRARY, true))
            .chain(rows)
            .collect()
    }
}

/// The wide column that stands at the left of the page, with the line at its right.
pub fn column_of<'a, M: Clone + 'static>(
    paint: Paint,
    rows: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    // The bar of the column stands in the room at its right, and so covers no row.
    let edge = look::SIDE_EDGE - look::RING_WIDTH;
    let rows = tap::area(column(rows).width(Fill), None);
    let body = container(rows).padding(Padding {
        right: edge,
        ..Padding::ZERO
    });
    let bar = scrollable::Scrollbar::new()
        .width(edge)
        .scroller_width(edge);
    row![
        container(
            scrollable(body)
                .direction(scrollable::Direction::Vertical(bar))
                .id(SIDE_ID)
        )
        .width(look::SIDEBAR_WIDTH)
        .height(Fill)
        .padding(Padding {
            top: look::SIDE_TOP,
            bottom: look::SIDE_TOP,
            left: edge,
            right: 0.0,
        }),
        container(Space::new())
            .width(look::EDGE_WIDTH)
            .height(Fill)
            .style(paint.rule()),
    ]
    .into()
}

/// The line under the rows of a narrow sidebar.
pub fn divider<'a, M: 'a>(paint: Paint) -> Element<'a, M> {
    container(
        container(Space::new())
            .width(Fill)
            .height(look::EDGE_WIDTH)
            .style(paint.rule()),
    )
    .padding([look::GAP, look::SIDE_NARROW_EDGE])
    .into()
}

/// The sidebar of Bookmarks, History and Downloads as a column beside the page, in a wide
/// window. On Settings the page draws it itself, with its categories.
#[allow(clippy::too_many_arguments)]
pub fn beside<'a, M: Clone + 'static>(
    paint: Paint,
    sidebar: &Sidebar,
    focused: Option<Entry>,
    scale: f32,
    send: fn(Entry) -> M,
    page: Element<'a, M>,
    coming: Duration,
    came: Option<M>,
) -> Element<'a, M> {
    let mut rows = library(paint, sidebar, focused, false, scale, send);
    rows.push(heading(paint, words::SETTINGS, false));
    rows.extend(categories(paint, sidebar, focused, false, scale, send));
    let column = animate::come(
        column_of(paint, rows),
        Origin::Left,
        surfaces::SIDEBAR,
        coming,
        came,
    );
    row![column, page].width(Fill).height(Fill).into()
}

fn categories<'a, M: Clone + 'static>(
    paint: Paint,
    sidebar: &Sidebar,
    focused: Option<Entry>,
    narrow: bool,
    scale: f32,
    send: fn(Entry) -> M,
) -> impl Iterator<Item = Element<'a, M>> {
    sidebar
        .entries()
        .into_iter()
        .skip(LIBRARY.len())
        .map(move |which| entry(paint, sidebar, which, focused, narrow, scale, send))
}

/// The sidebar with no page beside it, as it is seen going.
pub fn alone<'a, M: Clone + 'static>(
    paint: Paint,
    sidebar: &Sidebar,
    scale: f32,
    send: fn(Entry) -> M,
) -> Element<'a, M> {
    let mut rows = library(paint, sidebar, None, false, scale, send);
    rows.push(heading(paint, words::SETTINGS, false));
    rows.extend(categories(paint, sidebar, None, false, scale, send));
    column_of(paint, rows)
}

/// The same sidebar as rows over the page, in a narrow window, with the line under them. The
/// page puts them into its part that scrolls (`narrow_page`).
pub fn above<'a, M: Clone + 'static>(
    paint: Paint,
    sidebar: &Sidebar,
    focused: Option<Entry>,
    scale: f32,
    send: fn(Entry) -> M,
) -> Element<'a, M> {
    let mut rows = library(paint, sidebar, focused, true, scale, send);
    let categories = categories(paint, sidebar, focused, true, scale, send);
    rows.push(row(categories).spacing(look::LINE_GAP).wrap().into());
    column![
        container(column(rows).spacing(look::LINE_GAP))
            .padding(Padding {
                top: look::SIDE_NARROW_TOP,
                bottom: 0.0,
                left: look::SIDE_NARROW_EDGE,
                right: look::SIDE_NARROW_EDGE,
            })
            .width(Fill),
        divider(paint),
    ]
    .width(Fill)
    .into()
}

/// A page of a narrow window: the rows of the sidebar and the page under them, which scroll as
/// one, so that a low window can still reach all of the page.
pub fn narrow_page<'a, M: Clone + 'static>(
    id: &'static str,
    rows: Element<'a, M>,
    page: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    repainted(
        scrollable(tap::area(column![rows, page.into()].width(Fill), None))
            .id(id)
            .width(Fill)
            .height(Fill),
    )
}
