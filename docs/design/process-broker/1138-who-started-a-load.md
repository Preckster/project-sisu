<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Which origin a content process may state for a load (#1138)

Part of check 15 of [the first process checks what a content process asks for](../process-broker.md).

A load says who started it (`LoadData::load_origin`): a page's script, the constellation or WebDriver. The last two are in the first process. `constellation::load_data` refuses a load of a content process (`LoadUrl`, `ScriptLoadedURLInIFrame`, `ScriptNewIFrame` and `CreateAuxiliaryWebView`) that states either, and looks at the site of a page's origin as before. The `match` has no wildcard arm, so a new kind does not compile until someone has said whether a content process may state it.

Three honest paths said "the constellation's own" from a content process and now name an opaque origin (`LoadData::new_for_no_page`), with which the request is the same as before:

- the empty load that the constellation sends to the parent of a frame which asks for a load itself ([#843](843-a-frame-navigates-itself.md)), and which the parent sends back;
- a link or a picture that the person opens in a new tab;
- an address that the developer tools send a page to.

| Rule taken out | What fails |
|---|---|
| The constellation's kind is let by | `check_15_a_load_that_a_content_process_says_is_the_first_processs_own_is_refused` |
| WebDriver's kind is let by | `check_15_a_load_that_a_content_process_says_is_webdrivers_is_refused` |
| The new tab says "the constellation's own" again | `test_link_opens_in_new_tab_in_several_processes` |
| The empty load says "the constellation's own" again | the smoke test with the split: a frame of another site that reloads itself |

The developer tools' path has no test of its own.

## What a load carries besides

`load_data` holds four more fields of a load to what an honest page can say: a script's result (`js_eval_result`) is at an address of a site that the process holds (the rule also covers addresses without a site); no content process says that a page crashed (`crash`), or which load to bring back after a crash (`before_crash`, which is not sent between processes, so this rule is a second wall); and only an `about:blank` load is the initial `about:blank` (`is_initial_about_blank`).

The constellation knows more. It drops a script's result that is not at the address of a page of the event loop that it takes a place in, or that would be in a new window, it takes the initial `about:blank` flag only with that address, and it brings back a load only on a reload of the page that it showed for a crash (`components/constellation/load_checks.rs`). The other pages of the event loop count because `document.open()` gives a document another page's address without telling the constellation. If the page that had that address has since gone, or changed its address, a later result is dropped. A result that a parent gives for its frame is dropped too if the page that the frame shows does not run in the parent's event loop; no test covers this.

| Rule taken out | What fails |
|---|---|
| A script's result may be at any address (broker) | `check_15_the_result_of_a_script_is_at_an_address_of_a_held_site` |
| The rule for a script's result does not cover addresses without a site | `check_15_the_result_of_a_script_is_at_an_address_of_a_held_site` |
| A content process may say that a page crashed | `check_15_a_content_process_does_not_say_that_a_page_crashed` |
| A content process may give a load to bring back after a crash | `check_15_a_content_process_does_not_give_a_load_after_a_crash` |
| Any load may bring one back (constellation) | `check_15_only_the_page_shown_for_a_crash_brings_a_load_back` |
| Any load may be the initial `about:blank` (broker) | `check_15_only_an_about_blank_load_is_called_the_initial_one` |
| Any address is a page's (constellation) | `check_15_a_result_load_is_at_the_address_of_a_page_of_the_event_loop` |
| The flag alone makes the initial `about:blank` (constellation) | `check_15_only_an_about_blank_load_is_the_initial_one` |

The places where the constellation calls these three have no test of their own: no test has a content process that sends what an honest one does not.
