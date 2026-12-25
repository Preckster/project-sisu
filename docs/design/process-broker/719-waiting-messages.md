<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# What waits in the first process for a content process (#719)

A gate reads one message at a time (#511). Where its reader took the message from the IPC router,
the router emptied the channel at once into a queue without an end, so a content process that
sent faster than the first process read filled its memory.

**The rule: the gate waits.** With several processes, these readers hold one message and take the
next from the channel only when it has been taken. What is not read stays in the channel, and the
process's own `send` blocks. Nothing is ended and no message is lost.

| Reader | How it waits |
|---|---|
| The constellation: messages of script, pipeline numbers, media processes, hang alerts | `GenericReceiver::route_bounded(1)` |
| Client storage, cache storage | `GenericReceiver::route_bounded(1)` |
| The window (embedder) | a channel of its own for content processes, which holds one message |

For each process there then waits, on these paths, the message in the hand of each of its gates.
The readers above are shared: a process that floods one can slow the others' messages, and they
go on as the reader does. Each of these readers never sends into its own channel, and none waits
for a content process.

**Not covered yet** (#719 stays open):

- painting's queues;
- the service worker managers' channels to the constellation;
- the size of a single message;
- what the first process has sent towards a child (request bodies, #1530).

**Test:** `preck/broker/tests/waiting_memory.rs`: a sender into a gate whose reader takes nothing
gets at most a few messages of 1 MiB ahead (before, all 512 did), in data and in shared memory,
and all of them arrive once the reader goes on.
