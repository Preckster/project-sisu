<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 21: the history state of a page that is loaded again (#1454)

Part of [The first process checks what a content process asks for](../process-broker.md), which has the rule itself in its table of checks.

A page that was let go is loaded again when history comes back to it, perhaps in another process. That process did not store the entry's state, and check 21 refuses to give it one that it did not store. So the constellation reads the state itself and sends the data with the new page (`NewPipelineInfo::history_state`), or with `UpdateHistoryState` for another entry of the page that was let go. No process is given a right to read another's state from storage.

A state goes only to a document that is same-origin with the entry's address (`ServoUrl::may_have_history_state_of`): a server can redirect the page that is loaded again to another origin. The constellation holds the address that the document was made with and sends no data in `UpdateHistoryState` for an entry of another origin, and the script does not ask for one. The data in `NewPipelineInfo` is sent before a redirect is known, to the process chosen for the entry's address; a redirected document is not given it.

The constellation reads states that the history entries name, and a page names them with `PushHistoryState` and `ReplaceHistoryState`. Both are therefore held to the rule of `SetHistoryState`: the number is in the process's own namespace, and no other process has set it. Without this a process could name the number of another's state in an entry of its own and be sent its data.

The new document cannot replace or remove a state that the one before it stored: `replaceState` there stores under a new number.

| Piece taken out | Caught by |
| --- | --- |
| `PushHistoryState` and `ReplaceHistoryState` may name any number | `check_21_a_history_entry_names_no_state_of_another_process` |
