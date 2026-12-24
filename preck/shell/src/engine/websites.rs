// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What websites keep between two runs of the window (`docs/design/ux/data-folder.md`, section
//! 5). The engine writes the files into the folder; here is what the window does not keep of
//! them: cookies with no expiry, and the sign-ins to a server.

use std::path::{Path, PathBuf};
use std::{fs, io};

use servo::PageKind;

use super::Engine;

/// The engine's file of the sign-ins to a server (HTTP authentication), with the passwords.
const SIGN_INS: &str = "auth_cache.json";
/// The engine's file of the hosts that asked for encrypted connections only.
const ENCRYPTED_HOSTS: &str = "hsts_list.json";
/// The engine's file of the cookies.
const COOKIES: &str = "cookie_jar.json";

pub(super) struct Websites {
    folder: PathBuf,
    /// The person cleared the site data: the list of hosts, which the engine has no call to
    /// empty, is not to be there after the run.
    cleared: std::cell::Cell<bool>,
}

fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path) &&
        error.kind() != io::ErrorKind::NotFound
    {
        eprintln!(
            "preck-shell: {} could not be removed: {error}",
            path.display()
        );
    }
}

impl Websites {
    pub(super) fn open(folder: PathBuf) -> Websites {
        // What a run that did not end in order may have left.
        remove(&folder.join(SIGN_INS));
        Websites {
            folder,
            cleared: Default::default(),
        }
    }

    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// The files go at once, so that a window that is killed does not leave what was cleared.
    /// The engine writes what it has then when the window closes.
    pub(super) fn clear(&self) {
        self.cleared.set(true);
        for file in [COOKIES, ENCRYPTED_HOSTS, SIGN_INS] {
            remove(&self.folder.join(file));
        }
    }
}

/// Runs after the engine has been dropped, and so after it has written its files.
impl Drop for Websites {
    fn drop(&mut self) {
        remove(&self.folder.join(SIGN_INS));
        if self.cleared.get() {
            remove(&self.folder.join(ENCRYPTED_HOSTS));
        }
    }
}

/// The engine writes its cookie file when it is dropped: a cookie with no expiry ends with the
/// window, and is taken out before.
impl Drop for Engine {
    fn drop(&mut self) {
        if self.websites.is_some() {
            self.servo
                .site_data_manager()
                .clear_session_cookies(PageKind::Both, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_ins_do_not_stay_and_a_clear_takes_the_files_of_the_engine() {
        let folder = tempfile::tempdir().expect("a folder");
        let all = [COOKIES, ENCRYPTED_HOSTS, SIGN_INS];
        let fill = || {
            for file in all {
                fs::write(folder.path().join(file), "{}").expect("written");
            }
        };
        let left = || all.map(|file| folder.path().join(file).exists());
        fill();
        let websites = Websites::open(folder.path().to_owned());
        assert_eq!(left(), [true, true, false], "at the start");
        fill();
        drop(websites);
        assert_eq!(left(), [true, true, false], "at the end");
        let websites = Websites::open(folder.path().to_owned());
        fill();
        websites.clear();
        assert_eq!(left(), [false, false, false], "when the person clears");
        // The engine writes all three when it ends.
        fill();
        drop(websites);
        assert_eq!(left(), [true, false, false], "after a clear");
    }
}
