// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the downloads button, its panel and `about:downloads` show and say, as data (rules DL5
//! to DL8 of `docs/design/ux/downloads.md`): the rows, their words, and the stops of the
//! keyboard. The window draws it (`download_view.rs`) and describes it (`access.rs`) from the
//! same value, so that what is drawn and what is said are one thing.

use std::ops::Range;

use jiff::tz::TimeZone;

use crate::download::{Action, State};
use crate::download_list::List;
use crate::history::page::day_at;
use crate::strings::downloads as words;

/// One row, as it is drawn and described.
#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    /// The number of the row in the list.
    pub id: u64,
    pub name: String,
    /// `From example.org`.
    pub from: String,
    /// The host alone, as the row draws it.
    pub host: String,
    /// The state in words (rule DL6).
    pub state: String,
    /// How far it is, while it runs or is paused and the total is known.
    pub fraction: Option<f32>,
    /// About how many seconds a running one still takes, if that can be said.
    pub left: Option<u64>,
    /// Running, paused or waiting for an answer: it stands under "In progress".
    pub active: bool,
    /// When the row was added (`Entry::started`).
    pub started: u64,
    /// What can be done with the file, in the order of the row. "Remove from the list" is in
    /// the menu behind the three dots.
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
        match self.left {
            Some(left) => format!("{}, {}. {}", self.state, left_words(left), self.from),
            None => format!("{}. {}", self.state, self.from),
        }
    }

    /// The line under the name as it is drawn: the site, the state and the time it still takes.
    pub fn detail(&self) -> String {
        let left = self.left.map(left_words).unwrap_or_default();
        [self.host.as_str(), self.state.as_str(), left.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// "about 20 seconds left". Rounded, so that the words do not change with every byte.
pub fn left_words(seconds: u64) -> String {
    let counted = |said: &str, count: u64| words::fill(said, &[("count", &count.to_string())]);
    if seconds < 58 {
        return counted(words::LEFT_SECONDS, seconds.div_ceil(5).max(1) * 5);
    }
    match (seconds + 30) / 60 {
        1 => words::LEFT_MINUTE.to_string(),
        minutes if minutes < 60 => counted(words::LEFT_MINUTES, minutes),
        minutes => match (minutes + 30) / 60 {
            1 => words::LEFT_HOUR.to_string(),
            hours => counted(words::LEFT_HOURS, hours),
        },
    }
}

/// A place of the keyboard in a list of downloads, in the order of Tab (rule DL8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stop {
    /// The search field of the page.
    Search,
    /// "Open folder", on the page.
    OpenFolder,
    /// Button `button` of row `row` (a place in [`Screen::rows`]).
    Row { row: usize, button: usize },
    /// The three dots of a row.
    More { row: usize },
    /// "Show all downloads", on the panel.
    ShowAll,
    /// "Clear the list".
    Clear,
}

/// A stop by what it does, and not by its place, which changes when the list or the menu does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Press {
    Search,
    Clear,
    OpenFolder,
    ShowAll,
    /// The three dots of the row with this number.
    More(u64),
    /// A button of the row with this number.
    Row(u64, Action),
}

impl Press {
    /// The row that a control belongs to, if it is one of a row's.
    fn row(self) -> Option<u64> {
        match self {
            Press::More(id) | Press::Row(id, _) => Some(id),
            _ => None,
        }
    }

    /// The first button of a row that is not finished: the one is in the other's place as the
    /// transfer goes on.
    fn starts_or_stops(self) -> bool {
        matches!(
            self,
            Press::Row(
                _,
                Action::Save | Action::Pause | Action::Resume | Action::Retry
            )
        )
    }
}

/// A heading of the page and the rows under it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub heading: String,
    /// The places of its rows in [`Screen::rows`].
    pub rows: Range<usize>,
}

/// The rows of the panel, or of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub rows: Vec<RowView>,
    /// More rows than the panel shows: only for the panel.
    pub more: bool,
    /// The panel: it has "Show all downloads".
    pub panel: bool,
    /// How many rows the list has, whether or not they are shown here.
    pub total: usize,
    /// What the search field of the page holds.
    pub search: String,
    /// The row whose menu is open.
    pub menu: Option<u64>,
    /// The headings of the page ([`Screen::arranged`]); the panel has none.
    pub groups: Vec<Group>,
}

impl Screen {
    /// The rows of the panel (the most recent, rule DL6).
    pub fn panel(list: &List) -> Screen {
        Screen {
            rows: list.recent().map(row_of).collect(),
            more: list.len() > crate::download_list::PANEL_ROWS,
            panel: true,
            total: list.len(),
            search: String::new(),
            menu: None,
            groups: Vec::new(),
        }
    }

    /// The rows of the page (rule DL7): all of them.
    pub fn page(list: &List) -> Screen {
        Screen {
            rows: list.all().map(row_of).collect(),
            more: false,
            panel: false,
            total: list.len(),
            search: String::new(),
            menu: None,
            groups: Vec::new(),
        }
    }

    /// The page as it is drawn: the rows that have every word of `search` in their name or
    /// site, what is in progress first, and then the days, each with its heading.
    pub fn arranged(mut self, search: &str, zone: &TimeZone, now: u64) -> Screen {
        self.search = search.to_owned();
        let wanted: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
        self.rows.retain(|row| {
            let text = format!("{} {}", row.name, row.host).to_lowercase();
            wanted.iter().all(|word| text.contains(word))
        });
        // Stable: within each the newest stays first.
        self.rows.sort_by_key(|row| !row.active);
        self.groups.clear();
        for (at, row) in self.rows.iter().enumerate() {
            let heading = if row.active {
                words::IN_PROGRESS.to_string()
            } else if row.started == 0 {
                words::EARLIER.to_string()
            } else {
                day_at(zone, now, row.started).heading
            };
            match self.groups.last_mut() {
                Some(group) if group.heading == heading => group.rows.end = at + 1,
                _ => self.groups.push(Group {
                    heading,
                    rows: at..at + 1,
                }),
            }
        }
        self
    }

    /// Gives each row the time it still takes, which `seconds` knows by its number. The panel
    /// says none.
    pub fn time_left(&mut self, seconds: impl Fn(u64) -> Option<u64>) {
        if self.panel {
            return;
        }
        for row in &mut self.rows {
            row.left = seconds(row.id);
        }
    }

    /// The heading, which is also the tab's name and the panel's.
    pub fn heading(&self) -> &'static str {
        words::TITLE
    }

    /// The sentence that stands where the rows would be, if there are none.
    pub fn empty_words(&self) -> Option<&'static str> {
        self.rows.is_empty().then_some(if self.total == 0 {
            words::EMPTY
        } else {
            words::NO_MATCH
        })
    }

    /// The stops of one row: its buttons, the three dots, and what their menu holds while it
    /// is open.
    pub fn row_stops(&self, row: usize) -> Vec<Stop> {
        let Some(view) = self.rows.get(row) else {
            return Vec::new();
        };
        let mut stops = Vec::new();
        let mut remove = None;
        for (button, action) in view.buttons.iter().enumerate() {
            if *action == Action::Remove {
                remove = Some(button);
            } else {
                stops.push(Stop::Row { row, button });
            }
        }
        if let Some(button) = remove {
            stops.push(Stop::More { row });
            if self.menu == Some(view.id) {
                stops.push(Stop::Row { row, button });
            }
        }
        stops
    }

    /// Every stop of the keyboard, in the order of Tab. On the page: the search field, the
    /// buttons of the head, then the rows. On the panel: the rows, then "Show all downloads"
    /// and "Clear the list".
    pub fn stops(&self) -> Vec<Stop> {
        let mut stops = Vec::new();
        if !self.panel {
            stops.push(Stop::Search);
            if self.total > 0 {
                stops.push(Stop::Clear);
            }
            stops.push(Stop::OpenFolder);
        }
        for row in 0..self.rows.len() {
            stops.extend(self.row_stops(row));
        }
        if self.panel {
            stops.push(Stop::ShowAll);
            if self.total > 0 {
                stops.push(Stop::Clear);
            }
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
            _ => None,
        }
    }

    /// What a stop does.
    fn press_for(&self, stop: Stop) -> Option<Press> {
        match stop {
            Stop::Search => Some(Press::Search),
            Stop::Clear => Some(Press::Clear),
            Stop::OpenFolder => Some(Press::OpenFolder),
            Stop::ShowAll => Some(Press::ShowAll),
            Stop::More { row } => self.rows.get(row).map(|view| Press::More(view.id)),
            Stop::Row { .. } => self
                .action_of(stop)
                .map(|(id, action)| Press::Row(id, action)),
        }
    }

    /// What the stop with this number does.
    pub fn press_of(&self, index: usize) -> Option<Press> {
        self.press_for(*self.stops().get(index)?)
    }

    /// The number of the stop that does this, if it is there.
    pub fn index_of(&self, press: Press) -> Option<usize> {
        self.stops()
            .iter()
            .position(|stop| self.press_for(*stop) == Some(press))
    }

    /// Where the keyboard is here, when it was on stop `index` of `before`, the same list
    /// before it changed. It stays on the control of the same download. If that control has
    /// gone, it is on one of the same row: the one that starts and stops the transfer for its
    /// like, else the three dots, which only open the menu (the one next to what was in the
    /// menu), else the row's first.
    /// With the row gone it is on a control that acts on no file: the search field, or "Show
    /// all downloads" on the panel.
    pub fn follow(&self, before: &Screen, index: usize) -> usize {
        let safe = if self.panel {
            Press::ShowAll
        } else {
            Press::Search
        };
        let safe = self.index_of(safe).unwrap_or(0);
        let Some(press) = before.press_of(index) else {
            return safe;
        };
        if let Some(at) = self.index_of(press) {
            return at;
        }
        let Some(id) = press.row() else {
            return safe;
        };
        let row = self.presses_of(id);
        if press.starts_or_stops() &&
            let Some(&(at, _)) = row.iter().find(|(_, other)| other.starts_or_stops())
        {
            return at;
        }
        self.index_of(Press::More(id))
            .or_else(|| row.first().map(|&(at, _)| at))
            .unwrap_or(safe)
    }

    /// The controls of the row with this number, each with the number of its stop.
    fn presses_of(&self, id: u64) -> Vec<(usize, Press)> {
        self.stops()
            .iter()
            .enumerate()
            .filter_map(|(at, stop)| Some((at, self.press_for(*stop)?)))
            .filter(|(_, press)| press.row() == Some(id))
            .collect()
    }

    /// What becomes of the open menu when the keyboard goes to the stop with this number:
    /// `None` if nothing changes (there is none, or the stop is its dots or in it), and else
    /// the number of the same control once the menu is closed.
    pub fn leave_menu(&self, index: usize) -> Option<usize> {
        let menu = self.menu?;
        let press = self.press_of(index);
        if press == Some(Press::More(menu)) || press == Some(Press::Row(menu, Action::Remove)) {
            return None;
        }
        let closed = Screen {
            menu: None,
            ..self.clone()
        };
        Some(
            press
                .and_then(|press| closed.index_of(press))
                .unwrap_or(index),
        )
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
            Stop::More { row } => self.rows.get(row).map_or_else(String::new, |view| {
                words::fill(words::MORE, &[("name", &view.name)])
            }),
            Stop::Search => words::SEARCH_LABEL.to_string(),
            Stop::OpenFolder => words::OPEN_FOLDER.to_string(),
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
        host: entry.host.clone(),
        state: entry.state_words(),
        fraction: if entry.is_running() || entry.state == State::Paused {
            entry.fraction()
        } else {
            None
        },
        left: None,
        active: matches!(entry.state, State::Running | State::Paused | State::Waiting),
        started: entry.started,
        buttons: entry.actions(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::Entry;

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
        // "Open", "Show in folder" and the three dots for each finished row, then "Show all
        // downloads" and "Clear the list".
        assert_eq!(stops.len(), 5 * 3 + 2);
        assert_eq!(stops[2], Stop::More { row: 0 });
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
    fn an_empty_list_says_so_and_has_no_row_to_stop_at() {
        let list = List::in_memory();
        let page = Screen::page(&list);
        assert_eq!(page.empty_words(), Some("Nothing has been downloaded."));
        assert_eq!(page.stops(), vec![Stop::Search, Stop::OpenFolder]);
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

    #[test]
    fn remove_is_behind_the_three_dots_and_the_menu_closes_when_the_keyboard_leaves() {
        let mut list = List::in_memory();
        let first = list.add(entry("a.zip", State::Finished));
        let second = list.add(entry("b.zip", State::Finished));
        let mut page = Screen::page(&list);
        let remove = Press::Row(second, Action::Remove);
        assert_eq!(page.index_of(remove), None);
        assert_eq!(page.leave_menu(0), None, "there is no menu");
        let dots = page.index_of(Press::More(second)).expect("the dots");
        page.menu = Some(second);
        assert_eq!(page.index_of(remove), Some(dots + 1));
        assert_eq!(page.name_of(Stop::More { row: 0 }), "More for b.zip");
        assert_eq!(page.leave_menu(dots), None);
        assert_eq!(page.leave_menu(dots + 1), None);
        // The next row's first button is one place earlier once the entry has gone.
        let next = page
            .index_of(Press::Row(first, Action::Open))
            .expect("open");
        assert_eq!(next, dots + 2);
        assert_eq!(page.leave_menu(next), Some(dots + 1));
        assert_eq!(page.leave_menu(dots - 1), Some(dots - 1));
    }

    #[test]
    fn the_keyboard_stays_with_its_download_and_never_goes_to_another_file() {
        let mut list = List::in_memory();
        let first = list.add(entry("a.zip", State::Running));
        let before = Screen::page(&list);
        let at = |screen: &Screen, press| screen.index_of(press).expect("there");
        let pause = at(&before, Press::Row(first, Action::Pause));
        let cancel = at(&before, Press::Row(first, Action::Cancel));

        // Another starts, and stands before it.
        let second = list.add(entry("b.zip", State::Running));
        let started = Screen::page(&list);
        let held = started.follow(&before, pause);
        assert_eq!(
            started.press_of(held),
            Some(Press::Row(first, Action::Pause))
        );

        // It is paused: the button in its place goes on with it, and does not cancel it.
        list.get_mut(first).expect("there").state = State::Paused;
        let paused = Screen::page(&list);
        let held = paused.follow(&started, held);
        assert_eq!(
            paused.press_of(held),
            Some(Press::Row(first, Action::Resume))
        );

        // It fails: the row has dots now, and the keyboard is still on what goes on with it.
        list.get_mut(first).expect("there").state = State::Failed(String::new());
        let failed = Screen::page(&list);
        assert_eq!(
            failed.press_of(failed.follow(&before, pause)),
            Some(Press::Row(first, Action::Resume))
        );

        // It ends: no button of the finished row was chosen, so the keyboard is on the dots.
        list.get_mut(first).expect("there").state = State::Finished;
        let ended = Screen::page(&list);
        for (from, index) in [(&before, pause), (&before, cancel), (&paused, held)] {
            assert_eq!(
                ended.press_of(ended.follow(from, index)),
                Some(Press::More(first))
            );
        }

        // It is removed, from its menu: the keyboard is on no file's control.
        let mut open = ended.clone();
        open.menu = Some(first);
        let remove = at(&open, Press::Row(first, Action::Remove));
        list.remove(first);
        let removed = Screen::page(&list);
        assert_eq!(
            removed.press_of(removed.follow(&open, remove)),
            Some(Press::Search)
        );
        let panel = Screen::panel(&list);
        let mut both = panel.clone();
        both.rows.push(ended.rows[1].clone());
        let dots = at(&both, Press::More(first));
        assert_eq!(
            panel.press_of(panel.follow(&both, dots)),
            Some(Press::ShowAll)
        );
        assert!(panel.index_of(Press::More(second)).is_none());
    }

    #[test]
    fn what_was_in_the_menu_gives_the_keyboard_to_its_dots() {
        let mut list = List::in_memory();
        let id = list.add(entry("a.zip", State::Finished));
        let mut open = Screen::page(&list);
        open.menu = Some(id);
        let remove = open
            .index_of(Press::Row(id, Action::Remove))
            .expect("in the menu");
        // The menu closes: "Remove from the list" has gone, and its dots are next to it.
        let closed = Screen::page(&list);
        assert_eq!(
            closed.press_of(closed.follow(&open, remove)),
            Some(Press::More(id))
        );
    }

    #[test]
    fn the_page_puts_what_is_in_progress_first_and_then_the_days() {
        let zone = TimeZone::fixed(jiff::tz::offset(0));
        // Friday 15 January 2027, 12:00.
        let now = 1_800_014_400;
        let mut list = List::in_memory();
        let at = |name: &str, state: State, started: u64| Entry {
            started,
            ..entry(name, state)
        };
        // The oldest first, as they were added. `add` fills in a time of 0.
        let old = list.add(at("old.zip", State::Finished, 1));
        list.get_mut(old).expect("a row").started = 0;
        list.add(at("going.zip", State::Paused, now - 90_000));
        list.add(at("yesterday.zip", State::Finished, now - 86_400));
        list.add(at("today.zip", State::Cancelled, now - 60));
        let page = Screen::page(&list).arranged("", &zone, now);
        let shown: Vec<(&str, &str)> = page
            .groups
            .iter()
            .flat_map(|group| {
                page.rows[group.rows.clone()]
                    .iter()
                    .map(|row| (group.heading.as_str(), row.name.as_str()))
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("In progress", "going.zip"),
                ("Today", "today.zip"),
                ("Yesterday", "yesterday.zip"),
                ("Earlier", "old.zip"),
            ]
        );
        // Every word, in the name or the site, in either case.
        let found = Screen::page(&list).arranged("ZIP yester", &zone, now);
        assert_eq!(found.rows.len(), 1);
        assert_eq!(found.empty_words(), None);
        let none = Screen::page(&list).arranged("nothing", &zone, now);
        assert_eq!(none.empty_words(), Some("No download matches."));
        assert_eq!(
            none.stops(),
            vec![Stop::Search, Stop::Clear, Stop::OpenFolder]
        );
    }

    #[test]
    fn the_line_of_a_row_says_the_site_the_state_and_the_time_left() {
        let mut list = List::in_memory();
        list.add(entry("a.zip", State::Running));
        let mut page = Screen::page(&list);
        assert_eq!(page.rows[0].detail(), "example.org · 10 B of 100 B");
        page.rows[0].left = Some(17);
        assert_eq!(
            page.rows[0].detail(),
            "example.org · 10 B of 100 B · about 20 seconds left"
        );
        for (seconds, said) in [
            (0, "about 5 seconds left"),
            (59, "about 1 minute left"),
            (150, "about 3 minutes left"),
            (3600, "about 1 hour left"),
            (7300, "about 2 hours left"),
        ] {
            assert_eq!(left_words(seconds), said);
        }
    }

    #[test]
    fn the_time_left_is_on_the_page_and_said_there_and_not_in_the_panel() {
        let mut list = List::in_memory();
        list.add(entry("a.zip", State::Running));
        let mut page = Screen::page(&list);
        page.time_left(|_| Some(17));
        assert_eq!(page.rows[0].left, Some(17));
        assert_eq!(
            page.rows[0].description(),
            "10 B of 100 B, about 20 seconds left. From example.org"
        );
        let mut panel = Screen::panel(&list);
        panel.time_left(|_| Some(17));
        assert_eq!(panel.rows[0].left, None);
    }
}
