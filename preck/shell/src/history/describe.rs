// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the history page shows, as a flat list of items in the order of reading (rule HI4 of
//! `docs/design/ux/history.md`). The window draws this list (`history_view.rs`), and the
//! accessibility tree is made from it (`access.rs`), so that what is drawn and what is said to a
//! screen reader cannot differ.

use super::clear::{Data, Range};
use super::page::{Page, Stop};
use crate::bookmarks::describe::Kind;
use crate::strings::history as words;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Item {
    /// How far in it is in the tree of the page.
    pub depth: u8,
    pub kind: Kind,
    /// The name that a screen reader reads.
    pub name: String,
    /// The words drawn, where they are not the name ("Delete" is named "Delete: Name").
    pub label: String,
    /// The value, in words: what the search field holds.
    pub value: String,
    pub description: Vec<String>,
    /// The stop of the keyboard that this item is.
    pub stop: Option<Stop>,
    /// Its place among the rows, counted from one.
    pub place: Option<(usize, usize)>,
    /// Whether a choice is chosen or a box is ticked (`Kind::Radio`, `Kind::Check`).
    pub checked: bool,
}

impl Item {
    fn new(depth: u8, kind: Kind, name: impl Into<String>) -> Item {
        let name = name.into();
        Item {
            depth,
            kind,
            label: name.clone(),
            name,
            value: String::new(),
            description: Vec::new(),
            stop: None,
            place: None,
            checked: false,
        }
    }

    fn stop(mut self, stop: Stop) -> Item {
        self.stop = Some(stop);
        self
    }

    fn checked(mut self, checked: bool) -> Item {
        self.checked = checked;
        self
    }
}

/// The list for the page as it is now.
pub fn describe(page: &Page) -> Vec<Item> {
    let mut items = vec![
        Item::new(0, Kind::Document, words::TITLE),
        Item::new(1, Kind::Heading, words::TITLE),
    ];
    let mut search = Item::new(1, Kind::Search, words::SEARCH_LABEL).stop(Stop::Search);
    search.value = page.search.clone();
    items.push(search);
    items.push(Item::new(1, Kind::Button, words::CLEAR_OPEN).stop(Stop::ClearOpen));
    if let Some(form) = &page.form {
        items.push(Item::new(1, Kind::Group, words::CLEAR_RANGE));
        for range in Range::ALL {
            items.push(
                Item::new(2, Kind::Radio, range.label())
                    .stop(Stop::Range(range))
                    .checked(form.range == range),
            );
        }
        items.push(Item::new(1, Kind::Group, words::CLEAR_WHAT));
        for data in Data::ALL {
            items.push(
                Item::new(2, Kind::Check, data.label())
                    .stop(Stop::Box(data))
                    .checked(form.is_ticked(data)),
            );
            if let Some(note) = data.note(form.range) {
                items.push(Item::new(3, Kind::Text, note));
            }
        }
        items.push(Item::new(1, Kind::Text, words::UNTOUCHED));
        items.push(Item::new(1, Kind::Button, words::CLEAR_YES).stop(Stop::ClearYes));
        items.push(Item::new(1, Kind::Button, words::CLEAR_CANCEL).stop(Stop::ClearCancel));
        // The form stands in for the list while it is open, as Chrome's dialog does (rule CL1):
        // only the line that says what was just done stays, under its buttons.
        if let Some(line) = &page.line {
            items.push(Item::new(1, Kind::Status, line.clone()));
        }
        return items;
    }
    if let Some(line) = &page.line {
        items.push(Item::new(1, Kind::Status, line.clone()));
    }
    if page.removed.is_some() {
        items.push(Item::new(1, Kind::Button, words::UNDO).stop(Stop::Undo));
    }
    if let Some(why) = &page.unreadable {
        items.push(Item::new(1, Kind::Status, words::UNREADABLE));
        items.push(Item::new(1, Kind::Text, why.clone()));
    }
    if !page.keeping {
        items.push(Item::new(1, Kind::Text, words::NOT_KEEPING));
    }
    let rows = page.rows();
    if rows.is_empty() {
        let sentence = if page.search.trim().is_empty() {
            words::EMPTY
        } else {
            words::NO_MATCH
        };
        items.push(Item::new(1, Kind::Text, sentence));
        return items;
    }
    let total = page.found().len();
    if total > rows.len() {
        items.push(Item::new(1, Kind::Text, words::showing(rows.len(), total)));
    }
    items.push(Item::new(1, Kind::List, words::LIST));
    let count = rows.len();
    for (number, entry) in rows.iter().enumerate() {
        let name = entry.name().to_owned();
        let mut row = Item::new(2, Kind::Row, words::row_name(&name, &entry.url));
        row.place = Some((number + 1, count));
        items.push(row);
        let mut open = Item::new(3, Kind::Button, &name).stop(Stop::Open(entry.url.clone()));
        open.description.push(entry.url.clone());
        items.push(open);
        items.push(Item::new(3, Kind::Text, entry.url.clone()));
        items.push(Item::new(3, Kind::Text, page.ago(entry)));
        let mut delete = Item::new(3, Kind::Button, words::delete_of(&name))
            .stop(Stop::Delete(entry.url.clone()));
        delete.label = words::DELETE.to_owned();
        items.push(delete);
        let site = entry.site();
        if !site.is_empty() {
            let mut all = Item::new(3, Kind::Button, words::delete_site_of(&site, &name))
                .stop(Stop::DeleteSite(entry.url.clone()));
            all.label = words::DELETE_SITE.to_owned();
            items.push(all);
        }
    }
    items
}

/// Whether the keyboard is on this item.
pub fn has_keyboard(page: &Page, item: &Item) -> bool {
    item.stop.as_ref() == Some(&page.focus)
}

/// The place in the list of the item that has the keyboard.
pub fn keyboard_index(page: &Page, items: &[Item]) -> Option<usize> {
    items.iter().position(|item| has_keyboard(page, item))
}

#[cfg(test)]
mod tests {
    use super::super::model::History;
    use super::super::page::Key;
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn page() -> Page {
        let mut page = Page::new(History::default(), None);
        page.now = NOW;
        page.visit(
            "https://doc.rust-lang.org/book/",
            Some("The Rust Book"),
            NOW - 7200,
        );
        page.visit("file:///tmp/local.html", Some("A local page"), NOW - 10);
        page
    }

    #[test]
    fn an_empty_page_says_that_nothing_was_visited_and_a_search_that_nothing_matches() {
        let mut empty = Page::new(History::default(), None);
        let items = describe(&empty);
        assert_eq!(items[0].kind, Kind::Document);
        assert_eq!(
            items.last().map(|item| item.name.as_str()),
            Some(words::EMPTY)
        );
        assert!(items.iter().all(|item| item.kind != Kind::List));
        empty.text("x");
        let items = describe(&empty);
        assert_eq!(
            items.last().map(|item| item.name.as_str()),
            Some(words::NO_MATCH)
        );
    }

    #[test]
    fn the_form_stands_in_for_the_list_while_it_is_open_and_has_its_boxes_as_items() {
        let mut page = page();
        page.click(Stop::Delete("file:///tmp/local.html".to_owned()));
        assert!(page.stops().contains(&Stop::Undo));
        page.click(Stop::ClearOpen);
        let items = describe(&page);
        // No list, no rows and no Undo while the form is open; the keyboard has the form only.
        assert!(items.iter().all(|item| item.kind != Kind::List));
        assert!(items.iter().all(|item| item.kind != Kind::Row));
        assert!(!page.stops().contains(&Stop::Undo));
        let stops: Vec<Stop> = items.iter().filter_map(|item| item.stop.clone()).collect();
        assert_eq!(stops, page.stops());
        assert_eq!(stops.len(), 2 + 5 + 5 + 2);
        // The choice that is made and the boxes are said as such: one time is chosen, no box.
        let chosen: Vec<&str> = items
            .iter()
            .filter(|item| item.kind == Kind::Radio && item.checked)
            .map(|item| item.name.as_str())
            .collect();
        assert_eq!(chosen, ["Last hour"]);
        assert!(
            items
                .iter()
                .filter(|item| item.kind == Kind::Check)
                .all(|item| !item.checked)
        );
        // A line says what the cookies, cache and answers do about the time, and the downloads
        // about the files; "Everything" has no such line for the first three.
        let notes = |page: &Page| -> usize {
            describe(page)
                .iter()
                .filter(|item| item.name == words::WHATEVER_THE_TIME)
                .count()
        };
        assert_eq!(notes(&page), 3);
        page.click(Stop::Range(Range::Everything));
        assert_eq!(notes(&page), 0);
        assert!(
            describe(&page)
                .iter()
                .any(|item| item.name == words::FILES_STAY)
        );
        // Closing it brings the list and Undo back.
        page.click(Stop::ClearCancel);
        assert!(describe(&page).iter().any(|item| item.kind == Kind::List));
        assert!(page.stops().contains(&Stop::Undo));
    }

    #[test]
    fn every_stop_of_the_page_is_one_item_in_the_order_of_tab() {
        let mut page = page();
        let stops = |page: &Page| -> Vec<Stop> {
            describe(page)
                .iter()
                .filter_map(|item| item.stop.clone())
                .collect()
        };
        assert_eq!(stops(&page), page.stops());
        page.click(Stop::Delete("file:///tmp/local.html".to_owned()));
        assert_eq!(stops(&page), page.stops());
        assert!(stops(&page).contains(&Stop::Undo));
    }

    #[test]
    fn rows_say_their_place_and_what_they_are_and_the_buttons_say_which_page() {
        let items = describe(&page());
        let rows: Vec<&Item> = items.iter().filter(|item| item.kind == Kind::Row).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "A local page, file:///tmp/local.html");
        assert_eq!(rows[1].place, Some((2, 2)));
        let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
        assert!(names.contains(&"Delete: The Rust Book"));
        assert!(names.contains(&"Delete all from doc.rust-lang.org: The Rust Book"));
        // A file has no site, so it has no such button.
        assert!(
            !names
                .iter()
                .any(|name| name.contains("A local page") && name.starts_with("Delete all"))
        );
        assert!(names.contains(&"2 hours ago"));
        assert!(names.contains(&"Just now"));
    }

    #[test]
    fn the_keyboard_is_on_one_item() {
        let mut page = page();
        let items = describe(&page);
        assert_eq!(
            items[keyboard_index(&page, &items).unwrap()].kind,
            Kind::Search
        );
        page.press(Key::Down);
        let items = describe(&page);
        assert_eq!(
            items[keyboard_index(&page, &items).unwrap()].name,
            "A local page"
        );
    }

    #[test]
    fn a_cut_list_says_how_many_there_are_and_a_list_that_is_off_says_so() {
        let mut page = Page::new(History::default(), None);
        page.now = NOW;
        for number in 0..205 {
            page.visit(
                &format!("https://p.test/{number}"),
                None,
                NOW - 1000 + number,
            );
        }
        let items = describe(&page);
        assert!(items.iter().any(|item| item.name ==
            "Showing the newest 200 of 205 pages. Type in the search field to find the others."));
        assert!(items.iter().all(|item| item.name != words::NOT_KEEPING));
        page.keeping = false;
        assert!(
            describe(&page)
                .iter()
                .any(|item| item.name == words::NOT_KEEPING)
        );
    }

    #[test]
    fn a_file_that_could_not_be_read_is_said() {
        let page = Page::new(History::default(), Some("it is damaged".to_owned()));
        let names: Vec<String> = describe(&page).into_iter().map(|item| item.name).collect();
        assert!(names.contains(&words::UNREADABLE.to_owned()));
        assert!(names.contains(&"it is damaged".to_owned()));
    }
}
