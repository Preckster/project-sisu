<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The address that comes with a tab's icon (#1627)

Check 15 of [the first process checks what a content process asks for](../process-broker.md).

`SetFavicon` carries the icon together with the address of the document that it was read for, and the window shows the icon on the pages of that address's site. The address therefore says on which site's page the icon appears, and it is not the sender's to choose.

**What is checked.** After check 26 (the window, and a page at its top), the address is one that a page of the process at the top of that window, waiting or active, may give a history entry of its own (`ProcessRecord::may_change_history_to`). A site that the process merely holds is not enough, and nor is another origin of the page's own site. What [#1410](1410-document-open.md) lists as still refused for a history address is refused here too.

**Late messages.** With no page at the top, the message is dropped before the address is looked at. A message of a page that was left or closed a moment ago is dropped too: one with an address that only a page that was left may give, and, because a closed page's address is no longer known, one that no page at the top may give within `RELEASED_GRACE` of a page at the top being closed. None of these is counted.

Test: `check_15_the_address_of_an_icon_is_one_that_its_page_may_say_it_is_at` (`preck/broker/tests/embedder.rs`).
