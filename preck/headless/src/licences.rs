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

use std::io;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_names_servo_and_the_programs_own_packages() {
        assert!(PAGE.contains("servo"), "the page does not name servo");
        assert!(
            PAGE.contains("preck-headless"),
            "the page does not name preck-headless"
        );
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
