<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 52: the history state that a page starts with (#832)

Part of [The first process checks what a content process asks for](../process-broker.md), which has the rule itself in its table of checks.

A frame that history loads again starts with the `history.state` of its entry, and the constellation names that state in the load (`LoadData::history_state`). A process that was taken over could try to choose it, so that a new page starts with a state that another process saved: check 21 stops reading a foreign state, not this. The number can come from two places, and each is closed.

- **A load that a content process sends** (`LoadUrl`, `ScriptLoadedURLInIFrame`, `ScriptNewIFrame` and `CreateAuxiliaryWebView`) never has to name a state. The gate clears the field in all four messages.
- **The page's own history messages**, `PushHistoryState` and `ReplaceHistoryState`, give the number that the constellation keeps for the entry. The gate refuses one that another process has set, or that is of a namespace that is not the process's own: the rule of `SetHistoryState`. It does not ask whether the process has set it already, since that goes through another gate, which may not have got to it yet.

The constellation also keeps, with each state, the content process whose document saved it, and names the state only to a document of that process: in a reload, in the update after a traversal and in the removal of states that history no longer holds. A frame that was redirected to another site, or whose site's process has ended, is loaded again in another process. Its `history.state` is then `null`, and no honest process is refused a read for it. A traversal between two entries of that document still fires `popstate`, with `null`: the constellation says in `UpdateHistoryState` that the entry changed, since the document cannot tell that from two numbers that it does not get.

| Piece taken out or changed | Caught by |
| --- | --- |
| 52: the gate does not clear the field, for any of the four messages | `check_52_a_process_cannot_say_which_history_state_a_page_starts_with` |
| 52: the gate does not look at the number in `PushHistoryState` | the same test |
| 52: the gate does not look at the number in `ReplaceHistoryState` | the same test |
| A reload names the state whichever process the new document is in | the smoke check "frames: history in a frame of same origin" with several processes: the other site's process has its `GetHistoryState` refused |
| The update after a traversal names the state to any process | the same check: a `GetHistoryState` is refused on the way back to the entry before |
| The removal of states names them to any process | the same check: a `RemoveHistoryStates` is refused when the frame goes on from there |
