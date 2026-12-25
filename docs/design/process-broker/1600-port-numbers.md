<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 64: routers and new message ports are of the sender's namespaces (#1600)

A message port, a message port router and a broadcast channel router are named by the namespace of
the thread that made them and a counter. A process can write such a number for another process.

The first process now notes on a process's record every namespace that it gives to a thread of the
process. A request for one arrives through the process's own gate (check 31), so the first process
knows who asked, and it notes the number before it answers.

A message is refused and counted if it gives as the sender's own a router, or as a new port a port,
of a namespace that the sender was not given: `NewMessagePortRouter`, `RemoveMessagePortRouter`,
`NewMessagePort`, `CompleteMessagePortTransfer`, `MessagePortTransferResult`,
`NewBroadcastChannelRouter`, `RemoveBroadcastChannelRouter`, `NewBroadcastChannelNameInRouter`,
`RemoveBroadcastChannelNameInRouter` and `ScheduleBroadcast`.

A service worker sends through the channel of the process whose page registered it, with numbers
of a namespace that its manager's process asked for. Such a number passes for a process that has
registered a service worker and holds the site of the manager's origin.

**Not covered here:** the ports that a message names and that the sender did not just make (who may
complete a transfer, send a port on, send into it, entangle or disentangle it). How a transfer ends
is [held to the router that was sent the messages](1600-port-returns.md).

Code: `constellation::its_own_port_numbers`, `ProcessRecord::note_namespace`. Tests:
`preck/broker/tests/port_numbers.rs` (the rule), and
`components/servo/tests/multiprocess/port_numbers.rs` (an honest page with a dedicated and a shared
worker).
