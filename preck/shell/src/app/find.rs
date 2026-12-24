// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window does with the find bar (`docs/design/ux/find-and-zoom.md`, rules FP1 to FP9):
//! opening it, typing into it, stepping through the matches, closing it, and drawing it.
//!
//! The bar as a machine ([`crate::find::bar::Bar`]) and the script that searches the page
//! ([`crate::find::script`]) have no window in them. This file is the glue: it sends the machine's
//! questions to the engine, gives the machine the answers, keeps the keyboard where the rules say,
//! and draws the row between the line and the page.

use super::*;
use crate::find::{Ask, Facts};
use crate::find::bar::Bar;
use crate::find_row::find_row;

/// The id of the text field in Iced, so that the keyboard can be given to it.
pub(super) const FIELD_ID: &str = "find-field";
/// The id of the row, for the place the tree reports.
const BAR_ID: &str = "find-bar";

/// What the window keeps of the find bar.
#[derive(Default)]
pub(super) struct FindState {
    pub(super) bar: Bar,
    /// The tab and the page it showed when the bar was opened, without the part after `#`. The
    /// bar belongs to the window, not to a tab (rule FP8): it closes when another tab is shown
    /// and when the tab goes to another document.
    at: Option<(TabId, Option<String>)>,
}

/// The address without what comes after a `#`: a jump inside the page is the same document.
fn without_fragment(address: &Option<String>) -> Option<String> {
    address
        .as_deref()
        .map(|address| address.split('#').next().unwrap_or(address).to_owned())
}

impl App {
    /// Whether the page that is shown is one the engine can search: a page of the web, and not
    /// one of the window's own pages, which Iced draws and the engine knows nothing of.
    pub(super) fn page_can_be_searched(&self) -> bool {
        self.engine.is_some() && self.tabs.active().content == Content::Web && self.ours().is_none()
    }

    /// Sends a question of the bar to the engine, if there is one.
    fn find_ask(&self, ask: Option<Ask>) {
        if let (Some(ask), Some(engine)) = (ask, &self.engine) {
            engine.find(&ask);
        }
    }

    /// Remembers which page the bar was opened on (rule FP8).
    fn find_remember_page(&mut self) {
        let tab = self.tabs.active();
        self.find.at = Some((tab.id, without_fragment(&tab.page.url)));
    }

    /// Ctrl+F (rule FP1): the bar opens, with the keyboard in its field and the text of the last
    /// time selected; if it is open already, the keyboard goes to the field.
    pub(super) fn find_open(&mut self) -> Task<Message> {
        if !self.page_can_be_searched() {
            return Task::none();
        }
        self.site.close_panel();
        if !self.find.bar.is_open() {
            let ask = self.find.bar.open();
            self.find_ask(ask);
            self.find_remember_page();
        }
        self.set_focus(Focus::Find)
    }

    /// The next match or the previous one (rule FP5). With the bar closed it opens, and the
    /// keyboard goes to its field; with it open the keyboard stays where it is.
    pub(super) fn find_step(&mut self, forward: bool) -> Task<Message> {
        if !self.page_can_be_searched() {
            return Task::none();
        }
        let was_open = self.find.bar.is_open();
        let ask = self.find.bar.step(forward);
        self.find_ask(ask);
        if was_open {
            return Task::none();
        }
        self.site.close_panel();
        self.find_remember_page();
        self.set_focus(Focus::Find)
    }

    /// Closes the bar, and the keyboard goes to the page (rule FP6). The match stays selected.
    pub(super) fn find_close(&mut self) -> Task<Message> {
        if !self.find.bar.is_open() {
            return Task::none();
        }
        self.find.bar.close();
        self.find.at = None;
        if matches!(
            self.focus,
            Focus::Find |
                Focus::Button(Command::FindPrevious | Command::FindNext | Command::FindClose)
        ) {
            self.set_focus(Focus::Page)
        } else {
            Task::none()
        }
    }

    /// The text of the field was changed: the page is searched again, from the top (rule FP5).
    pub(super) fn find_edited(&mut self, text: String) -> Task<Message> {
        let ask = self.find.bar.edit(text);
        self.find_ask(ask);
        Task::none()
    }

    /// The keys that the field of the bar has for itself (rules FP5 and FP6): Enter goes to the
    /// next match, Shift+Enter to the previous, and Escape closes the bar.
    pub(super) fn find_key(&mut self, shortcut: Shortcut) -> Option<Task<Message>> {
        if self.focus != Focus::Find || shortcut.ctrl || shortcut.alt {
            return None;
        }
        match (shortcut.shift, shortcut.key) {
            (false, Key::Enter) => Some(self.find_step(true)),
            (true, Key::Enter) => Some(self.find_step(false)),
            (false, Key::Escape) => Some(self.find_close()),
            _ => None,
        }
    }

    /// Whether Iced's field has the keyboard now, after a click: the window's own idea of where
    /// the keyboard is follows (as for the address field).
    pub(super) fn find_probe(&self) -> Task<Message> {
        if self.find.bar.is_open() {
            operation::is_focused(FIELD_ID).map(Message::FindFocused)
        } else {
            Task::none()
        }
    }

    /// The answer to [`App::find_probe`].
    pub(super) fn find_focused(&mut self, focused: bool) {
        if focused && self.find.bar.is_open() {
            self.site.close_panel();
            self.focus = Focus::Find;
        } else if !focused && self.focus == Focus::Find {
            self.focus = Focus::Page;
        }
    }

    /// Takes what the page answered, and closes the bar when the tab shows another tab or another
    /// document (rule FP8). Called after every message.
    pub(super) fn find_follow(&mut self) {
        if let Some(engine) = &self.engine {
            for (id, answer) in engine.take_found() {
                self.find.bar.arrived(id, answer);
            }
        }
        if !self.find.bar.is_open() {
            return;
        }
        let tab = self.tabs.active();
        let now = (tab.id, without_fragment(&tab.page.url));
        if self.find.at.as_ref() != Some(&now) {
            self.find.bar.close();
            self.find.at = None;
        }
    }

    /// The parts of the bar whose place the tree reports, with the id each has in Iced.
    pub(super) fn find_parts(&self, state: &access::State) -> Vec<(widget::Id, Part)> {
        let mut parts = Vec::new();
        if state.find.is_some() {
            parts.push((widget::Id::new(BAR_ID), Part::Find));
            parts.push((widget::Id::new(FIELD_ID), Part::FindField));
            for command in [Command::FindPrevious, Command::FindNext, Command::FindClose] {
                parts.push((widget::Id::new(command.name()), Part::FindButton(command)));
            }
        }
        if state.zoom.is_some() {
            parts.push((widget::Id::new(super::zoom::INDICATOR_ID), Part::Zoom));
        }
        parts
    }

    /// The row between the line and the page, while the bar is open (rules FP2 and FP3): the
    /// field, the count and the three buttons.
    pub(super) fn find_row<'a>(&'a self, state: &access::State) -> Option<Element<'a, Message>> {
        let facts = state.find.as_ref()?;
        Some(bar(self.paint, facts, state.focus, |command| {
            state.enabled(command)
        }))
    }
}

/// The bar itself: the field, the count and the three buttons on a panel.
fn bar(
    paint: Paint,
    facts: &Facts,
    focus: Focus,
    enabled: impl Fn(Command) -> bool,
) -> Element<'static, Message> {
    let field = field_ring(
        paint,
        text_input(strings::find::PLACEHOLDER, &facts.query)
            .id(widget::Id::new(FIELD_ID))
            .on_input(Message::FindEdited)
            .size(look::TEXT)
            .padding(look::GAP)
            .style(paint.field()),
        focus == Focus::Find,
    )
    .width(Fill);
    let count = text(facts.count.clone()).size(look::TEXT).width(Fill);
    let buttons = [Command::FindPrevious, Command::FindNext, Command::FindClose].map(|command| {
        command_button(
            paint,
            command,
            enabled(command),
            focus == Focus::Button(command),
        )
    });
    container(find_row(field, count, buttons))
        .padding(look::PANEL_PADDING)
        .width(Fill)
        .style(paint.panel())
        .id(widget::Id::new(BAR_ID))
        .into()
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use iced::advanced::widget::Tree;
    use iced::advanced::{Layout, layout};
    use iced::{Pixels, Rectangle};
    use iced_tiny_skia::graphics::text::font_system;

    use super::*;
    use crate::look::{Colours, Scheme, System, Variant};

    /// The largest text size of the setting "Text size of the browser's own windows", 200%.
    const LARGEST_TEXT: f32 = 2.0;

    /// Where the field, the count, Previous, Next and Close are in a window of this width.
    fn rectangles(width: f32) -> [Rectangle; 5] {
        font_system()
            .write()
            .expect("the fonts")
            .load_font(Cow::Borrowed(fonts::REGULAR_BYTES));
        let paint = Paint::new(Colours::new(
            Scheme::Fjord,
            Variant::Light,
            &System::default(),
        ));
        let facts = Facts {
            query: "a word".to_owned(),
            count: "No matches".to_owned(),
        };
        let mut shown = bar(paint, &facts, Focus::Find, |_| true);
        let renderer = iced::Renderer::new(fonts::REGULAR, Pixels(look::TEXT));
        let mut tree = Tree::new(&shown);
        let limits = layout::Limits::new(Size::ZERO, Size::new(width, 600.0));
        let node = shown.as_widget_mut().layout(&mut tree, &renderer, &limits);
        // The panel, then the row on it, then the five parts.
        let row = Layout::new(&node).children().next().expect("the row");
        let parts: Vec<Rectangle> = row.children().map(|part| part.bounds()).collect();
        parts.try_into().expect("five parts")
    }

    /// Issue #1144: at every width the window allows, at every text size, the three buttons are
    /// inside the window, as large as in a wide one, and on nothing else.
    #[test]
    fn the_buttons_of_the_find_bar_are_whole_at_every_width_of_the_window() {
        let wide = rectangles(1200.0);
        assert!(wide[2].width > 60.0, "the words are measured: {wide:?}");
        let narrowest = (look::WINDOW_MIN_WIDTH / LARGEST_TEXT) as u32;
        for width in narrowest..=1200 {
            let width = width as f32;
            let parts = rectangles(width);
            for (index, part) in parts.iter().enumerate() {
                assert!(
                    part.x >= 0.0 && part.x + part.width <= width,
                    "part {index} is outside a window of {width}: {parts:?}"
                );
                for other in &parts[index + 1..] {
                    assert!(
                        part.intersection(other).is_none_or(|both| both.area() < 0.5),
                        "two parts lie on each other at {width}: {parts:?}"
                    );
                }
            }
            for button in 2..5 {
                assert_eq!(
                    parts[button].size(),
                    wide[button].size(),
                    "a button is squeezed at {width}"
                );
            }
            let beside = parts[2..]
                .iter()
                .filter(|button| (button.center_y() - parts[0].center_y()).abs() < 0.5)
                .count();
            assert!(
                beside == 0 || beside == 3,
                "the buttons are split at {width}: {parts:?}"
            );
            assert!(
                parts[0].width >= look::FIND_FIELD_LEAST,
                "the field is gone at {width}: {parts:?}"
            );
        }
    }

    /// In a wide window everything is in one line and as wide as it was; at 600 the field has
    /// given way; in the narrowest window the buttons are under the field.
    #[test]
    fn the_field_gives_way_before_the_buttons_go_under_it() {
        let in_line = |parts: &[Rectangle; 5]| {
            parts
                .iter()
                .all(|part| (part.center_y() - parts[0].center_y()).abs() < 0.5)
        };
        let wide = rectangles(1200.0);
        assert!(in_line(&wide), "{wide:?}");
        assert_eq!(wide[0].width, look::FIND_FIELD_WIDTH);
        assert_eq!(wide[1].width, look::FIND_COUNT_WIDTH);

        let six_hundred = rectangles(600.0);
        assert!(in_line(&six_hundred), "{six_hundred:?}");
        assert!(six_hundred[0].width < look::FIND_FIELD_WIDTH);
        assert_eq!(six_hundred[1].width, look::FIND_COUNT_WIDTH);

        let narrow = rectangles(look::WINDOW_MIN_WIDTH);
        assert!(!in_line(&narrow), "{narrow:?}");
        assert!(narrow[2].y >= narrow[0].y + narrow[0].height, "{narrow:?}");
    }

    #[test]
    fn the_window_is_not_made_narrower_than_the_find_bar_holds() {
        let settings = crate::app::window_settings(1100, 800, false);
        assert_eq!(
            settings.min_size,
            Some(Size::new(look::WINDOW_MIN_WIDTH, look::WINDOW_MIN_HEIGHT))
        );
    }
}
