// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the row of tabs is drawn, in Iced (`docs/design/ux/tabs.md`, rules TB1 to TB3).
//!
//! The row is one line under the system's title bar: the tabs side by side, each with its words
//! and a button that closes it, and at the end of the row the button that opens a new tab. When
//! the tabs do not fit, the tabs scroll and the button stays where it is. The sums (how wide a
//! tab is, which is under the pointer) are in `tab_row.rs`; which tab is shown, which has the
//! keyboard and what a press does are the window's (`app.rs`). Iced's buttons cannot take the
//! keyboard (`docs/shell.md`), so the window keeps it itself and these functions only draw the
//! ring round the control that has it.

use iced::advanced::widget;
use iced::widget::{
    Space, button, center, column, container, mouse_area, row, scrollable, text, tooltip,
};
use iced::{Element, Fill, Length, Point};

use crate::commands::Command;
use crate::icons::{Icon, Picture};
use crate::paint::Paint;
use crate::tab_row::Row;
use crate::{fonts, look};

/// The part of the row that scrolls.
const SCROLL_ID: &str = "tabs";

/// The id of the tab with this number, which the window's survey finds the place of.
pub fn tab_id(index: usize) -> widget::Id {
    widget::Id::from(format!("tab-{index}"))
}

/// The id of the part of the row that scrolls.
pub fn scroll_id() -> widget::Id {
    widget::Id::new(SCROLL_ID)
}

/// The id of the button that opens a new tab: the name of its command, as every button's is.
pub fn new_tab_id() -> widget::Id {
    widget::Id::new(Command::NewTab.name())
}

/// What the pointer on the row sends.
pub struct Handlers<M> {
    /// The pointer moved over the tabs: how far from their left edge.
    pub moved: fn(Point) -> M,
    /// The left button was pressed on a tab (not on its button).
    pub pressed: M,
    /// The left button was let go over the tabs. It reaches the window in the order of the
    /// press, which the release that is heard anywhere does not (rule TB7).
    pub released: M,
    /// The middle button was let go over the tabs.
    pub middle: M,
    /// The button that closes the tab with this number was pressed.
    pub close: fn(usize) -> M,
    /// The tabs scrolled: how far.
    pub scrolled: fn(f32) -> M,
    /// The button that opens a new tab was pressed.
    pub open: M,
}

/// What the row shows: the words of each tab, which is shown, and which has the keyboard.
pub struct Tabs<'a> {
    pub labels: &'a [String],
    pub shown: usize,
    /// The tab that has the keyboard, if one has.
    pub keyboard: Option<usize>,
    /// Whether the button that opens a tab has the keyboard.
    pub button_keyboard: bool,
    /// The window's physical pixels to one logical pixel, for the icons.
    pub scale: f32,
}

/// A ring round a control, drawn when it has the keyboard. The room for it is there all the time.
fn ring<'a, M: 'a>(
    paint: Paint,
    control: impl Into<Element<'a, M>>,
    focused: bool,
) -> iced::widget::Container<'a, M> {
    container(control)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
}

/// One tab: a bar along its top when it is shown, its words, and the button that closes it.
fn tab<'a, M: Clone + 'a>(
    paint: Paint,
    tabs: &Tabs<'_>,
    index: usize,
    width: f32,
    close: &fn(usize) -> M,
) -> Element<'a, M> {
    let shown = index == tabs.shown;
    let keyboard = tabs.keyboard == Some(index);
    let label = &tabs.labels[index];
    let cross = Picture::new(Icon::CloseTab, look::ICON_CLOSE, tabs.scale);
    let close = button(center(cross))
        .width(look::SMALL_TARGET)
        .height(look::SMALL_TARGET)
        .padding(0)
        .style(paint.tool_button(look::SMALL_RADIUS))
        .on_press(close(index));
    // The words are cut at the edge of their own room, so that a long title does not run under
    // the button that closes the tab (issue #472, W9). The text itself is not cut by Iced.
    let words = container(
        text(label.to_owned())
            .size(look::SMALL_TEXT)
            .font(if shown { fonts::BOLD } else { fonts::REGULAR })
            .wrapping(text::Wrapping::None)
            .width(Fill),
    )
    .width(Fill)
    .clip(true);
    let face = container(
        column![
            container(Space::new())
                .width(Fill)
                .height(look::TAB_BAR)
                .style(paint.tab_bar(shown)),
            container(
                row![words, close]
                    .spacing(look::GAP)
                    .align_y(iced::Center)
                    .width(Fill)
            )
            .padding([0.0, look::GAP])
            .center_y(Fill),
        ]
        .width(Fill)
        .height(Fill),
    )
    .id(tab_id(index))
    .width(width)
    .height(look::TAB_HEIGHT)
    .clip(true)
    .style(paint.tab(shown));
    ring(paint, face, keyboard).into()
}

/// The row of tabs, and at its end the button that opens one. `geometry` is how wide each tab is
/// (`tab_row.rs`), from the room the window gives the tabs.
pub fn tab_row<'a, M: Clone + 'a>(
    paint: Paint,
    tabs: &Tabs<'_>,
    geometry: &Row,
    handlers: &Handlers<M>,
) -> Element<'a, M> {
    let width = geometry.tab_width();
    let list =
        row((0..tabs.labels.len()).map(|index| tab(paint, tabs, index, width, &handlers.close)))
            .spacing(0);
    let moved = handlers.moved;
    let scrolled = handlers.scrolled;
    let strip = scrollable(list)
        .id(scroll_id())
        .direction(scrollable::Direction::Horizontal(
            // No bar is drawn: the wheel and the keyboard move the row, and the tab that has the
            // keyboard or is shown is brought into view (`app.rs`).
            scrollable::Scrollbar::new()
                .width(0.0)
                .scroller_width(0.0)
                .margin(0.0),
        ))
        .on_scroll(move |viewport| scrolled(viewport.absolute_offset().x))
        .width(Fill);
    let strip = mouse_area(strip)
        .on_move(moved)
        .on_press(handlers.pressed.clone())
        .on_release(handlers.released.clone())
        .on_middle_release(handlers.middle.clone());
    let open = ring(
        paint,
        container(tooltip(
            button(center(Picture::new(
                Icon::NewTab,
                look::ICON_NEW_TAB,
                tabs.scale,
            )))
            .width(look::TARGET)
            .height(look::TARGET)
            .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
            .padding(0)
            .style(paint.tool_button(look::BUTTON_RADIUS))
            .on_press(handlers.open.clone()),
            container(text(Command::NewTab.hint()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            // To the left, over the row of tabs: below it the tip would cover the buttons at the
            // right end of the toolbar (issue #472, W9).
            tooltip::Position::Left,
        ))
        .id(new_tab_id()),
        tabs.button_keyboard,
    );
    row![container(strip).width(Length::Fill), open]
        .spacing(look::GAP)
        .align_y(iced::Center)
        .into()
}
