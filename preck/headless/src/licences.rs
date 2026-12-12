// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The licences of the packages this program is built from, and where its source is.
//!
//! The page is the file `LICENCES.html` in this crate's directory, written by `cargo-about` from
//! this program's own packages (`python3 etc/ci/licence_pages.py write`; `docs/building.md`, "How
//! the licence pages are made"). It is compiled into the program, so it can be shown or written
//! with no network and with no file beside the program. A release package also holds the same
//! page as a plain file beside the program (issue #190).

use std::io::{self, Write};
use std::path::Path;

/// The page of third-party licences, as the HTML that `cargo-about` wrote.
pub const PAGE: &str = include_str!("../LICENCES.html");

/// Where the source code of this program is. A build says which tag or commit in its page.
pub const SOURCE_ADDRESS: &str = "https://github.com/Preckster/project-sisu";

/// The name of the file that a package holds beside the program, and of the one that the
/// `licences` command writes unless it is told another.
pub const FILE_NAME: &str = "LICENCES.html";

/// Writes the page to `path`.
pub fn write_page(path: &Path) -> io::Result<()> {
    std::fs::write(path, PAGE)
}

/// Prints the page on the standard output. A reader that stops early (`| head`) is not an error.
pub fn print_page() -> io::Result<()> {
    match io::stdout().lock().write_all(PAGE.as_bytes()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the page lists the package `name`: the link `>name 1.2.3<` of its licence. Only
    /// the packages that `cargo-about` lists have one; the words of the template (`servo.org`) do
    /// not.
    fn lists_package(page: &str, name: &str) -> bool {
        let start = format!(">{name} ");
        page.match_indices(&start).any(|(at, _)| {
            let rest = &page[at + start.len()..];
            rest.starts_with(|c: char| c.is_ascii_digit()) &&
                rest.find('<').is_some_and(|end| !rest[..end].contains('>'))
        })
    }

    #[test]
    fn the_page_lists_this_program_and_says_that_it_starts_servo_without_containing_it() {
        assert!(
            lists_package(PAGE, "preck-headless"),
            "the page does not list preck-headless"
        );
        // This program does not contain the engine, so its page has no `servo` package; it says
        // that the program starts the engine as a separate program.
        assert!(
            PAGE.contains(
                "starts the <a href=\"https://servo.org/\">Servo</a> engine as a separate program"
            ),
            "the page does not say that this program starts Servo"
        );
        assert!(!lists_package(PAGE, "servo"));
    }

    #[test]
    fn a_word_is_not_a_package() {
        assert!(!lists_package(
            "<a href=\"https://servo.org/\">Servo</a>",
            "servo"
        ));
        assert!(!lists_package("<a>servo-media 0.1.0</a>", "servo"));
        assert!(lists_package(
            "<a href=\"x\">preck-headless 0.1.0</a>",
            "preck-headless"
        ));
    }

    #[test]
    fn the_page_is_one_that_cargo_about_wrote_and_names_its_source() {
        assert!(PAGE.starts_with("<html>"));
        assert!(PAGE.contains(SOURCE_ADDRESS));
        // The words of the template's opening paragraph (etc/about.hbs), and no placeholder.
        assert!(PAGE.contains("made available by Preck.Dev"));
        assert!(!PAGE.contains("PLACEHOLDER"));
    }

    #[test]
    fn the_page_is_written_as_it_is() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(FILE_NAME);
        write_page(&path).unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), PAGE);
    }
}
