// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the bookmarks page, the star in the address field and the suggestions under it are drawn,
//! in Iced (issue #345; `docs/design/ux/bookmarks.md`). What is on the page is
//! `bookmarks/describe.rs`'s list of items (the same list the accessibility tree is made from),
//! and what a key or a click does is `bookmarks/page.rs`'s: this file draws, and sends the stop
//! that was pressed. Sizes and colours are the palette's (`look.rs`).

use iced::advanced::widget::Id;
use iced::widget::{Space, button, center, column, container, mouse_area, row, text};
use iced::{Element, Fill, Padding};

use crate::access::{Part, State};
use crate::bookmarks::describe::{Item, Kind, has_keyboard};
use crate::bookmarks::page::{Page, Stop};
use crate::icons::{Icon, Picture};
use crate::paint::Paint;
pub use crate::list_view::Around;
use crate::popup::Popup;
use crate::settings_view::caret_line;
use crate::strings::bookmarks as words;
use crate::{fonts, list_view, look, sidebar_view};

/// The id of the scrolling part, so that the window can bring the stop that has the keyboard
/// into view.
pub const MAIN_ID: &str = "bookmarks-main";
pub const STAR_ID: &str = "star";
pub const SUGGESTIONS_ID: &str = "suggestions";

/// The id of the widget of an item, so that the window can ask where it is
/// (`Part::Bookmarks`).
pub fn item_id(index: usize) -> Id {
    Id::from(format!("bookmarks-item-{index}"))
}

pub fn suggestion_id(index: usize) -> Id {
    Id::from(format!("suggestion-{index}"))
}

/// Whether an item is drawn as a widget of its own (the others are only in the tree), and so has
/// a place that the window can find.
pub fn drawn(item: &Item) -> bool {
    !matches!(item.kind, Kind::Document | Kind::List | Kind::Group)
}

/// The parts whose place is asked for: the star, the items of the page, the suggestions.
pub fn wanted(state: &State, items: usize) -> Vec<(Id, Part)> {
    let mut parts = vec![(Id::new(STAR_ID), Part::Star)];
    parts.extend((0..items).map(|index| (item_id(index), Part::Bookmarks(index))));
    if let Some(list) = &state.suggestions {
        parts.push((Id::new(SUGGESTIONS_ID), Part::Suggestions));
        parts.extend(
            (0..list.rows.len()).map(|index| (suggestion_id(index), Part::Suggestion(index))),
        );
    }
    parts
}

/// The star, at the right end of the address field: an outline, or filled when the page is kept
/// (the words are never left to the picture: the button's name changes too, rule BK1). A page
/// that cannot be kept has a star that does nothing.
pub fn star<'a, M: Clone + 'static>(
    paint: Paint,
    kept: bool,
    scale: f32,
    available: bool,
    focused: bool,
    press: M,
) -> Element<'a, M> {
    let picture = Picture::new(Icon::Bookmark, look::ICON_STAR, scale).filled(kept);
    let face = button(center(picture))
        .width(look::FIELD_BUTTON)
        .height(look::FIELD_BUTTON)
        .padding(0)
        .style(paint.tool_button(look::SMALL_RADIUS))
        .on_press_maybe(available.then_some(press));
    container(
        container(face)
            .padding(look::RING_WIDTH + look::RING_GAP)
            .style(paint.ring(focused)),
    )
    .id(Id::new(STAR_ID))
    .into()
}

/// The rows under the address field (rule BK11): the title, the address, and the kind in words,
/// each at least as high as a target.
pub fn suggestions<'a, M: Clone + 'static>(
    paint: Paint,
    highlighted: Option<usize>,
    rows: &'a [crate::suggest::Row],
    choose: fn(usize) -> M,
) -> Element<'a, M> {
    let mut column = column![].spacing(0);
    for (index, entry) in rows.iter().enumerate() {
        let lit = highlighted == Some(index);
        let font = if lit { fonts::BOLD } else { fonts::REGULAR };
        let mut line = row![
            text(entry.title.clone())
                .size(look::TEXT)
                .font(font)
                .width(Fill),
            text(entry.shown.clone()).size(look::SMALL_TEXT),
        ]
        .spacing(look::GAP * 2.0)
        .align_y(iced::Center);
        if entry.not_secure {
            line = line.push(text(words::NOT_SECURE).size(look::SMALL_TEXT));
        }
        line = line.push(text(entry.kind.words()).size(look::SMALL_TEXT));
        column = column.push(
            container(
                mouse_area(
                    container(line)
                        .width(Fill)
                        .height(look::TARGET)
                        .center_y(look::TARGET)
                        .padding(look::RING_WIDTH + look::RING_GAP)
                        .style(paint.ring(lit)),
                )
                .on_press(choose(index)),
            )
            .id(suggestion_id(index)),
        );
    }
    container(
        container(column)
            .padding(look::PANEL_PADDING)
            .style(paint.panel())
            .max_width(look::PAGE_COLUMN)
            .id(Id::new(SUGGESTIONS_ID)),
    )
    .width(Fill)
    .padding(iced::Padding {
        left: look::SUGGESTIONS_LEFT,
        ..iced::Padding::new(look::GAP)
    })
    .into()
}

/// How far in a row stands: what a folder holds is further in than the folder.
fn indent(items: u8) -> Option<f32> {
    (items > 0).then(|| f32::from(items) * look::LIST_INDENT - look::LIST_ROW_GAP)
}

/// What draws the items: the page, and what is the same for each of them.
struct Draw<'a, 'p, M> {
    paint: Paint,
    page: &'p Page,
    items: &'a [Item],
    send: fn(Stop) -> M,
    active: bool,
    around: Around<M>,
}

impl<'a, M: Clone + 'static> Draw<'a, '_, M> {
    fn keyboard(&self, index: usize) -> bool {
        self.active && has_keyboard(self.page, &self.items[index])
    }

    fn press(&self, index: usize) -> M {
        (self.send)(self.items[index].stop.clone().unwrap_or(Stop::Search))
    }

    /// A widget with the id of its item.
    fn placed(&self, index: usize, widget: impl Into<Element<'a, M>>) -> Element<'a, M> {
        container(widget).id(item_id(index)).into()
    }

    /// The words of an item, as they are drawn.
    fn words(&self, index: usize, size: f32) -> Element<'a, M> {
        self.placed(index, text(self.items[index].label.clone()).size(size))
    }

    fn quiet(&self, index: usize, size: f32) -> Element<'a, M> {
        container(self.words(index, size))
            .style(self.paint.quiet(true))
            .into()
    }

    fn strong(&self, index: usize, size: f32) -> Element<'a, M> {
        self.placed(
            index,
            text(self.items[index].label.clone())
                .size(size)
                .font(fonts::BOLD),
        )
    }

    /// A button of a form.
    fn worded(&self, index: usize) -> Element<'a, M> {
        let face = button(
            container(text(self.items[index].label.clone()).size(look::TEXT)).center_y(Fill),
        )
        .height(look::LIST_BUTTON)
        .padding([0.0, look::BUTTON_SIDE])
        .style(self.paint.button())
        .on_press(self.press(index));
        self.placed(
            index,
            sidebar_view::ringed(self.paint, face, self.keyboard(index)),
        )
    }

    /// A field with its name over it: the text and a bar where the caret is when the field has
    /// the keyboard.
    fn field(&self, index: usize) -> Element<'a, M> {
        let item = &self.items[index];
        let keyboard = self.keyboard(index);
        let caret = if keyboard { "|" } else { "" };
        let body = container(caret_line(format!("{}{caret}", item.value)))
            .padding([0.0, look::PANEL_PADDING])
            .width(Fill)
            .style(self.paint.panel());
        let field = sidebar_view::ringed(
            self.paint,
            mouse_area(body).on_press(self.press(index)),
            keyboard,
        );
        let name = text(item.name.clone()).size(look::SMALL_TEXT);
        self.placed(index, column![name, field].spacing(look::LINE_GAP))
    }

    /// A form, of an edit or of a file: its lines and fields under one another, its buttons in
    /// a row.
    fn form(&self, parts: std::ops::Range<usize>) -> Element<'a, M> {
        let mut body = column![].spacing(look::GAP);
        let mut buttons = row![].spacing(look::GAP);
        let mut after = Vec::new();
        for index in parts {
            match self.items[index].kind {
                Kind::Group => body = body.push(self.strong(index, look::SUBHEADING)),
                Kind::Field => body = body.push(self.field(index)),
                Kind::Button => buttons = buttons.push(self.worded(index)),
                Kind::Status => after.push(self.strong(index, look::TEXT)),
                _ => body = body.push(self.quiet(index, look::SMALL_TEXT)),
            }
        }
        body = body.push(buttons.wrap()).extend(after);
        container(body)
            .padding([look::LIST_ROW_PAD, look::ROW_SIDE])
            .width(Fill)
            .into()
    }

    /// The dots of a row, with the menu under them while it is open.
    fn dots(&self, index: usize, entries: Vec<usize>) -> Element<'a, M> {
        let dots = self.placed(
            index,
            list_view::icon_button(
                self.paint,
                Icon::More,
                self.around.scale,
                self.keyboard(index),
                self.press(index),
            ),
        );
        if entries.is_empty() {
            return dots;
        }
        let entries = entries
            .into_iter()
            .map(|index| {
                self.placed(
                    index,
                    list_view::menu_entry(
                        self.paint,
                        None,
                        self.items[index].label.clone(),
                        self.around.scale,
                        self.keyboard(index),
                        self.press(index),
                    ),
                )
            })
            .collect();
        Popup::new(
            dots,
            list_view::menu(self.paint, entries),
            self.around.close.clone(),
            look::LINE_GAP,
            0.0,
        )
        .into()
    }

    /// One row: the arrow of a folder, the square, the name over the address, and the dots; the
    /// form of an edit under it. The whole row is the button of its page or folder. `parts` are
    /// the places of the row's items, the row's own first.
    fn line(&self, parts: std::ops::Range<usize>) -> Element<'a, M> {
        let head = parts.start;
        let mut open = None;
        let mut under = Vec::new();
        let mut more = None;
        let mut entries = Vec::new();
        let mut form = None;
        for index in parts.clone().skip(1) {
            let item = &self.items[index];
            match (item.kind, &item.stop) {
                (Kind::Group, _) => {
                    form = Some(self.form(index..parts.end));
                    break;
                },
                (_, Some(Stop::Open(_))) => open = Some(index),
                (_, Some(Stop::More(_))) => more = Some(index),
                (_, Some(Stop::Edit(_) | Stop::Delete(_))) => entries.push(index),
                (Kind::Text, _) => under.push(index),
                _ => {},
            }
        }
        let mut line = row![].spacing(look::LIST_ROW_GAP).align_y(iced::Center);
        line = line.extend(
            indent(self.items[head].indent)
                .map(|width| Element::from(Space::new().width(width))),
        );
        if let Some(open) = open {
            let folder = self.items[open].expanded;
            if let Some(expanded) = folder {
                let arrow = if expanded {
                    Icon::OpensDown
                } else {
                    Icon::Opens
                };
                let picture = Picture::new(arrow, look::LIST_CHEVRON, self.around.scale);
                line = line.push(container(picture).style(self.paint.quiet(true)));
            }
            let icon = if folder.is_some() {
                Icon::Folder
            } else {
                Icon::Site
            };
            line = line.push(list_view::tile(self.paint, icon, self.around.scale));
            let mut words = column![list_view::line(
                self.items[open].label.clone(),
                look::TEXT,
                fonts::BOLD
            )]
            .width(Fill);
            for index in under {
                let below = list_view::line(
                    self.items[index].label.clone(),
                    look::SMALL_TEXT,
                    fonts::REGULAR,
                );
                words = words.push(
                    container(self.placed(index, below)).style(self.paint.quiet(true)),
                );
            }
            line = line.push(words);
        }
        line = line.extend(more.map(|index| self.dots(index, entries)));
        let line = container(line)
            .padding([look::LIST_ROW_PAD, look::ROW_SIDE])
            .width(Fill);
        let face: Element<'a, M> = match open {
            // The row is the button, so the ring goes round the row. Its dots keep their
            // presses.
            Some(open) => {
                let face = button(line)
                    .width(Fill)
                    .padding(0)
                    .style(self.paint.menu_row(self.keyboard(open)))
                    .on_press(self.press(open));
                self.placed(open, face)
            },
            None => line.into(),
        };
        let face = self.placed(head, face);
        match form {
            Some(form) => column![face, form].into(),
            None => face,
        }
    }
}

/// The page: the search field, the head with "New folder", "Import" and "Export", the form of a
/// file while it is open, and the two parts, each a heading over a card of rows. It scrolls as
/// one; the bar that says what was just done stands under it.
pub fn page<'a, M: Clone + 'static>(
    paint: Paint,
    state: &'a Page,
    items: &'a [Item],
    send: fn(Stop) -> M,
    active: bool,
    rows: Option<Element<'a, M>>,
    around: Around<M>,
) -> Element<'a, M> {
    let narrow = around.narrow;
    let draw = Draw {
        paint,
        page: state,
        items,
        send,
        active,
        around,
    };
    let mut parts = list_view::Parts::default();
    let mut lists = 0;
    let mut index = 0;
    while index < items.len() {
        let item = &items[index];
        match (item.kind, &item.stop) {
            (Kind::Document, _) => {},
            (Kind::Heading, _) => parts.title = Some(draw.strong(index, look::HEADING)),
            (Kind::Text, _) if parts.sentence.is_none() => {
                parts.sentence = Some(draw.quiet(index, look::TEXT));
            },
            (Kind::Search, _) => {
                parts.search = Some(draw.placed(
                    index,
                    list_view::search(
                        paint,
                        &item.name,
                        &item.value,
                        draw.keyboard(index),
                        draw.around.scale,
                        draw.press(index),
                    ),
                ));
            },
            (_, Some(Stop::NewFolder | Stop::Import | Stop::Export)) => {
                let icon = match item.stop {
                    Some(Stop::NewFolder) => Icon::NewFolder,
                    Some(Stop::Import) => Icon::Downloads,
                    _ => Icon::Upload,
                };
                parts.buttons.push(draw.placed(
                    index,
                    list_view::button_with(
                        paint,
                        icon,
                        item.label.clone(),
                        draw.around.scale,
                        draw.keyboard(index),
                        draw.press(index),
                    ),
                ));
            },
            (_, Some(Stop::Undo)) => {
                parts.undo = Some(draw.placed(
                    index,
                    list_view::undo(
                        paint,
                        item.label.clone(),
                        draw.keyboard(index),
                        draw.press(index),
                    ),
                ));
            },
            (Kind::Group, _) => {
                let end = items[index + 1..]
                    .iter()
                    .position(|next| next.depth <= item.depth)
                    .map_or(items.len(), |offset| index + 1 + offset);
                let form = list_view::card(paint, vec![draw.form(index..end)]);
                parts.body.push(
                    container(form)
                        .padding(Padding {
                            bottom: look::LIST_HEAD_BOTTOM,
                            ..Padding::ZERO
                        })
                        .into(),
                );
                index = end;
                continue;
            },
            (Kind::Status, _) if state.line.as_ref() == Some(&item.name) => {
                parts.said = Some(draw.words(index, look::TEXT));
            },
            (Kind::Status, _) => parts.body.push(draw.strong(index, look::TEXT)),
            (Kind::Subheading, _) => {
                let mut heading = row![draw.strong(index, look::SUBHEADING)]
                    .spacing(look::LIST_GROUP_BOTTOM)
                    .align_y(iced::Bottom);
                if items
                    .get(index + 1)
                    .is_some_and(|next| next.kind == Kind::Text)
                {
                    index += 1;
                    heading = heading.push(draw.quiet(index, look::SMALL_TEXT));
                }
                parts.body.push(
                    container(heading)
                        .padding(Padding {
                            top: if lists > 0 {
                                look::LIST_GROUP_TOP
                            } else {
                                0.0
                            },
                            bottom: look::LIST_GROUP_BOTTOM,
                            ..Padding::ZERO
                        })
                        .into(),
                );
            },
            (Kind::List, _) => {
                let mut lines = Vec::new();
                let mut at = index + 1;
                while items.get(at).is_some_and(|item| item.kind == Kind::Row) {
                    let end = items[at + 1..]
                        .iter()
                        .position(|item| item.depth <= 2)
                        .map_or(items.len(), |offset| at + 1 + offset);
                    lines.push(draw.line(at..end));
                    at = end;
                }
                parts
                    .body
                    .push(draw.placed(index, list_view::card(paint, lines)));
                lists += 1;
                index = at;
                continue;
            },
            _ => parts.body.push(draw.quiet(index, look::TEXT)),
        }
        index += 1;
    }
    list_view::frame(paint, MAIN_ID, parts, rows, narrow)
}
