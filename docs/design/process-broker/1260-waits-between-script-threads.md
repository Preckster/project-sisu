<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# No script thread waits for another one (#1260)

A frame needs the origin of the page above it, and that page's internal ancestor origin objects list, for `location.ancestorOrigins`. The constellation used to pass the question (`GetDocumentOriginDetails`) on to the script thread of that page, and the asking thread stood still until the answer came. Two script threads that asked each other at the same moment waited for good: pages of two sites that hold frames of each other could stop answering, in one process and in several.

**Now** a script thread tells the constellation both when it makes the document of a page (`SetDocumentOriginDetails`), and the constellation answers from its own records (`Pipeline::document_origin_details`). `GetDocumentOrigin` is answered from the same record. A page that the constellation knows and that has said nothing is answered with an opaque origin. The two messages that carried the questions to a script thread are gone. A page is told of before any frame below it can exist: its script thread sends the record before the messages that make the frame, on the same channel.

**The rule for the message (check 15 of [the broker](../process-broker.md)).** `SetDocumentOriginDetails` is about the sender's own page. The origin that it says is of a site that the process holds, or opaque, or, for a page at `about:blank`, the one that the constellation named as the initiator of its load (a page of another process navigated it). Anything else is refused and not kept. The constellation keeps the list of the origins above only if it is no longer than the pages above in its own tree and each entry is opaque or the recorded origin of the page at that place (`ancestors::list_fits`). A list that does not fit is not kept, and counts as a refusal. Check 17 still says who may ask.

| Piece taken out or changed | Caught by |
| --- | --- |
| Any origin is passed on | `check_15_the_origin_that_a_page_says_is_its_own_is_of_a_site_the_process_holds` |
| The initiator counts also for a page that is not at `about:blank` | `check_15_the_origin_that_a_page_says_is_its_own_is_of_a_site_the_process_holds` |
| A list longer than the pages above is kept; an entry is not compared with its page | `check_15_a_list_of_the_origins_above_is_kept_as_far_as_it_is_of_the_pages_above` |
| A page that has said nothing is told of as no page | `check_15_a_page_that_has_said_nothing_is_told_of_as_one_of_an_opaque_origin` |
| A worker's manager may send the message | `check_37_a_worker_manager_sends_what_a_worker_sends_and_no_page_message` |

No unit test covers the constellation's own part (which tree it reads, and that it asks `list_fits`), as for check 17.

The smoke test's check "frames: two sites that hold frames of each other answer" loads `each-other.html` 25 times, in one process and in several.

## The places where a script thread waits

Read from the code for #1260: every blocking receive in `components/script`, and every message of `ScriptThreadMessage` that carries a sender for an answer. None of those messages is left, so no script thread answers another one's question.

| Who is waited for | Where (examples) | Why no circle of script threads can form |
| --- | --- | --- |
| Another script thread | none | |
| The constellation, which answers from its own records | a page's origin, a browsing context and its frames, whether a page is fully active, the length of the session history, the removal of a frame | It asks no script thread before it answers |
| The constellation, which asks the embedder first | `window.open` | It waits for the embedder, not for a script thread |
| The embedder | `alert`, `confirm`, `prompt`, the clipboard, the window's size and the screen | It is the person or the program around the engine, not a page |
| A service of the first process or its own thread | network, cookies, history states, storage, files, canvas, WebGL, WebGPU, fonts, images, media, Bluetooth, parsing | They ask no script thread |
| The developer tools | a paused debugger, an object's actor | Not a script thread |
| A worker or worklet thread of its own | the start and end of a worker or service worker, a paint worklet (with a time limit), the test worklet | A new worker sends what is waited for before it asks its parent for anything, and no worker waits for an answer from the thread that made it |
| A shared worker's thread waits to be resumed | `sharedworker_host.rs` | Whoever resumes it does not wait for it |
