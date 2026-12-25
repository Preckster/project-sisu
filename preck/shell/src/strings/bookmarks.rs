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
/// The sentence under the heading. True: the bookmarks are one file in the profile folder
/// (rule BK9), and nothing sends them anywhere.
pub const SENTENCE: &str = "Pages you keep. Stored on this computer.";
/// The two parts of the page.
pub const BAR: &str = "Bookmarks bar";
pub const OTHER: &str = "Other bookmarks";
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

/// The line under the name of a folder.
pub fn folder_line(count: usize) -> String {
    format!("Folder · {}", bookmarks_count(count))
}

/// The name of the three dots of a row.
pub fn more_of(name: &str) -> String {
    format!("More for {name}")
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
        format!("{FOLDER_BUTTON}: {OTHER}")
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

// Import and export as an HTML file (issue #83; section 5 of the design note).
pub const IMPORT: &str = "Import";
pub const EXPORT: &str = "Export";
pub const IMPORT_FILE: &str = "Import file";
pub const EXPORT_FILE: &str = "Export file";
pub const IMPORT_GROUP: &str = "Import bookmarks from a file";
pub const EXPORT_GROUP: &str = "Export bookmarks to a file";
pub const FILE_FIELD: &str = "File";
/// The button of the form of import that opens the system's file window, and that window's title
/// and the name of its one kind of file.
pub const CHOOSE_FILE: &str = "Choose a file";
pub const CHOOSE_FILE_TITLE: &str = "Choose the file of bookmarks";
pub const HTML_FILES: &str = "HTML files";
pub const IMPORT_HINT: &str = "Choose the file, or type where it is. Firefox, Chrome and other browsers save their bookmarks as an HTML file when asked to export them.";
pub const EXPORT_HINT: &str = "Type where to save the file, with its name. Other browsers can read it. A file that is there already is not replaced.";
pub const NO_FILE_TO_IMPORT: &str = "Type where the file is.";
pub const NO_PLACE_TO_SAVE: &str = "Type where to save the file.";
pub const FILE_NOT_FOUND: &str = "There is no file there.";
pub const FILE_IS_A_FOLDER: &str = "That is a folder, not a file.";
pub const FILE_TOO_BIG: &str = "That file is too big to be a file of bookmarks.";
pub const FILE_NOT_ALLOWED: &str = "That file cannot be opened: it is not allowed.";
pub const FOLDER_NOT_FOUND: &str = "The folder for the file does not exist.";
pub const NOT_A_BOOKMARKS_FILE: &str = "That is not a file of bookmarks. Browsers save one as an HTML file when asked to export their bookmarks.";
pub const NO_PAGES_IN_FILE: &str = "The file has no bookmark that can be kept.";
pub const FILE_EXISTS: &str = "A file is there already, and it is not replaced. Type another name.";
pub const NOTHING_TO_EXPORT: &str = "Nothing is kept yet, so there is nothing to export.";
pub const CANNOT_IMPORT: &str =
    "Nothing can be imported while the file of bookmarks cannot be read.";
/// The name of a folder in an imported file that has none.
pub const UNNAMED_FOLDER: &str = "Unnamed folder";
/// The name of the folder an imported file is put in, when the file has no name to give it.
pub const IMPORTED_FOLDER: &str = "Imported bookmarks";

/// The name of the folder that an imported file is put in.
pub fn imported_folder(file_name: Option<&str>) -> String {
    match file_name {
        Some(name) if !name.trim().is_empty() => format!("Imported from {}", name.trim()),
        _ => IMPORTED_FOLDER.to_owned(),
    }
}

fn bookmarks_count(count: usize) -> String {
    match count {
        1 => "1 bookmark".to_owned(),
        count => format!("{count} bookmarks"),
    }
}

/// The line after a file was imported: how many, where they went, and how many entries were left
/// out because they are not pages of the web or files.
pub fn imported(count: usize, folder: &str, skipped: usize) -> String {
    let mut line = format!(
        "Imported {} into the folder {folder}.",
        bookmarks_count(count)
    );
    match skipped {
        0 => {},
        1 => line.push_str(" 1 entry was left out: it is not a page of the web or a file."),
        skipped => line.push_str(&format!(
            " {skipped} entries were left out: they are not pages of the web or files."
        )),
    }
    line
}

/// The line after the bookmarks were exported.
pub fn exported(count: usize, place: &str) -> String {
    format!("Exported {} to {place}.", bookmarks_count(count))
}

/// Why a file could not be read: the program's own words for the usual causes.
pub fn read_failed(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => FILE_NOT_FOUND.to_owned(),
        std::io::ErrorKind::PermissionDenied => FILE_NOT_ALLOWED.to_owned(),
        _ => format!("The file could not be read: {error}."),
    }
}

/// Why a file could not be written.
pub fn write_failed(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::AlreadyExists => FILE_EXISTS.to_owned(),
        std::io::ErrorKind::NotFound => FOLDER_NOT_FOUND.to_owned(),
        std::io::ErrorKind::PermissionDenied => {
            "The file cannot be saved there: it is not allowed.".to_owned()
        },
        _ => format!("The file could not be saved: {error}."),
    }
}
