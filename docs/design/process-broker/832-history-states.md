<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 49: the history state that a page starts with (#832)

Part of [The first process checks what a content process asks for](../process-broker.md), which has the rule itself in its table of checks.

A frame that history loads again starts with the `history.state` of its entry, and the constellation names that state in the load (`LoadData::history_state_id`). A content process sends a load too, in `LoadUrl`, `ScriptLoadedURLInIFrame`, `ScriptNewIFrame` and `CreateAuxiliaryWebView`, and never has to name a state. A process that was taken over could name one that another process of the same site saved, and the new page would start with it: check 21 stops reading a foreign state, not this. The gate clears the field in all four messages.

| Piece taken out or changed | Caught by |
| --- | --- |
| 49: the gate does not clear the field, for any of the four messages | `check_49_a_process_cannot_say_which_history_state_a_page_starts_with` |
