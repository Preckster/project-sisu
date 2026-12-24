// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the window's three buttons are drawn, at the right end of the row of tabs.

use iced::Element;
use iced::advanced::widget;
use iced::widget::{button, center, container, row};

use crate::icons::{Icon, Picture};
use crate::look;
use crate::paint::Paint;
use crate::title_bar::WindowButton;

/// The id of a button, which the window's survey finds its place by.
pub fn id(button: WindowButton) -> widget::Id {
    widget::Id::new(match button {
        WindowButton::Minimise => "window-minimise",
        WindowButton::Maximise => "window-maximise",
        WindowButton::Close => "window-close",
    })
}

/// How the buttons stand now.
pub struct Buttons {
    pub maximised: bool,
    /// The one that Windows says the pointer is on.
    pub hover: Option<WindowButton>,
    /// The one that has the keyboard.
    pub keyboard: Option<WindowButton>,
    pub scale: f32,
}

pub fn buttons<'a, M: Clone + 'a>(
    paint: Paint,
    state: &Buttons,
    press: fn(WindowButton) -> M,
) -> Element<'a, M> {
    row(WindowButton::ALL.map(|which| {
        let (icon, side) = match which {
            WindowButton::Minimise => (Icon::Minimise, look::ICON_MINIMISE),
            WindowButton::Maximise => (Icon::Maximise, look::ICON_MAXIMISE),
            WindowButton::Close => (Icon::CloseTab, look::ICON_CLOSE_WINDOW),
        };
        container(
            crate::animate::button_pointed(
                paint,
                button(center(Picture::new(icon, side, state.scale)))
                    .width(look::WINDOW_BUTTON)
                    .height(look::WINDOW_BUTTON)
                    .padding(0)
                    .on_press(press(which)),
                paint.window_button(false, state.keyboard == Some(which)),
                state.hover == Some(which),
            ),
        )
        .id(id(which))
        .into()
    }))
    .spacing(look::WINDOW_BUTTON_GAP)
    .into()
}
