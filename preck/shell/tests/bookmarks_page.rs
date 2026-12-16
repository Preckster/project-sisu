// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bookmarks across a restart (issue #345, `docs/design/ux/bookmarks.md`, section 4): a page is
//! kept, found on the bookmarks page and through the suggestions of the address field, its name is
//! edited, it is moved into a folder, deleted and taken back, and after each stage the browser is
//! started again on the same profile folder and what was kept is read. The test needs neither the
//! window nor the engine: it drives the page with the keys and clicks the window passes to it, and
//! reads the file and the folder as the window does at its start (`bookmarks::open`).

use std::path::Path;

use preck_shell::bookmarks::describe::{Item, Kind, describe};
use preck_shell::bookmarks::model::Item as Kept;
use preck_shell::bookmarks::page::{Kept as Outcome, Key, OpenAt, Page, Stop};
use preck_shell::bookmarks::store::{FILE, Store};
use preck_shell::bookmarks::suggest::suggest;
use preck_shell::bookmarks::{open, write_changes};

const GUIDE: &str = "https://example.org/guide/start";

/// Starts the browser on a profile folder: reads it as the window does.
fn start(folder: &Path) -> (Store, Page) {
    let store = Store::new(folder);
    let page = open(Some(&store));
    (store, page)
}

fn type_into(page: &mut Page, text: &str) {
    for letter in text.chars() {
        page.text(&letter.to_string());
    }
}

fn clear_field(page: &mut Page) {
    for _ in 0..80 {
        page.backspace();
    }
}

fn names(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.name.as_str()).collect()
}

#[test]
fn a_page_is_kept_found_edited_moved_deleted_and_taken_back_across_restarts() {
    let folder = tempfile::tempdir().expect("a folder");

    // The first start: nothing is kept, and the page says how to keep a page. The star's press
    // (`keep`) keeps the page that is on screen.
    let (store, mut page) = start(folder.path());
    assert!(page.bookmarks.is_empty());
    assert_eq!(
        describe(&page).last().map(|item| item.name.as_str()),
        Some(
            "Nothing is kept yet. Press Ctrl+D, or the star in the address field, on a page you want to keep."
        )
    );
    assert_eq!(
        page.keep(Some("Example Domain: the guide"), GUIDE, 100),
        Outcome::New(vec![0])
    );
    assert_eq!(
        page.line.as_deref(),
        Some("Bookmark kept: Example Domain: the guide")
    );
    write_changes(&mut page, Some(&store)).expect("written");
    assert!(folder.path().join(FILE).exists());
    drop(page);

    // The second start: it is kept. It is found on the bookmarks page, by two words that are in
    // its name and its address, and through the suggestions of the address field.
    let (store, mut page) = start(folder.path());
    assert_eq!(
        page.kept_at("https://example.org/guide/start#top"),
        Some(vec![0])
    );
    page.open(OpenAt::Top);
    type_into(&mut page, "GUIDE example.org");
    assert_eq!(page.rows().len(), 1);
    let items = describe(&page);
    assert!(names(&items).contains(&"Example Domain: the guide"));
    let rows = suggest(&page.bookmarks, "exam gui");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].url, GUIDE);
    assert_eq!(rows[0].shown, "example.org/guide/start");
    assert_eq!(
        rows[0].name(),
        "Example Domain: the guide, example.org/guide/start, bookmark"
    );
    assert!(suggest(&page.bookmarks, "exam python").is_empty());

    // A press on its name opens the page.
    page.press(Key::Down);
    assert_eq!(page.focus, Stop::Open(vec![0]));
    page.press(Key::Enter);
    assert_eq!(page.take_open().as_deref(), Some(GUIDE));

    // Its name is edited with the keys a person uses: Tab to Edit, Enter, the field is ready.
    page.focus = Stop::Search;
    page.press(Key::Escape);
    assert_eq!(page.search, "");
    page.click(Stop::Edit(vec![0]));
    clear_field(&mut page);
    type_into(&mut page, "The guide");
    page.press(Key::Enter);
    assert_eq!(page.focus, Stop::Edit(vec![0]));
    write_changes(&mut page, Some(&store)).expect("written");
    drop(page);

    // The third start: the new name is kept, and the old one finds nothing.
    let (store, mut page) = start(folder.path());
    assert_eq!(page.bookmarks.get(&[0]).map(Kept::name), Some("The guide"));
    assert_eq!(suggest(&page.bookmarks, "the guide").len(), 1);
    // The address still has the word "guide"; the old name's other words are gone.
    assert!(suggest(&page.bookmarks, "domain").is_empty());

    // A folder is made and the page goes into it.
    page.open(OpenAt::Top);
    page.click(Stop::NewFolder);
    clear_field(&mut page);
    type_into(&mut page, "Reading");
    page.press(Key::Enter);
    assert_eq!(page.bookmarks.get(&[1]).map(Kept::name), Some("Reading"));
    page.click(Stop::Edit(vec![0]));
    while page.focus != Stop::Folder {
        assert!(page.press(Key::Tab));
    }
    page.press(Key::Enter);
    page.press(Key::Tab);
    assert_eq!(page.focus, Stop::Save);
    page.press(Key::Enter);
    write_changes(&mut page, Some(&store)).expect("written");
    drop(page);

    // The fourth start: it is in the folder, and a search says so.
    let (store, mut page) = start(folder.path());
    assert_eq!(page.bookmarks.items.len(), 1);
    assert_eq!(page.bookmarks.count(), 1);
    page.open(OpenAt::Top);
    type_into(&mut page, "guide");
    let found = page.rows();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].in_folders, ["Reading"]);

    // It is deleted, and the deletion is taken back, and deleted again, and that is kept.
    page.open(OpenAt::Top);
    page.click(Stop::Delete(vec![0, 0]));
    assert_eq!(page.bookmarks.count(), 0);
    page.click(Stop::Undo);
    assert_eq!(page.bookmarks.count(), 1);
    page.click(Stop::Delete(vec![0, 0]));
    write_changes(&mut page, Some(&store)).expect("written");
    drop(page);
    let (_store, page) = start(folder.path());
    assert_eq!(page.bookmarks.count(), 0);
    assert_eq!(page.bookmarks.items.len(), 1, "the empty folder is kept");
}

#[test]
fn the_star_of_a_kept_page_opens_the_page_with_that_bookmark_to_edit() {
    let folder = tempfile::tempdir().expect("a folder");
    let (store, mut page) = start(folder.path());
    assert_eq!(page.keep(None, GUIDE, 1), Outcome::New(vec![0]));
    // Pressed again, the page is not kept twice, and says where it is.
    let Outcome::Already(path) = page.keep(None, GUIDE, 2) else {
        panic!("a second press adds nothing");
    };
    assert_eq!(page.bookmarks.count(), 1);
    // A page with no title is named by its address.
    assert_eq!(page.bookmarks.get(&path).map(Kept::name), Some(GUIDE));
    page.open(OpenAt::Edit(path.clone()));
    assert_eq!(page.focus, Stop::Name);
    let items = describe(&page);
    assert!(
        items
            .iter()
            .any(|item| item.kind == Kind::Field && item.value == GUIDE)
    );
    write_changes(&mut page, Some(&store)).expect("written");
}

#[test]
fn only_pages_of_the_web_are_kept_and_a_damaged_file_is_left_alone() {
    let folder = tempfile::tempdir().expect("a folder");
    let (_store, mut page) = start(folder.path());
    for address in [
        "about:bookmarks",
        "about:blank",
        "javascript:1",
        "data:text/html,a",
        "mailto:a@b.c",
    ] {
        assert_eq!(
            page.keep(Some("x"), address, 1),
            Outcome::Refused,
            "{address}"
        );
    }
    assert!(page.bookmarks.is_empty());

    // A damaged file is not read, the page says so, and nothing is written over it.
    std::fs::write(folder.path().join(FILE), "{ damaged").expect("a file");
    let (store, mut page) = start(folder.path());
    assert!(page.unreadable.is_some());
    assert!(names(&describe(&page)).contains(&"The file of bookmarks could not be read. It was left as it is, and nothing will be kept until it is mended or taken away."));
    page.keep(Some("A page"), GUIDE, 1);
    write_changes(&mut page, Some(&store)).expect("nothing to write is not an error");
    assert_eq!(
        std::fs::read_to_string(folder.path().join(FILE)).unwrap(),
        "{ damaged"
    );
}
