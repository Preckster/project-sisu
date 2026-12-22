// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window does as its own title bar (`title_bar.rs`): its three buttons, the dragging,
//! resizing and system menu, and what Windows is told of the row (`frame.rs`).

use iced::Length;
use iced::mouse::Interaction;
use iced::widget::{Space, column, mouse_area, row, stack};
use iced::window::Direction;

use super::*;
use crate::title_bar::{self, WindowButton};

/// The window's own title bar, while it has one.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Chrome {
    pub maximised: bool,
    /// The button that Windows says the pointer is on.
    pub hover: Option<WindowButton>,
}

/// What the title bar sends.
#[derive(Clone, Debug)]
pub(super) enum ChromeMessage {
    /// One of the three buttons was pressed with the pointer.
    Press(WindowButton),
    /// The empty part of the row was pressed: it drags the window. Windows does this itself.
    Drag,
    /// The empty part of the row was pressed twice.
    ToggleMaximise,
    /// The system menu was asked for.
    Menu,
    /// An edge of the window was pressed. Windows resizes by itself.
    Resize(Direction),
    Maximised(bool),
    /// Only Windows says this.
    #[cfg_attr(not(windows), allow(dead_code))]
    Hover(Option<WindowButton>),
}

impl App {
    pub(super) fn chrome_message(&mut self, message: ChromeMessage) -> Task<Message> {
        match message {
            ChromeMessage::Press(button) => self.window_button(button),
            ChromeMessage::Drag => self.window_task(window::drag),
            ChromeMessage::ToggleMaximise => self.window_task(window::toggle_maximize),
            // On Windows the menu is opened as Alt+Space opens it; elsewhere by Iced.
            ChromeMessage::Menu if cfg!(windows) => {
                frame::open_menu();
                Task::none()
            },
            ChromeMessage::Menu => self.window_task(window::show_system_menu),
            ChromeMessage::Resize(direction) => {
                self.window_task(|id| window::drag_resize(id, direction))
            },
            ChromeMessage::Maximised(maximised) => {
                if let Some(chrome) = &mut self.chrome {
                    chrome.maximised = maximised;
                }
                Task::none()
            },
            ChromeMessage::Hover(button) => {
                if let Some(chrome) = &mut self.chrome {
                    chrome.hover = button;
                }
                Task::none()
            },
        }
    }

    fn window_task(&self, task: impl FnOnce(window::Id) -> Task<Message>) -> Task<Message> {
        self.access.window.map_or_else(Task::none, task)
    }

    /// Does what one of the three buttons says.
    pub(super) fn window_button(&mut self, button: WindowButton) -> Task<Message> {
        match button {
            WindowButton::Minimise => self.window_task(|id| window::minimize(id, true)),
            WindowButton::Maximise => self.window_task(window::toggle_maximize),
            WindowButton::Close => self.window_task(window::close),
        }
    }

    /// Asks whether the window is maximised, which changes the name of a button and the edges.
    pub(super) fn ask_maximised(&self) -> Task<Message> {
        if self.chrome.is_none() {
            return Task::none();
        }
        self.window_task(|id| {
            window::is_maximized(id)
                .map(|maximised| Message::Chrome(ChromeMessage::Maximised(maximised)))
        })
    }

    /// Tells Windows where the tabs end, so that they are never taken for the title bar.
    pub(super) fn tell_frame(&self) {
        if self.chrome.is_some() {
            let row = self.tab_geometry();
            let button = look::NEW_TAB_TARGET + 2.0 * look::RING_WIDTH;
            frame::set_row(look::GAP + row.seen_width() + button, self.pixel_scale());
        }
    }

    /// Puts strips that resize the window over the edges of what is drawn, where nothing else
    /// does: not on Windows, which is told of the edges, and not while maximised.
    pub(super) fn with_edges<'a>(&self, content: Element<'a, Message>) -> Element<'a, Message> {
        let free = self.chrome.is_some_and(|chrome| !chrome.maximised);
        if cfg!(windows) || !free {
            return content;
        }
        let strip = |width: Length, height: Length, direction, look: Interaction| {
            mouse_area(Space::new().width(width).height(height))
                .on_press(Message::Chrome(ChromeMessage::Resize(direction)))
                .interaction(look)
        };
        let edge = Length::Fixed(title_bar::EDGE);
        let across = Interaction::ResizingHorizontally;
        let along = Interaction::ResizingVertically;
        let down = Interaction::ResizingDiagonallyDown;
        let up = Interaction::ResizingDiagonallyUp;
        let top = row![
            strip(edge, edge, Direction::NorthWest, down),
            strip(Fill, edge, Direction::North, along),
            strip(edge, edge, Direction::NorthEast, up),
        ];
        let middle = row![
            strip(edge, Fill, Direction::West, across),
            Space::new().width(Fill),
            strip(edge, Fill, Direction::East, across),
        ]
        .height(Fill);
        let bottom = row![
            strip(edge, edge, Direction::SouthWest, up),
            strip(Fill, edge, Direction::South, along),
            strip(edge, edge, Direction::SouthEast, down),
        ];
        stack![content, column![top, middle, bottom]].into()
    }
}
