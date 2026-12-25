// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a load that a content process sends says of itself, where the constellation can compare
//! it with what it knows (docs/design/process-broker/1138-who-started-a-load.md).

use servo_constellation_traits::LoadData;
use servo_url::ServoUrl;

/// Whether this is the load of the initial `about:blank`, which is no navigation. Only an
/// `about:blank` load can be it, whatever the message says.
pub(crate) fn is_initial_about_blank(load: &LoadData) -> bool {
    load.is_initial_about_blank && load.url.as_str() == "about:blank"
}

/// The load that a reload of the page with the load `stored` brings back: that of the page that
/// crashed, if `stored` is the load of the page shown for the crash. No other load has one to
/// give, whatever it carries.
pub(crate) fn load_after_crash(stored: &LoadData) -> Option<&LoadData> {
    stored.crash.as_ref()?;
    stored.before_crash.as_deref()
}

/// Whether the result of a `javascript:` URL may be loaded at `url`. The result has the address
/// of the document that it takes the place of; `pages` are the addresses of the pages that run
/// in that document's event loop, its own among them. The others count because
/// `document.open()` gives a document the address of another page of its event loop, and the
/// constellation is not told. A fragment is no part of it.
pub(crate) fn is_address_of_a_page<'a>(
    url: &ServoUrl,
    pages: impl IntoIterator<Item = &'a ServoUrl>,
) -> bool {
    let address = |url: &ServoUrl| {
        let mut url = url.clone();
        url.set_fragment(None);
        url
    };
    let wanted = address(url);
    pages.into_iter().any(|page| address(page) == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> ServoUrl {
        ServoUrl::parse(text).expect("an address")
    }

    #[test]
    fn check_15_a_result_load_is_at_the_address_of_a_page_of_the_event_loop() {
        let pages = [url("http://a.example/one?q#top"), url("about:blank")];
        for at in [
            "http://a.example/one?q",
            "http://a.example/one?q#else",
            "about:blank",
        ] {
            assert!(is_address_of_a_page(&url(at), &pages), "{at}");
        }
        for at in [
            "http://a.example/one",
            "http://a.example/two?q",
            "http://b.example/one?q",
        ] {
            assert!(!is_address_of_a_page(&url(at), &pages), "{at}");
        }
    }

    #[test]
    fn check_15_only_the_page_shown_for_a_crash_brings_a_load_back() {
        let mut stored = LoadData::new_for_no_page(url("http://a.example/"));
        let crashed = LoadData::new_for_no_page(url("http://b.example/"));
        stored.before_crash = Some(Box::new(crashed));
        assert!(load_after_crash(&stored).is_none());

        stored.crash = Some("text".to_owned());
        let kept = load_after_crash(&stored).expect("the kept load");
        assert_eq!(kept.url, url("http://b.example/"));
    }

    #[test]
    fn check_15_only_an_about_blank_load_is_the_initial_one() {
        let load = |at: &str, said: bool| {
            let mut load = LoadData::new_for_no_page(url(at));
            load.is_initial_about_blank = said;
            load
        };
        assert!(is_initial_about_blank(&load("about:blank", true)));
        assert!(!is_initial_about_blank(&load("about:blank", false)));
        assert!(!is_initial_about_blank(&load("http://a.example/", true)));
    }
}
