// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the downloads button, its panel and `about:downloads` show and say, as data (rules DL5
//! to DL8 of `docs/design/ux/downloads.md`): the rows, their words, and the stops of the
//! keyboard. The window draws it (`download_view.rs`) and describes it (`access.rs`) from the
//! same value, so that what is drawn and what is said are one thing.

use crate::download::Action;
use crate::download_list::List;
use crate::strings::downloads as words;

/// One row, as it is drawn and described.
#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    /// The number of the row in the list.
    pub id: u64,
    pub name: String,
    /// `From example.org`.
    pub from: String,
    /// The state in words (rule DL6).
    pub state: String,
    /// How far it is, while it runs and the total is known.
    pub fraction: Option<f32>,
    pub buttons: Vec<Action>,
}

impl RowView {
    /// The name of one of the row's buttons for a screen reader: what it does, and to which file.
    pub fn button_name(&self, action: Action) -> String {
        words::fill(
            words::BUTTON_OF,
            &[("action", action.label()), ("name", &self.name)],
        )
    }

    /// What is said of the row as a whole: the state and where it came from.
    pub fn description(&self) -> String {
        format!("{}. {}", self.state, self.from)
    }
}

/// A place of the keyboard in a list of downloads, in the order of Tab (rule DL8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stop {
    /// Button `button` of row `row` (a place in [`Screen::rows`]).
    Row { row: usize, button: usize },
    /// "Show all downloads", on the panel.
    ShowAll,
    /// "Clear the list".
    Clear,
}

/// The rows of the panel, or of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub rows: Vec<RowView>,
    /// More rows than the panel shows: only for the panel.
    pub more: bool,
    /// The panel: it has "Show all downloads".
    pub panel: bool,
}

impl Screen {
    /// The rows of the panel (the most recent, rule DL6).
    pub fn panel(list: &List) -> Screen {
        Screen {
            rows: list.recent().map(row_of).collect(),
            more: list.len() > crate::download_list::PANEL_ROWS,
            panel: true,
        }
    }

    /// The rows of the page (rule DL7): all of them.
    pub fn page(list: &List) -> Screen {
        Screen {
            rows: list.all().map(row_of).collect(),
            more: false,
            panel: false,
        }
    }

    /// The heading, which is also the tab's name and the panel's.
    pub fn heading(&self) -> &'static str {
        words::TITLE
    }

    /// The sentence that stands where the rows would be, if there are none.
    pub fn empty_words(&self) -> Option<&'static str> {
        self.rows.is_empty().then_some(words::EMPTY)
    }

    /// Every stop of the keyboard, in the order of Tab: the buttons of each row, then "Show all
    /// downloads" (the panel), then "Clear the list".
    pub fn stops(&self) -> Vec<Stop> {
        let mut stops = Vec::new();
        for (row, view) in self.rows.iter().enumerate() {
            for button in 0..view.buttons.len() {
                stops.push(Stop::Row { row, button });
            }
        }
        if self.panel {
            stops.push(Stop::ShowAll);
        }
        if !self.rows.is_empty() {
            stops.push(Stop::Clear);
        }
        stops
    }

    /// The row and the action of a stop, if it is one of a row's buttons.
    pub fn action_of(&self, stop: Stop) -> Option<(u64, Action)> {
        match stop {
            Stop::Row { row, button } => {
                let view = self.rows.get(row)?;
                Some((view.id, *view.buttons.get(button)?))
            },
            Stop::ShowAll | Stop::Clear => None,
        }
    }

    /// The name of a stop for a screen reader.
    pub fn name_of(&self, stop: Stop) -> String {
        match stop {
            Stop::Row { row, button } => match self.rows.get(row) {
                Some(view) => match view.buttons.get(button) {
                    Some(action) => view.button_name(*action),
                    None => String::new(),
                },
                None => String::new(),
            },
            Stop::ShowAll => words::SHOW_ALL.to_string(),
            Stop::Clear => words::CLEAR.to_string(),
        }
    }
}

/// What the window shows of the downloads in its toolbar (rule DL5), and in the panel while it
/// is open (rule DL6): there is one from the first download of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    /// The name of the button for a screen reader.
    pub name: String,
    /// How far the running downloads are, together, if every one of them knows its total.
    pub fraction: Option<f32>,
    /// The last download to end did not finish: the button has a dot (by shape, not by colour
    /// alone, rule DL5).
    pub failed: bool,
    /// Whether a download is going now.
    pub running: bool,
    pub panel: Option<Screen>,
}

impl Bar {
    /// The button and its panel, or nothing before the window's first download.
    pub fn of(list: &List, panel_open: bool) -> Option<Bar> {
        list.button_shown().then(|| Bar {
            name: list.button_name(),
            fraction: list.fraction(),
            failed: list.failed_last(),
            running: list.running() > 0,
            panel: panel_open.then(|| Screen::panel(list)),
        })
    }
}

fn row_of(entry: &crate::download::Entry) -> RowView {
    RowView {
        id: entry.id,
        name: entry.name.clone(),
        from: if entry.host.is_empty() {
            String::new()
        } else {
            words::fill(words::FROM, &[("host", &entry.host)])
        },
        state: entry.state_words(),
        fraction: if entry.is_running() {
            entry.fraction()
        } else {
            None
        },
        buttons: entry.actions(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::{Entry, State};

    fn entry(name: &str, state: State) -> Entry {
        Entry {
            id: 0,
            name: name.to_string(),
            folder: "/tmp".to_string(),
            url: format!("https://example.org/{name}"),
            ask_url: String::new(),
            host: "example.org".to_string(),
            state,
            received: 10,
            total: Some(100),
            accepts_ranges: true,
            validator: Some("\"v\"".to_string()),
            referrer: None,
            repeatable: true,
            started: 0,
        }
    }

    #[test]
    fn the_panel_has_the_last_five_and_a_way_to_all_of_them() {
        let mut list = List::in_memory();
        for number in 0..7 {
            list.add(entry(&format!("{number}.zip"), State::Finished));
        }
        let panel = Screen::panel(&list);
        assert_eq!(panel.rows.len(), 5);
        assert!(panel.more);
        assert_eq!(panel.rows[0].name, "6.zip");
        assert_eq!(Screen::page(&list).rows.len(), 7);
        let stops = panel.stops();
        // Three buttons for each finished row, then "Show all downloads" and "Clear the list".
        assert_eq!(stops.len(), 5 * 3 + 2);
        assert_eq!(stops[stops.len() - 2], Stop::ShowAll);
        assert_eq!(stops[stops.len() - 1], Stop::Clear);
        assert_eq!(panel.name_of(Stop::ShowAll), "Show all downloads");
        assert_eq!(
            panel.name_of(Stop::Row { row: 0, button: 2 }),
            "Remove from the list: 6.zip"
        );
        assert_eq!(
            panel.action_of(Stop::Row { row: 1, button: 0 }),
            Some((6, Action::Open))
        );
        assert!(
            Screen::page(&list)
                .stops()
                .iter()
                .all(|stop| *stop != Stop::ShowAll)
        );
    }

    #[test]
    fn an_empty_list_says_so_and_has_no_stops() {
        let list = List::in_memory();
        let page = Screen::page(&list);
        assert_eq!(page.empty_words(), Some("Nothing has been downloaded."));
        assert!(page.stops().is_empty());
        assert_eq!(Screen::panel(&list).stops(), vec![Stop::ShowAll]);
    }

    #[test]
    fn a_running_row_has_its_fraction_and_says_where_it_came_from() {
        let mut list = List::in_memory();
        list.add(entry("a.zip", State::Running));
        let page = Screen::page(&list);
        assert_eq!(page.rows[0].fraction, Some(0.1));
        assert_eq!(page.rows[0].from, "From example.org");
        assert_eq!(
            page.rows[0].description(),
            "10 B of 100 B. From example.org"
        );
    }
}
