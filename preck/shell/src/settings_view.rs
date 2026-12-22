// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the settings page is drawn, in Iced, in the place of the engine's picture. What is on it
//! is `settings/describe.rs`'s list of items (the same list the accessibility tree is made
//! from), and what a key or a click does is `settings/page.rs`'s: this file draws, and sends the
//! act of the item that was pressed. Sizes and colours are the palette's (`look.rs`).

use iced::widget::{
    Id, Space, button, checkbox, column, container, mouse_area, row, scrollable, text,
};
use iced::{Element, Fill};

use crate::paint::Paint;
use crate::settings::describe::{Act, Item, Kind, Region, has_keyboard};
use crate::settings::page::Page;
use crate::sidebar::{Entry, Sidebar};
use crate::strings::sidebar as sidebar_words;
use crate::strings::settings as words;
use crate::{fonts, look, sidebar_view};

/// The id of the scrolling part, so that the window can bring the stop that has the keyboard
/// into view.
pub const MAIN_ID: &str = "settings-main";

/// A stop of the keyboard: a ring that is there, transparent, when the stop has no keyboard, so
/// that nothing moves when it does (the ring of `start_view.rs`, `app.rs`).
fn stop<'a, M: 'a>(paint: Paint, body: impl Into<Element<'a, M>>, focused: bool) -> Element<'a, M> {
    container(body)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
        .into()
}

/// The id of the widget of an item, so that the window can ask where it is (`Part::Settings`):
/// a screen reader's focus rectangle and a magnifier's tracking need the place of the item.
pub fn item_id(index: usize) -> Id {
    Id::from(format!("settings-item-{index}"))
}

/// Whether an item is drawn as a widget of its own (the others are only in the tree), and so has
/// a place that the window can find.
pub fn drawn(item: &Item) -> bool {
    !matches!(
        item.kind,
        Kind::Document | Kind::Categories | Kind::Dialog | Kind::Group
    )
}

fn indent(depth: u8) -> f32 {
    f32::from(depth.saturating_sub(1)) * look::GAP * 3.0
}

/// One item as a widget, or nothing for the items that are only in the tree.
fn item<'a, M: Clone + 'a>(
    paint: Paint,
    page: &Page,
    index: usize,
    item: &'a Item,
    send: fn(Act) -> M,
    around: &Around<M>,
) -> Option<Element<'a, M>> {
    let keyboard = around.active && has_keyboard(page, item);
    let press = move |act: Act| send(act);
    let line =
        |words: &str, size: f32| -> Element<'a, M> { text(words.to_owned()).size(size).into() };
    let widget: Element<'a, M> = match item.kind {
        Kind::Document | Kind::Categories | Kind::Dialog | Kind::Group => return None,
        Kind::List => text(item.name.clone())
            .size(look::TEXT)
            .font(fonts::BOLD)
            .into(),
        Kind::Heading(1) => text(item.name.clone())
            .size(look::HEADING)
            .font(fonts::BOLD)
            .into(),
        Kind::Heading(2) => text(item.name.clone())
            .size(look::SUBHEADING)
            .font(fonts::BOLD)
            .into(),
        Kind::Heading(_) => text(item.name.clone())
            .size(look::TEXT)
            .font(fonts::BOLD)
            .into(),
        // A line that is a stop of the keyboard (the version) has the ring when it has it.
        Kind::Text | Kind::Status if item.stop.is_some() => {
            stop(paint, line(&item.name, look::SMALL_TEXT), keyboard)
        },
        Kind::Text | Kind::Status => line(&item.name, look::SMALL_TEXT),
        Kind::Search => {
            // The name stands in the empty field until the keyboard is there.
            let shown = if item.value.is_empty() && !keyboard {
                words::SEARCH_LABEL.to_owned()
            } else {
                item.value.clone()
            };
            let caret = if keyboard { "|" } else { "" };
            let field = container(text(format!("{shown}{caret}")).size(look::TEXT))
                .padding(look::PANEL_PADDING)
                .width(Fill)
                .style(paint.panel());
            stop(
                paint,
                mouse_area(field).on_press(press(item.act.clone())),
                keyboard,
            )
        },
        Kind::Row => line(&item.name, look::TEXT),
        Kind::Button => stop(
            paint,
            button(text(item.label.clone()).size(look::TEXT))
                .height(look::TARGET)
                .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                .style(paint.button())
                .on_press(press(item.act.clone())),
            keyboard,
        ),
        Kind::Category { selected } => {
            let Act::Category(cat) = item.act else {
                return None;
            };
            let entry = Entry::Category(cat);
            sidebar_view::ringed(
                paint,
                sidebar_view::face(
                    paint,
                    entry,
                    item.name.clone(),
                    around
                        .sidebar
                        .as_ref()
                        .and_then(|side| side.trailing(entry)),
                    selected,
                    around.narrow,
                    around.scale,
                    press(item.act.clone()),
                ),
                keyboard,
            )
        },
        Kind::Switch { on } => {
            let label = format!("{}  ({})", item.name, item.value);
            stop(
                paint,
                checkbox(on)
                    .label(label)
                    .size(look::SMALL_TARGET)
                    .text_size(look::TEXT)
                    .style(paint.checkbox())
                    .on_toggle({
                        let act = item.act.clone();
                        move |_| press(act.clone())
                    }),
                keyboard,
            )
        },
        Kind::Choice { open } => stop(
            paint,
            button(
                text(format!(
                    "{}: {} {}",
                    item.name,
                    item.value,
                    if open { "(open)" } else { "" }
                ))
                .size(look::TEXT),
            )
            .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
            .style(paint.button())
            .on_press(press(item.act.clone())),
            keyboard,
        ),
        Kind::Option { current, .. } => stop(
            paint,
            button(text(item.name.clone()).size(look::TEXT).font(if current {
                fonts::BOLD
            } else {
                fonts::REGULAR
            }))
            .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
            .style(paint.button())
            .on_press(press(item.act.clone())),
            keyboard,
        ),
        Kind::ModeGroup => text(words::MODE_GROUP)
            .size(look::TEXT)
            .font(fonts::BOLD)
            .into(),
        Kind::Mode { chosen, .. } => stop(
            paint,
            checkbox(chosen)
                .label(item.name.clone())
                .size(look::SMALL_TARGET)
                .text_size(look::TEXT)
                .style(paint.checkbox())
                .on_toggle({
                    let act = item.act.clone();
                    move |_| press(act.clone())
                }),
            keyboard,
        ),
        Kind::CheckBox { ticked } => stop(
            paint,
            checkbox(ticked)
                .label(item.name.clone())
                .size(look::SMALL_TARGET)
                .text_size(look::TEXT)
                .style(paint.checkbox())
                .on_toggle({
                    let act = item.act.clone();
                    move |_| press(act.clone())
                }),
            keyboard,
        ),
        Kind::Field => container(text(format!("{}|", item.value)).size(look::TEXT))
            .padding(look::PANEL_PADDING)
            .width(Fill)
            .style(paint.panel())
            .into(),
    };
    // The depth of an item is how far in it stands (a line under a setting, a button of a list).
    let widget: Element<'a, M> = if item.depth > 1 && item.region != Region::Side {
        row![Space::new().width(indent(item.depth)), widget].into()
    } else {
        widget
    };
    Some(container(widget).id(item_id(index)).into())
}

/// The sidebar round the page (`sidebar.rs`): the Library rows, and what draws the rows.
pub struct Around<M> {
    pub sidebar: Option<Sidebar>,
    /// The entry of the Library that has the keyboard.
    pub focused: Option<Entry>,
    /// Whether the window is too narrow for two columns.
    pub narrow: bool,
    /// Physical pixels to a logical one.
    pub scale: f32,
    /// Whether the keyboard is on the page, so that its stop has the ring.
    pub active: bool,
    pub press: fn(Entry) -> M,
}

/// The page: the sidebar (the Library, the list of categories and what is under it), the
/// heading, the search field and what is under them at the top, and the category (or the results
/// of a search, or a question). The category scrolls. In a narrow window the sidebar is rows
/// under the search field and over the category.
pub fn page<'a, M: Clone + 'a>(
    paint: Paint,
    state: &'a Page,
    items: &'a [Item],
    send: fn(Act) -> M,
    around: Around<M>,
) -> Element<'a, M> {
    let narrow = around.narrow;
    let mut top = column![].spacing(look::GAP);
    let mut categories: Vec<Element<'a, M>> = Vec::new();
    let mut under: Vec<Element<'a, M>> = Vec::new();
    let mut main = column![].spacing(look::GAP);
    for (index, entry) in items.iter().enumerate() {
        let Some(widget) = item(paint, state, index, entry, send, &around) else {
            continue;
        };
        match entry.region {
            Region::Top => top = top.push(widget),
            Region::Side if matches!(entry.kind, Kind::Category { .. }) => categories.push(widget),
            Region::Side => under.push(widget),
            Region::Main => main = main.push(widget),
        }
    }
    let main = scrollable(
        container(main)
            .padding(look::PAGE_PADDING / 2.0)
            .max_width(look::PAGE_COLUMN * 1.5),
    )
    .id(MAIN_ID)
    .width(Fill)
    .height(Fill);
    let library = match &around.sidebar {
        Some(side) => sidebar_view::library(
            paint,
            side,
            around.focused,
            narrow,
            around.scale,
            around.press,
        ),
        None => Vec::new(),
    };
    if narrow {
        let mut body = column![top].spacing(look::LINE_GAP);
        body = body.extend(library);
        if !categories.is_empty() {
            body = body.push(row(categories).spacing(look::LINE_GAP).wrap());
        }
        body = body.extend(under);
        return column![
            container(body)
                .padding([look::SIDE_NARROW_TOP, look::SIDE_NARROW_EDGE])
                .width(Fill),
            sidebar_view::divider(paint),
            container(main).padding([0.0, look::SIDE_NARROW_EDGE]),
        ]
        .width(Fill)
        .height(Fill)
        .into();
    }
    let content = container(column![top, main].spacing(look::GAP * 2.0))
        .padding(look::PAGE_PADDING)
        .width(Fill)
        .height(Fill);
    if categories.is_empty() && library.is_empty() {
        return content.into();
    }
    let mut side = library;
    if !categories.is_empty() {
        side.push(sidebar_view::heading(paint, sidebar_words::SETTINGS, false));
    }
    side.extend(categories);
    side.extend(under);
    row![sidebar_view::column_of(paint, side), content]
        .width(Fill)
        .height(Fill)
        .into()
}
