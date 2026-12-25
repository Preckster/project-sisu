<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# An unfinished message no longer holds the router (#645, point 2)

Part of [the checks of the first process](../process-broker.md); the numbers F44 and F50 are rows of its section 6.

A message that does not fit into one write travels in pieces. `ipc-channel` read the pieces after the first with a blocking receive, also inside a set of receivers, so one message of a content process whose rest never came stopped the first process's router, and with it every route, for every process.

On Linux and Windows our fork of `ipc-channel` (topic `unfinished-message`, decision record [0004](../../decisions/0004-windows-transport.md)) now keeps what has arrived with the message's channel, reads the other channels, and takes that channel up again when the rest comes. The order within a channel does not change. On Windows the data of a large message travels through a pipe of its own, which the set reads together with its channels; of the handles of such a message only that pipe's is taken at once, the others when the message is complete, and a message that is given up closes them. macOS was not looked at.

**Time and memory.**

- A message that has stood still for 30 seconds gets a last call of 1 second and is then given up. Its channel gets one message that cannot be read, the sender's `send` fails, and a line on standard error names its group (the first 10 of a set).
- A sender that writes a little now and then keeps its message, and so its channel, without end. Its other channels and other processes are not held.
- What is kept grows with what arrives, not with the length that the message states.
- For each group at most 8 unfinished messages and 1 GiB received; 64 messages in a set. On Unix a group also has at most 128 descriptors in its unfinished messages. Windows has no such bound: the handles of an unfinished message stay counted in the broker's account of its process (at most 8,192 for each process), and the first process holds one pipe handle for each unfinished message. While a group has 8 unfinished messages, its channels without one are not read until it has fewer; no message is dropped for their number. So 8 messages that never end keep the group's other channels waiting, until they are given up. A group over its bound of descriptors or bytes loses its own message that has stood still the longest; a full set takes it from the group that holds the most.

**For debugging.** `PRECK_IPC_STALL_SECS` in the environment of the first process changes the 30 seconds; `0` means no limit. A content process that is stopped in a debugger in the middle of a send loses that message after the limit.

**Whose a message is.** Each content process is a group of its own (`ProcessRecord::router_group`), on the three channels that such a process writes and the router reads:

| Channel | Where the group is set |
| --- | --- |
| Painting's channel of the process | `paint::gate`, `CrossProcessPaintApi::new_checked` |
| A request body's chunks | `http_loader.rs`, from the number that `resource::rule` writes into the request (#835, `UnreadableReport`); for the body of a form that is its writer's |
| A WebSocket's actions | `websocket_loader.rs`, from the same number |

Every other route shares the default group. That includes the developer tools' channel, which content processes write: it is one channel for all of them, so it holds at most one unfinished message at a time, and while it does, the developer tools hear no process. Without the process split every route is in the default group.

**What this does not do.**

- The bounds are for each process and each router. There is no budget of bytes or descriptors for all processes together (#532, #719).
- A receiver that is read by itself (the gates, `Gate:paint`'s two receivers of a display list) still waits for the whole message once it has begun. That holds only the thread of one process.
- A process's own router (`answers.rs`) is read by nobody but that process and the first one.

**Tests.** The fork's, for Linux (`src/platform/unix/partial_tests.rs`) and Windows (`src/platform/windows/partial_tests.rs`), and here, on Linux only (they stop a thread in the middle of its send), in `components/net/tests/unreadable_messages.rs`, module `unfinished`: half a message in a body stream holds up no other process (#771, criterion 3); a process with too many unfinished messages holds up only itself; its WebSocket actions and its paint messages count with its bodies.
