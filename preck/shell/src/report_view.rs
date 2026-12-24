// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the report page is drawn, in Iced, in the place of the engine's picture (section 9.3 of
//! `docs/design/ux/broken-site.md`). What is on it, and what each press does, is in
//! `report_page.rs`; the words are in `strings/broken.rs`.
//!
//! Nothing here fetches anything: the page has text, boxes, one field to write in, one field to
//! read, and buttons, no picture and no font but the one the window has. Iced's buttons, boxes
//! and choices cannot take the keyboard (`docs/shell.md`), so the window keeps it itself
//! (`app.rs`), and these functions only draw a ring round the stop that has it, as
//! `start_view.rs` does. The page is longer than a window, so it scrolls.

use iced::advanced::widget;
use iced::widget::{
    button, column, container, radio, row, scrollable, text, text_editor, text_input,
};
use iced::{Element, Fill};

use crate::access::{Part, State};
use crate::check_box::check_box;
use crate::paint::Paint;
use crate::repaint::repainted;
use crate::report_page::{Screen, Stop};
use crate::strings::broken as words;
use crate::{fonts, look};

const REPORT_ID: &str = "report";
/// The field that the person writes in. It is Iced's own: the keyboard is given to it with
/// [`describe_id`] when the stop of the description has it.
const DESCRIBE_ID: &str = "report-describe";
/// The scrolling part of the page, which is moved to the stop that has the keyboard.
const SCROLL_ID: &str = "report-scroll";
const TEXT_ID: &str = "report-text";

fn stop_id(index: usize) -> widget::Id {
    widget::Id::from(format!("report-stop-{index}"))
}

/// The id of the field that the person writes the description in.
pub fn describe_id() -> widget::Id {
    widget::Id::new(DESCRIBE_ID)
}

/// The id of the report's text, which has the keyboard when the stop of the text has it, so that
/// it can be selected and copied from the keyboard.
pub fn text_id() -> widget::Id {
    widget::Id::new(TEXT_ID)
}

/// The id of the part of the page that scrolls.
pub fn scroll_id() -> widget::Id {
    widget::Id::new(SCROLL_ID)
}

/// The parts of the report page whose place the accessibility tree reports, each with the id it
/// has in Iced. A stop is an `OursButton`, as the stops of the page for a failed load are.
pub fn wanted(state: &State) -> Vec<(widget::Id, Part)> {
    let mut parts = Vec::new();
    if let Some(screen) = &state.report {
        parts.push((widget::Id::new(REPORT_ID), Part::Ours));
        for index in 0..screen.stops.len() {
            parts.push((stop_id(index), Part::OursButton(index)));
        }
    }
    parts
}

/// What a press, a choice or a keystroke on the page sends.
pub struct Handlers<M> {
    pub choose: fn(crate::broken::report::Problem) -> M,
    pub tick: fn(crate::broken::report::Tick) -> M,
    pub describe: fn(String) -> M,
    pub edit: fn(text_editor::Action) -> M,
    pub press: fn(usize) -> M,
}

/// A stop of the keyboard: the ring is always there, transparent when the stop has no keyboard,
/// so that nothing moves when it does (as `start_view.rs` and `notice_view.rs` draw it).
fn stop<'a, M: 'a>(
    paint: Paint,
    index: usize,
    body: impl Into<Element<'a, M>>,
    focus: Option<usize>,
) -> Element<'a, M> {
    stop_box(index, body)
        .style(paint.ring(focus == Some(index)))
        .into()
}

/// A stop that is a text field: its ring is there after a click too.
fn field_stop<'a, M: 'a>(
    paint: Paint,
    index: usize,
    body: impl Into<Element<'a, M>>,
    focus: Option<usize>,
) -> Element<'a, M> {
    stop_box(index, body)
        .style(paint.field_ring(focus == Some(index)))
        .into()
}

fn stop_box<'a, M: 'a>(
    index: usize,
    body: impl Into<Element<'a, M>>,
) -> iced::widget::Container<'a, M> {
    container(container(body).id(stop_id(index))).padding(look::RING_WIDTH + look::RING_GAP)
}

/// The page: the heading, the sentences, then the parts in the order of doing (NK4): what goes
/// wrong, the description, the ticks, the report's text and the buttons. `focus` is the stop that
/// has the keyboard, if one does. `report` is the report's text as a field that can be read and
/// selected and not written in.
pub fn page<'a, M: Clone + 'a>(
    paint: Paint,
    screen: &Screen,
    focus: Option<usize>,
    report: &'a text_editor::Content,
    handlers: Handlers<M>,
    scale: f32,
) -> Element<'a, M> {
    let Handlers {
        choose,
        tick,
        describe,
        edit,
        press,
    } = handlers;
    let small = |line: &'static str| text(line).size(look::SMALL_TEXT);
    let mut body = column![text(screen.heading).size(look::HEADING).font(fonts::BOLD)]
        .spacing(look::GAP * 2.0);
    let mut sentences = column![].spacing(look::GAP);
    for sentence in &screen.sentences {
        sentences = sentences.push(text(sentence.clone()).size(look::TEXT));
    }
    body = body.push(sentences);

    for (index, stop_kind) in screen.stops.iter().enumerate() {
        match *stop_kind {
            Stop::Problems => {
                let chosen = screen
                    .problems
                    .iter()
                    .find(|(_, chosen)| *chosen)
                    .map(|(problem, _)| *problem);
                let mut choices = column![].spacing(look::GAP);
                for (problem, _) in &screen.problems {
                    choices = choices.push(
                        radio(problem.words(), *problem, chosen, choose)
                            .size(look::SMALL_TARGET)
                            .text_size(look::TEXT)
                            .style(paint.radio()),
                    );
                }
                body = body.push(
                    column![
                        text(words::REP_PROBLEM).size(look::TEXT).font(fonts::BOLD),
                        stop(paint, index, choices, focus),
                    ]
                    .spacing(look::GAP),
                );
            },
            Stop::Describe => {
                body = body.push(
                    column![
                        text(words::REP_DESCRIBE).size(look::TEXT).font(fonts::BOLD),
                        field_stop(
                            paint,
                            index,
                            text_input("", &screen.description)
                                .id(describe_id())
                                .on_input(describe)
                                .size(look::TEXT)
                                .padding(look::GAP)
                                .style(paint.field()),
                            focus,
                        ),
                        small(words::REP_DESCRIBE_NOTE),
                    ]
                    .spacing(look::GAP),
                );
            },
            Stop::Tick(which) => {
                let ticked = screen
                    .ticks
                    .iter()
                    .any(|(set, ticked)| *set == which && *ticked);
                let first = screen
                    .stops
                    .iter()
                    .position(|other| matches!(other, Stop::Tick(_))) ==
                    Some(index);
                let mut part = column![].spacing(look::GAP);
                if first {
                    part = part.push(text(words::REP_ADD).size(look::TEXT).font(fonts::BOLD));
                }
                part = part.push(stop(
                    paint,
                    index,
                    check_box(paint, scale, ticked, which.words(), move |_| tick(which)),
                    focus,
                ));
                body = body.push(part);
            },
            Stop::Text => {
                body = body.push(
                    column![
                        text(words::REP_TEXT).size(look::TEXT).font(fonts::BOLD),
                        field_stop(
                            paint,
                            index,
                            text_editor(report)
                                .id(text_id())
                                .on_action(edit)
                                .size(look::TEXT)
                                .padding(look::GAP)
                                .height(look::TARGET * 7.0)
                                .style(paint.editor()),
                            focus,
                        ),
                        small(words::REP_TEXT_NOTE),
                    ]
                    .spacing(look::GAP),
                );
            },
            Stop::Copy | Stop::Form | Stop::List | Stop::Private => {
                let label = Screen::button_words(*stop_kind).unwrap_or_default();
                let mut line = row![stop(
                    paint,
                    index,
                    crate::animate::button(
                        paint,
                        button(text(label).size(look::TEXT))
                            .height(look::TARGET)
                            .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                            .on_press(press(index)),
                        paint.button(),
                        true
                    ),
                    focus,
                )]
                .spacing(look::GAP)
                .align_y(iced::Center);
                if *stop_kind == Stop::Copy && screen.copied {
                    line = line.push(text(words::REP_COPIED).size(look::TEXT));
                }
                let mut part = column![].spacing(look::GAP);
                // The sentence stands above its button (section 9.3); the copy button has none.
                if let Some(note) = screen.note_of(*stop_kind) {
                    part = part.push(text(note.to_owned()).size(look::TEXT));
                }
                body = body.push(part.push(line));
            },
        }
    }

    repainted(
        scrollable(
            container(
                container(body)
                    .max_width(look::PAGE_COLUMN)
                    .id(widget::Id::new(REPORT_ID)),
            )
            .padding(look::PAGE_PADDING)
            .width(Fill),
        )
        .id(scroll_id())
        .width(Fill)
        .height(Fill),
    )
}
