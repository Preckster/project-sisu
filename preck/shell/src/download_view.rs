// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the downloads button, its panel and the page `about:downloads` (rules DL5 to DL8 of
//! `docs/design/ux/downloads.md`).
//!
//! What is drawn is made from the same data that the accessibility tree is made from
//! ([`crate::download_page`]). The face of the button is words, not a picture: "Downloads", with
//! the share that has arrived beside it while a file comes, and a "!" while the last one did not
//! finish, so that nothing is told by a colour alone; a line under the words fills as the files
//! arrive. Iced's buttons cannot hold the keyboard, so a ring is drawn round the control that has
//! it, as for every other control of the window.

use iced::advanced::widget::Id;
use iced::widget::{Space, Stack, button, column, container, row, scrollable, text};
use iced::{Element, Fill, Length};

use crate::download_page::{Bar, Screen, Stop};
use crate::icons::{Icon, Picture};
use crate::paint::Paint;
use crate::repaint::repainted;
use crate::strings::downloads as words;
use crate::{fonts, look, sidebar_view, tap};

/// The ids that the survey finds the places of the button, the panel and the page by.
pub const BUTTON_ID: &str = "downloads-button";
pub const PANEL_ID: &str = "downloads-panel";
pub const PAGE_ID: &str = "downloads-page";

/// How wide the panel is, in logical pixels.
const PANEL_WIDTH: f32 = look::PANEL_WIDTH;
/// How tall the line of progress is.
const LINE_HEIGHT: f32 = look::DOWNLOADS_LINE_HEIGHT;

/// The id of the stop with this number of the panel.
pub fn panel_stop_id(index: usize) -> Id {
    Id::from(format!("downloads-panel-stop-{index}"))
}

/// The id of the part of the page `about:downloads` that scrolls.
pub const MAIN_ID: &str = "downloads-main";

/// The id of the stop with this number of the page.
pub fn page_stop_id(index: usize) -> Id {
    Id::from(format!("downloads-page-stop-{index}"))
}

fn ring<'a, M: 'a>(
    paint: Paint,
    control: impl Into<Element<'a, M>>,
    focused: bool,
) -> iced::widget::Container<'a, M> {
    container(control)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
}

/// The words on the button: "Downloads", the share that has arrived while files come, and "!"
/// when the last to end did not finish.
pub fn button_words(bar: &Bar) -> String {
    let mut face = words::BUTTON.to_string();
    if let Some(fraction) = bar.fraction.filter(|_| bar.running) {
        face.push_str(&format!(" {}%", (fraction * 100.0).floor() as u32));
    } else if bar.running {
        face.push_str(" …");
    }
    if bar.failed && !bar.running {
        face.push_str(" !");
    }
    face
}

/// A line that fills from the left as far as `fraction`, over a track of the same length. It is
/// there, empty, when there is nothing to show, so that nothing moves when it fills.
fn line<'a, M: 'a>(paint: Paint, fraction: Option<f32>) -> Element<'a, M> {
    let filled = fraction.map_or(0, |fraction| {
        (fraction * 100.0).round().clamp(0.0, 100.0) as u16
    });
    // A portion of nothing is drawn as a whole line by Iced, so the two ends are left out.
    let mut parts: Vec<Element<'a, M>> = Vec::new();
    if filled > 0 {
        parts.push(
            container(Space::new())
                .width(Length::FillPortion(filled))
                .height(LINE_HEIGHT)
                .style(paint.loading())
                .into(),
        );
    }
    if filled < 100 {
        parts.push(
            Space::new()
                .width(Length::FillPortion(100 - filled))
                .height(LINE_HEIGHT)
                .into(),
        );
    }
    row(parts).width(Fill).into()
}

/// What the button shows in a narrow window, where its words go first (rule D12 of the address
/// field): the share, or "…" for a file of unknown size, and "!" when the last to end did not
/// finish. `None` when there is neither, and the button shows its icon.
pub fn narrow_words(bar: &Bar) -> Option<String> {
    let words = button_words(bar);
    let rest = words.strip_prefix(words::BUTTON).unwrap_or(&words).trim();
    (!rest.is_empty()).then(|| rest.to_owned())
}

/// The room that the line takes under the words. Without a line there is none, and the words
/// stand in the middle of the button.
fn line_room(bar: &Bar) -> f32 {
    if bar.running {
        look::DOWNLOADS_LINE_BOTTOM + LINE_HEIGHT
    } else {
        0.0
    }
}

/// The downloads button, after the address field: its words and, near its lower edge, the line
/// that fills. `narrow` leaves the words out.
pub fn button_of<'a, M: Clone + 'static>(
    paint: Paint,
    bar: &Bar,
    narrow: bool,
    scale: f32,
    focused: bool,
    press: M,
) -> Element<'a, M> {
    let words = if narrow {
        narrow_words(bar)
    } else {
        Some(button_words(bar))
    };
    let face: Element<'a, M> = match words {
        Some(words) => text(words)
            .size(look::SMALL_TEXT)
            .height(Fill)
            .align_y(iced::Center)
            .into(),
        None => container(Picture::new(Icon::Downloads, look::ICON_DOWNLOAD, scale))
            .center_y(Fill)
            .into(),
    };
    let face = crate::animate::button(
        paint,
        button(face)
            .height(look::TARGET)
            .padding(iced::Padding {
                left: look::DOWNLOADS_PADDING,
                right: look::DOWNLOADS_PADDING,
                bottom: line_room(bar),
                top: 0.0,
            })
            .on_press(press),
        paint.button(),
        true,
    );
    let mut stack = Stack::new().push(face);
    if bar.running {
        stack = stack.push(
            container(line(paint, bar.fraction))
                .height(Fill)
                .align_bottom(Fill)
                .padding(iced::Padding {
                    left: look::DOWNLOADS_LINE_INSET,
                    right: look::DOWNLOADS_LINE_INSET,
                    bottom: look::DOWNLOADS_LINE_BOTTOM,
                    top: 0.0,
                }),
        );
    }
    ring(paint, container(stack).id(Id::new(BUTTON_ID)), focused).into()
}

/// The buttons of one row, each with its ring if it has the keyboard. `first` is the number of
/// the row's first button among the screen's stops.
fn row_buttons<'a, M: Clone + 'static>(
    paint: Paint,
    screen: &Screen,
    row_at: usize,
    first: usize,
    focus: Option<usize>,
    press: fn(usize) -> M,
    id_of: fn(usize) -> Id,
) -> Element<'a, M> {
    let view = &screen.rows[row_at];
    row(view.buttons.iter().enumerate().map(|(button_at, action)| {
        let stop = first + button_at;
        ring(
            paint,
            container(crate::animate::button(
                paint,
                button(text(action.label()).size(look::SMALL_TEXT))
                    .height(look::TARGET)
                    .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                    .on_press(press(stop)),
                paint.button(),
                true,
            ))
            .id(id_of(stop)),
            focus == Some(stop),
        )
        .into()
    }))
    .spacing(look::GAP)
    .wrap()
    .into()
}

/// The rows of a list of downloads and the buttons after them.
fn list<'a, M: Clone + 'static>(
    paint: Paint,
    screen: &Screen,
    focus: Option<usize>,
    press: fn(usize) -> M,
    id_of: fn(usize) -> Id,
) -> Element<'a, M> {
    let mut body = column![].spacing(look::GAP * 2.0).width(Fill);
    if let Some(empty) = screen.empty_words() {
        body = body.push(text(empty).size(look::TEXT));
    }
    let mut first = 0;
    for (row_at, view) in screen.rows.iter().enumerate() {
        let mut entry = column![
            text(view.name.clone()).size(look::TEXT).font(fonts::BOLD),
            text(view.description()).size(look::SMALL_TEXT),
        ]
        .spacing(look::LINE_GAP)
        .width(Fill);
        if let Some(fraction) = view.fraction {
            entry = entry.push(line(paint, Some(fraction)));
        }
        entry = entry.push(row_buttons(
            paint, screen, row_at, first, focus, press, id_of,
        ));
        first += view.buttons.len();
        body = body.push(entry);
    }
    let mut foot = Vec::new();
    for stop in screen.stops().into_iter().skip(first) {
        let at = first;
        first += 1;
        foot.push(Element::from(ring(
            paint,
            container(crate::animate::button(
                paint,
                button(
                    text(match stop {
                        Stop::ShowAll => words::SHOW_ALL,
                        _ => words::CLEAR,
                    })
                    .size(look::SMALL_TEXT),
                )
                .height(look::TARGET)
                .padding([look::BUTTON_PADDING, look::BUTTON_SIDE])
                .on_press(press(at)),
                paint.button(),
                true,
            ))
            .id(id_of(at)),
            focus == Some(at),
        )));
    }
    tap::area(body.push(row(foot).spacing(look::GAP).wrap()), None).into()
}

/// The panel that hangs from the button: the last five and the way to all of them (rule DL6).
pub fn panel<'a, M: Clone + 'static>(
    paint: Paint,
    screen: &Screen,
    focus: Option<usize>,
    press: fn(usize) -> M,
) -> Element<'a, M> {
    container(
        scrollable(
            column![
                text(screen.heading()).size(look::TEXT).font(fonts::BOLD),
                list(paint, screen, focus, press, panel_stop_id),
            ]
            .spacing(look::GAP * 2.0)
            .width(Fill),
        )
        .height(Length::Shrink),
    )
    .padding(look::PANEL_PADDING)
    .width(PANEL_WIDTH)
    .max_height(look::PANEL_MAX_HEIGHT)
    .style(paint.panel())
    .id(Id::new(PANEL_ID))
    .into()
}

/// The page `about:downloads` (rule DL7): every row, with the same buttons, and a note under
/// "Clear the list" that says what it does not do.
pub fn page<'a, M: Clone + 'static>(
    paint: Paint,
    screen: &Screen,
    focus: Option<usize>,
    press: fn(usize) -> M,
    rows: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut body = column![
        text(screen.heading()).size(look::HEADING).font(fonts::BOLD),
        list(paint, screen, focus, press, page_stop_id),
    ]
    .spacing(look::GAP * 2.0);
    if !screen.rows.is_empty() {
        body = body.push(text(words::CLEAR_NOTE).size(look::SMALL_TEXT));
    }
    if let Some(rows) = rows {
        let page = container(
            container(body)
                .max_width(look::PAGE_COLUMN)
                .id(Id::new(PAGE_ID)),
        )
        .padding(look::PAGE_PADDING)
        .width(Fill);
        return sidebar_view::narrow_page(MAIN_ID, rows, page);
    }
    container(
        container(repainted(scrollable(body).id(MAIN_ID)))
            .max_width(look::PAGE_COLUMN)
            .id(Id::new(PAGE_ID)),
    )
    .padding(look::PAGE_PADDING)
    .width(Fill)
    .height(Fill)
    .into()
}

/// The parts whose place is asked for, each with the id it has in Iced.
pub fn wanted(state: &crate::access::State) -> Vec<(Id, crate::access::Part)> {
    use crate::access::Part;
    let mut parts = Vec::new();
    if let Some(bar) = &state.downloads {
        parts.push((Id::new(BUTTON_ID), Part::Downloads));
        if let Some(screen) = &bar.panel {
            parts.push((Id::new(PANEL_ID), Part::DownloadsPanel));
            for index in 0..screen.stops().len() {
                parts.push((panel_stop_id(index), Part::DownloadsPanelStop(index)));
            }
        }
    }
    if let Some(screen) = &state.downloads_page {
        parts.push((Id::new(PAGE_ID), Part::DownloadsPage));
        for index in 0..screen.stops().len() {
            parts.push((page_stop_id(index), Part::DownloadsPageStop(index)));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(running: bool, failed: bool, fraction: Option<f32>) -> Bar {
        Bar {
            name: String::new(),
            fraction,
            failed,
            running,
            panel: None,
        }
    }

    #[test]
    fn only_a_running_download_keeps_room_for_the_line() {
        assert_eq!(line_room(&bar(false, false, None)), 0.0);
        assert_eq!(line_room(&bar(false, true, None)), 0.0);
        assert!(line_room(&bar(true, false, None)) > 0.0);
    }

    /// Rule D12 of the address field: in a narrow window the words of the button go first, and
    /// the share and the mark of a failure stay.
    #[test]
    fn a_narrow_button_keeps_the_share_and_the_mark() {
        for (running, failed, fraction, words) in [
            (true, false, Some(0.45), Some("45%")),
            (true, false, None, Some("…")),
            (false, true, None, Some("!")),
            (true, true, Some(0.45), Some("45%")),
            (false, false, None, None),
        ] {
            assert_eq!(
                narrow_words(&bar(running, failed, fraction)).as_deref(),
                words
            );
        }
    }
}
