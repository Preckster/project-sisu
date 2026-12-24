// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the row of tabs is drawn, in Iced (`docs/design/ux/tabs.md`, rules TB1 to TB3).
//!
//! The row is one line under the system's title bar: the tabs side by side, flat on the band,
//! each with its icon and its words, and after the last the button that opens a new tab. The tab
//! that is shown is raised and has its button that closes it; the others have theirs when the
//! pointer or the keyboard is on them. When the tabs do not fit, the tabs scroll and the button
//! stays at the end of the row. The sums are in
//! `tab_row.rs` (how wide a tab is) and in `group_row.rs` (where each thing is and which is under
//! the pointer); which tab is shown, which has the keyboard and what a press does are the
//! window's (`app.rs`). Iced's buttons cannot take the
//! keyboard (`docs/shell.md`), so the window keeps it itself and these functions only draw the
//! ring round the control that has it.

use iced::advanced::text::{self as core_text, Paragraph as _};
use iced::advanced::widget;
use iced::widget::{
    Space, button, center, column, container, image, mouse_area, pin, row, scrollable, stack, text,
    tooltip,
};
use iced::{Element, Fill, Length, Point};

use crate::animate::{Faded, Place, Shares, Slots, mix};
use crate::commands::Command;
use crate::group_row::{Entry, Strip};
use crate::icons::{Icon, Picture};
use crate::look::Role;
use crate::paint::Paint;
use crate::site_icon::SiteIcon;
use crate::tab::TabId;
use crate::tab::group::GroupId;
use crate::tab_row::{has_close, line_before};
use crate::{ellipsis, fonts, group_view, look};

/// The part of the row that scrolls.
const SCROLL_ID: &str = "tabs";

/// The id of the tab with this number, which the window's survey finds the place of.
pub fn tab_id(index: usize) -> widget::Id {
    widget::Id::from(format!("tab-{index}"))
}

/// The id of the part of the row that scrolls.
pub fn scroll_id() -> widget::Id {
    widget::Id::new(SCROLL_ID)
}

/// The id of the button that opens a new tab: the name of its command, as every button's is.
pub fn new_tab_id() -> widget::Id {
    widget::Id::new(Command::NewTab.name())
}

/// What the pointer on the row sends.
pub struct Handlers<M> {
    /// The pointer moved over the tabs: how far from their left edge.
    pub moved: fn(Point) -> M,
    /// The left button was pressed on a tab (not on its button).
    pub pressed: M,
    /// The left button was let go over the row. It reaches the window in the order of the
    /// press, which the release that is heard anywhere does not (rule TB7).
    pub released: M,
    /// The middle button was let go over the tabs.
    pub middle: M,
    /// The button that closes the tab with this number was pressed.
    pub close: fn(usize) -> M,
    /// The tabs scrolled: how far.
    pub scrolled: fn(f32) -> M,
    /// The button that opens a new tab was pressed.
    pub open: M,
    /// The pointer left the tabs.
    pub left: M,
    /// The right button was pressed on a tab or on the button that opens one. It must be taken
    /// here: the row behind would take it for a press on the title bar. A menu of a tab can be
    /// opened from this.
    pub context: M,
    /// The right button was pressed on the tabs themselves: on a tab, its menu opens. The
    /// window knows where the pointer is.
    pub tab_context: M,
}

/// What stands on a tab beside its words.
pub struct Mark {
    /// The page's own icon, drawn where there is no site's icon.
    pub icon: Icon,
    pub site: Option<SiteIcon>,
    /// Whether its page uses the camera. The words of the tab say it as well (rule TB10).
    pub camera: bool,
}

/// What a thing of the row is, from one picture to the next.
#[derive(Clone, Copy, PartialEq)]
enum Key {
    /// The band of an open group.
    Band(GroupId),
    Label(GroupId),
    Tab(TabId),
    /// The row that scrolls, and after it the button that opens a tab.
    Row,
    NewTab,
}

/// What the row shows: the words of each tab, which is shown, and which has the keyboard.
pub struct Tabs<'a> {
    pub labels: &'a [String],
    /// Which tab each is.
    pub ids: &'a [TabId],
    /// How wide the row has room to be: when that changes, nothing slides.
    pub room: f32,
    pub shown: usize,
    /// The tab that has the keyboard, if one has.
    pub keyboard: Option<usize>,
    /// Whether the button that opens a tab has the keyboard.
    pub button_keyboard: bool,
    /// The window's physical pixels to one logical pixel, for the icons.
    pub scale: f32,
    /// One for each tab.
    pub marks: &'a [Mark],
    /// The tab that the pointer is on.
    pub pointed: Option<usize>,
    /// The labels of the groups.
    pub groups: &'a [group_view::Label],
    /// The label that has the keyboard, if one has.
    pub label_keyboard: Option<GroupId>,
    /// Whether a title that is cut shows its tooltip: not while the menu of a tab is open, as the
    /// tooltip would lie over its entries.
    pub hints: bool,
}

/// A ring round a control, drawn when it has the keyboard. The room for it is there all the
/// time: between two tabs it is the space that parts them.
fn ring<'a, M: 'a>(
    paint: Paint,
    control: impl Into<Element<'a, M>>,
    focused: bool,
) -> iced::widget::Container<'a, M> {
    container(control)
        .padding(look::RING_WIDTH)
        .style(paint.ring(focused))
}

/// How the button that closes a tab is drawn: not the same on the shown tab as on the others.
type CrossStyle = Box<dyn Fn(&iced::Theme, button::Status) -> button::Style>;

/// The icon at the left of a tab: the site's own, or the page's.
fn mark<'a, M: 'a>(mark: &Mark, scale: f32) -> Element<'a, M> {
    match &mark.site {
        Some(site) => {
            let pixels = &site.0;
            let handle = pixels.handle.get_or_init(|| {
                image::Handle::from_rgba(pixels.width, pixels.height, pixels.rgba.clone())
            });
            image(handle.clone())
                .width(look::ICON_TAB)
                .height(look::ICON_TAB)
                .into()
        },
        None => Picture::new(mark.icon, look::ICON_TAB, scale).into(),
    }
}

/// How wide some words of a tab are drawn.
pub(crate) fn width_of(words: &str, font: iced::Font) -> f32 {
    type Paragraph = <iced::Renderer as core_text::Renderer>::Paragraph;
    Paragraph::with_text(core_text::Text {
        content: words,
        bounds: iced::Size::INFINITE,
        size: look::SMALL_TEXT.into(),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::default(),
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

/// One tab: its icon, its words, the camera's mark, and the button that closes it, if it has it
/// now. In high contrast the shown tab also has a bar along its top.
fn tab<'a, M: Clone + 'a>(
    paint: Paint,
    tabs: &Tabs<'_>,
    index: usize,
    width: f32,
    line: bool,
    close: &fn(usize) -> M,
) -> Element<'a, M> {
    let shown = index == tabs.shown;
    let keyboard = tabs.keyboard == Some(index);
    let pointed = tabs.pointed == Some(index);
    let closes = has_close(index, tabs.shown, tabs.pointed, tabs.keyboard);
    // The words are cut at the edge of their own room, so that a long title does not run under
    // what follows them (issue #472, W9). The text itself is not cut by Iced.
    let label = &tabs.labels[index];
    let font = if shown { fonts::BOLD } else { fonts::REGULAR };
    // The room that is left for the words beside what else stands on the tab.
    let mut room = width - look::TAB_PADDING - look::ICON_TAB - look::TAB_SPACING;
    if tabs.marks[index].camera {
        room -= look::ICON_TAB + look::TAB_SPACING;
    }
    room -= if closes {
        look::SMALL_TARGET + look::TAB_SPACING + look::TAB_CLOSE_PADDING
    } else {
        look::TAB_PADDING
    };
    let cut = ellipsis::cut_once(label, room, shown, |words| width_of(words, font));
    let is_cut = cut.is_some();
    let words = container(
        text(cut.unwrap_or_else(|| label.clone()))
            .size(look::SMALL_TEXT)
            .font(font)
            .wrapping(text::Wrapping::None)
            .width(Fill),
    )
    .width(Fill)
    .clip(true);
    let mut parts = row![mark(&tabs.marks[index], tabs.scale), words]
        .spacing(look::TAB_SPACING)
        .align_y(iced::Center)
        .width(Fill);
    if tabs.marks[index].camera {
        parts = parts.push(Picture::new(Icon::Camera, look::ICON_TAB, tabs.scale));
    }
    if closes {
        let cross = Picture::new(Icon::CloseTab, look::ICON_CLOSE, tabs.scale);
        let style: CrossStyle = if shown {
            Box::new(paint.tool_button(look::SMALL_RADIUS))
        } else {
            Box::new(paint.band_button(Role::Background))
        };
        parts = parts.push(crate::animate::button(
            paint,
            button(center(cross))
                .width(look::SMALL_TARGET)
                .height(look::SMALL_TARGET)
                .padding(0)
                .on_press(close(index)),
            style,
            true,
        ));
    }
    let padding = iced::Padding {
        top: 0.0,
        bottom: 0.0,
        left: look::TAB_PADDING,
        right: if closes {
            look::TAB_CLOSE_PADDING
        } else {
            look::TAB_PADDING
        },
    };
    let shares: Shares = Shares::default();
    let read = shares.clone();
    let face = container(
        column![
            container(Space::new())
                .width(Fill)
                .height(look::TAB_BAR)
                .style(paint.tab_bar(shown)),
            container(parts).padding(padding).center_y(Fill),
            // As much room under the words as the bar takes over them: they stay in the middle.
            Space::new().height(look::TAB_BAR),
        ]
        .width(Fill)
        .height(Fill),
    )
    .id(tab_id(index))
    .width(width)
    .height(look::TAB_HEIGHT)
    .clip(true)
    .style(move |theme: &iced::Theme| {
        let mut style = paint.tab(shown, false)(theme);
        let under = paint.tab(shown, true)(theme);
        if style.background != under.background {
            let colour = |background| match background {
                Some(iced::Background::Color(colour)) => colour,
                _ => iced::Color::TRANSPARENT,
            };
            style.background = Some(iced::Background::Color(mix(
                read.get(),
                [
                    colour(style.background),
                    colour(under.background),
                    iced::Color::TRANSPARENT,
                ],
            )));
        }
        style
    });
    let face = Faded::told(face, shares, pointed, paint.fades(), 0);
    // A title that is cut is whole in the tooltip.
    let face: Element<'a, M> = if is_cut && tabs.hints {
        tooltip(
            Element::new(face),
            container(text(label.clone()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            tooltip::Position::Bottom,
        )
        .into()
    } else {
        Element::new(face)
    };
    let cell = ring(paint, face, keyboard);
    if !line {
        return cell.into();
    }
    // The line is laid over the space between this tab and the one before it.
    let line = container(
        container(Space::new())
            .width(look::EDGE_WIDTH)
            .height(look::TAB_LINE)
            .style(paint.tab_line()),
    )
    .center_y(look::TAB_HEIGHT + 2.0 * look::RING_WIDTH);
    stack![cell, line].into()
}

/// What stands in the row, each thing where `strip` says: the bands behind, the labels and the
/// tabs on them. Each slides to its new place when the row changes.
fn list<'a, M: Clone + 'a>(
    paint: Paint,
    tabs: &Tabs<'_>,
    strip: &Strip,
    close: &fn(usize) -> M,
) -> Element<'a, M> {
    let height = look::TAB_HEIGHT + 2.0 * look::RING_WIDTH;
    let label_of = |group| tabs.groups.iter().find(|label| label.group == group);
    let mut slots: Vec<(Place<Key>, Element<'a, M>)> = Vec::new();
    for band in &strip.bands {
        if let Some(label) = label_of(band.group) {
            let width = band.right - band.left;
            slots.push((
                Place {
                    key: Key::Band(band.group),
                    x: band.left,
                    y: look::RING_WIDTH - look::GROUP_PAD,
                    width,
                    height: look::TAB_HEIGHT + 2.0 * look::GROUP_PAD,
                    clips: true,
                },
                group_view::band(paint, label.colour, width),
            ));
        }
    }
    // The tab in no group that stands right before, which a thin line can part from the next.
    let mut before = None;
    for placed in &strip.items {
        let (key, cell): (Key, Element<'a, M>) = match placed.entry {
            Entry::Label { group, .. } => {
                before = None;
                let Some(label) = label_of(group) else {
                    continue;
                };
                (
                    Key::Label(group),
                    group_view::label(paint, label, tabs.label_keyboard == Some(group)),
                )
            },
            Entry::Tab { index, group } => {
                let flat = group.is_none().then_some(index);
                let line = flat.is_some() && line_before(before, index, tabs.shown, tabs.pointed);
                before = flat;
                (
                    Key::Tab(tabs.ids[index]),
                    tab(paint, tabs, index, placed.width, line, close),
                )
            },
        };
        let width = placed.width + 2.0 * look::RING_WIDTH;
        slots.push((
            Place {
                key,
                x: placed.x - look::RING_WIDTH,
                y: 0.0,
                width,
                height,
                clips: true,
            },
            cell,
        ));
    }
    Slots::new(
        slots,
        Length::Fixed(strip.content_width()),
        height,
        tabs.room,
        paint.motion(),
    )
    .ghost(paint.colour(Role::ButtonPressed), look::BUTTON_RADIUS)
    .into()
}

/// The row of tabs, and at its end the button that opens one. `strip` is where everything in the
/// row is (`group_row.rs`), from the room the window gives the tabs.
pub fn tab_row<'a, M: Clone + 'a>(
    paint: Paint,
    tabs: &Tabs<'_>,
    strip: &Strip,
    handlers: &Handlers<M>,
) -> Element<'a, M> {
    let list = list(paint, tabs, strip, &handlers.close);
    let moved = handlers.moved;
    let scrolled = handlers.scrolled;
    let scrolling = scrollable(list)
        .id(scroll_id())
        .direction(scrollable::Direction::Horizontal(
            // No bar is drawn: the wheel and the keyboard move the row, and the tab that has the
            // keyboard or is shown is brought into view (`app.rs`).
            scrollable::Scrollbar::new()
                .width(0.0)
                .scroller_width(0.0)
                .margin(0.0),
        ))
        .on_scroll(move |viewport| scrolled(viewport.absolute_offset().x))
        .width(Fill);
    let scrolling = mouse_area(scrolling)
        .on_move(moved)
        .on_exit(handlers.left.clone())
        .on_press(handlers.pressed.clone())
        .on_release(handlers.released.clone())
        .on_middle_release(handlers.middle.clone())
        .on_right_press(handlers.tab_context.clone());
    let open = ring(
        paint,
        container(tooltip(
            crate::animate::button(
                paint,
                button(center(Picture::new(
                    Icon::NewTab,
                    look::ICON_NEW_TAB,
                    tabs.scale,
                )))
                .width(look::NEW_TAB_TARGET)
                .height(look::NEW_TAB_TARGET)
                .padding(0)
                .on_press(handlers.open.clone()),
                paint.band_button(Role::ButtonPressed),
                true,
            ),
            container(text(Command::NewTab.hint()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            // To the left, over the row of tabs: below it the tip would cover the buttons at the
            // right end of the toolbar (issue #472, W9).
            tooltip::Position::Left,
        ))
        .id(new_tab_id()),
        tabs.button_keyboard,
    );
    let open = mouse_area(open).on_right_press(handlers.context.clone());
    // The button follows the last tab until the tabs fill the row (rule TB1). It slides there.
    let height = look::TAB_HEIGHT + 2.0 * look::RING_WIDTH;
    let button = look::NEW_TAB_TARGET + 2.0 * look::RING_WIDTH;
    let button_height = button.max(height);
    Slots::new(
        vec![
            (
                Place {
                    key: Key::Row,
                    x: 0.0,
                    y: (button_height - height) / 2.0,
                    width: strip.seen_width(),
                    height,
                    clips: false,
                },
                scrolling.into(),
            ),
            (
                Place {
                    key: Key::NewTab,
                    x: strip.seen_width(),
                    y: 0.0,
                    width: button,
                    height: button_height,
                    clips: false,
                },
                open.into(),
            ),
        ],
        Length::Fill,
        button_height,
        tabs.room,
        paint.motion(),
    )
    .into()
}

#[cfg(test)]
mod tests {
    use iced::advanced::widget::{Tree, tree};

    use super::*;
    use crate::look::{Colours, Scheme, System, Variant};

    /// What kind of widget the one tab of a row is, with this title.
    fn kind(title: &str, hints: bool) -> tree::Tag {
        let paint = Paint::new(Colours::new(
            Scheme::Fjord,
            Variant::Light,
            &System::default(),
        ));
        let labels = [title.to_owned()];
        let ids = [1];
        let marks = [Mark {
            icon: Icon::NewTab,
            site: None,
            camera: false,
        }];
        let tabs = Tabs {
            labels: &labels,
            ids: &ids,
            room: 500.0,
            shown: 0,
            keyboard: None,
            button_keyboard: false,
            scale: 1.0,
            marks: &marks,
            pointed: Some(0),
            groups: &[],
            label_keyboard: None,
            hints,
        };
        let close: fn(usize) = |_| ();
        let element: Element<'_, ()> = tab(paint, &tabs, 0, look::TAB_MIN_WIDTH, false, &close);
        Tree::new(&element).tag
    }

    #[test]
    fn a_cut_title_has_no_tooltip_over_an_open_menu() {
        let long = "A title that is far too long for a narrow tab ".repeat(4);
        assert_ne!(kind(&long, true), kind("a", true), "a tooltip");
        assert_eq!(kind(&long, false), kind("a", false), "none");
    }
}
