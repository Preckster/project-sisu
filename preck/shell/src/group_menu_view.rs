// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the menu of a group of tabs, from the data of [`crate::group_menu`], with the card and
//! the rows of the window's menu (`menu_view.rs`).

use iced::advanced::widget::Id;
use iced::widget::{Space, button, column, container, mouse_area, row, text, text_input};
use iced::{Element, Fill, Length};

use crate::access::{Part, State};
use crate::group_menu::{GroupMenu, Stop};
use crate::icons::{Icon, Picture};
use crate::paint::Paint;
use crate::tab::group::Colour;
use crate::{look, strings, tab_menu_view};

/// The ids that the survey finds the parts by.
pub const MENU_ID: &str = "group-menu";
pub const SCROLL_ID: &str = "group-menu-scroll";
/// The id of the field of the name, which is also Iced's own.
pub const NAME_ID: &str = "group-menu-name";

/// The id of a control.
pub fn stop_id(stop: Stop) -> Id {
    match stop {
        Stop::Name => Id::new(NAME_ID),
        _ => Id::from(format!("group-menu-stop-{stop:?}")),
    }
}

/// What the menu sends.
pub struct Handlers<M> {
    /// A control was pressed.
    pub press: fn(Stop) -> M,
    /// The text of the field was changed.
    pub named: fn(String) -> M,
    /// A click on the menu that is on no control, so that it reaches nothing under the menu.
    pub inside: M,
}

/// The menu, `width` wide. `keyboard` is the control that has the keyboard.
pub fn menu<'a, M: Clone + 'static>(
    paint: Paint,
    menu: &GroupMenu,
    keyboard: Option<Stop>,
    width: f32,
    scale: f32,
    handlers: Handlers<M>,
) -> Element<'a, M> {
    let name = container(
        text_input(strings::GROUP_MENU_NAME, &menu.name)
            .id(Id::new(NAME_ID))
            .on_input(handlers.named)
            .size(look::TEXT)
            .padding(look::GAP)
            .style(paint.field()),
    )
    .padding(look::RING_WIDTH + look::RING_GAP)
    .style(paint.field_ring(keyboard == Some(Stop::Name)));
    let line = || {
        container(
            container(Space::new())
                .width(Fill)
                .height(look::EDGE_WIDTH)
                .style(paint.rule()),
        )
        .padding([look::MENU_PADDING, look::MENU_ROW_SIDE])
    };
    let entry = |stop: Stop, words: &'static str, before: Element<'a, M>, marked: bool| {
        let tick: Element<'a, M> = if marked {
            Picture::new(Icon::Tick, look::MENU_ICON, scale).into()
        } else {
            Space::new().into()
        };
        container(
            button(
                container(
                    row![
                        before,
                        text(words)
                            .size(look::TEXT)
                            .width(Fill)
                            .wrapping(text::Wrapping::None),
                        tick,
                    ]
                    .spacing(look::GAP)
                    .align_y(iced::Center),
                )
                .center_y(Fill)
                .clip(true),
            )
            .width(Fill)
            .height(look::MENU_ROW)
            .padding([0.0, look::MENU_ROW_SIDE])
            .style(paint.menu_row(keyboard == Some(stop)))
            .on_press((handlers.press)(stop)),
        )
        .id(stop_id(stop))
    };
    let mut body = column![name].width(Fill);
    for stop in menu.stops() {
        let words = match stop {
            Stop::Name => continue,
            Stop::Colour(colour) => colour.word(),
            Stop::NewTab => strings::GROUP_MENU_NEW_TAB,
            Stop::Ungroup => strings::GROUP_MENU_UNGROUP,
            Stop::Close => strings::GROUP_MENU_CLOSE,
        };
        // A line before the colours and one after them.
        if stop == Stop::NewTab || stop == Stop::Colour(Colour::ALL[0]) {
            body = body.push(line());
        }
        let before: Element<'a, M> = match stop {
            Stop::Colour(colour) => container(Space::new())
                .width(Length::Fixed(look::MENU_ICON))
                .height(Length::Fixed(look::MENU_ICON))
                .style(paint.group_swatch(colour))
                .into(),
            _ => Space::new().width(Length::Fixed(look::MENU_ICON)).into(),
        };
        body = body.push(entry(
            stop,
            words,
            before,
            stop == Stop::Colour(menu.colour),
        ));
    }
    let card = tab_menu_view::card(paint, body.into(), MENU_ID, SCROLL_ID, width);
    mouse_area(card)
        .on_press(handlers.inside.clone())
        .on_right_press(handlers.inside)
        .into()
}

/// The parts whose place is asked for, each with the id it has in Iced.
pub fn wanted(state: &State) -> Vec<(Id, Part)> {
    let Some(menu) = &state.group_menu else {
        return Vec::new();
    };
    std::iter::once((Id::new(MENU_ID), Part::GroupMenu))
        .chain(
            menu.stops()
                .into_iter()
                .map(|stop| (stop_id(stop), Part::GroupMenuStop(stop))),
        )
        .collect()
}
