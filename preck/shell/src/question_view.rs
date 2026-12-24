// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the question that a site's request brings up, and the label beside the site button
//! (sections 3.1 and 11 of `docs/design/ux/permission-prompts.md`).
//!
//! What is drawn is made from the same [`Question`] that the accessibility tree is made from, so
//! that the two cannot say different things. Iced's buttons cannot hold the keyboard, so a ring is
//! drawn round the place that has it, as for every other control of the window. The three answers
//! have the same height, shape, colours and weight of text (rule PQ11), and none has the ring
//! until the keyboard is put there (rule PK5).

use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, scroll_by, scroll_to};
use iced::advanced::widget::{Id, Operation};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, center, column, container, opaque, row, scrollable, text, tooltip};
use iced::{Element, Fill, Length, alignment};

use crate::access::{Part, State};
use crate::focus::{Focus, QuestionStop};
use crate::icons::{Icon, Picture};
use crate::look;
use crate::paint::Paint;
use crate::permission::{Answer, Question};

/// The ids that the survey finds the places of the question and of the label by.
pub const QUESTION_ID: &str = "question";
/// The part of the question that scrolls in a window that is too low for all of it.
pub const SCROLL_ID: &str = "question-scroll";
pub const SENTENCE_ID: &str = "question-sentence";
pub const BLOCKED_ID: &str = "blocked-label";
pub const QUESTION_LABEL_ID: &str = "question-label";

/// How wide the question is, in logical pixels.
const WIDTH: f32 = look::QUESTION_WIDTH;

/// The id of an answer.
pub fn answer_id(answer: Answer) -> Id {
    Id::from(format!("question-answer-{answer:?}").to_ascii_lowercase())
}

/// The parts whose place is asked for, each with the id it has in Iced.
pub fn wanted(state: &State) -> Vec<(Id, Part)> {
    let mut parts = Vec::new();
    if state.question.is_some() {
        parts.push((Id::new(QUESTION_ID), Part::Question));
        parts.push((Id::new(SENTENCE_ID), Part::QuestionSentence));
        for answer in Answer::ALL {
            parts.push((answer_id(answer), Part::QuestionAnswer(answer)));
        }
    }
    if state.blocked.is_some() {
        parts.push((Id::new(BLOCKED_ID), Part::Blocked));
    }
    parts
}

fn ring<'a, M: 'a>(
    paint: Paint,
    control: impl Into<Element<'a, M>>,
    focused: bool,
) -> container::Container<'a, M> {
    container(control)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
}

/// The picture that stands for the words of a label where there is no room for them, chosen by
/// what the words are about: "Use your location?", "Location blocked", "No place chosen",
/// "Show notifications?", "Read your clipboard?". The camera's picture is for what is left.
pub fn sign(words: &str) -> Icon {
    let words = words.to_lowercase();
    if words.contains("location") || words.contains("place") {
        Icon::Place
    } else if words.contains("notification") {
        Icon::Notifications
    } else if words.contains("clipboard") {
        Icon::Clipboard
    } else {
        Icon::Camera
    }
}

/// The picture of a label in a window of this width (in logical pixels): none where there is room
/// for the words.
pub fn picture(words: &str, window_width: f32, scale: f32) -> Option<Picture> {
    (!crate::toolbar::has_label_words(window_width))
        .then(|| Picture::new(sign(words), look::ICON_SITE, scale))
}

/// The label that stands beside the site button: the question in three or four words while it is
/// open (rule PQ5), and after a blocked request that followed a click, "Location blocked" (rule
/// PA6). A press on either goes to what it is about: into the question, or into the panel.
///
/// Where the window has no room for the words, the whole of them gives way to `picture`, and the
/// words are its tooltip (issue #1188). The accessibility tree has the words in either case.
pub fn label<'a, M: Clone + 'a>(
    paint: Paint,
    words: &str,
    focused: bool,
    id: &'static str,
    press: M,
    picture: Option<Picture>,
) -> Element<'a, M> {
    let face: Element<'a, M> = match picture {
        Some(picture) => tooltip(
            button(center(picture))
                .width(look::FIELD_BUTTON)
                .height(look::FIELD_BUTTON)
                .padding(0)
                .style(paint.button())
                .on_press(press),
            container(text(words.to_owned()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            tooltip::Position::Bottom,
        )
        .into(),
        None => button(
            text(words.to_owned())
                .size(look::SMALL_TEXT)
                .height(Fill)
                .align_y(iced::Center),
        )
        .height(look::FIELD_BUTTON)
        .padding([0.0, look::ZOOM_PADDING])
        .style(paint.button())
        .on_press(press)
        .into(),
    };
    ring(paint, container(face).id(Id::new(id)), focused).into()
}

/// Puts a question that is shown anew at its beginning: the one before it may have been scrolled,
/// and Iced keeps that for whatever stands in the same place.
pub fn to_the_top<T>() -> impl Operation<T> {
    scroll_to(
        Id::new(SCROLL_ID),
        AbsoluteOffset {
            x: None,
            y: Some(0.0),
        },
    )
}

/// Scrolls the question down by this much, or up when it is negative.
pub fn scrolling<T>(by: f32) -> impl Operation<T> {
    scroll_by(Id::new(SCROLL_ID), AbsoluteOffset { x: 0.0, y: by })
}

/// The question: its sentence, the lines that follow, the three answers and the last line.
pub fn card<'a, M: Clone + 'a>(
    paint: Paint,
    question: &Question,
    focus: Focus,
    press: fn(Answer) -> M,
    stacked: bool,
    low: bool,
    scrolled: M,
) -> Element<'a, M> {
    let mut lines = column![].spacing(look::GAP).width(Fill);
    for (index, words) in question.lines.iter().enumerate() {
        let line = text(words.clone()).size(look::TEXT).width(Fill);
        lines = lines.push(if index == 0 {
            // The sentence is not a control, but it can hold the keyboard (rule PK3).
            ring(
                paint,
                container(line).id(Id::new(SENTENCE_ID)),
                focus == Focus::Question(QuestionStop::Sentence),
            )
            .into()
        } else {
            Element::from(line)
        });
    }
    // Side by side, or one under the other in a narrow window, so that no words are cut.
    let answers = Answer::ALL.map(|answer| {
        let face = text(answer.words())
            .size(look::TEXT)
            .width(Fill)
            .align_x(alignment::Horizontal::Center);
        let button = button(face)
            .width(Fill)
            .height(look::TARGET)
            .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
            .style(paint.button())
            .on_press(press(answer));
        // In a low window there is no room below an answer, and Iced would put its tooltip over
        // the answers: none is shown there.
        let face: Element<'a, M> = if low {
            button.into()
        } else {
            tooltip(
                button,
                container(text(question.tip(answer)).size(look::SMALL_TEXT))
                    .padding(look::GAP)
                    .max_width(WIDTH)
                    .style(paint.panel()),
                tooltip::Position::Bottom,
            )
            .into()
        };
        ring(
            paint,
            container(face).id(answer_id(answer)),
            focus == Focus::Question(QuestionStop::Answer(answer)),
        )
        .width(Length::FillPortion(1))
        .into()
    });
    let answers: Element<'a, M> = if stacked {
        column(answers).spacing(look::GAP).width(Fill).into()
    } else {
        row(answers).spacing(look::GAP).width(Fill).into()
    };
    let body = column![
        lines,
        answers,
        text(question.change).size(look::SMALL_TEXT).width(Fill)
    ]
    .spacing(look::GAP * 2.0)
    .width(Fill);
    // In a window that is too low for all of it, the question scrolls inside its frame. The
    // scrollbar is beside the answers, and takes room only while there is something to scroll.
    let body = scrollable(container(body).padding(look::PANEL_PADDING).width(Fill))
        .id(Id::new(SCROLL_ID))
        .direction(Direction::Vertical(Scrollbar::new().spacing(0.0)))
        // The accessibility tree is told where the answers are now.
        .on_scroll(move |_| scrolled.clone());
    // A click or the wheel inside the question is the question's: it reaches nothing under it.
    opaque(
        container(body)
            .id(Id::new(QUESTION_ID))
            .padding(look::EDGE_WIDTH)
            // Narrower than usual in a window that has no room for it.
            .width(Fill)
            .max_width(WIDTH)
            .style(paint.panel()),
    )
    .into()
}
