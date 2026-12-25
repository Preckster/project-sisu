<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Honest pages with web fonts (#1197)

`components/servo/tests/multiprocess/web_fonts.rs` (Linux and Windows), with the process split and the font loaded by address: a font in a dedicated worker, drawn on its own canvas; one site in two tabs; and a page that is left and come back to. Each test looks at the pixels and fails if the first process writes any refusal. The content processes of these tests have no sandbox.
