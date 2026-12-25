<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 17: messages about frames say no more than the engine needs (#995)

Part of [The first process checks what a content process asks for](../process-broker.md), which has the rule itself in its table of checks. [The page on origins](737-ancestor-origins.md) (#737) found five messages that told a content process more about its browsing context group than the engine asks for.

| Message | What a process that was taken over could learn or do | Now |
| --- | --- | --- |
| `GetBrowsingContextInfo` | The shape of the tree of frames in the other windows of the group | Only about a page of the process, or one above such a page: the rule of the origins (`Named::OwnOrAncestor`) |
| `IsCurrentlyFullyActive` | When a frame beside it, or another window, goes to another page | The same rule |
| `ForwardKeyboardScroll` | Scroll any page of the group | The same rule |
| `ScriptLoadedURLInIFrame` | Whether any page of the group has completely loaded, by naming it as the old page of an iframe | The message has no old page any more. The constellation takes the page that the iframe shows from its own record (`components/constellation/frame_load.rs`) |
| `RemoveIFrame` | The numbers of all pages in the iframe and in the frames below it, those of other processes and those in the history too | The answer is empty. The engine waits for it, so that the iframe is gone when the script goes on, and never read what was in it |

**Why the old page is left out and not checked.** The engine names the page that its iframe element knows, and hears of a new one a moment after the constellation has put it there. A page that loads something into the iframe in that moment names the page before, and does nothing wrong. A rule would refuse it. The constellation knows better in any case.

**Who asks.** A page used to send `GetBrowsingContextInfo` about its parent in the parent's name, and the gate put a page of the process in its place: the one with the lowest number in that web view, not the one that asked. With this rule that would be wrong. If that page was just being closed, a frame that is there would be told that nothing is above it. So the engine now says which page asks (`script_window_proxies.rs`), the gate changes nothing, and a message in the name of a page of another process is refused by check 13 like any other.

**A page that is being closed** may still ask about the pages above it, as for the origins: it is answered as if they were gone (`None`, `false`, no scrolling), and that is not counted as a refusal. The iframe can be removed between two questions of one load, so the engine must bear `None` from `GetBrowsingContextInfo` right after `IsCurrentlyFullyActive` said `true`: the page then has no parent, and its script thread goes on (`script_thread.rs`). The same can happen one level up, between the question about the parent and the one about the parent's parent. Then the engine keeps no window proxy for the parent (`script_window_proxies.rs`): one that knows nothing above it would stay, and the next page of the process in that parent would take it for `window.top`. No test covers these moments.

| Piece taken out or changed | Caught by |
| --- | --- |
| Any page of the group may be named again, for each of `GetBrowsingContextInfo`, `IsCurrentlyFullyActive`, `ForwardKeyboardScroll` (it names nothing that is checked) | `check_17_a_page_is_named_by_its_process_and_by_those_of_the_frames_in_it` |
| A refused `GetBrowsingContextInfo` or `IsCurrentlyFullyActive` is not answered | the same |
| Only a question for an origin is answered without a refusal while the page is being closed | `check_17_a_page_that_is_being_closed_may_name_the_page_that_was_above_it` |
| A page may speak for its parent in another process again | `check_13_a_page_asks_about_its_parent_in_another_process_for_itself` |
| A refused `RemoveIFrame` is not answered | `a_refused_query_is_answered_and_not_waited_for` |
| A load into an iframe never replaces the page that is still loading; it always does; it does when the page is gone | `check_17_a_frame_is_replaced_while_the_page_that_it_shows_is_loading` |

That the old page and the list of removed pages are gone needs no test: the messages have no place for them, so code that uses them does not compile.

**No unit test covers the constellation's own part**: that it gives `frame_load.rs` the page that the iframe shows, and that the engine names the page that asks. The smoke test and the web platform tests with several processes show that no honest page is refused.
