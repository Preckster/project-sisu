// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the page of ours for a load that failed, the two warnings, and the line under the toolbar
//! are drawn, in Iced (sections 4 to 7 of `docs/design/ux/broken-site.md`). What is on them, and
//! what each button does, is in `notice.rs`; the words are in `strings/broken.rs`.
//!
//! Nothing here fetches anything: a page of ours has text and buttons, no picture and no font but
//! the one the window has. Iced's buttons cannot take the keyboard (`docs/shell.md`), so the
//! window keeps it itself (`app.rs`), and these functions only draw a ring round the button that
//! has it, as `start_view.rs` does. The line begins with an information mark, which carries no
//! meaning; it has no colour that carries meaning and no animation: it appears and goes in one
//! step (NM3).

use iced::advanced::widget;
use iced::widget::{Space, button, column, container, row, text};
use iced::{Element, Fill, Padding};

use crate::access::{Part, State};
use crate::icons::{Icon, Picture};
use crate::notice::{Row, Screen};
use crate::paint::Paint;
use crate::{fonts, loading, look};

const LINE_ID: &str = "line";
const OURS_ID: &str = "ours";

fn line_button_id(index: usize) -> widget::Id {
    widget::Id::from(format!("line-button-{index}"))
}

fn ours_button_id(index: usize) -> widget::Id {
    widget::Id::from(format!("ours-button-{index}"))
}

/// The parts of the line and of the page of ours whose place the accessibility tree reports,
/// each with the id it has in Iced.
pub fn wanted(state: &State) -> Vec<(widget::Id, Part)> {
    let mut parts = Vec::new();
    if let Some(row) = &state.line {
        parts.push((widget::Id::new(LINE_ID), Part::Line));
        for index in 0..row.buttons.len() {
            parts.push((line_button_id(index), Part::LineButton(index)));
        }
    }
    if let Some(screen) = &state.ours {
        parts.push((widget::Id::new(OURS_ID), Part::Ours));
        for index in 0..screen.buttons.len() {
            parts.push((ours_button_id(index), Part::OursButton(index)));
        }
    }
    parts
}

/// A control that can have the keyboard: the ring is always there, transparent when the control
/// does not have the keyboard, so that nothing moves when it does (as `app.rs` and `start_view.rs`
/// draw it).
fn ringed<'a, M: 'a>(
    paint: Paint,
    body: impl Into<Element<'a, M>>,
    focused: bool,
) -> Element<'a, M> {
    container(body)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
        .into()
}

/// The page of ours: the heading, the sentences, the buttons, and what stands under them while
/// "Details" or "More" is open (NP2, NP5, NC3). `focus` is the button that has the keyboard, if
/// one does; `press` makes the message of a press of the button with that number.
pub fn page<M: Clone + 'static>(
    paint: Paint,
    screen: &Screen,
    focus: Option<usize>,
    press: fn(usize) -> M,
) -> Element<'static, M> {
    let mut body = column![
        text(screen.heading.clone())
            .size(look::HEADING)
            .font(fonts::BOLD)
    ]
    .spacing(look::GAP * 2.0);
    let mut sentences = column![].spacing(look::GAP);
    for sentence in &screen.sentences {
        sentences = sentences.push(text(sentence.clone()).size(look::TEXT));
    }
    body = body.push(sentences);
    if !screen.buttons.is_empty() {
        let buttons = row(screen.buttons.iter().enumerate().map(|(index, action)| {
            ringed(
                paint,
                container(
                    button(text(action.words()).size(look::TEXT))
                        .height(look::TARGET)
                        .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                        .style(paint.button())
                        .on_press(press(index)),
                )
                .id(ours_button_id(index)),
                focus == Some(index),
            )
        }))
        .spacing(look::GAP)
        .wrap();
        body = body.push(buttons);
    }
    if !screen.under.is_empty() {
        // What stands under the buttons is indented, and is plain text.
        let mut under = column![].spacing(look::GAP);
        for words in &screen.under {
            under = under.push(text(words.clone()).size(look::TEXT));
        }
        body = body.push(container(under).padding([0.0, look::GAP * 2.0]));
    }
    container(
        container(body)
            .max_width(look::PAGE_COLUMN)
            .id(widget::Id::new(OURS_ID)),
    )
    .padding(look::PAGE_PADDING)
    .width(Fill)
    .height(Fill)
    .into()
}

/// The line that moves along the lower edge of the toolbar while a page loads (section 8.1, NG1
/// and NG2): a thin bar of one colour, as long as `loading::BAR` of the toolbar's width, that
/// shows that something is happening and not how much is left. With less motion it stands still.
/// It is drawn over the toolbar's lower edge and takes no room, so nothing moves when it comes
/// and goes.
pub fn loading_bar<'a, M: 'a>(paint: Paint, phase: f32, less_motion: bool) -> Element<'a, M> {
    let [before, line, after] = loading::portions(phase, less_motion);
    let share = |part: u16| iced::Length::FillPortion(part);
    let bar = row![
        Space::new().width(share(before)).height(look::RING_WIDTH),
        container(Space::new())
            .width(share(line))
            .height(look::RING_WIDTH)
            .style(paint.loading()),
        Space::new().width(share(after)).height(look::RING_WIDTH),
    ];
    container(bar)
        .width(Fill)
        .height(Fill)
        .align_y(iced::alignment::Vertical::Bottom)
        .into()
}

/// The line under the toolbar: its sentence, and its buttons at the right, in a row of their
/// own (NM3). The sentence wraps rather than being cut. After "Copy the address" the line also
/// says "Copied." (NM9). With `stacked`, for a narrow window, the buttons stand under the
/// sentence, so that the sentence is not squeezed to nothing.
pub fn line<M: Clone + 'static>(
    paint: Paint,
    shown: &Row,
    focus: Option<usize>,
    press: fn(usize) -> M,
    stacked: bool,
    scale: f32,
) -> Element<'static, M> {
    // The information mark stands where the controls' faces begin, and says nothing of its own.
    let mark = container(Picture::new(Icon::About, look::ICON_LINE, scale))
        .padding(Padding::ZERO.left(look::RING_WIDTH + look::RING_GAP))
        .style(paint.quiet(true));
    let sentence = row![
        mark,
        text(shown.sentence.clone()).size(look::TEXT).width(Fill)
    ]
    .spacing(look::GAP + look::RING_WIDTH + look::RING_GAP)
    .align_y(iced::Center)
    .width(Fill);
    let mut items = row![].spacing(look::BAR_GAP).align_y(iced::Center);
    if let Some(copied) = shown.status() {
        items = items.push(text(copied).size(look::TEXT));
    }
    for (index, shown_button) in shown.buttons.iter().enumerate() {
        items = items.push(ringed(
            paint,
            container(
                button(text(shown_button.words()).size(look::TEXT))
                    .height(look::TARGET)
                    .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                    .style(paint.button())
                    .on_press(press(index)),
            )
            .id(line_button_id(index)),
            focus == Some(index),
        ));
    }
    let items: Element<'static, M> = if stacked {
        // The buttons go on to another line where they do not fit beside each other.
        column![sentence, items.wrap()].spacing(look::GAP).into()
    } else {
        row![sentence, items]
            .spacing(look::BAR_GAP)
            .align_y(iced::Center)
            .into()
    };
    container(items)
        .padding(Padding {
            top: look::BAR_BLOCK,
            right: look::BAR_RIGHT,
            bottom: look::BAR_BLOCK,
            left: look::BAR_LEFT,
        })
        .width(Fill)
        .style(paint.line_band())
        .id(widget::Id::new(LINE_ID))
        .into()
}
