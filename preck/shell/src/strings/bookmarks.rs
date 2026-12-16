// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words of the bookmarks page, of the star and of the suggestions (issue #345;
//! `docs/design/ux/bookmarks.md`).

/// The heading of the page, its name for a screen reader, and the label of its tab.
pub const TITLE: &str = "Bookmarks";
/// The address that the field shows on the page, and that a person types to reach it.
pub const ADDRESS: &str = "about:bookmarks";
pub const SEARCH_LABEL: &str = "Search bookmarks";
pub const NEW_FOLDER: &str = "New folder";
/// The name a new folder has until it is changed.
pub const NEW_FOLDER_NAME: &str = "New folder";
pub const EMPTY: &str = "Nothing is kept yet. Press Ctrl+D, or the star in the address field, on a page you want to keep.";
pub const NO_MATCH: &str = "No bookmark has all of these words.";
pub const LIST: &str = "Bookmarks";
pub const EDIT: &str = "Edit";
pub const DELETE: &str = "Delete";
pub const UNDO: &str = "Undo";
pub const SAVE: &str = "Save";
pub const CANCEL: &str = "Cancel";
pub const NAME_FIELD: &str = "Name";
pub const ADDRESS_FIELD: &str = "Address";
pub const FOLDER_BUTTON: &str = "Folder";
/// What the folder button says when the bookmark is at the top.
pub const TOP: &str = "None (the top)";
pub const NO_NAME: &str = "A bookmark needs a name.";
pub const REFUSED: &str =
    "That address cannot be bookmarked. Use the address of a web page or of a file.";
pub const UNREADABLE: &str = "The file of bookmarks could not be read. It was left as it is, and nothing will be kept until it is mended or taken away.";
pub const NOT_KEPT: &str = "The bookmarks could not be written to the profile folder.";
pub const NO_PROFILE: &str =
    "There is no profile folder, so bookmarks last until the window is closed.";

/// The line after a page is kept (rule BK2).
pub fn kept(name: &str) -> String {
    format!("Bookmark kept: {name}")
}

/// The line after something was deleted (rule BK7): what it was, and how many pages went with a
/// folder.
pub fn deleted(name: &str, pages_with_it: Option<usize>) -> String {
    match pages_with_it {
        None => format!("Deleted: {name}"),
        Some(1) => format!("Deleted: {name} and 1 bookmark"),
        Some(count) => format!("Deleted: {name} and {count} bookmarks"),
    }
}

/// How a screen reader is told what a folder is.
pub fn folder_description(count: usize) -> String {
    match count {
        1 => "folder, 1 bookmark".to_owned(),
        count => format!("folder, {count} bookmarks"),
    }
}

/// "In Reading, Later": where a result of a search is.
pub fn in_folders(folders: &[String]) -> String {
    format!("In {}", folders.join(", "))
}

pub fn edit_of(name: &str) -> String {
    format!("{EDIT}: {name}")
}

pub fn delete_of(name: &str) -> String {
    format!("{DELETE}: {name}")
}

pub fn folder_choice(folders: &[String]) -> String {
    if folders.is_empty() {
        format!("{FOLDER_BUTTON}: {TOP}")
    } else {
        format!("{FOLDER_BUTTON}: {}", folders.join(" / "))
    }
}

// The star in the address field (rule BK1) and the commands.
pub const STAR_ADD: &str = "Bookmark this page";
pub const STAR_EDIT: &str = "Edit this bookmark";
pub const STAR_NONE: &str = "This page cannot be bookmarked";
pub const BOOKMARK_PAGE: &str = "Bookmark this page";
pub const SHOW_BOOKMARKS: &str = "Bookmarks";

// The suggestions under the address field (rule BK11).
pub const SUGGESTIONS: &str = "Suggestions";
pub const KIND_BOOKMARK: &str = "Bookmark";
pub const NOT_SECURE: &str = "Not secure";
