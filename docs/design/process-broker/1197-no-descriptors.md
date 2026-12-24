<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 32 and the other gates: a channel that cannot be made, and honest pages with web fonts (#1197)

## Without descriptors, one message fails and the gate goes on

A gate makes channels while it serves a message. When the first process had no descriptors left, five of these places panicked and two counted the message against the process:

| Where | Now |
|---|---|
| A font key or an instance key (`fonts::note_given_key`) | refused, and answered with the key that no font has, as any refused key is |
| An image key, a canvas, a WebGL context (`gpu::interpose`) | refused: the page sees the channel close |
| A bottle of client storage | refused, the same way |
| A file token, a new token (`files.rs`; also the thread for the answer) | refused, the same way. A token that the file manager had already given is revoked |
| The gates of a file token, also for a shared worker's manager (made on a gate's thread) | refused; a claim that was to go to the manager stays the page's |
| The sender that replaces one in a message (F31) | the message is turned away whole. It was counted as unreadable |
| The router that reads a process's answers | made with the process's first gate, not by the first sender that a gate reads: it cannot be made without panicking when there are no descriptors |

None of these refusals is one that ends a process (check 50): the process did nothing.

Test: `a_channel_that_cannot_be_made_is_an_error_for_one_message` (`preck/broker/tests/channel_limit.rs`, Linux) lowers the limit on descriptors, fills it, leaves exactly as many free as the step needs, and asks again afterwards.

**What this does not cover.** A message whose own descriptors cannot be received panics in `ipc-channel` before a gate sees it, and no budget holds the processes together back from the limit: both are [#532](https://github.com/preck-dev/project-sisu/issues/532). The gates that are made with a process still panic if they cannot be made then, and the gates of a first canvas or WebGL context are made on the thread of that answer, which a failure would end.

## Honest pages with web fonts

`components/servo/tests/multiprocess/web_fonts.rs` (Linux and Windows), with the process split and the font loaded by address: a font in a dedicated worker, drawn on its own canvas; one site in two tabs; and a page that is left and come back to. Each test looks at the pixels and fails if the first process writes any refusal. The content processes of these tests have no sandbox.
