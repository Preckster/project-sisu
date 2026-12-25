<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A large answer reaches its page (#1617)

Part of [the checks of the first process](../process-broker.md); this changes the queue of row 39.

**The fault.** The queue of a process took an answer of any size only while it was empty. A
`data:` address of 32 MiB or more is answered with two large messages, the response (which names
the address) and the body. The body was made while the response was still being written, did not
fit, and was dropped.

**Now** `MOST_LARGE_ANSWERS` (two) answers of more than an eighth of the bound (4 MiB) wait besides
`MOST_UNSENT_BYTES`, whatever their size. All other answers are under the bound as before. A place
is free again when its answer has been written. The same holds for the queue of each port. The messages of message ports in the queue of the answers
([#728](728-messages-for-a-port.md)) are counted apart, under their own bound, and take none of the two.

**What a process that does not read can make the first process keep** for one queue: 32 MiB and two
large answers. Before, it was 32 MiB or one large answer. The queue counts them
(`Answers::unsent_bytes`).

**What this does not do.** A third large answer that is made while two still wait, and that does not
fit under the bound, is dropped as before and its channel closes. A process reads its answers on a
thread that does nothing else, so this takes several very large loads at once.

**Tests:** `preck/broker/tests/large_fetch_answers.rs` (`data:` addresses of 32 MiB and 100 MiB,
read only after all is queued; a process that does not read) and
`components/servo/tests/multiprocess/large_data_address.rs` (a page fetches a `data:` address of
33 MiB).
