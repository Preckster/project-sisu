<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A person asked for the page (#1348)

A navigation that the person made with the browser itself (a typed address, a bookmark, a link from another program, a tab's first page) is sent with `Sec-Fetch-Site: none`. A server takes such a request to be no page's doing, so a content process must not be able to say it of a request of its own.

The constellation marks the load (`LoadData::user_navigation`), and the content process copies the mark into the request (`RequestBuilder::user_navigation`). As part of check 8:

- A load that a content process **sends** with the mark is refused (`load_data` in `preck/broker/src/constellation.rs`).
- A **request** with the mark is passed on only if it is a navigation of a page that the constellation put into the process with a marked load (`only_a_person_says_a_person_asked` in `resource.rs`, `ProcessRecord::is_user_navigation`). Redirects of that navigation keep the mark.

**A tab for a link of a page** has no mark. When the embedder opens a middle-clicked link itself (the window does), the engine's `MiddleClickedLink` says what the load is to say of the page (`LinkLoad`: origin, referrer, policy, and what `upgrade-insecure-requests` upgrades), the window hands it back (`WebViewBuilder::opened_by_link`), and the constellation makes the load from it, only for a `WebView` of the same kind, private or not, as the page's (the page's process says which; the broker does not check that either). The broker passes the message on only with an origin of a site that the sender holds, because the new tab's process may then make the request for it (check 7); `a_middle_clicked_link_is_refused_with_the_origin_of_another_site` in `preck/broker/tests/embedder.rs`. The referrer, the policy and what is upgraded are not checked: the broker does not check them on a request either.

**What is left.** The record does not hold the method or the body of the load, so a taken-over process that was given such a page may send its one navigation, to the address that the person chose, with a method of its own.

Tests: `check_8_a_load_that_says_a_person_made_it_is_refused` and `check_8_only_a_page_that_a_person_loaded_says_a_person_asked` in `preck/broker/tests/pages.rs`; the headers at a server in `components/servo/tests/multiprocess/link_headers.rs`.
