// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the history page is drawn, in Iced (issues #358 and #549; `docs/design/ux/history.md`).
//! What is on the page is `history/describe.rs`'s list of items (the same list the
//! accessibility tree is made from), and what a key or a click does is `history/page.rs`'s: this
//! file draws, and sends the stop that was pressed. The head, the cards, the rows' buttons and
//! the bar are those of every list (`list_view.rs`).

use iced::advanced::widget::Id;
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Element, Fill, Padding};

use crate::access::{Part, State};
use crate::bookmarks::describe::Kind;
use crate::check_box::check_box;
use crate::history::describe::{Item, has_keyboard};
use crate::history::page::{Page, Stop};
use crate::icons::Icon;
use crate::paint::Paint;
use crate::popup::Popup;
use crate::repaint::repainted;
use crate::{fonts, list_view, look, sidebar_view, tap};

/// The id of the scrolling part, so that the window can bring the stop that has the keyboard
/// into view.
pub const MAIN_ID: &str = "history-main";

/// The id of the widget of an item, so that the window can ask where it is (`Part::History`).
pub fn item_id(index: usize) -> Id {
    Id::from(format!("history-item-{index}"))
}

/// The parts whose place is asked for: the items of the page.
pub fn wanted(_state: &State, items: usize) -> Vec<(Id, Part)> {
    (0..items)
        .map(|index| (item_id(index), Part::History(index)))
        .collect()
}

/// What of the window the page needs to draw itself.
pub struct Around<M> {
    /// Whether the window is too narrow for two columns.
    pub narrow: bool,
    /// Physical pixels to a logical one.
    pub scale: f32,
    /// What a press outside the open menu of a row sends.
    pub close: M,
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

    /// A button of the form, or of the head.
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

    /// The form that clears browsing data, which stands in for the list while it is open: its
    /// groups, choices, boxes and lines under one another in a card.
    fn form(&self, from: usize) -> Element<'a, M> {
        let mut body = column![].spacing(look::GAP);
        let mut buttons = row![].spacing(look::GAP);
        for (index, item) in self.items.iter().enumerate().skip(from) {
            match item.kind {
                Kind::Group => body = body.push(self.strong(index, look::SUBHEADING)),
                Kind::Radio | Kind::Check => {
                    let press = self.press(index);
                    let widget = check_box(
                        self.paint,
                        self.around.scale,
                        item.checked,
                        item.label.clone(),
                        move |_| press.clone(),
                    );
                    let widget = sidebar_view::ringed(self.paint, widget, self.keyboard(index));
                    body = body.push(self.placed(index, widget));
                },
                Kind::Button => buttons = buttons.push(self.worded(index)),
                // The line that says what was done is the bar's.
                Kind::Status => {},
                _ => body = body.push(self.quiet(index, look::SMALL_TEXT)),
            }
        }
        body = body.push(buttons);
        list_view::card(
            self.paint,
            vec![
                container(body)
                    .padding([look::LIST_ROW_PAD, look::ROW_SIDE])
                    .width(Fill)
                    .into(),
            ],
        )
    }

    /// One row: the time, the square, the name over the address, the dots and the cross. The
    /// whole row opens the page. `parts` are the places of the row's items, the row's own first.
    fn line(&self, parts: std::ops::Range<usize>) -> Element<'a, M> {
        let head = parts.start;
        let mut open = None;
        let mut address = None;
        let mut time = None;
        let mut more = None;
        let mut delete = None;
        let mut entries = Vec::new();
        for index in parts.skip(1) {
            match (&self.items[index].kind, &self.items[index].stop) {
                (_, Some(Stop::Open(_))) => open = Some(index),
                (_, Some(Stop::More(_))) => more = Some(index),
                (_, Some(Stop::Delete(_))) => delete = Some(index),
                (_, Some(Stop::NewTab(_) | Stop::DeleteSite(_))) => entries.push(index),
                (Kind::Text, _) if address.is_none() => address = Some(index),
                (Kind::Text, _) => time = Some(index),
                _ => {},
            }
        }
        let mut line = row![].spacing(look::LIST_ROW_GAP).align_y(iced::Center);
        if let Some(index) = time {
            line = line
                .push(container(self.quiet(index, look::SMALL_TEXT)).width(look::LIST_TIME_WIDTH));
        }
        line = line.push(list_view::tile(self.paint, Icon::Site, self.around.scale));
        if let (Some(open), Some(address)) = (open, address) {
            let one =
                |words: String, size: f32| text(words).size(size).wrapping(text::Wrapping::None);
            let under = container(self.placed(
                address,
                one(self.items[address].label.clone(), look::SMALL_TEXT),
            ))
            .style(self.paint.quiet(true));
            let words = column![
                one(self.items[open].label.clone(), look::TEXT).font(fonts::BOLD),
                under,
            ];
            line = line.push(container(words).width(Fill).clip(true));
        }
        let mut buttons = row![].align_y(iced::Center);
        if let Some(index) = more {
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
            buttons = buttons.push(if entries.is_empty() {
                dots
            } else {
                let entries = entries
                    .into_iter()
                    .map(|index| {
                        let icon = match self.items[index].stop {
                            Some(Stop::NewTab(_)) => Icon::OpenOutside,
                            _ => Icon::Delete,
                        };
                        self.placed(
                            index,
                            list_view::menu_entry(
                                self.paint,
                                icon,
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
                    // To the middle of the cross.
                    look::LIST_BUTTON / 2.0,
                )
                .into()
            });
        }
        if let Some(index) = delete {
            buttons = buttons.push(self.placed(
                index,
                list_view::icon_button_sized(
                    self.paint,
                    Icon::CloseTab,
                    look::LIST_CROSS_ICON,
                    self.around.scale,
                    self.keyboard(index),
                    self.press(index),
                ),
            ));
        }
        line = line.push(buttons);
        let line = container(line)
            .padding([look::LIST_ROW_PAD, look::ROW_SIDE])
            .width(Fill);
        match open {
            // The row is the button of its page, so the ring goes round the row. Its own
            // buttons keep their presses.
            Some(open) => {
                let face = button(line)
                    .width(Fill)
                    .padding(0)
                    .style(self.paint.menu_row(self.keyboard(open)))
                    .on_press(self.press(open));
                self.placed(head, self.placed(open, face))
            },
            None => self.placed(head, line),
        }
    }
}

/// The page: the search field, the head with "Clear browsing data", what there is to say, and
/// the days, each a heading over a card of rows. It scrolls as one; the bar that says what was
/// just done stands under it.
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
    let mut title = None;
    let mut sentence = None;
    let mut search = None;
    let mut clear = None;
    let mut body = column![];
    let mut said = None;
    let mut undo = None;
    let mut index = 0;
    while index < items.len() {
        let item = &items[index];
        match (&item.kind, &item.stop) {
            (Kind::Document, _) => {},
            (Kind::Heading, _) => title = Some(draw.strong(index, look::HEADING)),
            (Kind::Text, _) if sentence.is_none() => {
                sentence = Some(draw.quiet(index, look::TEXT));
            },
            (Kind::Search, _) => {
                search = Some(draw.placed(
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
            (_, Some(Stop::ClearOpen)) => {
                clear = Some(draw.placed(
                    index,
                    list_view::button_with(
                        paint,
                        Icon::Delete,
                        item.label.clone(),
                        draw.around.scale,
                        draw.keyboard(index),
                        draw.press(index),
                    ),
                ));
            },
            (_, Some(Stop::Undo)) => {
                undo = Some(draw.placed(
                    index,
                    list_view::undo(
                        paint,
                        item.label.clone(),
                        draw.keyboard(index),
                        draw.press(index),
                    ),
                ));
            },
            (Kind::Status, _) if state.line.as_ref() == Some(&item.name) => {
                said = Some(draw.words(index, look::TEXT));
            },
            (Kind::Group, _) => {
                body = body.push(draw.form(index));
                // The line under the form is the last item there may be.
                if let Some(line) = items.iter().rposition(|item| item.kind == Kind::Status) {
                    said = Some(draw.words(line, look::TEXT));
                }
                break;
            },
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
                body = body.push(container(heading).padding(Padding {
                    top: if body_has_days(items, index) {
                        look::LIST_GROUP_TOP
                    } else {
                        0.0
                    },
                    bottom: look::LIST_GROUP_BOTTOM,
                    ..Padding::ZERO
                }));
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
                body = body.push(draw.placed(index, list_view::card(paint, lines)));
                index = at;
                continue;
            },
            _ => body = body.push(draw.quiet(index, look::TEXT)),
        }
        index += 1;
    }
    let mut content = column![].width(Fill);
    if let Some(search) = search {
        content = content.push(container(search).padding(Padding {
            bottom: look::LIST_SEARCH_BOTTOM,
            ..Padding::ZERO
        }));
    }
    let title = title.unwrap_or_else(|| Space::new().into());
    let sentence = sentence.unwrap_or_else(|| Space::new().into());
    content = content.push(
        container(list_view::head(
            title,
            sentence,
            clear.into_iter().collect(),
            narrow,
        ))
        .padding(Padding {
            bottom: look::LIST_HEAD_BOTTOM,
            ..Padding::ZERO
        }),
    );
    content = content.push(body);
    let side = if narrow {
        look::SIDE_NARROW_EDGE
    } else {
        look::LIST_SIDE
    };
    let content = container(content)
        .padding([look::LIST_TOP, side])
        .max_width(look::PAGE_COLUMN * 1.5);
    let bar = said.map(|said| {
        container(list_view::bar(paint, said, undo))
            .padding([look::GAP, side])
            .max_width(look::PAGE_COLUMN * 1.5)
    });
    let scrolling: Element<'a, M> = match rows {
        Some(rows) => sidebar_view::narrow_page(MAIN_ID, rows, content),
        None => repainted(
            scrollable(tap::area(content, None))
                .id(MAIN_ID)
                .width(Fill)
                .height(Fill),
        ),
    };
    let mut page = column![scrolling].width(Fill).height(Fill);
    page = page.extend(bar.map(Element::from));
    page.into()
}

/// Whether a day stands over the one whose heading (or date) is at `index`.
fn body_has_days(items: &[Item], index: usize) -> bool {
    items[..index].iter().any(|item| item.kind == Kind::List)
}
