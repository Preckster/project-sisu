// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the menu of a tab, from the data of [`crate::tab_menu`], with the card and the rows of
//! the window's menu (`menu_view.rs`).

use iced::advanced::widget::Id;
use iced::widget::{Space, button, column, container, mouse_area, scrollable, text};
use iced::{Element, Fill, Length};

use crate::access::{Part, State};
use crate::paint::Paint;
use crate::tab_menu::{Stop, TabMenu};
use crate::{look, tap};

/// The ids that the survey finds the parts by.
pub const MENU_ID: &str = "tab-menu";
pub const SCROLL_ID: &str = "tab-menu-scroll";

/// The id of an entry.
pub fn stop_id(stop: Stop) -> Id {
    Id::from(format!("tab-menu-stop-{stop:?}"))
}

/// Where the left edge of a menu `width` wide is when its tab begins at `tab`: under the tab,
/// and moved left as far as it takes to stay in the window.
pub fn left(tab: f32, width: f32, window: f32, margin: f32) -> f32 {
    tab.min(window - margin - width).max(margin)
}

/// The menu, `width` wide. `keyboard` is the entry that has the keyboard. `inside` is what a
/// click on the menu that is on no entry sends, so that it reaches nothing under the menu.
pub fn menu<'a, M: Clone + 'static>(
    paint: Paint,
    menu: &TabMenu,
    keyboard: Option<Stop>,
    width: f32,
    press: impl Fn(Stop) -> M,
    inside: M,
) -> Element<'a, M> {
    let mut body = column![].width(Fill);
    for (index, section) in menu.sections.iter().enumerate() {
        if index > 0 {
            body = body.push(
                container(
                    container(Space::new())
                        .width(Fill)
                        .height(look::EDGE_WIDTH)
                        .style(paint.rule()),
                )
                .padding([look::MENU_PADDING, look::MENU_ROW_SIDE]),
            );
        }
        for item in section {
            body = body.push(
                container(crate::animate::button(
                    paint,
                    button(
                        container(
                            text(item.label.clone())
                                .size(look::TEXT)
                                .wrapping(text::Wrapping::None),
                        )
                        .center_y(Fill)
                        .clip(true),
                    )
                    .width(Fill)
                    .height(look::MENU_ROW)
                    .padding([0.0, look::MENU_ROW_SIDE])
                    .on_press(press(item.stop)),
                    paint.menu_row(keyboard == Some(item.stop)),
                    true,
                ))
                .id(stop_id(item.stop)),
            );
        }
    }
    mouse_area(card(paint, body.into(), MENU_ID, SCROLL_ID, width))
        .on_press(inside.clone())
        .on_right_press(inside)
        .into()
}

/// The card of a menu, `width` wide, round its rows. It scrolls when the window is too low.
pub fn card<'a, M: Clone + 'static>(
    paint: Paint,
    body: Element<'a, M>,
    id: &'static str,
    scroll: &'static str,
    width: f32,
) -> Element<'a, M> {
    let bar = scrollable::Scrollbar::new()
        .width(look::MENU_PADDING - 2.0 * look::EDGE_WIDTH)
        .scroller_width(look::MENU_PADDING - 2.0 * look::EDGE_WIDTH)
        .margin(look::EDGE_WIDTH);
    container(
        scrollable(tap::area(
            container(body).padding(iced::Padding::ZERO.right(look::MENU_PADDING)),
            None,
        ))
        .direction(scrollable::Direction::Vertical(bar))
        .id(Id::new(scroll))
        .height(Length::Shrink),
    )
    .id(Id::new(id))
    .padding(iced::Padding::new(look::MENU_PADDING).right(0.0))
    .width(Length::Fixed(width))
    .style(paint.menu())
    .into()
}

/// The parts whose place is asked for, each with the id it has in Iced.
pub fn wanted(state: &State) -> Vec<(Id, Part)> {
    let Some(menu) = &state.tab_menu else {
        return Vec::new();
    };
    std::iter::once((Id::new(MENU_ID), Part::TabMenu))
        .chain(
            menu.stops()
                .into_iter()
                .map(|stop| (stop_id(stop), Part::TabMenuStop(stop))),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_stands_under_its_tab_and_stays_in_the_window() {
        assert_eq!(left(200.0, 300.0, 1000.0, 6.0), 200.0);
        assert_eq!(left(900.0, 300.0, 1000.0, 6.0), 694.0);
        assert_eq!(left(-80.0, 300.0, 1000.0, 6.0), 6.0);
        assert_eq!(left(40.0, 300.0, 305.0, 6.0), 6.0);
    }
}
