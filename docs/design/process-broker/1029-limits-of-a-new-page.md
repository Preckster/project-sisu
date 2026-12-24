<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The sandbox limits of a new window and a nested frame (#1029)

Check 49 of [the first process checks what a content process asks for](../process-broker.md).

When a page opens a window, or a page in a frame makes a frame of its own, the process of that page states the sandbox flags that the new page starts with. The constellation now stores for each page (`Pipeline::sandboxing_flags`) the flags it was made with, and adds them to what is stated (`components/constellation/sandbox_limits.rs`):

| New page | Flags |
| --- | --- |
| In a frame: the empty page of a new frame, and every page loaded into it | what is stated, and all that the page that embeds the frame has |
| A window that a page opened | what is stated, and all that the opener has, unless the opener's sandbox does not reach its windows (`allow-popups-to-escape-sandbox`) |

The window's flags are also what every later load in it takes, as before. An honest process states at least what the constellation adds, so nothing changes for it. The stored flags are those a page was made with, not those its frame has now: an `<iframe>` whose `sandbox` attribute is added after its page loaded does not limit that page's windows, as HTML says.

## Tests

`sandbox_limits.rs` has a test of each rule. `components/servo/tests/webview.rs` has four pages below a sandboxed frame: a frame inside it, a window from the empty page of a frame inside it, a window of a window of it, and a window that escapes the sandbox. An honest process states the limits itself, so the first three pass also without the constellation's addition. What the addition does was shown with a script crate changed to leave the inherited flags out of what it sends.

## What is left

- A `sandbox` directive of a page's `Content-Security-Policy` is read by the page's process alone, so the constellation does not store it.
- Which `sandbox` attribute an `<iframe>` has is known to the embedding page's process alone. A process that has been taken over can leave it out, and only the limits of the embedding page itself remain.
- A process that holds several pages can name a less limited one of them as the opener of a window, or as the maker of a new frame.
- The added flags do not choose the content process: that is still decided by the flags of the load as stated.
