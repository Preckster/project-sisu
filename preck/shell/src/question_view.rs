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
use iced::widget::text::Span;
use iced::widget::{button, column, container, mouse_area, rich_text, row, span, text, tooltip};
use iced::{Element, Fill, Length, alignment};

use crate::access::{Part, State};
use crate::focus::{Focus, QuestionStop};
use crate::icons::{Icon, Picture};
use crate::paint::Paint;
use crate::permission::{Answer, Form, Kind, Question};
use crate::site::Site;
use crate::{fonts, look};

/// The ids that the survey finds the places of the question and of the label by.
pub const QUESTION_ID: &str = "question";
pub const SENTENCE_ID: &str = "question-sentence";
pub const BLOCKED_ID: &str = "blocked-label";
pub const QUESTION_LABEL_ID: &str = "question-label";

/// How wide the question is, in logical pixels.
const WIDTH: f32 = look::QUESTION_WIDTH;

/// The room that the ring takes round a control; words are set in by it, to stand in line.
const RING: f32 = look::RING_WIDTH + look::RING_GAP;

/// The icon of what is asked for.
fn icon(form: Form) -> Icon {
    match form {
        Form::One(Kind::Location) => Icon::Location,
        Form::One(Kind::Camera) | Form::CameraMicrophone => Icon::Camera,
        Form::One(Kind::Microphone) => Icon::Microphone,
        Form::One(Kind::Notifications) => Icon::Notifications,
        Form::One(Kind::Clipboard) => Icon::Clipboard,
    }
}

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
        container(
            button(
                text(words.to_owned())
                    .size(look::SMALL_TEXT)
                    .font(fonts::BOLD)
                    .height(Fill)
                    .align_y(iced::Center),
            )
            .height(look::FIELD_BUTTON)
            .padding([0.0, look::ZOOM_PADDING])
            .style(paint.button())
            .on_press(press),
        )
        .id(Id::new(id)),
        focused,
    )
    .into()
}

/// The sentence in parts, and whether each stands out: the site's name within the host is the
/// part that does. A sentence without the host in it, or a host without a name, is one plain part.
fn emphasis<'a>(sentence: &'a str, host: &str, name: Option<&str>) -> Vec<(&'a str, bool)> {
    let found = name.and_then(|name| {
        let at = sentence.find(host)? + host.rfind(name)?;
        Some((at, at + name.len()))
    });
    match found {
        Some((from, to)) => vec![
            (&sentence[..from], false),
            (&sentence[from..to], true),
            (&sentence[to..], false),
        ],
        None => vec![(sentence, false)],
    }
}

/// The question: its sentence, the lines that follow, the three answers and the last line.
pub fn card<'a, M: Clone + 'a>(
    paint: Paint,
    question: &Question,
    scale: f32,
    focus: Focus,
    press: fn(Answer) -> M,
) -> Element<'a, M> {
    // The site's name stands out in the sentence, as in the address field (rule PQ7).
    let name = Site::of(&format!("https://{}/", question.host)).map(|site| site.name);
    let mut lines = column![].spacing(look::GAP).width(Fill);
    for (index, words) in question.lines.iter().enumerate() {
        lines = lines.push(if index == 0 {
            let spans: Vec<Span<'a, ()>> = emphasis(words, &question.host, name.as_deref())
                .into_iter()
                .map(|(part, strong)| {
                    let part = span(part.to_owned());
                    if strong { part.font(fonts::BOLD) } else { part }
                })
                .collect();
            let sentence = row![
                Picture::new(icon(question.form), look::ICON_QUESTION, scale),
                rich_text(spans).size(look::TEXT).width(Fill),
            ]
            .spacing(look::GAP)
            .align_y(iced::Center);
            // The sentence is not a control, but it can hold the keyboard (rule PK3).
            Element::from(ring(
                paint,
                container(sentence).id(Id::new(SENTENCE_ID)),
                focus == Focus::Question(QuestionStop::Sentence),
            ))
        } else {
            container(text(words.clone()).size(look::TEXT).width(Fill))
                .padding([0.0, RING])
                .into()
        });
    }
    // The rings' room is the space between two answers.
    let mut answers = row![].width(Fill);
    for answer in Answer::ALL {
        let face = text(answer.words())
            .size(look::TEXT)
            .width(Fill)
            .height(Fill)
            .align_x(alignment::Horizontal::Center)
            .align_y(iced::Center);
        answers = answers.push(
            ring(
                paint,
                container(tooltip(
                    button(face)
                        .width(Fill)
                        .height(look::ANSWER_HEIGHT)
                        .padding(0.0)
                        .style(paint.button())
                        .on_press(press(answer)),
                    container(text(question.tip(answer)).size(look::SMALL_TEXT))
                        .padding(look::GAP)
                        .max_width(WIDTH)
                        .style(paint.panel()),
                    tooltip::Position::Bottom,
                ))
                .id(answer_id(answer)),
                focus == Focus::Question(QuestionStop::Answer(answer)),
            )
            .width(Length::FillPortion(1)),
        );
    }
    let body = column![
        lines,
        answers,
        container(
            text(question.change)
                .size(look::SMALL_TEXT)
                .color_maybe(paint.muted())
                .width(Fill)
        )
        .padding([0.0, RING])
    ]
    .spacing(look::LINE_GAP * 2.0)
    .width(Fill);
    // A click inside the question is the question's: it reaches nothing under it.
    mouse_area(
        container(body)
            .id(Id::new(QUESTION_ID))
            .padding([
                look::PANEL_BLOCK_PADDING - RING,
                look::PANEL_BLOCK_SIDE - RING,
            ])
            .width(Length::Fixed(WIDTH))
            .style(paint.panel()),
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sites_name_within_the_host_stands_out() {
        assert_eq!(
            emphasis(
                "www.example.org wants to know your location.",
                "www.example.org",
                Some("example.org")
            ),
            [
                ("www.", false),
                ("example.org", true),
                (" wants to know your location.", false)
            ]
        );
        for name in [None, Some("other.net")] {
            assert_eq!(
                emphasis("a.test wants it.", "a.test", name),
                [("a.test wants it.", false)]
            );
        }
    }

    #[test]
    fn each_kind_has_its_own_icon() {
        let mut names: Vec<&str> = Kind::ALL
            .iter()
            .map(|kind| icon(Form::One(*kind)).name())
            .collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Kind::ALL.len());
    }
}
