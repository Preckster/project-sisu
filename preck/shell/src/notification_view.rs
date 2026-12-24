// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the card that shows a notification that a page was allowed to show (issue #333,
//! section 15.1 of `docs/design/ux/permission-prompts.md`).
//!
//! What is drawn is made from the same [`Shown`] that the accessibility tree is made from, so that
//! the two cannot say different things. The first line is the window's own and names the host;
//! the title and the text under it are the page's, cut short (`notification.rs`). The card has no
//! picture, no colour that carries meaning and no animation. Iced's buttons cannot hold the
//! keyboard, so a ring is drawn round "Close" when the keyboard is put there, as for every other
//! control of the window.

use iced::advanced::widget::Id;
use iced::widget::{button, column, container, mouse_area, row, text};
use iced::{Element, Fill, Length, alignment};

use crate::access::{Part, State};
use crate::notification::Shown;
use crate::paint::Paint;
use crate::strings::permission as words;
use crate::{fonts, look};

/// The ids that the survey finds the places of the card and of its button by.
pub const CARD_ID: &str = "notification";
pub const CLOSE_ID: &str = "notification-close";

/// How wide the card is, in logical pixels.
const WIDTH: f32 = look::PANEL_WIDTH;

/// The parts whose place is asked for, each with the id it has in Iced.
pub fn wanted(state: &State) -> Vec<(Id, Part)> {
    if state.notification.is_some() {
        vec![
            (Id::new(CARD_ID), Part::Notification),
            (Id::new(CLOSE_ID), Part::NotificationClose),
        ]
    } else {
        Vec::new()
    }
}

/// The card: the host that made the notification, its title, its text, how many wait, and the
/// button that closes it. `focused` is whether the keyboard is on the button.
pub fn card<'a, M: Clone + 'a>(
    paint: Paint,
    shown: &Shown,
    focused: bool,
    close: M,
) -> Element<'a, M> {
    let mut lines = column![
        text(shown.from_line()).size(look::SMALL_TEXT).width(Fill),
        text(shown.title.clone())
            .size(look::TEXT)
            .font(fonts::BOLD)
            .width(Fill),
    ]
    .spacing(look::GAP)
    .width(Fill);
    if !shown.body.is_empty() {
        lines = lines.push(text(shown.body.clone()).size(look::TEXT).width(Fill));
    }
    if let Some(waiting) = shown.waiting_line() {
        lines = lines.push(text(waiting).size(look::SMALL_TEXT).width(Fill));
    }
    let close = container(
        container(crate::animate::button(
            paint,
            button(text(words::N_CLOSE).size(look::TEXT))
                .height(look::TARGET)
                .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                .on_press(close),
            paint.button(),
            true,
        ))
        .id(Id::new(CLOSE_ID)),
    )
    .padding(look::RING_WIDTH + look::RING_GAP)
    .style(paint.ring(focused));
    let body = column![
        lines,
        row![close].width(Fill).align_y(alignment::Vertical::Center)
    ]
    .spacing(look::GAP * 2.0)
    .width(Fill);
    // A click inside the card is the card's: it reaches nothing under it.
    mouse_area(
        container(body)
            .id(Id::new(CARD_ID))
            .padding(look::PANEL_PADDING)
            .width(Length::Fixed(WIDTH))
            .style(paint.panel()),
    )
    .into()
}
