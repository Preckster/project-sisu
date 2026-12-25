<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Checks 30 and 31 (#400, slice 1)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

A script in the build container changed one place of `preck/broker/src/profilers.rs` or `src/storage.rs` at a time, ran `cargo test -p preck-broker --no-fail-fast`, and put the file back: 27 pieces (23 in round 1; in round 2 the row about `system-content-` was replaced by five, which also touch `src/record.rs`). Each fails a test of its own check. `profilers` is `tests/profilers.rs`.

| Piece taken out | Tests that fail (all in `profilers`) |
| --- | --- |
| 30: no limit on pending requests for a bottle | `check_30_obtain_bottle_map_cannot_start_unbounded_threads_…` |
| 30: no limit on the bottles that a process is given | `check_30_a_process_is_given_a_bounded_number_of_bottles` |
| 30: a finished request is not counted down | `check_30_obtain_bottle_map_cannot_start_unbounded_threads_…` |
| 30: the limit is not looked at in the rule (`interpose` never refuses) | both of the above |
| 31, memory: any name may be registered | `check_31_the_memory_profiler_takes_a_content_process_reporters_…`, `check_31_the_memory_profiler_of_the_first_process_reads_only_…` |
| 31, memory: a name that is taken is not looked at | `check_31_a_reporter_is_registered_once_and_unregistered_only_by_…` |
| 31, memory: a registered name is not taken (the rule) | the same |
| 31, memory: any reporter may be unregistered | the same, and `…_of_the_first_process_reads_only_…` |
| 31, memory: a late unregistration after the collection is counted, or passed on | `check_31_a_late_unregistration_of_a_collected_reporter_is_dropped_and_not_counted` |
| 31, memory: a collected process may unregister anything, or one name again and again | `check_31_a_collected_process_may_not_unregister_what_it_did_not_hold` |
| 31, memory: a registration read after the collection is counted, at the gate or in the rule (#780) | `a_registration_read_after_the_collection_is_dropped_and_not_counted` (`late.rs`), `check_31_a_registration_that_meets_the_collection_in_the_rule_is_dropped_and_not_counted`, `check_31_the_reporters_of_a_collected_process_are_all_unregistered` |
| 31, memory: late registrations are not bounded, or a name that another process holds is excused (#780) | `late_registrations_are_bounded` (`late.rs`) |
| 39: a late message with a reply sender is counted, or one that the process may not send is excused (#780) | `preck/broker/tests/late.rs` |
| 19, 39: the `Cancel` after a late `Fetch` or `FetchRedirect` is counted, or a refused one is noted (#780) | `the_cancel_of_a_late_fetch_is_not_counted`, `the_cancel_of_a_late_fetch_that_was_refused_is_counted` (`late.rs`) |
| 38: a late WebXR request changes what the gate counts (#780) | `late_webxr_requests_leave_the_gate_as_it_was` (`late.rs`) |
| 39: a message turned away for another reason than the end of the process is excused (#780) | `a_message_turned_away_for_another_reason_is_counted_after_the_close` (`src/gate.rs`) |
| 33, 34: a late `SetImageKey` is counted or passed on, or any key is excused (#780) | `check_33_a_late_image_key_is_dropped_and_not_counted`, `check_34_a_late_image_key_is_dropped_and_not_counted` |
| 31, memory: `Exit` is passed | `…_takes_a_content_process_reporters_…`, `…_of_the_first_process_reads_only_…` |
| 31, memory: `Report` is passed | the same two |
| 31, memory: the script reporter of any event loop is allowed | `…_takes_a_content_process_reporters_and_nothing_else` |
| 31, memory: no limit on reporters | `check_31_a_process_registers_a_bounded_number_of_reporters` |
| 31, memory: an unregistered name is not let go | `check_31_a_reporter_is_registered_once_and_unregistered_only_by_…` |
| 31, memory: any number after `system-content-` is the process's own | `check_31_a_process_registers_the_system_reporter_of_its_own_number_and_no_other` |
| 31, memory: the gate does not wait for the process's number | `check_31_the_system_reporter_waits_for_the_number_of_the_process_and_is_refused_without_one` |
| 31, memory: a process whose number is not known may register it | the same |
| 31, memory: the record never keeps the number | five tests: `…_of_its_own_number_and_no_other`, `…_waits_for_the_number_…`, `…_of_the_first_process_reads_only_…`, `…_takes_a_content_process_reporters_…`, `…_is_let_go_when_the_process_is_collected` |
| 31, memory: the name of a collected process is not let go | `check_31_the_system_reporter_name_is_let_go_when_the_process_is_collected` |
| 31, time: `Get` is passed | `check_31_the_time_profiler_takes_what_a_content_process_times_…` |
| 31, time: `Print` is passed | that one and `check_31_the_time_profiler_of_the_first_process_reads_only_…` |
| 31, time: `Exit` is passed | the same two |
| 31, hang: any event loop may be reported | `check_31_a_hang_alert_names_the_script_event_loop_of_…`, `check_31_hang_alerts_are_few_and_reach_the_constellation_…` |
| 31, hang: a process with no event loop may report | `check_31_a_hang_alert_names_the_script_event_loop_of_…` |
| 31, hang: no limit on alerts | `check_31_hang_alerts_are_few_and_reach_the_constellation_…` |
| 31, hang: the limit is not looked at in the rule | the same |
| 31, memory: the limit on reporters is 4,096, not 64 (round 4) | `check_31_a_process_registers_a_bounded_number_of_reporters` |

Round 4 (the second review's three findings, and the test of `close()` that the reviewer's surviving piece asked for) replaced the two rows about a lifetime limit on namespaces by the ones below, and added the first five. These were run on their own, in `tests/profilers.rs` and the new `tests/memory_profiler.rs` (which runs a real `Profiler` over IPC channels):

| Piece taken out | Tests that fail |
| --- | --- |
| 31, collection: the record is not closed (a registration afterwards is kept) | `check_31_the_reporters_of_a_collected_process_are_all_unregistered` |
| 31, collection: the profiler is not told | the same |
| 31, collection: the names are not let go | the same |
| 31, collection: a closed record takes a reporter | the same |
| 31, `close()` does not wake the gate that waits for the number of the process (`notify_all`) | `check_31_closing_the_record_ends_the_wait_for_the_number_of_the_process` |
| profiler: a reporter that cannot be reached panics the profiler | `a_reporter_whose_process_is_gone_does_not_stop_the_profiler` |
| profiler: a reporter that cannot be reached is not taken out | `a_reporter_whose_process_is_gone_does_not_stop_the_profiler` |
| profiler: no deadline for the answer of a reporter | `a_reporter_that_never_answers_does_not_stop_the_profiler` |
| reporter: an answer that comes after the deadline panics the reporter's thread | `a_reporter_that_answers_after_the_deadline_does_not_panic` |

With nothing taken out: 21 tests in `profilers`, 4 in `memory_profiler` and 1 in `namespace_descriptors` (10 of 10 repeated runs pass); and all the others as before (36 unit tests, 3 in `arms.rs`, 1 in `asks.rs`, 18 in `embedder.rs`, 21 in `identifiers.rs`, 19 in `pages.rs`, 26 in `rules.rs`).

**Round 5 (the Senior's second round on PR 474: the held requests).** The gate of the namespace request was rewritten: while it holds a request for the rate it keeps reading the queue, and holds at most 4. The old rows about the namespace (the rule `namespace_rule_at`, which slept) are replaced by these, run on the new code (`src/profilers.rs`, in the build container, with `tests/profilers.rs` and `tests/namespace_descriptors.rs`):

| Piece taken out | Tests that fail |
| --- | --- |
| 31, namespace: no limit on the requests held | `check_31_requests_held_for_the_rate_keep_at_most_the_held_few_descriptors`, `check_31_the_requests_beyond_the_held_few_are_refused_and_counted` |
| 31, namespace: one more is held than the limit | the same two |
| 31, namespace: a request beyond the limit is dropped and not counted | the same two |
| 31, namespace: the gate sleeps while it holds, and reads once a look (the old behaviour) | the same two |
| 31, namespace: a request over the rate is dropped, not held | the two above, `check_31_a_request_over_the_rate_is_held_until_the_window_allows_it`, `check_31_a_burst_over_the_rate_is_answered_after_the_window`, `check_31_a_held_request_of_a_process_that_is_gone_is_dropped`, `check_31_the_constellation_gives_numbers_at_the_rate_the_gate_allows` |
| 31, namespace: a held request of a closed process is kept | `check_31_a_held_request_of_a_process_that_is_gone_is_dropped` |
| 31, namespace: the rate never counts what it gave | the same six as for a request over the rate that is dropped |

**What the descriptor test shows.** `tests/namespace_descriptors.rs` is a program of its own (it counts `/proc/self/fd`, or on Windows its handles, for the whole program, so no other test may run in it, and it switches IPC on for the whole program: with crossbeam channels a request holds no descriptor and the count could not fail; it asserts `use_ipc()`): the gate at 2 requests in 1.5 seconds, 500 requests sent as fast as they can be, each with a clone of one reply sender. A thread counts the descriptors every 100 microseconds all the while, for the **peak** (the count after the burst cannot tell a router that read every request at once from a gate that does not). It waits until 496 are refused (the 4 held are all that are left), and the peak must be at most the 4 held and the one in the gate's hand over where it began. The 4 held are then answered as the window allows, a later request is answered, and the descriptors are back to where they were. **Round 6** (the reviewer's and the Senior's third round): the gate reads its own channel (`recv` while nothing is held, `try_recv_timeout` while it holds; an error that is not "empty" or "disconnected" is refused as unreadable and counted), so the IPC router never turns a request into a descriptor of the first process before the gate has refused it. The test failed at the head of round 5 (peak +500 by the router) and with `drop(request)` made `mem::forget(request)` (the descriptors are never let go). Run again on the new code (10 pieces, `tests/profilers.rs` and `tests/namespace_descriptors.rs`; the run of 20 December 2026):

| Piece taken out | Tests that fail |
| --- | --- |
| 31, namespace: the gate reads through the IPC router again (round 4) | `check_31_requests_held_for_the_rate_keep_at_most_the_held_few_descriptors` |
| 31, namespace: a refused request is leaked, its descriptor kept (`mem::forget`) | the same |
| 31, namespace: no limit on the requests held; one more is held than the limit; a request beyond the limit is not counted; the gate sleeps while it holds | the same, and `check_31_the_requests_beyond_the_held_few_are_refused_and_counted` |
| 31, namespace: a request over the rate is dropped, not held; the rate never counts what it gave | six tests of `profilers` and the descriptor test (see round 5) |
| 31, namespace: a held request of a closed process is kept | `check_31_a_held_request_of_a_process_that_is_gone_is_dropped` |
| 31, namespace: **an unreadable request is not counted as refused** | **none (survives).** A receiver that fails with an error other than "disconnected" cannot be made with the channels the tests have; the line only counts. Not covered by a test |

With nothing taken out: 21 tests in `profilers`, 4 in `memory_profiler`, 1 in `namespace_descriptors` (10 of 10 repeated runs pass), and the others as before. The engine: `preck-headless smoke` 20 of 20, `--sandbox` 22 of 22, `--single-process` 12 of 12.


**The engine** (a real content process; the smoke test, `preck-headless smoke`, 20 tests with `profilers.html`). Four pieces of the gate were taken out, with a full rebuild each:

| Piece taken out | Smoke test |
| --- | --- |
| The gate of the namespace request refuses every request | fails (`profilers.html` and the one that no content process asked for what it does not hold) |
| A memory reporter's name is never one of a content process's | fails (7 of 19: the frame, cookie, file, redirect, storage and no-request tests) |
| The constellation never tells the record the process's number (round 2) | fails (7 of 19: the frame, cookie, file, shared-worker file, redirect, image and no-request tests: every content process is refused its `system-content-<number>` reporter) |
| The hang alerts of the process's own event loop are refused | **passes (19 of 19).** No smoke page hangs its script thread for long enough to send an alert; the alert's two rules are tested only in `profilers.rs` (mutations above) |

**A flaky test, found and fixed.** The test of check 30 counts threads of this program by name in `/proc/self/task`. In 1 of 25 repeated runs it failed: a thread is counted down as a request a moment before it ends, and a thread's name is set a moment after it starts, so the count was read too early. It now waits for the count and checks again after 50 ms (`wait_for_bottle_threads`). 60 of 60 repeated runs pass (and 25 of 25 in round 2, with 15 tests); all the pieces above were run again with the new test and are still caught.

With the smoke test: the default, `--sandbox` (every content process locked down, no refusal logged) and `--single-process` runs all pass.
