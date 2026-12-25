// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window knows about the page. It is plain data, so that the self-check can be tested
//! without an engine.

/// What the engine reports about the page, at one moment.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PageState {
    pub url: Option<String>,
    pub title: Option<String>,
    /// Whether the page, and everything it needs, has finished loading.
    pub loaded: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// How many changes the engine has reported so far (address, title, load state, history
    /// moves). It only ever grows.
    pub changes: u64,
    /// How many times a page has finished loading so far.
    pub loads: u64,
    /// Why the page crashed, if it did.
    pub crashed: Option<String>,
    /// Whether that is because no content process was started: this system cannot lock one down.
    /// Never to be read from the words of `crashed`, which a content process can write.
    pub no_lockdown: bool,
    /// What the engine's own page for a load that failed says, while that page is on screen. The
    /// window shows a page of its own in its place (`broken/failure.rs`, section 5 of
    /// `docs/design/ux/broken-site.md`). `None` for a page that loaded.
    pub failure: Option<LoadFailure>,
    /// Whether the page has the title of one of the engine's pages for a failure and has not
    /// been read yet to see whether it is one, so that `failure` may still come. The history
    /// waits for it (rule HI1).
    pub reading_failure: bool,
    /// Counts the readings that set `failure`. It tells one `failure` from a later one that says
    /// the same, and a new document alone does not change it.
    pub failure_read: u64,
    /// The site's own icon, once the engine has handed one over for this page.
    pub icon: Option<crate::site_icon::SiteIcon>,
}

/// What the window learns of a failed load from the engine's own page for it, which is all the
/// engine says (section 16 of `docs/design/ux/broken-site.md`): the engine does not tell the
/// window that a load failed, so the page is recognised by its title and its shape, as
/// `preck-headless` does (`LOAD_ERROR_SCRIPT`), and its words are read out.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadFailure {
    /// Which of the engine's two pages it is.
    pub kind: LoadFailureKind,
    /// The engine's own words, as the page holds them: the reason for an error, the text of the
    /// certificate error for the other.
    pub reason: String,
    /// The address that failed, as the engine reports it.
    pub address: String,
}

/// The engine's own pages for a load that failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadFailureKind {
    /// "Could not load the requested page: {reason}", title `Error loading page`
    /// (`neterror.html`).
    Error,
    /// The page with the buttons "Go back (recommended)" and "Allow certificate temporarily",
    /// title `Certificate error` (`badcert.html`).
    Certificate,
}

/// The line that says why a page could not be loaded, if it is wanted.
pub fn load_error_line(failure: &LoadFailure, wanted: bool) -> Option<String> {
    wanted.then(|| {
        format!(
            "preck-shell: a page could not be loaded: {}",
            failure.reason
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn why_a_page_could_not_be_loaded_is_said_only_when_wanted() {
        let failure = LoadFailure {
            kind: LoadFailureKind::Error,
            reason: "Connection refused".to_owned(),
            address: "http://127.0.0.1:8733/find.html".to_owned(),
        };
        assert_eq!(load_error_line(&failure, false), None);
        assert_eq!(
            load_error_line(&failure, true).as_deref(),
            Some("preck-shell: a page could not be loaded: Connection refused")
        );
    }
}
