<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The address that `document.open()` gives (#1410)

Check 15 of [the first process checks what a content process asks for](../process-broker.md).

`document.open()` gives a document the address of the document that called it, and no message says so. A frame at `about:blank` that its parent wrote into is at the parent's address, and its `history.replaceState()` there was refused.

**What the first process records.** For a page that begins as `about:blank` or `about:srcdoc`: the page whose frame it is, or that opened its window, and the origin of the blank document. The gate notes a new frame when it passes `ScriptNewIFrame` on, before the constellation hears of it, because the frame's script runs on at once. The constellation notes a window that a page opens, and a frame that it navigates to a blank page. Who the maker is, is checked: it is a page of the sender's process.

**What it allows.** `PushHistoryState`, `ReplaceHistoryState` and `NavigatedToFragment` of such a page are judged by its own addresses and by those of its maker (and, through blank makers, further up) that are of the blank document's origin. Not for a sandboxed origin, not after the maker is closed, and not for a page given to another process.

**What a process can still say.** The origin of a new frame is the sender's word, but it only selects among the maker's addresses: a process cannot get an address that no page above the frame is or was at.

**Still refused.** A blank page of a `file:` or `data:` maker (their origins are opaque here); a window whose opener closed before the window's first history entry; a fragment of an address that `document.open()` took from a page that is not above the frame (a frame beside it).

Tests: `check_15_a_blank_page_that_document_open_gave_its_makers_address_may_say_it` and `check_15_a_blank_page_is_given_no_address_but_one_of_its_origin_from_its_maker` (`preck/broker/tests/pages.rs`); the whole engine in `components/servo/tests/multiprocess/opened_documents.rs`.
