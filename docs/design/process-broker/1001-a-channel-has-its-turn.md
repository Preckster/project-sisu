<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Each channel of a receiver set has its turn (#1001)

Check 49 of [the first process checks what a content process asks for](../process-broker.md).

A set of receivers, and so the router, read one channel until nothing was left before it went on. A content process that wrote small messages without pause held the router of the first process on its channel: in a test with 8 busy senders, honest messages waited up to 20 seconds.

This is the topic `fair-turn` of our `ipc-channel` fork (decision record [0004](../../decisions/0004-windows-transport.md)). The fork's `PRECK.md` holds the full description and its limits.

- **Unix.** A channel gives at most 1,024 messages or 1 MiB in one share, and at most two shares in a turn, the second after the other channels were read. What is left comes first in the next turn, and nothing is lost. Of a message that is still unfinished, a share reads at most 4 MiB while more than 1 MiB of it is still to come.
- **Windows.** Unchanged: a turn of a channel is what one read brought, at most the buffer of the pipe, and the set takes the channels in turn.

**Order.** Within a channel it is unchanged. Between channels there is no general order, as before. A message whose `send` has returned still comes before what was sent after it, as far as the fork's `PRECK.md` says: a share takes all that a socket buffer of the default size holds. The browser's own case, the answers into copies of one sender, is `check_f31_answers_into_copies_of_one_sender_come_in_order` in `preck/broker/tests/answers.rs`.

**How long an honest message waits.** The fork's test holds on Linux and Windows that with 8 senders that never pause, each message of an honest one is taken within 2 seconds.

**Limits.** A second share can report a message before one that was sent earlier on another channel. A sender that enlarges its socket buffer beyond what a share takes is not covered; that needs a system setting above the default. A turn takes longer the more channels are busy. macOS is not done.
