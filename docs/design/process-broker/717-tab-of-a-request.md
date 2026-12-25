<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 42: the tab that a request is for (#717, F47)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

**What it was.** No rule compared the tab that a request names with the tabs that the process holds. A taken-over process could have its requests counted for another tab, and have the question for a password of its own server asked in that tab, where the person takes it for a question of the page they see.

**Every way to send a request** goes through one rule (`resource::tab_of_the_process`, in `request_rules`): `Fetch` on each of its three channels (an answer, a WebSocket, a prefetch) and `FetchRedirect`.

| Who asks | The tab that it names | What happens |
| --- | --- | --- |
| A page, and a frame of the same site | Its own | Passed on |
| A frame of another site | The tab of the page that framed it. The constellation puts the frame's page into the frame's process with that tab | Passed on |
| A dedicated worker | The tab of its page; it runs in the page's process | Passed on |
| A shared worker | The tab of the page that made it, as long as the worker runs. The manager's record holds every page that connected | Passed on while a page of that tab is connected. Later the request goes on for the tab of another page that is connected, or for none |
| A service worker (off by default) | The tab of the page that registered it, through that page's gate. The manager itself asks for the script, for no tab | As for a shared worker, with the pages of that page's process |
| A page that was just closed | Its own | Passed on for 10 seconds (`RELEASED_GRACE`), as for the messages of the other channels |
| A page that another page took the place of, and that stays in the session history; the same for its frames, also one that is still loading | The tab that it was in, which may show another site now | Passed on for 10 seconds. Later the request goes on for a tab whose page is the process's, or for none. When the person goes back, the tab is the page's again |
| A navigation of such a page or frame, or of one that was closed: its first request, or a redirect that the process follows (`FetchRedirect`) | The same | Goes on for **no** tab at once, also when the process has a page in another tab, or another page in this one |
| `navigator.sendBeacon`, the reports of a page's policy and of the Reporting API, the pictures of a notification | The tab of the page or worker that sends them (since #787; none before) | As for any other request of that page or worker |
| Anything that names no tab and is no navigation (the script of a service worker) | None | Passed on for no tab |
| Anything that names a tab of which the process never held a page | | **Refused**, and answered with a network error |
| A navigation that names no tab, or another tab than its page's, also another one of the same process | | **Refused**, the same. Servo's own navigations always name the tab of their page |
| A navigation whose client says that its page is a frame when it is not, or that it is none when it is | | **Refused**, the same |

**Why a tab that was left is not refused.** An honest shared worker would lose the network when the page that made it goes. The process gains nothing by it: it could name the tab that the request is given itself. The record remembers the last 1,024 tabs that were left (`MOST_LEFT_WEBVIEWS`).

**What a tab shows** (the second review, item 1, and the review after it). A page that another page took the place of stays in its process, so that the process "held a page of the tab" for as long as the session history did, while the tab showed another site. The constellation now tells the record of the process, and the managers of the shared workers that the page connected to, whether each page belongs to what its tab shows (`enter_tab`, `leave_tab`). These belong to it:

- the page at the top of the tab, and one at the top that is still loading;
- a frame, there or still loading, while the page that it is in is shown, and every page above that one.

A frame that is still loading in a page that was left does not: the process decides when a load ends, and could keep the tab for good with one that never does. The constellation says it at these moments:

- **Another page takes the place of one**, in the tab or in a frame, and when the person goes back or forward: for every page of the tab, before a page that is shown again is woken, so that what it asks for first is for its tab.
- **The tab's tree of pages goes to painting** (`set_frame_tree_for_webview`): for every page of the tab once more.
- **A page is closed** (`close_pipeline`), a frame that its page removed as well: for that page at once. The process need not confirm that the page has ended.

A frame gives its process the tab only if the page that it is made in is shown at that moment, or a page that was left could keep the tab by making frames; it does when that page is shown again. The constellation works it out before the record holds the frame and before the process is sent it (`a_new_page_belongs_to_its_tab`, the last argument of `hold_pipeline_as`), because the process may use the frame as soon as it hears of it. For the same reason, going back or forward brings back the pages that are still alive before it makes the ones that must load again, which may be frames of them. A frame counts for the tab that it names, but a request for another tab is never moved to a tab that shows only a frame of the process.

**Why a navigation goes by its own page.** The question for a password is asked in the tab of a navigation. A process that follows a redirect itself could hold it back until the tab shows another site, and then follow it to an address that answers 401. So a navigation is for the tab only while the page that it names belongs there (`webview_for_a_navigation`), and it is not moved to another tab, where nobody asked for it. It is not refused, because a frame that an honest page makes in `pagehide` loads. For a number that the process made and the constellation does not know yet, a page or a frame of the process must be in the tab; one that was left or closed does not count.

**Why a page that was left has 10 seconds, and its navigations have none.** The constellation sends a page the order to unload just before it says that the page is left, so what an honest page asks for in `pagehide` and `unload` reaches the gate after that. Without the grace those requests would go on for no tab: the content blocker is asked about them there too (#787), but what it stops is counted for no page, and nobody is asked for a password. It is the time that a closed page has. A navigation gets none of it, because another site may be in the tab a second later, and the question for a password would come up over it. No honest navigation needs it: it names the page that is being loaded, which belongs to the tab from the start, and a page that was left starts none for itself.

**Who the tab's own document is for** (the second review, item 2). The network hands the tab a download, and the window's blocker lets a request go without a question, when the request is the navigation of the tab's own page. Both used to go by the request's destination (`Document`), and the download also by what the client says of the page, and a process writes both. Now both ask `net::download::is_navigation_of_a_tab`: the mode is `Navigate`, the destination is `Document`, and the client is no frame's; and the gate holds a navigation to what the constellation made its page. Another request may still say `Document`, because a service worker's `fetch(event.request)` honestly does; it gets neither. In one process too, the blocker is now asked about the document that a frame goes on to by a link or a script, as a frame's: such a request also says `Document`, and was let go without a question.

**What a request without a tab may do.** What any other request may, and three things less: the network asks nobody for a password for it (`request_authentication`), hands its answer to no tab as a download (`is_download`), and gives it to the window's `ServoDelegate` and not to a tab's `WebViewDelegate`. The window asks its content blocker in both (#787), and counts a stop only in the second. A process can name no tab for a request itself, but not for a navigation.

**The page of a request that is no navigation** (#1306, `for_a_tab_of_the_process`). The window counts what it stops for the page that the request names, also one that it is told of later. So in a request for a tab, a page that the process does not hold in that tab, and whose number it did not make, is taken off; a `keepalive` request, for which the network needs a page, gets one that is nobody's (`PAGE_OF_NO_ONE`). Nothing is refused: a shared worker goes on naming the page that made it. Test: `a_request_that_is_no_navigation_names_no_page_of_another_process`.

**What this does not close.** A taken-over process can name no tab for a request, so that what the blocker stops is counted for no page. The blocker judges a request by the address of the page in the request's client (`top_level_url`), which the first process writes (check 45). (The mark of the window's own download, which the blocker passes over, is refused since #877: check 43.) (The other channels ask what the tab shows since #802: [the page of check 44](../process-broker/802-what-a-tab-shows.md).) For a navigation that goes on for no tab nobody is asked for a password. The blocker is asked about it when its page is a frame. When its page was the tab's own it is not, as for every navigation of such a page.

A page at the top of a tab that is still loading has the tab while the tab still shows the page before it, for as long as its process does not end the load or another navigation takes its place. The tab was sent there, by the person or by the page that it shows, and the question for a password of such a page is honestly asked then.

Each piece was changed alone, and the tests of the library, `tests/rules.rs`, `tests/identifiers.rs` and `tests/request_tabs.rs` ran again:

| Piece changed | Caught by (`check_42_…`) |
| --- | --- |
| The rule taken out | `a_request_for_a_tab_that_the_process_never_held_is_refused` and others |
| A navigation is held to the rule of the other requests; the same, for `FetchRedirect` only (2 pieces) | `a_navigation_is_for_the_tab_of_its_page` |
| A navigation may name any tab that the process holds | the same test |
| Any tab passes for a request that is no navigation | `a_request_for_a_tab_that_the_process_never_held_is_refused` and others |
| A request without a tab is refused | `a_request_without_a_tab_goes_on_without_one` |
| A tab that was left goes on as it was named (2 pieces: the step taken out, the question whether it is held taken out) | `a_request_for_a_tab_that_the_process_left_goes_on_for_one_that_it_holds`, `a_shared_worker_outlives_the_tab_that_made_it` |
| Every tab is replaced, also one that is held | `a_tab_that_was_just_closed_is_still_named` |
| The tab that takes its place is not the one of the lowest page number, or is always none (2 pieces) | `a_request_for_a_tab_that_the_process_left_goes_on_for_one_that_it_holds` |
| The tabs that were left are not remembered | the same test, and the one on the shared worker |
| A tab that was left twice is remembered twice; the bound is another number (2 pieces) | `the_tab_that_was_left_first_is_forgotten_first` |
| A page that was left keeps its tab; has no grace; has a new grace each time the constellation says it (3 pieces) | `a_page_in_the_session_history_does_not_keep_its_tab` |
| A closed page has its grace also when it was left long before | the same test |
| A page that was left may be the one whose tab takes the place of another; the person goes back, and the page does not get its tab again (2 pieces) | the same test |
| A tab that shows only a frame takes the place of another | `a_frame_keeps_the_tab_only_while_its_page_is_shown` |
| Every frame is held as one that is in its tab | the same test, and `a_frame_made_in_a_page_that_was_left_has_no_tab` |
| What a navigation says of its page is not looked at; is not looked at when the page was just closed (2 pieces) | `a_navigation_says_whether_its_page_is_a_frame` |
| A redirect that the process follows goes on for the tab that it names; a navigation is moved to another tab, as any other request is; a navigation goes on as it was named (3 pieces) | `a_navigation_of_a_page_that_was_left_goes_on_for_no_tab` |
| Any page of the process in the tab will do for a navigation; a navigation of a page that was left has the 10 seconds (2 pieces) | the same test |
| The page of a navigation is not looked for among the closed ones; a navigation of a closed page has the 10 seconds (2 pieces) | `a_navigation_of_a_page_that_was_just_closed_goes_on_for_no_tab` |
| A navigation of a number that the constellation does not know is always for the tab that it names; a page that was left lately, one that was closed lately, or one in another tab will do for it (4 pieces) | `a_navigation_of_a_number_that_nobody_knows_needs_a_page_in_the_tab` |
| In `tab_pages.rs`: a frame that is loading counts whatever page it is in; only the page that a frame is in is looked at, and none above it; a frame of a page that is still loading counts (3 pieces) | `a_frame_belongs_to_its_tab_while_every_page_above_it_is_shown` |
| In `tab_pages.rs`: a page that is loading does not count; one that was left does (2 pieces) | `a_page_at_the_top_belongs_to_its_tab_while_shown_or_loading` |
| In `tab_pages.rs`: a frame of a page that is gone counts | `a_page_that_is_not_known_belongs_to_no_tab`, `a_page_that_is_made_belongs_to_its_tab_while_the_page_it_is_in_is_shown` |

Which pages belong to what a tab shows is judged apart from the constellation (`components/constellation/tab_pages.rs`) and has unit tests. The constellation's calls themselves have a test of the whole engine since #802 ([the page of check 44](../process-broker/802-what-a-tab-shows.md)). It does not cover the order in which going back takes a live page and a frame that must load again. That the constellation says something of each new page before the process hears of it is kept by the compiler: `hold_pipeline_as` cannot be called without it.
