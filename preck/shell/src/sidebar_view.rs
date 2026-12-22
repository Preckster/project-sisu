// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the sidebar of `sidebar.rs`, in a column at the left of the page or, in a narrow
//! window, as rows above it. Sizes and colours are the palette's (`look.rs`).

use iced::widget::{Id, Space, button, column, container, row, text};
use iced::{Element, Fill, Padding};

use crate::icons::Picture;
use crate::paint::Paint;
use crate::sidebar::{Entry, LIBRARY, Sidebar};
use crate::strings::sidebar as words;
use crate::{fonts, look};

/// The id of the scrolling column, so that the window can bring the row with the keyboard into
/// view in a low window.
pub const SIDE_ID: &str = "side-column";

/// The id of the widget of an entry, so that the window can ask where it is (`Part::Side`).
pub fn entry_id(entry: Entry) -> Id {
    Id::from(format!("side-entry-{}", entry.number()))
}

/// Whether the window is too narrow for the sidebar to stand beside the page.
pub fn is_narrow(width: f32) -> bool {
    width < look::SIDE_NARROW_BELOW
}

/// A row of the sidebar, without its ring: the icon, the words and, in a wide window, the count
/// at the end. The row of the page that is shown has the face of the band and bold words.
#[allow(clippy::too_many_arguments)]
pub fn face<'a, M: Clone + 'a>(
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
        .style(paint.category(selected))
        .on_press(press);
    if narrow { face } else { face.width(Fill) }.into()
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
pub fn entry<'a, M: Clone + 'a>(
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
pub fn library<'a, M: Clone + 'a>(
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
pub fn column_of<'a, M: 'a>(paint: Paint, rows: Vec<Element<'a, M>>) -> Element<'a, M> {
    let body = column(rows).width(Fill);
    row![
        container(iced::widget::scrollable(body).id(SIDE_ID))
            .width(look::SIDEBAR_WIDTH)
            .height(Fill)
            .padding(Padding {
                top: look::SIDE_TOP,
                bottom: look::SIDE_TOP,
                left: look::SIDE_EDGE - look::RING_WIDTH,
                right: look::SIDE_EDGE - look::RING_WIDTH,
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

/// The sidebar of Bookmarks, History and Downloads, put beside (or above) the page. On Settings
/// the page draws it itself, with its categories.
pub fn around<'a, M: Clone + 'a>(
    paint: Paint,
    sidebar: &Sidebar,
    focused: Option<Entry>,
    narrow: bool,
    scale: f32,
    send: fn(Entry) -> M,
    page: Element<'a, M>,
) -> Element<'a, M> {
    let library = library(paint, sidebar, focused, narrow, scale, send);
    let categories = sidebar
        .entries()
        .into_iter()
        .skip(LIBRARY.len())
        .map(|which| entry(paint, sidebar, which, focused, narrow, scale, send));
    if narrow {
        let mut rows = library;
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
            page,
        ]
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        let mut rows = library;
        rows.push(heading(paint, words::SETTINGS, false));
        rows.extend(categories);
        row![column_of(paint, rows), page]
            .width(Fill)
            .height(Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sidebar_stands_above_the_page_only_in_a_narrow_window() {
        assert!(is_narrow(600.0));
        assert!(!is_narrow(1000.0));
    }
}
