<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The data of a display list (#645)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

The tests of `preck/broker/tests/display_list.rs`. The content process in them is a pretended one that writes what it likes into the way to painting that it was given, and the window's thread is a stand-in that waits for a display list's data where `Painter::handle_new_display_list` does. With the code as it was before the change, a list that is announced and not sent, or sent without its data, leaves the stand-in waiting. With the rule behind the queue of the process's thread, a refused message waited there behind a silent list (`a_refused_message_does_not_wait_behind_a_silent_display_list`). Each row below is one piece of `paint.rs` taken out:

| Piece changed | Caught by |
| --- | --- |
| `serve`: the data is not read, the message goes on as it came | `a_display_list_that_is_announced_and_never_sent_does_not_stop_the_window`, `a_display_list_without_its_data_does_not_stop_the_window` |
| `DISPLAY_LIST_WAIT` is nothing | `a_display_list_that_is_a_second_late_is_painted` and seven more |
| the information is waited for with no limit | `a_display_list_that_is_announced_and_never_sent_does_not_stop_the_window` |
| the data is waited for with no limit | `a_display_list_without_its_data_does_not_stop_the_window` |
| a content process may send `DisplayListReceived` | `a_content_process_may_not_send_what_the_first_process_makes` |
| a list that does not arrive is not counted as a refusal | the two tests of the first row that name the missing part |
| no bound on what waits with channels | `only_so_many_display_lists_of_a_process_wait`, `requests_for_font_keys_that_wait_count_with_the_display_lists`, `requests_for_image_keys_that_wait_count_with_the_display_lists` |
| what the thread has read is not uncounted | `a_thousand_display_lists_in_a_row_are_all_painted` |
| requests for font keys are not counted | `requests_for_font_keys_that_wait_count_with_the_display_lists` |
| requests for image keys are not counted | `requests_for_image_keys_that_wait_count_with_the_display_lists` |
| the pipeline that the information names is not checked | `a_display_list_for_another_processes_page_is_refused` |
| `rule` runs behind the queue of the process's thread | `a_refused_message_does_not_wait_behind_a_silent_display_list` |
| a waiting message holds one descriptor more | `waiting_messages_hold_no_more_descriptors_than_5_7a_says` |

**Figures** (a release build of the test, 300 lists of each size, medians; before the change and after it). The time that the stand-in for the window's thread is busy with taking a list's data: 20 kB 12 µs and 47 ns, 500 kB 150 µs and 66 ns, 5 MB 2.8 ms and 130 ns. From the sender to that thread: 53 µs and 59 µs, 214 µs and 239 µs, 2.89 ms and 2.84 ms.

**The smoke test** of `preck-headless`, on 4 processors, the build before the change beside the build after it: with nothing else running, 6 of 6 runs passed with each; with 8 busy loops on the same processors, 11 of 12 passed before (one page failed) and 12 of 12 after.
