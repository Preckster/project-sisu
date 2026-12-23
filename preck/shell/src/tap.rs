// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A press area that acts when the finger or the left mouse button lifts (issue #768).
//!
//! Iced's `mouse_area`, toggler, radio and box act when the press goes down, and they and its
//! buttons keep the press from the scrolling part round them, so that a swipe that starts on one
//! of them does not scroll. This widget lies between the scrolling part and the rows. It gives
//! what it holds every event, but holds back what that says, and the capture of a press, until
//! the lift. It then lets it through only if there was one finger, it has not moved more than a
//! few pixels and it is still over the area. A press that nothing inside took is the area's own.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, overlay, renderer};
use iced::touch::{self, Finger};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, mouse};

/// How far, in logical pixels, a press may move and still be a press.
const SLOP: f32 = 8.0;

/// What it holds, and the message for a press that nothing in it took.
pub struct TapArea<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    on_tap: Option<Message>,
}

/// An area round `content`, a row or a list of rows, inside what scrolls it.
pub fn area<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    on_tap: Option<Message>,
) -> TapArea<'a, Message, Theme, Renderer> {
    TapArea {
        content: content.into(),
        on_tap,
    }
}

/// A press that may still act.
struct Press<Message> {
    /// The finger, or nothing for the mouse.
    finger: Option<Finger>,
    from: Point,
    /// What the content said when the press went down.
    held: Vec<Message>,
    /// Whether something in the content took the press.
    taken: bool,
}

struct State<Message> {
    press: Option<Press<Message>>,
    /// The fingers that are down, wherever they are.
    fingers: Vec<Finger>,
}

/// What an event is to a press. `None` for the finger is the mouse.
enum Phase {
    Down(Option<Finger>),
    Move(Option<Finger>),
    Up(Option<Finger>),
    Lost(Finger),
    Other,
}

fn phase(event: &Event) -> Phase {
    match event {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Phase::Down(None),
        Event::Mouse(mouse::Event::CursorMoved { .. }) => Phase::Move(None),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Phase::Up(None),
        Event::Touch(touch::Event::FingerPressed { id, .. }) => Phase::Down(Some(*id)),
        Event::Touch(touch::Event::FingerMoved { id, .. }) => Phase::Move(Some(*id)),
        Event::Touch(touch::Event::FingerLifted { id, .. }) => Phase::Up(Some(*id)),
        Event::Touch(touch::Event::FingerLost { id, .. }) => Phase::Lost(*id),
        _ => Phase::Other,
    }
}

/// Where the press is. A finger's own place on the screen: the cursor is in the place of the
/// content, which moves with the finger while the page scrolls.
fn place(event: &Event, cursor: mouse::Cursor) -> Option<Point> {
    match event {
        Event::Touch(
            touch::Event::FingerPressed { position, .. } |
            touch::Event::FingerMoved { position, .. },
        ) => Some(*position),
        _ => cursor.position(),
    }
}

/// Passes on what the content asked of the window, without its messages and its capture.
fn pass_on<Message>(from: &Shell<'_, Message>, to: &mut Shell<'_, Message>) {
    to.request_redraw_at(from.redraw_request());
    if from.is_layout_invalid() {
        to.invalidate_layout();
    }
    if from.are_widgets_invalid() {
        to.invalidate_widgets();
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for TapArea<'_, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
    Message: Clone + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Message>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Message> {
            press: None,
            fingers: Vec::new(),
        })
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
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State<Message>>();
        let child = &mut tree.children[0];
        let content = &mut self.content;
        let mut give = |event: &Event, shell: &mut Shell<'_, Message>| {
            content.as_widget_mut().update(
                child, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        };
        // Lets the content forget a press that will not act, so that it does not stay pressed.
        let forget = |finger: Option<Finger>| {
            Event::Touch(touch::Event::FingerLost {
                id: finger.unwrap_or(Finger(0)),
                position: Point::ORIGIN,
            })
        };
        match phase(event) {
            Phase::Down(finger) => {
                match finger {
                    Some(id) => state.fingers.push(id),
                    // There is no mouse press while a finger is down: a lift was not seen.
                    None => state.fingers.clear(),
                }
                let mut said = Vec::new();
                let mut local = Shell::new(&mut said);
                give(event, &mut local);
                let taken = local.is_event_captured();
                pass_on(&local, shell);
                // A second finger ends the press of the first, and starts none.
                state.press = place(event, cursor)
                    .filter(|_| state.fingers.len() < 2 && cursor.is_over(layout.bounds()))
                    .map(|from| Press {
                        finger,
                        from,
                        held: said,
                        taken,
                    });
            },
            Phase::Move(finger) => {
                let moved = state.press.as_ref().is_some_and(|press| {
                    press.finger == finger &&
                        place(event, cursor).is_none_or(|at| press.from.distance(at) > SLOP)
                });
                if moved {
                    state.press = None;
                    let mut said = Vec::new();
                    let mut local = Shell::new(&mut said);
                    give(&forget(finger), &mut local);
                    shell.request_redraw();
                }
                give(event, shell);
            },
            Phase::Up(finger) => {
                // All of them: a button in a layer above keeps the lift of any finger while it
                // is pressed, and one that stayed counted would end every later tap.
                state.fingers.clear();
                let mut said = Vec::new();
                let mut local = Shell::new(&mut said);
                give(event, &mut local);
                pass_on(&local, shell);
                if local.is_event_captured() {
                    shell.capture_event();
                }
                let Some(press) = state.press.take_if(|press| press.finger == finger) else {
                    return;
                };
                if !cursor.is_over(layout.bounds()) {
                    return;
                }
                for message in press.held.into_iter().chain(said) {
                    shell.publish(message);
                }
                if !press.taken &&
                    let Some(message) = &self.on_tap
                {
                    shell.publish(message.clone());
                }
            },
            Phase::Lost(id) => {
                state.fingers.retain(|down| *down != id);
                state.press.take_if(|press| press.finger == Some(id));
                give(event, shell);
            },
            Phase::Other => give(event, shell),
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
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<TapArea<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a + Clone + 'static,
    Theme: 'a,
    Renderer: 'a + renderer::Renderer,
{
    fn from(area: TapArea<'a, Message, Theme, Renderer>) -> Self {
        Element::new(area)
    }
}

#[cfg(test)]
mod pages;
#[cfg(test)]
mod tests;
