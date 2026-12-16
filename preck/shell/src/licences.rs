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
//! Showing it in the window is `preck-shell --licences`: the page is written to a new folder with
//! a random name in the system's temporary files (made only if it does not exist, readable only by
//! the user), and the window opens that `file:` address. The button "Licences and notices" under
//! About in the settings (issue #179) does the same from a running window, with the same folder
//! (`Shown`), which goes away when the window closes.

use std::io::{self, Write};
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

/// Prints the page on the standard output. A reader that stops early (`| head`) is not an error.
pub fn print_page() -> io::Result<()> {
    match io::stdout().lock().write_all(PAGE.as_bytes()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

/// A new folder in the system's temporary files that holds the page for the window to open. The
/// folder is removed when this value is dropped.
///
/// The name is random and the folder is made only if it does not exist, with access for the user
/// alone (mode 0o700 asked for, because `tempfile` would otherwise leave it to the umask), so
/// that another user of the machine cannot put a link or a page of their
/// own where this program writes.
#[derive(Debug)]
pub struct Shown {
    directory: tempfile::TempDir,
}

impl Shown {
    /// Writes the page into a new folder and says where it is.
    pub fn write() -> io::Result<Shown> {
        let mut builder = tempfile::Builder::new();
        builder.prefix("preck-shell-licences-");
        // A new folder gets the default permissions (0o777 less the umask), not 0o700: say it.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(std::fs::Permissions::from_mode(0o700));
        }
        let directory = builder.tempdir()?;
        let shown = Shown { directory };
        write_page(&shown.path())?;
        Ok(shown)
    }

    /// The file that was written.
    pub fn path(&self) -> PathBuf {
        self.directory.path().join(FILE_NAME)
    }

    /// The `file:` address of the page, which the window opens (nothing is fetched).
    pub fn url(&self) -> Option<url::Url> {
        url::Url::from_file_path(self.path()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the page lists the package `name`: the link `>name 1.2.3<` of its licence. Only
    /// the packages that `cargo-about` lists have one; the words of the template and the
    /// addresses of other packages' repositories (`github.com/servo`, `iced-rs`) do not.
    fn lists_package(page: &str, name: &str) -> bool {
        let start = format!(">{name} ");
        page.match_indices(&start).any(|(at, _)| {
            let rest = &page[at + start.len()..];
            rest.starts_with(|c: char| c.is_ascii_digit()) &&
                rest.find('<').is_some_and(|end| !rest[..end].contains('>'))
        })
    }

    #[test]
    fn the_page_lists_the_packages_servo_and_iced_and_this_program() {
        assert!(lists_package(PAGE, "servo"), "the page does not list servo");
        assert!(lists_package(PAGE, "iced"), "the page does not list iced");
        assert!(
            lists_package(PAGE, "preck-shell"),
            "the page does not list preck-shell"
        );
    }

    #[test]
    fn a_word_is_not_a_package() {
        // What the test above must not be satisfied by.
        assert!(!lists_package(
            "<a href=\"https://servo.org/\">Servo</a>",
            "servo"
        ));
        assert!(!lists_package("https://github.com/servo/rust-url", "servo"));
        assert!(!lists_package("https://github.com/iced-rs/iced", "iced"));
        assert!(!lists_package("<a>servo-media 0.1.0</a>", "servo"));
        assert!(lists_package("<a href=\"x\">servo 0.9.0</a>", "servo"));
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

    #[test]
    fn the_address_is_a_file_address_of_the_page_and_nothing_is_fetched() {
        let shown = Shown::write().unwrap();
        let url = shown.url().expect("a file address");
        assert_eq!(url.scheme(), "file");
        assert_eq!(url.to_file_path().unwrap(), shown.path());
        assert_eq!(
            std::fs::read_to_string(url.to_file_path().unwrap()).unwrap(),
            PAGE
        );
    }

    #[test]
    fn each_folder_is_new_and_has_a_name_that_cannot_be_guessed() {
        let first = Shown::write().unwrap();
        let second = Shown::write().unwrap();
        assert_ne!(first.path(), second.path());
        let name = first
            .path()
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_owned();
        assert_ne!(
            name.to_string_lossy(),
            format!("preck-shell-licences-{}", std::process::id())
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_folder_is_for_the_user_alone() {
        use std::os::unix::fs::PermissionsExt;
        let shown = Shown::write().unwrap();
        let mode = std::fs::metadata(shown.path().parent().unwrap())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "mode {mode:o}");
    }
}
