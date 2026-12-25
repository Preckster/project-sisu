<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Messages for a port that is on its way (#728)

Check 56 of [the first process checks what a content process asks for](../process-broker.md).

**The finding.** The constellation keeps the messages for a message port from the moment the port is sent off until a page or worker has taken it. Nothing limited how many, and each picture in them (`ImageBitmap`) holds a descriptor of the first process. A content process that was taken over could send off a port, never finish that, and send into it without end.

**Who it counts against.** A message counts against the side that keeps the port on its way: the process that sent the port off, and the one that posted the message only if that is not known. That holds also after the last page of that process is closed, for as long as the port waits. So a port that does not arrive takes nothing from what a process posts to its other ports.

**What may wait, for each content process** (`preck_broker::ProcessRecord::hold_port_message`):

| What | Bound |
| --- | --- |
| Messages | 16,384 (`MOST_WAITING_PORT_MESSAGES`) |
| Bytes, shared memory included, also of messages inside ports that are sent on | 512 MiB (`MOST_WAITING_PORT_BYTES`) |
| Shared memory | One descriptor each, out of [the budget of #532](532-descriptor-budget.md) |

A message that does not fit is refused: it does not arrive, the refusal is logged, and it is not one of those that end a process (check 50). A message counts until it is handed to the one that takes the port. What a global was handed and gives back, because it sent the port on, is counted again in the same way. A thread of the first process has no bound.

**A port ends with the process that sent it off.** 60 seconds after that process has ended, a port that nobody has taken is ended with what waits for it, and the port that it is entangled with is told. The same 60 seconds start at once for a port whose sending is read after its process has ended, or that names a page that no process is known for (`components/constellation/orphaned_ports.rs`). The time is for the honest case: the page that sends a port to a window of another site and closes itself may be gone before that window has read the message.

**Handing over.** A message of `ipc-channel` takes 64 descriptors and its sender panics with more. So a transfer carries at most 32 pieces of shared memory, and the messages from the first one that does not fit are sent one by one behind it, as messages that arrive after a transfer are. Before this, 65 pictures sent to a worker that had not yet taken its port were more than one message can carry. Since #1522 pictures travel as bytes and take no descriptor of a message; the limit of 32 stays, and each picture still counts one in the queue below, for the region that the first process holds.

**The queue to the receiving process.** What is handed over goes into the queue that the first process writes to a content process from (F31), which takes 32 MiB of answers and drops the rest. Messages of ports are counted apart in it (`MOST_UNSENT_PORT_BYTES`, 544 MiB), so that a hand-over and what is sent behind it arrive, and other answers keep their 32 MiB. Each piece of shared memory in them stays in the budget of #532 until it is written. A process that does not read can so make the first process hold 544 MiB of port messages, besides what waits for ports.

**What real use needs** (figures of pixel data, 4 bytes a pixel; not measurements of sites):

| What an honest page has waiting while a worker or frame loads | Bytes | Share of 512 MiB |
| --- | --- | --- |
| 300 tiles of 256 by 256 (the engine test) | 75 MiB | 15 % |
| 60 frames of 1280 by 720 | 211 MiB | 41 % |
| 30 frames of 1920 by 1080 | 237 MiB | 46 % |
| 16 pictures of 3840 by 2160 | 506 MiB | 99 % |

A port is on its way only until the other side's script has taken the message that carries it, so messages wait for the time that a worker's script or a frame takes to load.

**What is not covered.** A message of a port for whose shared memory the receiving process has no descriptors left in the budget is dropped when it is queued, and the router of that global's ports is closed. Since #1522 pictures travel as bytes, so a message with more than 63 of them (one `postMessage`, or a port that is sent on with them in its buffer) is no longer too much for `ipc-channel` by their number. A worker manager's messages carry the page that connected to the worker, so they are counted against that page's process, and a port that it sends off follows that process, not the manager's. With more than 32 pictures waiting, a port that is sent on again before it has arrived can get messages out of order: those sent one by one may still be on their way. A process that receives ports from several processes can be handed more than 544 MiB at once, and what does not fit is dropped. A port that is sent off by a process that goes on living waits as long as the process does, within the bounds. Until the other side has received a port that was sent to it, what waits counts against who sent it. The number of content processes is not bounded, and so neither is the sum of their bytes (#719).

**Tests.** `preck/broker/tests/port_messages.rs` (the bounds and the budget), the tests of `components/constellation/port_backlog.rs` (what a message weighs, what goes with a transfer) and `components/servo/tests/multiprocess/port_messages.rs` (a page and its workers: 300 pictures of 256 by 256, 60 of 1280 by 720 and 16 of 3840 by 2160 all arrive, in order, and a message sent after them; of 16,484 messages 16,384 do), `port_messages_kept.rs` beside it (a port that a frame of another site keeps on its way, with the frame there and with it removed) and `preck/broker/tests/port_messages.rs` for the queue. The end of an orphaned port is tested with the time passed in (`components/constellation/orphaned_ports.rs`); no engine test waits the 60 seconds.
