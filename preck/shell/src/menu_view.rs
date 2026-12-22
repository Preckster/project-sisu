// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the menu button and the menu (`docs/design/ux/menu.md`, sketch 6 of the design), from
//! the data of [`crate::menu`].

use iced::advanced::widget::Id;
use iced::widget::{
    Space, Stack, button, column, container, mouse_area, row, scrollable, text, tooltip,
};
use iced::{Element, Fill, Length};

use crate::access::{Part, State};
use crate::look;
use crate::menu::{Entry, Item, Menu, Stop};
use crate::paint::Paint;
use crate::strings::menu as words;

/// The ids that the survey finds the parts by.
pub const BUTTON_ID: &str = "menu-button";
pub const MENU_ID: &str = "menu";
pub const LINE_ID: &str = "menu-line";
pub const SCROLL_ID: &str = "menu-scroll";

/// The id of a control of the menu.
pub fn stop_id(stop: Stop) -> Id {
    Id::from(format!("menu-stop-{stop:?}"))
}

/// What has an icon in the menu.
#[derive(Clone, Copy, Debug)]
enum Glyph {
    Menu,
    Entry(Entry),
    Minus,
    Plus,
}

/// The one place where the menu's icons go: the icon module of issue #537 draws them. Until it
/// is there, an entry keeps the room of its icon, and the three buttons that would be an icon
/// alone have words.
fn icon<'a, M: 'a>(glyph: Glyph) -> Element<'a, M> {
    match glyph {
        Glyph::Menu => text(words::MENU).size(look::TEXT).into(),
        Glyph::Minus => text("\u{2212}").size(look::TEXT).into(),
        Glyph::Plus => text("+").size(look::TEXT).into(),
        Glyph::Entry(entry) => container(Space::new())
            .id(Id::from(format!("menu-icon-{entry:?}")))
            .width(Length::Fixed(look::MENU_ICON))
            .height(Length::Fixed(look::MENU_ICON))
            .into(),
    }
}

/// The menu button, the last of the toolbar (rule MN1), with its dot (rule MN9). It has no
/// tooltip while the menu is open, which the tip would lie over.
pub fn menu_button<'a, M: Clone + 'a>(
    paint: Paint,
    open: bool,
    dot: bool,
    focused: bool,
    press: M,
) -> Element<'a, M> {
    let face = button(container(icon(Glyph::Menu)).center_y(Fill))
        .height(look::TARGET)
        .padding([0.0, look::BUTTON_SIDE])
        .style(paint.tool_button(look::BUTTON_RADIUS))
        .on_press(press);
    let tip: Element<'a, M> = if open {
        Space::new().into()
    } else {
        container(text(words::MENU).size(look::SMALL_TEXT))
            .padding(look::GAP)
            .style(paint.panel())
            .into()
    };
    let mut stack = Stack::new().push(tooltip(face, tip, tooltip::Position::Bottom));
    if dot {
        let side = look::MENU_DOT + 2.0 * look::MENU_DOT_RING;
        stack = stack.push(
            container(
                container(Space::new())
                    .width(Length::Fixed(side))
                    .height(Length::Fixed(side))
                    .style(paint.dot()),
            )
            .width(Fill)
            .padding(look::MENU_DOT_INSET)
            .align_right(Fill),
        );
    }
    container(container(stack).id(Id::new(BUTTON_ID)))
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
        .into()
}

/// A ring round a control that has a line of its own, there and transparent when it does not
/// have the keyboard.
fn ringed<'a, M: 'a>(
    paint: Paint,
    stop: Stop,
    control: impl Into<Element<'a, M>>,
    focused: bool,
) -> Element<'a, M> {
    container(container(control).id(stop_id(stop)))
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
        .into()
}

/// One of the three buttons of the zoom row.
fn zoom_button<'a, M: Clone + 'a>(
    paint: Paint,
    stop: Stop,
    face: Element<'a, M>,
    width: Length,
    usable: bool,
    focused: bool,
    press: impl Fn(Stop) -> M,
) -> Element<'a, M> {
    ringed(
        paint,
        stop,
        button(container(face).center_y(Fill))
            .width(width)
            .height(look::MENU_ZOOM_TARGET)
            .padding([0.0, look::MENU_ZOOM_SIDE])
            .style(paint.button())
            .on_press_maybe(usable.then(|| press(stop))),
        focused,
    )
}

/// An entry: its icon, its words, and its key at the right.
fn entry<'a, M: Clone + 'a>(
    paint: Paint,
    item: &Item,
    keyboard: Option<Stop>,
    press: impl Fn(Stop) -> M,
) -> Element<'a, M> {
    let stop = Stop::Entry(item.entry);
    let mut face = row![
        icon(Glyph::Entry(item.entry)),
        text(item.entry.label()).size(look::TEXT).width(Fill),
    ]
    .spacing(look::MENU_ROW_GAP)
    .align_y(iced::Center);
    if let Some(keys) = &item.keys {
        let mut keys = text(keys.clone()).size(look::SMALL_TEXT);
        if let Some(colour) = paint.muted().filter(|_| item.enabled) {
            keys = keys.color(colour);
        }
        face = face.push(keys);
    }
    container(
        button(container(face).center_y(Fill))
            .width(Fill)
            .height(look::MENU_ROW)
            .padding([0.0, look::MENU_ROW_SIDE])
            .style(paint.menu_row(keyboard == Some(stop)))
            .on_press_maybe(item.enabled.then(|| press(stop))),
    )
    .id(stop_id(stop))
    .into()
}

/// The menu, `width` wide. `keyboard` is the control that has the keyboard. `inside` is what a
/// click on the menu that is on no control sends, so that it reaches nothing under the menu.
pub fn menu<'a, M: Clone + 'a>(
    paint: Paint,
    menu: &Menu,
    keyboard: Option<Stop>,
    width: f32,
    press: impl Fn(Stop) -> M + Copy,
    inside: M,
) -> Element<'a, M> {
    let mut body = column![].width(Fill);
    if let Some((line, its_button)) = &menu.line {
        // The button has the room of the ring round it: the words are moved in by the same, so
        // that the two begin on one line.
        let room = look::RING_WIDTH + look::RING_GAP;
        let mut said = column![
            container(text(line.clone()).size(look::TEXT)).padding(iced::Padding::ZERO.left(room))
        ]
        .spacing(look::GAP);
        if let Some(kind) = its_button {
            said = said.push(ringed(
                paint,
                Stop::Update,
                button(container(text(kind.label()).size(look::TEXT)).center_y(Fill))
                    .height(look::MENU_LINE_BUTTON)
                    .padding([0.0, look::BUTTON_SIDE])
                    .style(paint.button())
                    .on_press(press(Stop::Update)),
                keyboard == Some(Stop::Update),
            ));
        }
        body = body.push(
            container(
                container(said)
                    .id(Id::new(LINE_ID))
                    .width(Fill)
                    .padding([look::MENU_LINE_PADDING, look::MENU_ROW_SIDE - room])
                    .style(paint.inset()),
            )
            .padding(iced::Padding::ZERO.bottom(look::MENU_PADDING)),
        );
    }
    for (index, group) in menu.groups.iter().enumerate() {
        if index > 0 {
            body = body.push(
                container(
                    container(Space::new())
                        .width(Fill)
                        .height(look::EDGE_WIDTH)
                        .style(paint.rule()),
                )
                .padding([look::MENU_PADDING, look::MENU_ROW_SIDE]),
            );
        }
        for item in group {
            if item.entry != Entry::Zoom {
                body = body.push(entry(paint, item, keyboard, press));
                continue;
            }
            let three = [
                (
                    Stop::ZoomOut,
                    icon(Glyph::Minus),
                    Length::Fixed(look::MENU_ZOOM_TARGET),
                ),
                (
                    Stop::ZoomReset,
                    text(menu.zoom_words()).size(look::TEXT).into(),
                    Length::Shrink,
                ),
                (
                    Stop::ZoomIn,
                    icon(Glyph::Plus),
                    Length::Fixed(look::MENU_ZOOM_TARGET),
                ),
            ];
            let mut line = row![
                icon(Glyph::Entry(Entry::Zoom)),
                text(item.entry.label()).size(look::TEXT).width(Fill),
            ]
            .spacing(look::MENU_ROW_GAP)
            .align_y(iced::Center);
            let mut buttons = row![].align_y(iced::Center);
            for (stop, face, button_width) in three {
                buttons = buttons.push(zoom_button(
                    paint,
                    stop,
                    face,
                    button_width,
                    menu.zoomable,
                    keyboard == Some(stop),
                    press,
                ));
            }
            line = line.push(buttons);
            body = body.push(
                container(line)
                    .height(look::MENU_ZOOM_ROW)
                    .center_y(look::MENU_ZOOM_ROW)
                    .padding(iced::Padding {
                        left: look::MENU_ROW_SIDE,
                        right: look::MENU_ROW_SIDE - look::RING_WIDTH - look::RING_GAP,
                        ..iced::Padding::ZERO
                    }),
            );
        }
    }
    mouse_area(
        container(
            scrollable(body)
                .id(Id::new(SCROLL_ID))
                .height(Length::Shrink),
        )
        .id(Id::new(MENU_ID))
        .padding(look::MENU_PADDING)
        .width(Length::Fixed(width))
        .style(paint.menu()),
    )
    .on_press(inside)
    .into()
}

/// The parts whose place is asked for, each with the id it has in Iced.
pub fn wanted(state: &State) -> Vec<(Id, Part)> {
    let mut parts = vec![(Id::new(BUTTON_ID), Part::MenuButton)];
    if let Some(menu) = &state.menu {
        parts.push((Id::new(MENU_ID), Part::Menu));
        parts.push((Id::new(LINE_ID), Part::MenuLine));
        // The controls that are greyed have a place too.
        let mut stops = menu.stops();
        for item in menu.items().filter(|item| !item.enabled) {
            match item.entry {
                Entry::Zoom => stops.extend([Stop::ZoomOut, Stop::ZoomReset, Stop::ZoomIn]),
                entry => stops.push(Stop::Entry(entry)),
            }
        }
        for stop in stops {
            parts.push((stop_id(stop), Part::MenuStop(stop)));
        }
    }
    parts
}
