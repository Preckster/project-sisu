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
