<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Checks 13 to 18 (#396)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

Each piece was taken out alone (a script in the build container changes one place in the source, runs `cargo test -p preck-broker --no-fail-fast`, and puts the file back; the first run of it is listed with the one that was repeated). Every piece fails a test of its own check. `pages` is `tests/pages.rs`; `asks` is `tests/asks.rs` (a real content process).

| Piece taken out | Tests that fail |
| --- | --- |
| 13: the page that a message is for is not looked at | `check_13_…`, `a_refused_query_is_answered_…`, `asks` |
| 13: the web view of the page is not compared (`holds_pipeline_of`) | `check_13_…`, `check_18_…` |
| 13: a page that was closed is not remembered | `check_13_…` |
| 13: every number is the process's own (`made_by_process`) | `check_13_…`, both `check_14_…`, `check_18_…`, `asks` |
| 13: the placeholder web view of a worker's global is not accepted for its page | `check_13_…` |
| 13: the placeholder web view is accepted for any pipeline | `check_13_…` |
| 13: a page's question about its parent in another process is not made the process's own (`about_a_page_of_another_process`) | `check_13_a_page_asks_about_its_parent_…` (found by the smoke test: without it, a frame of another site crashes, see 4.3) |
| 13: a number that the constellation put into another process stays the maker's (`give_away_pipeline` does nothing) | `check_13_a_number_that_the_constellation_put_into_another_process_…` |
| 13: the constellation does not tell the other processes (`pipeline_is_of_one_process` is not called) | **no test shows it**: `Constellation` is not built in a test. An iframe of another site loads in several processes since #408, so the smoke test now has a page of another process whose number the parent made, but it does not try to speak for it. The record's half is the test above; the call is one line in `Constellation::new_pipeline` and is on the list of what the reviewer should look at |
| 14: `own_pipeline` always allows | both `check_14_…` |
| 14: `own_webview` always allows | `check_14_a_page_that_a_message_gives_…` |
| 14: the creator of a load is not looked at | `check_14_a_page_that_a_message_gives_…` |
| 14: the web view of an iframe, the number of a new page, the number of a new iframe, the address of a new iframe: each | `check_14_an_iframe_is_made_…` |
| 14: the page that posts a message is not looked at | `check_14_a_page_that_a_message_gives_…` |
| 14: the page of a forwarded message is not looked at | `check_14_a_page_that_a_message_gives_…` (a test was added for this arm after the first run, in which this piece survived) |
| 15: `address_of_a_held_site` always allows | `check_15_…` |
| 15: `origin_of_a_held_site` always allows | `check_15_…`, `check_14_a_page_that_…` |
| 15: the origin that a page posts from is not looked at | `check_14_a_page_that_…` |
| 15: `history_address` always allows | `check_15_the_address_of_a_history_entry_…`, `check_14_…` (the page that posts), `asks` |
| 15: `may_navigate_to_fragment_of` always allows | `check_15_the_address_of_a_history_entry_…` |
| 15: the origin of a history entry is a site that the process holds (the old rule) | `check_15_the_address_of_a_history_entry_…` |
| 15: the address of a passed history entry is not noted (`note_history_address`) | `check_15_the_address_of_a_history_entry_…` |
| 15: the address of a passed history entry is noted for the first page of the process, not the page that sent it | `check_15_the_address_of_a_history_entry_…` (this piece survived the first run; the test then got a second page of the process) |
| 16: `SetFinalUrl` is believed | `check_16_…` (three tests), `asks` |
| 16: the network's answers do not make an address final | the three `check_16_…` |
| 16: the answers are not noted for the page, in the record or by the gate (`note_answer`) | the `check_16_…` that need an answer |
| 16: an answer is noted for any page of the process, not the one that the request names | `check_16_an_answer_to_a_navigation_of_another_page_…` |
| 17: `check_named` never refuses | `check_17_…` |
| 17: a pipeline named by a message, the target of a `PostMessage`, the iframe that is removed, the closing of a web view, the old page of an iframe: each | `check_17_…` |
| 17: `check_named` does not look at the sender (`Pages::knows_page`) | `check_17_a_page_that_is_closed_or_that_nobody_put_anywhere_…` |
| 17: the gate does not look at the sender of a message that names a page (`holds_live_pipeline`, `made_and_not_given_away`) | `check_17_a_page_that_is_closed_or_that_nobody_put_anywhere_…` |
| 17: a sender that the constellation does not know is not looked for in the processes (`named_pages_are_the_senders`) | **no test shows it** (`Constellation` is not built in a test, and the smoke test's pages are known while they speak); `check_named` with a sender that the constellation does not know (`Stranger`) is the test of the rule that this function applies |
| 17: a refused query is not answered (its reply is dropped) | `a_refused_query_is_answered_and_not_waited_for`, `asks` (the first run of this piece held the reply and the test waited for ever; it drops it) |
| 18: a pipeline, a numbered pipeline, a web view, a painter: each looked at | `check_18_…` (`asks` for a pipeline and a painter) |
| 18: what only the first process sends to painting is passed on | `check_18_…` |
| 18: a numbered pipeline is made into one (index 0 panics) | `check_18_…` |

With nothing taken out: 29 unit tests, 3 in `arms.rs`, 1 in `asks.rs`, 25 in `rules.rs`, 18 in `pages.rs`.

The second review's three findings (A6, A7, A8) and the binding of a final address to the navigation that the constellation named the page for (round 1) were taken out one at a time in a second run (the 15 pieces of the rows above marked 13, 15, 16, 17 and the three of check 16 and 8 that #405 shares): each fails a test of its own check, and with nothing taken out all pass.
