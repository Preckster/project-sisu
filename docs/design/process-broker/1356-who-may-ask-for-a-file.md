<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Who may ask for a local file (#1356)

The first process starts a process with the right to local files (check 4) for the page of a `file:` address. Before #1356 a process that showed pages of the web could name such an address for a load. It could not read the answer, but the process was started.

## What a web page may do

A web page's link, form, frame, `location`, `window.open`, `<meta http-equiv=refresh>` and "open in a new tab" of a `file:` address do nothing: the page stays, a frame keeps the page that it has, no new tab is made (`window.open` returns null), and the console says `Not allowed to load local resource`. A local file's page, and its `about:blank` and `about:srcdoc` pages, open other files as before, in a tab with no opener too: what counts is the page that asks. This is the engine's rule (`may_open` and `may_load_a_file` in `components/script/navigation.rs`), so it is **the same with one process**. It is asked before a target is chosen, and again by `navigate`.

Chrome refuses these with the same words, and Firefox refuses them with a security error (its `CheckLoadURI`). Both let a local file open another. This is what their documentation and source are known to say; it was not tried in either for this page.

What the person opens is not touched: the address bar, a file given to the window, and WebDriver do not come from a content process.

## What the first process refuses

`load_data` in `preck/broker/src/constellation.rs` refuses a load of a `file:` address from a process that holds no `file:` page, in each message that carries a load: `LoadUrl`, `ScriptLoadedURLInIFrame`, `CreateAuxiliaryWebView` and `ScriptNewIFrame` (a new iframe is an `about:blank` one for anybody). No flag of the load lets it by, so neither does one that says it comes from the history. An honest process does not send such a load, because of the engine's rule.

- **After a redirect.** The network does not follow a redirect of a web page to a `file:` address, and check 8 gives the process no `file:` page for one.
- **From the history.** A process cannot give a history entry a `file:` address (check 15). `TraverseHistory` names no address: it moves the tab to an entry that was loaded before. So `history.back()` of a web page still goes to a file that the person had opened in that tab, as the person's Back does.
- **The developer tools** send an address to the page's process, which then asks for the load: with the split, a `file:` address is refused for a process that holds no `file:` page.
- **A local file that sends a frame inside a web page to a file** (through a window that it opened) has the web page's process asked to load it, which is refused with the split and not with one process.

| Rule taken out | What fails |
|---|---|
| The first process lets the load by | `check_4_a_load_of_a_file_address_is_asked_for_by_a_process_with_a_file_page_only` |
| `navigate` lets the load by | `test_only_a_local_file_opens_a_local_file` |
| `window.open`, a link or a form is not asked before a target is chosen | `test_only_a_local_file_opens_a_local_file` |
| The page that asks is judged by its address alone, not by its origin too | `test_only_a_local_file_opens_a_local_file` |
| A frame lets the load by | `test_only_a_local_file_opens_a_local_file` |
| "Open in a new tab" lets the load by | `test_only_a_local_file_opens_a_local_file` |
