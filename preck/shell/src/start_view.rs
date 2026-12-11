// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the new tab page and the welcome page are drawn, in Iced, in the place of the engine's
//! picture. What is on them, and the rules for the keyboard, are in `start_page.rs`; the words are
//! in `strings.rs`.
//!
//! Nothing here fetches anything: the pages have text, boxes and buttons, no pictures, and no
//! font but the one the window already has. Iced's buttons and boxes cannot take the focus
//! (`docs/shell.md`), so the window keeps the focus itself (`app.rs`), and these functions only
//! draw a ring round the stop that has it.

use iced::font::Weight;
use iced::widget::{Space, button, checkbox, column, container, text};
use iced::{Border, Color, Element, Fill, Font, Theme};

use crate::start_page::{Choice, Choices, PinnedSite};
use crate::{look, strings};

const BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

/// The page: a column of at most 640 pixels, at the left, with room round it. No sidebar.
fn page<'a, M: 'a>(body: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(container(body).max_width(look::PAGE_COLUMN))
        .padding(look::PAGE_PADDING)
        .width(Fill)
        .height(Fill)
        .into()
}

fn heading<'a, M: 'a>(words: &'static str) -> Element<'a, M> {
    text(words).size(look::HEADING).font(BOLD).into()
}

/// A stop of the keyboard. It is drawn as the controls of the window are (`app.rs`, `ring`): a
/// ring of `look::RING_COLOUR`, 2 pixels wide. The ring is there, transparent, when the stop has
/// no focus, so that nothing moves when the focus does. Colour is not the only sign of it: the
/// ring is also a shape that is not there otherwise.
fn stop<'a, M: 'a>(body: impl Into<Element<'a, M>>, focused: bool) -> Element<'a, M> {
    let [red, green, blue] = look::RING_COLOUR;
    container(body)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(move |_theme: &Theme| container::Style {
            border: Border {
                color: if focused {
                    Color::from_rgb8(red, green, blue)
                } else {
                    Color::TRANSPARENT
                },
                width: look::RING_WIDTH,
                radius: look::RING_RADIUS.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// The new tab page (section 5.5): the person's own pinned sites, empty at first, with nothing
/// preset. There is no search box (the address field is that) and nothing fetched.
///
/// The line that counts what was blocked is not here, because there is no blocker yet to count.
/// A line that said "0" would claim a protection that does not exist.
pub fn new_tab<'a, M: Clone + 'a>(
    sites: &'a [PinnedSite],
    focus: Option<usize>,
    open: fn(usize) -> M,
) -> Element<'a, M> {
    let mut body = column![heading(strings::NEW_TAB_SITES)].spacing(look::GAP * 2.0);
    if sites.is_empty() {
        body = body.push(text(strings::NEW_TAB_NO_SITES).size(look::TEXT));
    }
    for (index, site) in sites.iter().enumerate() {
        body = body.push(stop(
            button(text(site.title.clone()).size(look::TEXT))
                .height(look::TARGET)
                .on_press(open(index)),
            focus == Some(index),
        ));
    }
    page(body)
}

/// The welcome page (section 5.13): four sentences on what the browser does without being asked,
/// and two optional things, neither chosen in advance. It has no choice of search engine and says
/// nothing about donations. The tab it is in can simply be closed.
pub fn welcome<'a, M: Clone + 'a>(
    choices: Choices,
    focus: Option<usize>,
    toggle: fn(Choice) -> M,
    proceed: M,
) -> Element<'a, M> {
    let sentence = |words: &'static str| text(words).size(look::TEXT);
    let choice = |choice: Choice, label: &'static str, index: usize| {
        stop(
            checkbox(choices.is_chosen(choice))
                .label(label)
                .size(look::TARGET - 8.0)
                .text_size(look::TEXT)
                .on_toggle(move |_| toggle(choice)),
            focus == Some(index),
        )
    };
    let body = column![
        heading(strings::WELCOME_HEADING),
        column![
            sentence(strings::WELCOME_BLOCKS),
            sentence(strings::WELCOME_SENDS_NOTHING),
            sentence(strings::WELCOME_HONEST),
            sentence(strings::WELCOME_BROKEN),
        ]
        .spacing(look::GAP),
        sentence(strings::WELCOME_OPTIONAL),
        column![
            choice(Choice::Bookmarks, strings::WELCOME_BOOKMARKS, 0),
            choice(Choice::DefaultBrowser, strings::WELCOME_DEFAULT_BROWSER, 1),
        ]
        .spacing(look::GAP),
        stop(
            button(text(strings::WELCOME_CONTINUE).size(look::TEXT))
                .height(look::TARGET)
                .on_press(proceed),
            focus == Some(2),
        ),
        Space::new().height(look::GAP),
        text(strings::WELCOME_KEYS).size(look::SMALL_TEXT),
    ]
    .spacing(look::GAP * 3.0);
    page(body)
}
