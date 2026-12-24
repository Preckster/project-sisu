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

use iced::advanced::widget::Id;
use iced::widget::{button, column, container, mouse_area, row, text, tooltip};
use iced::{Element, Fill, Length, alignment};

use crate::access::{Part, State};
use crate::focus::{Focus, QuestionStop};
use crate::look;
use crate::paint::Paint;
use crate::permission::{Answer, Question};

/// The ids that the survey finds the places of the question and of the label by.
pub const QUESTION_ID: &str = "question";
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

/// The label that stands beside the site button: the question in three or four words while it is
/// open (rule PQ5), and after a blocked request that followed a click, "Location blocked" (rule
/// PA6). A press on either goes to what it is about: into the question, or into the panel.
pub fn label<'a, M: Clone + 'a>(
    paint: Paint,
    words: &str,
    focused: bool,
    id: &'static str,
    press: M,
) -> Element<'a, M> {
    ring(
        paint,
        container(crate::animate::button(
            paint,
            button(
                text(words.to_owned())
                    .size(look::SMALL_TEXT)
                    .height(Fill)
                    .align_y(iced::Center),
            )
            .height(look::FIELD_BUTTON)
            .padding([0.0, look::ZOOM_PADDING])
            .on_press(press),
            paint.button(),
            true,
        ))
        .id(Id::new(id)),
        focused,
    )
    .into()
}

/// The question: its sentence, the lines that follow, the three answers and the last line.
pub fn card<'a, M: Clone + 'a>(
    paint: Paint,
    question: &Question,
    focus: Focus,
    press: fn(Answer) -> M,
    stacked: bool,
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
        ring(
            paint,
            container(tooltip(
                crate::animate::button(
                    paint,
                    button(face)
                        .width(Fill)
                        .height(look::TARGET)
                        .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                        .on_press(press(answer)),
                    paint.button(),
                    true,
                ),
                container(text(question.tip(answer)).size(look::SMALL_TEXT))
                    .padding(look::GAP)
                    .max_width(WIDTH)
                    .style(paint.panel()),
                tooltip::Position::Bottom,
            ))
            .id(answer_id(answer)),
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
    // A click inside the question is the question's: it reaches nothing under it.
    mouse_area(
        container(body)
            .id(Id::new(QUESTION_ID))
            .padding(look::PANEL_PADDING)
            // Narrower than usual in a window that has no room for it.
            .width(Fill)
            .max_width(WIDTH)
            .style(paint.panel()),
    )
    .into()
}
