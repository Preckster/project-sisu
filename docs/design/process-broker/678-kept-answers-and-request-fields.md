<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 12: a kept answer, and every field of a request and of an answer (#678, #716)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

**A kept answer.** The network keeps the answer to a request that has a `preload_id`, and gives it to a later request whose client names that number in its `preloaded_resources`. The process writes both, and the network does not compare the modes of the two requests. So a process could ask for a page of another site with `no-cors` (the filter gave it nothing), have the answer kept, and then name it in a request of mode `same-origin` or `cors` for the same address. The answer was still opaque, but only a `no-cors` request was filtered, so the process was given the whole body, which had been fetched with the user's cookies. This was on `dev` since check 12 was made. Now the answer to every `Fetch` that is no navigation is filtered, whatever its mode and whatever its client names (`resource::watch`). The gate does not list the ways that lead to an opaque answer, because the next one is known already: a service worker may answer a request of any mode, and step 3.5.7 of the Fetch Standard's HTTP fetch, which makes an opaque answer to a request that is not `no-cors` a network error, is not in Servo. A page notices nothing: an answer that is not opaque (of the page's own site, or allowed by CORS) goes on whole. It costs `same-origin` and `cors` requests the one step through the first process that `no-cors` requests took already.

**Whose answer it is.** The network has one store of kept answers for all processes and does not ask who made a number. Only its 122 random bits kept a process from naming another's, which gives it an answer that is not opaque whole, or from using it again, which puts the new answer in the place of the old one. Now **no number that a process chose reaches that store** (`resource::number_kept_answers`): the first process makes a new one for each request whose answer is to be kept, and the record of the process notes which of the process's numbers it stands for (`ProcessRecord::keep_answer`). The names in a request are translated through that note. So a process that names or uses another's number, or even the network's own, reaches nothing but its own answers. A name that is not in the note is taken out and the request goes on, so the network fetches the address as if there were no preload. It is not refused, because honest pages send such names: `Window::request_client` puts the document's whole map of preloads into every request, and a preload that a rule refused is in the map as well (`<link rel=preload href="file:...">`). Each of the page's later requests would be refused for it.

The note is the record's own, holds 1,024 answers (`MOST_KEPT_ANSWERS`, the oldest forgotten first; a page that still names a forgotten one has the address fetched again), and goes with the process (`close`). A request that a rule refused is not noted. The network lets go of a kept answer when a request uses it; the note does not hear of that, and the name then finds nothing. **The network's store (#752).** An answer that no request uses goes when its page goes (the constellation tells the network, `ForgetPreloadsOfPage`, which only the first process sends; the pages of a process that ends go the same way), nothing is kept for a preload that arrives after that (the network remembers the last 1,024 pages that went), and the store is bounded for each page and for all pages, the oldest going first (`components/net/fetch/preload_store.rs`). The page of a preload is what the process says, so it is the bounds for all pages that hold against a process that was taken over.

**The other ways to send a request (#716).** The answers to `FetchRedirect` and to a `Fetch` in mode `navigate` are not filtered, and their addresses are believed (check 8). The network looks for a kept answer for neither, but the gate does not rely on that: a navigation whose client names one is refused (`resource::a_navigation_names_no_kept_answer`). Servo's own navigations name none. On the channels `WebSocket` and `Prefetch` the network sends the process no body.

**Every field.** `resource::check` has no wildcard arm, so a new *message* does not compile until it has a rule. A new *field* did compile. `resource::every_field_is_known` names each field of `RequestBuilder` and `RequestClient`, and `orb::what_goes_on` each field of the `Metadata` of an opaque answer, without `..`. That is a check of the compiler's and has no test of its own; it was tried with the next change of Servo's that adds such fields (`Cache.put()`, section 6.0a).

| Piece changed | Caught by |
| --- | --- |
| 12: only a `no-cors` request, or one that names a kept answer, is filtered | `check_12_an_opaque_answer_is_filtered_for_a_request_of_any_mode` |
| 12: only a request that is not `no-cors` is filtered | `check_12_a_cookie_bearing_cross_site_answer_…` and other tests of check 12 in `tests/rules.rs` |
| 12: the process's own number goes to the network | `check_12_an_answer_that_was_kept_for_another_process_is_neither_named_nor_replaced` |
| 12: the same, for `FetchRedirect` only | `check_12_a_redirect_does_not_use_the_number_of_a_kept_answer_again` |
| 12: the same, for a prefetch only (`FetchChannels::Prefetch`) | `check_12_an_answer_that_was_kept_for_another_process_is_neither_named_nor_replaced` |
| 12: a name that is not in the note goes on | `check_12_an_answer_that_was_kept_for_another_process_is_neither_named_nor_replaced`, `check_12_a_preload_that_was_refused_does_not_stop_the_later_requests_of_its_page`, `check_12_the_numbers_of_kept_answers_go_with_the_process` |
| 12: a name goes on as the process wrote it | `check_12_an_answer_that_was_kept_for_another_process_is_neither_named_nor_replaced` |
| 12: a request's own number is noted before its names are translated | the same test |
| 12: the note has no bound, or only its order has one; the newest is forgotten instead of the oldest (3 pieces) | `check_12_the_oldest_kept_answer_is_forgotten_first` |
| 12: the note stays when the process ends; a record that is closed still notes (2 pieces) | `check_12_the_numbers_of_kept_answers_go_with_the_process` |
| 12: a request is noted before the rules are asked | the same test |
| 12: a navigation may name a kept answer | `check_12_a_navigation_that_names_a_kept_answer_is_refused` |
| 12: the same, for `FetchRedirect` only | the same test |
| 12: the redirect's address, the redirect taint or the TLS details of an allowed answer are dropped (3 pieces) | `everything_else_that_the_network_says_of_an_allowed_answer_goes_on` (`src/orb.rs`) |
| 12: the cookie of an allowed answer goes on | the same test, and `an_allowed_answer_is_passed_on_in_order_without_the_cookies_it_set` |
| 12: the mark for the Cache API stays on a request; the same, for `FetchRedirect` only | `check_12_no_answer_is_kept_for_the_cache_api_while_it_is_off` |
| 12: the handle of an answer kept for the Cache API goes on | `everything_else_that_the_network_says_of_an_allowed_answer_goes_on` (`src/orb.rs`) |
| Servo's `Cache.put()` on top, with the gate as it was before | nothing: `preck-broker` compiles |
| The same, with this gate | `preck-broker` does not compile: the two new fields are not named |
