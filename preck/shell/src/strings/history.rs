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

// ---------- Clearing browsing data (rules CL1 to CL5) ----------

/// The command's label, and the button on the page that opens the form.
pub const CLEAR_COMMAND: &str = "Clear browsing data";
pub const CLEAR_OPEN: &str = "Clear browsing data";
/// The group of the five times, and the group of the five boxes.
pub const CLEAR_RANGE: &str = "Time range";
pub const CLEAR_WHAT: &str = "What to clear";
pub const RANGE_HOUR: &str = "Last hour";
pub const RANGE_DAY: &str = "Last 24 hours";
pub const RANGE_WEEK: &str = "Last 7 days";
pub const RANGE_MONTH: &str = "Last 4 weeks";
pub const RANGE_ALL: &str = "Everything";
pub const DATA_HISTORY: &str = "History";
pub const DATA_COOKIES: &str = "Cookies and site data";
pub const DATA_CACHE: &str = "Cached files";
pub const DATA_DOWNLOADS: &str = "The list of downloads";
pub const DATA_ANSWERS: &str = "Your answers to sites";
/// The line under a box that is cleared for every site whatever the time (rule CL2).
pub const WHATEVER_THE_TIME: &str = "Cleared for every site, whatever the time range: the browser does not know when this was kept.";
pub const FILES_STAY: &str = "The files themselves stay where they are.";
pub const UNTOUCHED: &str = "Bookmarks, settings and files are not touched.";
pub const CLEAR_YES: &str = "Clear";
pub const CLEAR_CANCEL: &str = "Cancel";
pub const CLEAR_NONE: &str = "Choose what to clear.";
/// What a box that is ticked is called for a screen reader, and one that is not.
pub const TICKED: &str = "ticked";
pub const NOT_TICKED: &str = "not ticked";
/// The sentence added to the line when pages could hold what was cleared (rule CL4).
pub const PAGES_KEEP: &str = "Pages that are open keep what they have until they are loaded again.";

/// The line after clearing (rule CL4): "Cleared: history, cookies and site data."
pub fn cleared(what: &[&str], pages_keep: bool) -> String {
    let list = what
        .iter()
        .map(|name| name.to_lowercase())
        .collect::<Vec<_>>()
        .join(", ");
    if pages_keep {
        format!("Cleared: {list}. {PAGES_KEEP}")
    } else {
        format!("Cleared: {list}.")
    }
}
