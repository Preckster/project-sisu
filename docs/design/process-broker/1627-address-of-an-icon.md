<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The address that comes with a tab's icon (#1627)

Check 15 of [the first process checks what a content process asks for](../process-broker.md).

`SetFavicon` carries the icon together with the address of the document that it was read for, and the window shows the icon on the pages of that address's site. The address therefore says on which site's page the icon appears, and it is not the sender's to choose.

**What is checked.** After check 26 (the window, and a page at its top), the address is of a site that the process holds. `about:`, `data:` and `file:` addresses name no site and pass. A message of a page that was left is dropped before the address is looked at, and is not counted.

**What is not checked.** A process that holds several sites can name any one of them.

Test: `check_15_the_address_of_an_icon_is_of_a_site_the_process_holds` (`preck/broker/tests/embedder.rs`). Without the check it fails: the address of another site is passed on.
