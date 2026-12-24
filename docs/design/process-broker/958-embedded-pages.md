<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 18: the pages that a display list embeds (#958)

Part of [the broker's design](../process-broker.md).

A display list draws an `<iframe>` with an item that names the page in it. The gate reads the items and lets a list name only the pages that are in frames of its own page.

**What the first process knows.** The constellation tells the record of a page's process of each page that it makes in a frame of that page (`Constellation::place_page`), before any process holds the new page. Whose frame it is comes from the constellation's own browsing context, not from the message that started the load. The record keeps this for as long as the constellation holds the page that the frame is in, also when the page in the frame is closed: two small entries for each page that was ever made in a frame of that page. Every record first forgets the number when the constellation makes a page with it (`event_loop::place_page`), so that a number that is used again is in no old frame. (Since #1072 the gate [refuses such a number](1072-numbers-of-new-frames.md).)

**What the gate does** with each list, on the process's own thread (`Gate:paint`):

| The list | What happens |
| --- | --- |
| embeds pages that the constellation made in frames of its page | painted |
| embeds its own page, another page, or one page twice | refused and counted |
| has other embedded pages in its information than in its items (painting reads the first, WebRender the second) | refused and counted |
| embeds a page that was made in a frame of its page and is closed, however long ago | painted. The page may never hear of the one that took the place: if its script sends the frame to a third address first, it waits for that one and goes on embedding the closed page. WebRender has no list for a closed page and draws nothing there |
| embeds a number of the process's own that the constellation has not heard of | the gate waits for the constellation, at most 5 seconds (`DISPLAY_LIST_WAIT`), and then refuses. The process makes the number of a new frame's page itself and says so on another channel, so an honest list can be here first. The gate looks at nothing behind the first such number until it is known, and when it wakes it goes on at that number. At the end it goes through the whole list once more, because a number that it knew can have been used again meanwhile; it does not wait for such a one. So for one list the gate goes at most twice over the embedded pages while it holds the record's lock, which the constellation takes too, however often it wakes. The number of frames that a page has had is not bounded, so the length of one such walk is not either |
| has frames, and is for a page that is closed, or whose own frame was never made, or that left its tab and embeds a number that the constellation does not know | dropped, not counted: nobody sees it, and an honest page gets here by being closed at the wrong moment |
| asks for something that our layout never makes | refused and counted |
| cannot be read | refused and counted, and no other list of the process is read |

**The scene always ends.** A page is made after the page that it is in, so what the gate lets through has no circle. The gate does not know which lists WebRender still holds. So the painter keeps, for the lists that it has given to WebRender, which page embeds which (`EmbeddedPages`, `components/paint/embedded_pages.rs`). It leaves out a list that would close a circle, or that embeds a page that another page's list embeds. Each page is then built at most once for a scene. This holds with every page in one process too.

**Input goes to a page of its own tab.** Whatever page painting names, `ConstellationWebView::forward_input_event` sends an input event only to a page of the web view in which it happened. An event for another one is dropped, and the window is told that nobody handled it.

**What it costs** (release build, Linux, 300 lists of each size, one at a time; `figures` in `tests/display_list.rs`). The reading is on the process's own thread in the first process. For each list, the window's thread goes once through the embedded pages of the window's lists (`EmbeddedPages::install`), which was not measured apart:

| Items in the list | Bytes | Reading the items, median (95th) | Sender to the window's thread, with the reading, median (95th) |
| --- | --- | --- | --- |
| 250 | 20,934 | 0.002 ms (0.003 ms) | 0.05 ms (0.08 ms) |
| 6,000 | 498,184 | 0.03 ms (0.03 ms) | 0.27 ms (0.77 ms) |
| 60,000 | 4,980,184 | 0.36 ms (0.51 ms) | 2.9 ms (3.4 ms) |

Each piece was changed alone:

| Piece changed | Caught by |
| --- | --- |
| A list may embed its own page | `check_18_a_display_list_that_embeds_itself_is_refused` |
| A list may embed a page twice, or a frame of another page; the gate waits for a number of another process, for one that was given away, or for a closed page (5) | `check_18_a_display_list_embeds_only_the_frames_of_its_page` |
| The information may name another number of pages than the items, or other pages (2) | `check_18_the_information_names_the_pages_that_the_items_embed` |
| What the record refuses is painted | `check_18_a_display_list_embeds_only_the_frames_of_its_page` and five more |
| A closed page is forgotten | `check_18_a_page_whose_frame_was_closed_is_painted` |
| A number that is used again is not forgotten, or stays with its old frame too (2) | `check_18_a_number_that_is_used_again_is_not_in_its_old_frame` |
| The whole list is looked at while a number in it is not known | `check_18_a_list_that_embeds_many_unknown_pages_does_not_hold_up_the_constellation` |
| The gate begins at the first number again each time it wakes | `check_18_a_list_that_embeds_many_known_pages_does_not_hold_up_the_constellation` |
| The whole list is not looked at once more at the end, or a number that was forgotten is waited for (2) | `check_18_a_page_that_is_forgotten_while_the_gate_waits_for_another_is_refused` |
| `place_page`: the other records do not forget the number, or the record of the frame's page is not told (2) | `a_page_is_in_the_frame_that_it_was_made_in_last_and_in_no_other` |
| A number that the constellation does not know is allowed | `check_18_a_frame_that_the_constellation_never_hears_of_is_refused` |
| Such a number is not waited for, or the gate is not woken when the constellation hears of it (2) | `check_18_a_frame_that_the_constellation_hears_of_a_moment_later_is_embedded` |
| A late list is painted; the list of a page that left its tab is counted; a process that has ended is waited for, or its end wakes nobody (4) | `check_18_a_list_with_frames_for_a_page_that_is_gone_is_dropped_and_not_counted` |
| The frames of a closed page stay | `check_18_a_page_has_none_of_the_frames_of_an_earlier_one_with_its_number` |
| A list may ask for what layout never makes | `check_18_a_display_list_asks_for_nothing_that_layout_never_makes` |
| After a list that cannot be read, the next is read | `a_display_list_that_cannot_be_read_is_refused_and_no_other_is_read` |
| `EmbeddedPages`: a circle is allowed, or only looked for in the page itself (2) | `a_circle_of_embedded_pages_is_refused` |
| `EmbeddedPages`: the lists of two pages embed one page | `a_page_is_embedded_by_the_list_of_one_page` |
| `EmbeddedPages`: a replaced or a removed list is not forgotten (2) | `a_list_that_is_replaced_or_removed_embeds_nothing` |
| Input goes to a page of another web view | `input_goes_to_a_page_of_the_web_view_that_it_happened_in_and_to_no_other` |
| The constellation does not tell of a frame's page, in either of the two places (2) | `preck-headless smoke`: honest pages with frames are refused |
| The painter does not go by the answer of `EmbeddedPages` | **nothing**: a `Painter` needs a GL context, and no honest page makes such a list. Read only |
