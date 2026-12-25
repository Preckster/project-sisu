<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Checks 5, 11 and 26 to 29, and the clipboard window (#398)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

Each piece was taken out alone, by a script that changes one place in the source in the build container, runs the tests of the crate, and puts the file back (the script is not in the repository). A first run with the 27 pieces of the broker left one alive (the write window of check 28 was one hour: the tests used the constant, not five seconds); `a_write_is_let_through_for_five_seconds_after_an_act_and_not_for_longer` now writes the seconds out, and the piece fails it. Every piece below fails a test of its own check, except the last, which is an equivalent change (see its row). `embedder` is `tests/embedder.rs`; `record` is the unit tests of `src/record.rs`; `input` is `what_kind_of_act_an_input_event_of_the_user_is` (in `tests/embedder.rs`).

| Piece taken out | Tests that failed |
| --- | --- |
| 26: `window_held` always allows | `a_refused_message_is_answered_where_its_sender_waits`, `check_26_a_message_may_speak_only_for_a_window_the_process_holds_a_page_of` |
| 26: `control_held` always allows | `check_26_…` |
| 26: `watch_held` always allows | `check_26_…`, `check_29_a_position_and_a_notification_follow_only_an_allow_that_the_window_gave` |
| 26: a dialog's control may be in another window | `check_26_…` |
| 27: `first_process_only` always allows | `check_27_what_only_the_first_process_sends_is_refused_and_answered` |
| 28: `written` always allows | `check_28_the_clipboard_is_written_only_after_the_user_acted_on_the_window` |
| 28: a copy or cut command does not count | `check_28_…`, `the_acts_of_the_user_are_kept_for_each_page_and_a_read_uses_one_up` (record) |
| 28: the write window is one hour | `a_write_is_let_through_for_five_seconds_after_an_act_and_not_for_longer` (record) |
| 29: `allowed` always allows | `check_29_…` |
| 29: a notification needs no allow | `check_29_…` |
| 29: an allow is noted for any answer | `check_29_…` |
| 29: the answer is not watched | `check_11_a_process_has_at_most_so_many_questions_open`, `check_29_…` |
| 5: a `Person` read needs no paste | `a_content_process_that_asks_for_what_it_does_not_hold_is_refused_and_it_is_logged`, `check_5_the_person_reads_only_after_a_paste_and_a_paste_is_one_read` |
| 5: a paste is not used up | `check_5_the_person_…`, the record test above |
| 5: a page reads with no activation | `check_5_a_page_reads_only_with_its_own_unused_activation_and_not_four_seconds_later`, `check_11_a_document_of_another_site_…`, the refused-and-logged test |
| 5: an activation is not used up | `check_5_a_page_…`, the record test |
| 5: the read window is 5 seconds, not 2 | `check_5_a_page_…`, the record test |
| 5: a mouse button coming up is an activation | `input` |
| 5: a key press that is Escape is an activation | `input` |
| 5: a paste is any Ctrl or Meta key | `input` |
| 5: a copy is not a command | `input` |
| 11: the page that asks need not be the process's | `check_11_the_page_and_the_frame_flag_of_a_permission_request_are_the_constellations` |
| 11: `is_frame` is believed | `check_11_the_page_and_the_frame_flag_…` |
| 11: open questions are not counted | `check_11_a_process_has_at_most_so_many_questions_open` |
| 11: an answer does not close its question | `check_11_a_process_…`, `at_most_so_many_questions_are_open_and_an_answer_closes_one` (record) |
| 11: the origin's site is not held | the refused-and-logged test, `check_11_a_document_…`, `check_5_a_page_…` |
| PG10 (the window, `preck/shell`): a read counts a click for 5 seconds | `a_read_of_the_clipboard_uses_its_click_up_and_needs_it_within_two_seconds` |
| PG10: a read does not use its click up | the same |
| PG10: a new click is not a new activation | the same, `the_eighteen_requests_of_section_5_2` |
| PG10: a new document keeps the used click | **none, and none can**: the piece is the line `read_used = false` in the reset of a new document, and a read needs a click that is not older than 2 seconds, which a new document has not got (`gesture_at` is `None`); every new click sets `read_used` to false by itself. The line is kept as the second of two ways to the same end, and the piece is an equivalent change, not a missing test (the document that has no click is `a_read_of_the_clipboard_…`, its last step) |

With nothing taken out (the run of 19 December 2026, after the third round): 36 unit tests in the library, 3 in `arms.rs`, 1 in `asks.rs`, 18 in `embedder.rs`, 21 in `identifiers.rs`, 19 in `pages.rs` and 26 in `rules.rs` all pass; and in `preck-shell` 806 unit tests and the page tests, among them `permission_page` (its step 19 reads the clipboard 4 seconds after a click, in a timer, and is refused).

**The second review's changes (#398, round 2).** The same script, run again with the tests of the library and of `tests/embedder.rs` (`cargo test --no-fail-fast`, so that every test that a piece fails is listed, not only the first binary's), for the pieces that are new: the page's standing in its window (`Standing`: waiting, active, left, or an iframe), the accessibility tree, the title, icon and load status, the ten seconds for a closed page, the notification's origin, and the one that the first review found alive (the number of open questions: the test used the constant, and the piece `MOST_OPEN_QUESTIONS = 17` passed; it now writes sixteen out, and refuses the seventeenth). Each of the 24 was killed (two more, found alive in round 3, follow the table). `record` is a unit test of `src/record.rs`; `embedder` is `tests/embedder.rs`; the three tests of check 26 are written `check_26_tree`, `check_26_tab` and `check_26_grace` for the ones whose names are `check_26_only_the_active_top_level_page_updates_the_accessibility_tree`, `check_26_a_frame_or_a_page_that_left_the_tab_does_not_set_its_title_icon_or_load_state` and `check_26_a_page_that_was_closed_is_named_for_ten_seconds_and_no_longer`, and `check_29_origin` for `check_29_a_notification_names_only_an_origin_of_the_process`.

| Piece taken out | Tests that failed |
| --- | --- |
| 26: a closed page is named for an hour (`RELEASED_GRACE`) | `check_26_grace`, `a_closed_page_is_named_for_ten_seconds_and_not_longer` (record) |
| 26: a closed page is named for ever (the time is not looked at) | `check_26_grace`, the record test above |
| 26: a window is held through a page closed long ago (`knows_webview`) | `check_26_grace`, the record test above |
| 26: a page is held through a page closed long ago (`holds_pipeline_of`, which a control and a request for a permission name) | `check_26_grace`, the record test above |
| 26: an iframe is made the window's page | `check_26_tab`, `check_26_tree`, `a_page_at_the_top_waits_is_active_or_is_left_and_an_iframe_is_none_of_them` (record) |
| 26: an iframe is put into the process as a page that is loading | `check_26_tab`, the record test above |
| 26: making a page active does not leave the one that was | `check_26_tab`, `check_26_tree`, the record test above |
| 26: leaving a page does nothing | `check_26_tab`, `check_26_tree` |
| 26: a page that was left speaks for the top | `check_26_tab`, the record test above |
| 26: a page that is loading speaks for nothing | `check_26_tab`, `check_26_a_message_may_speak_only_for_a_window_the_process_holds_a_page_of`, the record test above |
| 26: the epoch of a tree is not looked at | `check_26_tree`, the record test above |
| 26: an epoch above the current one is let through, one below refused | `check_26_tree`, the record test above |
| 26: the current epoch is refused | `check_26_tree`, the record test above |
| 26: the tree is any page's | `check_26_tree`, the record test above |
| 26: the tree of a page that is loading or was left is let through | `check_26_tree`, the record test above |
| 26: `ChangePageTitle` needs only a window | `check_26_tab` |
| 26: `SetFavicon` needs only a window | `check_26_tab` |
| 27: `NotifyLoadStatusChanged` is passed on from a content process (#678) | `check_27_what_only_the_first_process_sends_is_refused_and_answered` |
| 26: `top_page_held` always allows | `check_26_tab` |
| 26: a late title or icon is counted as a refusal, is passed on, or is excused for an iframe or for a page closed long ago (#695) | `check_26_tab`, `check_26_a_late_title_of_a_page_that_lost_the_tab_is_dropped_and_not_counted` |
| 26: `AccessibilityTreeUpdate` needs only a window | `check_26_tree` |
| 26: `accessibility_of_the_active_page` always allows | `check_26_tree` |
| 29: a notification's origin is not looked at | `check_29_origin` |
| 29: a notification's origin is looked at only when it names a window | `check_29_origin` |
| 11: at most 17 questions open (the piece of the first review that survived) | `check_11_a_process_has_at_most_so_many_questions_open`, `at_most_so_many_questions_are_open_and_an_answer_closes_one` (record) |
| 26: the page at the top of any window speaks for this window (`speaks_for_the_top_of` does not look at the window; found alive by the reviewer's second round) | `check_26_a_top_page_of_one_window_does_not_speak_for_another_window_of_the_process` |
| 26: making a page active leaves the active pages of every window, not of its own (`activate_top_level`; found alive) | `check_26_a_navigation_in_one_window_leaves_the_active_pages_of_the_others` |

**Round 3.** The reviewer's second round took two more pieces out and found both alive: `speaks_for_the_top_of` without the match on the window, and `activate_top_level` leaving the active pages of every window of the process, not only of the window of the page that is made active (a page that `window.open` makes shares its opener's process, so a navigation in it would cost the opener's window its title and its accessibility tree). Each has a test now, in `tests/embedder.rs`, and each piece fails its test and no other (the run of 19 December 2026 with the library and `tests/embedder.rs`: both killed, with nothing taken out 36, 3, 1, 18, 21, 19 and 26 tests pass). The first test has a process hold the active page of one window and only an iframe of another: the title, icon and load status of the first pass, of the second are refused. The second has the process hold an active page in each of two windows, makes a next page active in the first, and shows that the second window's page keeps its title and its tree at its own epoch, that the first window's old page is left, and that the page of one window is not the tree of the other.

**What the tests do not show: the constellation's two calls.** `set_frame_tree_for_webview` (in `components/constellation/constellation.rs`) tells the record of the old page's process that the page is left, and the record of the new page's that it is active (`EventLoop::top_level_left`, `top_level_activated`). The broker's tests cannot see them (the constellation is not in the crate). The engine does, for the second: with `accessibility_enabled` and `dom_servo_helpers_enabled` on, in several processes (`servoshell --headless --multiprocess --webdriver`), a page of one site (`127.0.0.1`), a page of another (`localhost`, another process), back, and forward each ask their layout for an accessibility update (`ServoTestUtils.forceAccessibilityUpdate()`, which gives 13 nodes each time). With the code as it is the first process refuses none of the four, and `preck-headless smoke` (19 passed, 0 failed) shows no `refused embedder` line. With the body of `EventLoop::top_level_activated` made empty, it refuses all four (`refused embedder::AccessibilityTreeUpdate: ... it holds no active top-level page there`). The probe is a script that is not in the repository. The call to `leave_top_level` has no engine test: a page that was left speaks, in the engine's own runs, only for what it may say, so only a process that has been taken over shows the difference; the unit tests of the record and `check_26_tab` and `check_26_tree` are what hold it. **Since #802 an engine test covers both calls and their order** ([the page of check 44](../process-broker/802-what-a-tab-shows.md)).
