// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words of the history page and of the suggestions that come from it (issue #358;
//! `docs/design/ux/history.md`).

/// The heading of the page, its name for a screen reader, and the label of its tab.
pub const TITLE: &str = "History";
/// The address that the field shows on the page, and that a person types to reach it.
pub const ADDRESS: &str = "about:history";
pub const SEARCH_LABEL: &str = "Search history";
pub const LIST: &str = "Pages visited";
pub const SHOW_HISTORY: &str = "History";
pub const EMPTY: &str = "No page has been visited yet.";
pub const NO_MATCH: &str = "No page has all of these words.";
pub const DELETE: &str = "Delete";
pub const DELETE_SITE: &str = "Delete all from this site";
pub const UNDO: &str = "Undo";
pub const UNREADABLE: &str = "The file of the history could not be read. It was left as it is, and nothing will be kept until it is mended or taken away.";
pub const NOT_KEPT: &str = "The history could not be written to the profile folder.";
pub const NOT_KEEPING: &str = "The list is off in the settings, so no page is being added to it. The list that is here stays until you delete it.";
pub const KIND_HISTORY: &str = "History";

/// The line under a list that is cut (rule HI4).
pub fn showing(shown: usize, total: usize) -> String {
    format!(
        "Showing the newest {shown} of {total} pages. Type in the search field to find the others."
    )
}

/// "3 hours ago": how long ago a page was last visited (rule HI4).
pub fn ago(seconds: u64) -> String {
    let plural = |count: u64, unit: &str| {
        if count == 1 {
            format!("1 {unit} ago")
        } else {
            format!("{count} {unit}s ago")
        }
    };
    match seconds {
        0..=59 => "Just now".to_owned(),
        60..=3599 => plural(seconds / 60, "minute"),
        3600..=86_399 => plural(seconds / 3600, "hour"),
        _ => plural(seconds / 86_400, "day"),
    }
}

/// The line after a page was deleted (rule HI6).
pub fn deleted(name: &str) -> String {
    format!("Deleted: {name}")
}

/// The line after the pages of a site were deleted (rule HI6).
pub fn deleted_site(site: &str, pages: usize) -> String {
    if pages == 1 {
        format!("Deleted 1 page of {site}")
    } else {
        format!("Deleted {pages} pages of {site}")
    }
}

/// The name of the button that opens a page, for a screen reader: the page and its address.
pub fn row_name(name: &str, address: &str) -> String {
    format!("{name}, {address}")
}

pub fn delete_of(name: &str) -> String {
    format!("{DELETE}: {name}")
}

pub fn delete_site_of(site: &str, name: &str) -> String {
    format!("Delete all from {site}: {name}")
}
