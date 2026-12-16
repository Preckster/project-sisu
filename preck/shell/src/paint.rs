// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the window's parts are drawn, in the colours of `palette.toml` and nothing else.
//!
//! Iced draws a button, a text field or a check box from its theme, and works out many of their
//! colours (the shade of a hovered button, the edge of a field) from a few. None of those would
//! have been measured by `etc/ci/check_palette.py`. So every widget of the window is given a style
//! from here, which takes each colour from a [`Role`], and Iced's theme is made from the same
//! colours only so that what has no style of its own (the background of the window, the colour
//! of plain text) is also one of them.

use iced::theme::Palette;
use iced::widget::{button, checkbox, container, radio, text_editor, text_input};
use iced::{Background, Border, Color, Theme};

use crate::look::{self, Colours, Role};

/// The colours of the variant that is on. It is `Copy`, and each style is a closure that holds a
/// copy, so a window page and the toolbar are drawn from the same one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Paint {
    colours: Colours,
}

impl Paint {
    pub fn new(colours: Colours) -> Paint {
        Paint { colours }
    }

    pub fn colour(&self, role: Role) -> Color {
        let [red, green, blue, opaque] = self.colours.get(role);
        Color::from_rgba8(red, green, blue, f32::from(opaque) / 255.0)
    }

    /// Iced's theme, made of the same colours.
    pub fn theme(&self) -> Theme {
        Theme::custom(
            "preck",
            Palette {
                background: self.colour(Role::Background),
                text: self.colour(Role::Text),
                primary: self.colour(Role::Check),
                success: self.colour(Role::Check),
                warning: self.colour(Role::Ring),
                danger: self.colour(Role::Text),
            },
        )
    }

    fn edge(&self, colour: Role) -> Border {
        Border {
            color: self.colour(colour),
            width: look::EDGE_WIDTH,
            radius: look::EDGE_RADIUS.into(),
        }
    }

    /// A panel: a tab, the status over the page, a tooltip.
    pub fn panel(self) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            text_color: Some(self.colour(Role::Text)),
            background: Some(Background::Color(self.colour(Role::Panel))),
            border: self.edge(Role::Edge),
            ..container::Style::default()
        }
    }

    /// A tab of the row: the one that is shown has the face of a panel and the others the face of
    /// a button, both with the text on them that the palette measures against each. The bar and
    /// the weight of the text say which is shown as well, so that it is not told by a colour
    /// alone.
    pub fn tab(self, selected: bool) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            text_color: Some(self.colour(Role::Text)),
            background: Some(Background::Color(self.colour(if selected {
                Role::Panel
            } else {
                Role::Button
            }))),
            border: self.edge(Role::Edge),
            ..container::Style::default()
        }
    }

    /// The bar along the top of the tab that is shown: the colour of the text, which the palette
    /// measures against the panel it is on. The tabs that are not shown have none, in a space of
    /// the same height, so that nothing moves.
    pub fn tab_bar(self, selected: bool) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            background: selected.then(|| Background::Color(self.colour(Role::Text))),
            ..container::Style::default()
        }
    }

    /// The ring that shows which control has the keyboard. It is there, transparent, when the
    /// control does not have it, so that nothing moves when it does.
    pub fn ring(self, focused: bool) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            border: Border {
                color: if focused {
                    self.colour(Role::Ring)
                } else {
                    Color::TRANSPARENT
                },
                width: look::RING_WIDTH,
                radius: look::RING_RADIUS.into(),
            },
            ..container::Style::default()
        }
    }

    pub fn button(self) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let (face, text, edge) = match status {
                button::Status::Active => (Role::Button, Role::Text, Role::Edge),
                button::Status::Hovered => (Role::ButtonHover, Role::ButtonActiveText, Role::Edge),
                button::Status::Pressed => {
                    (Role::ButtonPressed, Role::ButtonActiveText, Role::Edge)
                },
                button::Status::Disabled => {
                    (Role::Disabled, Role::DisabledText, Role::DisabledText)
                },
            };
            button::Style {
                background: Some(Background::Color(self.colour(face))),
                text_color: self.colour(text),
                border: self.edge(edge),
                ..button::Style::default()
            }
        }
    }

    pub fn field(self) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
        move |_, status| {
            let disabled = matches!(status, text_input::Status::Disabled);
            let text = if disabled {
                Role::DisabledText
            } else {
                Role::Text
            };
            text_input::Style {
                background: Background::Color(self.colour(Role::Field)),
                border: self.edge(if disabled {
                    Role::DisabledText
                } else {
                    Role::Edge
                }),
                icon: self.colour(text),
                placeholder: self.colour(Role::Placeholder),
                value: self.colour(text),
                selection: self.colour(Role::Selection),
            }
        }
    }

    /// The line that moves along the lower edge of the toolbar while a page loads (rule NG1): one
    /// colour, of the palette, with no edge.
    pub fn loading(self) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            background: Some(Background::Color(self.colour(Role::Ring))),
            ..container::Style::default()
        }
    }

    /// A choice of a group (the report page): a ring with a dot in it when it is the one chosen.
    pub fn radio(self) -> impl Fn(&Theme, radio::Status) -> radio::Style {
        move |_, status| {
            let (selected, hovered) = match status {
                radio::Status::Active { is_selected } => (is_selected, false),
                radio::Status::Hovered { is_selected } => (is_selected, true),
            };
            radio::Style {
                background: Background::Color(self.colour(if hovered {
                    Role::ButtonHover
                } else {
                    Role::Field
                })),
                dot_color: self.colour(if selected { Role::Check } else { Role::Field }),
                border_width: look::EDGE_WIDTH,
                border_color: self.colour(Role::Edge),
                text_color: Some(self.colour(Role::Text)),
            }
        }
    }

    /// The text that can be read and selected and not typed into (the report on the report page).
    pub fn editor(self) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
        move |_, status| {
            let edge = match status {
                text_editor::Status::Disabled => Role::DisabledText,
                _ => Role::Edge,
            };
            text_editor::Style {
                background: Background::Color(self.colour(Role::Field)),
                border: self.edge(edge),
                placeholder: self.colour(Role::Placeholder),
                value: self.colour(Role::Text),
                selection: self.colour(Role::Selection),
            }
        }
    }

    pub fn checkbox(self) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
        move |_, status| {
            let (checked, disabled) = match status {
                checkbox::Status::Active { is_checked } |
                checkbox::Status::Hovered { is_checked } => (is_checked, false),
                checkbox::Status::Disabled { is_checked } => (is_checked, true),
            };
            let edge = if disabled {
                Role::DisabledText
            } else {
                Role::Edge
            };
            checkbox::Style {
                background: Background::Color(self.colour(if checked {
                    Role::Check
                } else {
                    Role::Field
                })),
                icon_color: self.colour(Role::CheckMark),
                border: self.edge(edge),
                text_color: Some(self.colour(if disabled {
                    Role::DisabledText
                } else {
                    Role::Text
                })),
            }
        }
    }
}
