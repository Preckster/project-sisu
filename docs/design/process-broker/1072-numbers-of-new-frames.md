<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 14: the number of a new frame is a new number (#1072)

Part of [the broker's design](../process-broker.md).

A content process makes the numbers of the frames of its pages, and of the pages in them, and tells the constellation (`ScriptNewIFrame`, `ScriptLoadedURLInIFrame`). The constellation relies on such a number being new. The gate checked only whose it is.

**The gate** passes each number on once. The numbers of a process are counted up, and the engine sends each message right after it has made the number, on one channel. So a new number is higher than every one before it, and the record keeps only the highest that was used for a page in a frame and the highest that was used for a new frame (`ProcessRecord::is_new_frame_page`, `is_new_frame`). That holds however long ago a number was used, and whether its page is there, was closed, was put into another process, or is not known to the constellation yet. It costs the same for a page with a great many frames. A message that is refused uses no number.

This is a rule for the engine too: **the messages must be sent in the order in which their numbers were made.** Code that makes a number, lets another frame be made, and only then sends its message would be refused.

**The constellation** does not rely on the gate. Before it does anything with one of the two messages, it looks whether there is a page with the number of the new page, or a browsing context with that of the new frame (`frame_load::uses_a_number_again`). If so, it drops the message and counts it against the process of the page that the frame is in. Nothing else changes, and all other pages go on.

| Piece taken out or changed | Caught by |
| --- | --- |
| The gate does not look whether the number of the page was used | `check_14_the_number_of_a_page_in_a_frame_is_used_once`, `check_14_a_page_may_make_many_frames_and_no_number_comes_back` |
| The gate does not look whether the number of the frame was used | `check_14_the_number_of_a_new_frame_is_used_once` |
| The gate asks that of a load into an old frame too | the same, and `check_14_a_page_may_make_many_frames_and_no_number_comes_back` |
| The number of the page is not noted, for either message (2) | `check_14_the_number_of_a_page_in_a_frame_is_used_once` |
| The number of the frame is not noted | `check_14_the_number_of_a_new_frame_is_used_once` |
| The constellation does not look at the page, or at the frame (2) | `check_14_the_constellation_makes_nothing_with_a_number_that_is_there` |
| The constellation asks that of a load into an old frame too | the same |
| The constellation does not count the message | the same |

**No unit test covers the call** of `uses_a_number_again` in `Constellation::handle_request_from_script`: a `Constellation` is not built in a test. That honest pages with frames are not refused is seen in the smoke test with several processes.
