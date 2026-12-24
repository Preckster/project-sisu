// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the groups of the row of tabs are drawn, in Iced: the band and the label (rule GR12 of
//! `docs/design/ux/tab-groups.md`). Where they are is `group_row.rs`'s to say.

use iced::advanced::widget;
use iced::widget::{Space, container, text, tooltip};
use iced::{Element, Fill};

use crate::paint::Paint;
use crate::tab::group::{Colour, Group, GroupId};
use crate::{ellipsis, fonts, group_row, look, tab_view};

/// The id of the label of a group, which the window's survey finds the place of.
pub fn label_id(group: GroupId) -> widget::Id {
    widget::Id::from(format!("tab-group-{group}"))
}

/// The label of a group, ready to be drawn.
pub struct Label {
    pub group: GroupId,
    pub colour: Colour,
    pub folded: bool,
    /// What stands on it: the name, cut if it is long, and on a folded one the number.
    pub words: String,
    /// The whole name, when the words have it cut.
    pub whole: Option<String>,
    /// The width of the label: its words and the room beside them, at most that of a tab.
    pub width: f32,
}

impl Label {
    /// The label of a group of `count` tabs.
    pub fn new(group: &Group, count: usize) -> Label {
        let name = group.label();
        let width = |words: &str| tab_view::width_of(words, fonts::BOLD);
        let mut whole = None;
        let words = group_row::label_words(name, group.folded.then_some(count), |name, count| {
            let room = look::TAB_MAX_WIDTH - 2.0 * look::GROUP_LABEL_PADDING - width(count);
            match ellipsis::cut_once(name, room, true, width) {
                Some(cut) => {
                    whole = Some(name.to_owned());
                    cut
                },
                None => name.to_owned(),
            }
        });
        Label {
            group: group.id,
            colour: group.colour,
            folded: group.folded,
            width: (width(&words).ceil() + 2.0 * look::GROUP_LABEL_PADDING)
                .min(look::TAB_MAX_WIDTH),
            words,
            whole,
        }
    }
}

/// The band behind the label and the tabs of an open group.
pub fn band<'a, M: 'a>(paint: Paint, colour: Colour, width: f32) -> Element<'a, M> {
    container(Space::new())
        .width(width)
        .height(look::TAB_HEIGHT + 2.0 * look::GROUP_PAD)
        .style(paint.group_band(colour))
        .into()
}

/// A label in its cell, with the ring when it has the keyboard. A press is read by the row.
pub fn label<'a, M: 'a>(
    paint: Paint,
    label: &Label,
    keyboard: bool,
    hints: bool,
) -> Element<'a, M> {
    let height = if label.folded {
        look::TAB_HEIGHT
    } else {
        look::GROUP_LABEL_HEIGHT
    };
    let face = container(
        text(label.words.clone())
            .size(look::SMALL_TEXT)
            .font(fonts::BOLD)
            .wrapping(text::Wrapping::None),
    )
    .id(label_id(label.group))
    .center_x(label.width)
    .center_y(height)
    .clip(true)
    .style(paint.group_label(label.colour, label.folded));
    let face: Element<'a, M> = match label.whole.as_ref().filter(|_| hints) {
        Some(whole) => tooltip(
            face,
            container(text(whole.clone()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            tooltip::Position::Bottom,
        )
        .into(),
        None => face.into(),
    };
    container(
        container(face)
            .padding(look::RING_WIDTH)
            .style(paint.ring(keyboard)),
    )
    .width(Fill)
    .center_y(look::TAB_HEIGHT + 2.0 * look::RING_WIDTH)
    .into()
}
