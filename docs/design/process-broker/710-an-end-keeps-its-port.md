<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# An end that the first process reads keeps its port (#710, Windows)

Check 48 of [the first process checks what a content process asks for](../process-broker.md); the number F50 is a row of its section 6.

A read of a receiver, by itself or in a set of receivers (and so in the router), queues nothing by itself to the completion port that the receiver's end is on. An end in a set keeps its port. This is the topic `read-no-packet` of our `ipc-channel` fork (decision record [0004](../../decisions/0004-windows-transport.md)); a set hears of its reads by waits of its own, and messages of different channels are reported in the order in which they came.

**Tests** (in the fork, on Windows): `src/platform/windows/read_no_packet_tests.rs` for a receiver in no set, and `set_no_packet_tests.rs` for a set, where each read queues one packet: a read that ends later, one that ends at once, and the next one.

**Mutants** (Windows, each taken out alone). Both are caught by all three tests of `set_no_packet_tests.rs`:

| Taken out | What the tests see |
| --- | --- |
| The mark on the reads in a set | two packets for a read, not one |
| The wait of the set for a read | no packet, not one |

**What was not run.** The tests are the fork's. No test of the browser gives the first process an end that is on another port.
