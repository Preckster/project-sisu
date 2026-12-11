// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The licences of the packages this window is built from, and where its source is.
//!
//! The page is the file `LICENCES.html` in this crate's directory, written by `cargo-about` from
//! the packages and the features of this program (`python3 etc/ci/licence_pages.py write`;
//! `docs/building.md`, "How the licence pages are made"). It is compiled into the program, so the
//! window can show it and `--write-licences` can write it with no network and with no file beside
//! the program. A release package also holds the same page as a plain file beside the program
//! (issue #190; rule FN7 of `docs/design/first-run.md`).
//!
//! Showing it in the window is `preck-shell --licences`: the page is written to a folder of its
//! own in the system's temporary files, and the window opens that `file:` address. A menu entry
//! comes with the interface (`docs/shell.md`, "The licences").

use std::io;
use std::path::{Path, PathBuf};

/// The page of third-party licences, as the HTML that `cargo-about` wrote.
pub const PAGE: &str = include_str!("../LICENCES.html");

/// Where the source code of this program is. The page says which tag or commit.
pub const SOURCE_ADDRESS: &str = "https://github.com/Preckster/project-sisu";

/// The name of the file that a package holds beside the program.
pub const FILE_NAME: &str = "LICENCES.html";

/// Writes the page to `path`.
pub fn write_page(path: &Path) -> io::Result<()> {
    std::fs::write(path, PAGE)
}

/// A folder in the system's temporary files that holds the page for the window to open, and is
/// removed when this value is dropped.
#[derive(Debug)]
pub struct Shown {
    directory: PathBuf,
}

impl Shown {
    /// Writes the page into a new folder and says where it is.
    pub fn write() -> io::Result<Shown> {
        let directory =
            std::env::temp_dir().join(format!("preck-shell-licences-{}", std::process::id()));
        std::fs::create_dir_all(&directory)?;
        let shown = Shown { directory };
        write_page(&shown.path())?;
        Ok(shown)
    }

    /// The file that was written.
    pub fn path(&self) -> PathBuf {
        self.directory.join(FILE_NAME)
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_names_servo_and_iced() {
        assert!(PAGE.contains("servo"), "the page does not name servo");
        assert!(PAGE.contains("iced"), "the page does not name iced");
    }

    #[test]
    fn iced_has_its_own_copyright_notice() {
        // The packages of Iced hold no licence file, so `about.toml` takes the notice from
        // Iced's repository. Without that entry the page has the licence's blank instead.
        assert!(PAGE.contains("Copyright 2019 Héctor Ramón, Iced contributors"));
    }

    #[test]
    fn the_page_says_who_and_where_and_has_no_placeholder() {
        assert!(PAGE.contains("made available by Preck.Dev"));
        assert!(PAGE.contains(SOURCE_ADDRESS));
        assert!(!PAGE.contains("PLACEHOLDER"));
    }

    #[test]
    fn the_page_is_written_as_it_is_and_the_folder_goes_away() {
        let kept;
        {
            let shown = Shown::write().unwrap();
            kept = shown.path();
            assert_eq!(std::fs::read_to_string(&kept).unwrap(), PAGE);
        }
        assert!(!kept.exists());
    }
}
