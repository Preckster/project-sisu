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

use std::cell::Cell;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, scroll_by, scroll_to};
use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, overlay, renderer};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::{LineHeight, Span};
use iced::widget::{
    button, center, column, container, opaque, rich_text, row, scrollable, span, text, tooltip,
};
use iced::{
    Element, Event, Fill, Length, Rectangle, Renderer, Size, Theme, Vector, alignment, mouse,
    window,
};

use crate::access::{Part, State};
use crate::focus::{Focus, QuestionStop};
use crate::icons::{Icon, Picture};
use crate::paint::Paint;
use crate::permission::{Answer, Form, Kind, Question};
use crate::site::Site;
use crate::{fonts, look, motion};

/// The ids that the survey finds the places of the question and of the label by.
pub const QUESTION_ID: &str = "question";
/// The part of the question that scrolls in a window that is too low for all of it.
pub const SCROLL_ID: &str = "question-scroll";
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

/// The height of a line of the label: two lines fit its button. In a narrow window the label
/// wraps, and with the text's usual line height the first line was cut off.
fn label_line() -> LineHeight {
    LineHeight::Absolute((look::FIELD_BUTTON / 2.0).into())
}

/// The picture that stands for the words of a label where there is no room for them, chosen by
/// what the words are about: "Use your location?", "Location blocked", "No place chosen",
/// "Show notifications?", "Read your clipboard?". The camera's picture is for what is left.
pub fn sign(words: &str) -> Icon {
    let words = words.to_lowercase();
    if words.contains("location") || words.contains("place") {
        Icon::Location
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
            crate::animate::button(
                paint,
                button(center(picture))
                    .width(look::FIELD_BUTTON)
                    .height(look::FIELD_BUTTON)
                    .padding(0)
                    .on_press(press),
                paint.button(),
                true,
            ),
            container(text(words.to_owned()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            tooltip::Position::Bottom,
        )
        .into(),
        // The words stand in the middle. Where they are higher than the button, they start at
        // its top and lose their end, never their first line.
        None => crate::animate::button(
            paint,
            button(
                container(
                    text(words.to_owned())
                        .size(look::SMALL_TEXT)
                        .font(fonts::BOLD)
                        .line_height(label_line()),
                )
                .height(Fill)
                .align_y(iced::Center),
            )
            .height(look::FIELD_BUTTON)
            .padding([0.0, look::ZOOM_PADDING])
            .clip(true)
            .on_press(press),
            paint.button(),
            true,
        ),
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

/// The sentence as it is drawn, with the site's name in the heavier weight.
///
/// The text library shapes a word of plain ASCII in the font of its first letter, and a host is
/// one word. The word joiner (U+2060), which is not seen and breaks no line, makes the word one
/// that is shaped part by part.
fn sentence_spans<'a>(sentence: &str, host: &str, name: Option<&str>) -> Vec<Span<'a, ()>> {
    emphasis(sentence, host, name)
        .into_iter()
        .enumerate()
        .map(|(index, (part, strong))| {
            // The part after the name starts with the joiner.
            if index == 2 {
                span(format!("\u{2060}{part}"))
            } else if strong {
                span(part.to_owned()).font(fonts::BOLD)
            } else {
                span(part.to_owned())
            }
        })
        .collect()
}

/// The question: its sentence, the lines that follow, the three answers and the last line. It says
/// `seen(showing)` once a picture has shown it (rule PQ10).
#[allow(clippy::too_many_arguments)]
pub fn card<'a, M: Clone + 'a>(
    paint: Paint,
    question: &Question,
    scale: f32,
    focus: Focus,
    press: fn(Answer) -> M,
    stacked: bool,
    low: bool,
    scrolled: M,
    showing: u64,
    seen: fn(u64) -> M,
) -> Element<'a, M> {
    // The site's name stands out in the sentence, as in the address field (rule PQ7).
    let name = Site::of(&format!("https://{}/", question.host)).map(|site| site.name);
    let mut lines = column![].spacing(look::GAP).width(Fill);
    for (index, words) in question.lines.iter().enumerate() {
        lines = lines.push(if index == 0 {
            let spans = sentence_spans(words, &question.host, name.as_deref());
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
    // Side by side, or one under the other in a narrow window, so that no words are cut. The
    // rings' room is the space between two answers.
    let answers = Answer::ALL.map(|answer| {
        let face = text(answer.words())
            .size(look::TEXT)
            .width(Fill)
            .height(Fill)
            .align_x(alignment::Horizontal::Center)
            .align_y(iced::Center);
        let button = crate::animate::button(
            paint,
            button(face)
                .width(Fill)
                .height(look::ANSWER_HEIGHT)
                .padding(0.0)
                .on_press(press(answer)),
            paint.button(),
            true,
        );
        // In a low window there is no room below an answer, and Iced would put its tooltip over
        // the answers: none is shown there.
        let face: Element<'a, M> = if low {
            button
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
        column(answers).width(Fill).into()
    } else {
        row(answers).width(Fill).into()
    };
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
    // In a window that is too low for all of it, the question scrolls inside its frame. The
    // scrollbar is beside the answers, and takes room only while there is something to scroll.
    let body = scrollable(
        container(body)
            .padding([
                look::PANEL_BLOCK_PADDING - RING - look::EDGE_WIDTH,
                look::PANEL_BLOCK_SIDE - RING - look::EDGE_WIDTH,
            ])
            .width(Fill),
    )
    .id(Id::new(SCROLL_ID))
    .direction(Direction::Vertical(Scrollbar::new().spacing(0.0)))
    // The accessibility tree is told where the answers are now.
    .on_scroll(move |_| scrolled.clone());
    // A click or the wheel inside the question is the question's: it reaches nothing under it.
    let frame = container(body)
        .id(Id::new(QUESTION_ID))
        .padding(look::EDGE_WIDTH)
        // Narrower than usual in a window that has no room for it.
        .width(Fill)
        .max_width(WIDTH)
        .style(paint.panel());
    watched(opaque(frame), showing, seen)
}

/// `content`, the question, which says `seen(showing)` once a picture has shown it: the half
/// second of rule PQ10 starts then, not when the site asked (issue #1557).
///
/// Drawing cannot send a message, so it is noted, and said at the next picture, which is after
/// the noted one has been handed to the screen. Until then another picture is asked for.
fn watched<'a, M: 'a>(content: Element<'a, M>, showing: u64, seen: fn(u64) -> M) -> Element<'a, M> {
    Element::new(Watched {
        content,
        showing,
        seen,
    })
}

struct Watched<'a, M> {
    content: Element<'a, M>,
    showing: u64,
    seen: fn(u64) -> M,
}

#[derive(Default)]
struct WatchedState {
    /// The showing that was drawn last, and the one that the window has been told of.
    drawn: Cell<Option<u64>>,
    told: Option<u64>,
}

impl<M> Widget<M, Theme, Renderer> for Watched<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<WatchedState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(WatchedState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let state = tree.state.downcast_mut::<WatchedState>();
        if state.told == Some(self.showing) {
            return;
        }
        if state.drawn.get() == Some(self.showing) {
            state.told = Some(self.showing);
            shell.publish((self.seen)(self.showing));
        } else {
            shell.request_redraw_at(*now + motion::FRAME);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        tree.state
            .downcast_ref::<WatchedState>()
            .drawn
            .set(Some(self.showing));
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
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

    /// How wide the text library draws the spans on one line, in the window's own typeface.
    fn width(spans: &[Span<'_, ()>]) -> f32 {
        use iced::advanced::text::{self as core_text, Paragraph as _};
        type Paragraph = <iced::Renderer as core_text::Renderer>::Paragraph;
        Paragraph::with_spans(core_text::Text {
            content: spans,
            bounds: iced::Size::INFINITE,
            size: look::TEXT.into(),
            line_height: iced::widget::text::LineHeight::default(),
            font: fonts::REGULAR,
            align_x: iced::widget::text::Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: iced::widget::text::Shaping::Advanced,
            wrapping: iced::widget::text::Wrapping::None,
        })
        .min_width()
    }

    #[test]
    fn the_name_is_drawn_heavier_although_it_is_part_of_a_word() {
        for bytes in [fonts::REGULAR_BYTES, fonts::BOLD_BYTES] {
            iced::advanced::graphics::text::font_system()
                .write()
                .expect("the font system")
                .load_font(std::borrow::Cow::Borrowed(bytes));
        }
        for host in [
            "www.example.org",
            "example.org:8080",
            "www.example.org:8080",
        ] {
            let sentence = format!("{host} wants to know your location.");
            let marked = sentence_spans(&sentence, host, Some("example.org"));
            let plain = sentence_spans(&sentence, host, None);
            assert!(width(&marked) > width(&plain) + 1.0, "{host}");
        }
    }

    #[test]
    fn at_400_wide_the_wrapped_label_keeps_its_first_line() {
        use iced::advanced::text::{self as core_text, Paragraph as _};
        type Paragraph = <iced::Renderer as core_text::Renderer>::Paragraph;
        iced::advanced::graphics::text::font_system()
            .write()
            .expect("the font system")
            .load_font(std::borrow::Cow::Borrowed(fonts::BOLD_BYTES));
        // The room for the words in a window 400 wide, and a little more than their longest one.
        for room in [96.0, 64.0] {
            let height = Paragraph::with_text(core_text::Text {
                content: "Use your location?",
                bounds: iced::Size::new(room, f32::INFINITY),
                size: look::SMALL_TEXT.into(),
                line_height: label_line(),
                font: fonts::BOLD,
                align_x: iced::widget::text::Alignment::Default,
                align_y: alignment::Vertical::Top,
                shaping: iced::widget::text::Shaping::default(),
                wrapping: iced::widget::text::Wrapping::default(),
            })
            .min_bounds()
            .height;
            // Two lines, both inside the button.
            assert!(height > look::SMALL_TEXT * 1.5, "{room}: {height}");
            assert!(height <= look::FIELD_BUTTON, "{room}: {height}");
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
