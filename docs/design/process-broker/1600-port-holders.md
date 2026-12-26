<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 65: a process names only the ports that it holds (#1600)

A process holds a message port if it made it (the number is of a namespace that the first process
gave to it, check 64) or if the first process handed it the port in a message. The first process
notes the second before it sends the message: the messages of a port (also those that waited for
it, and the ports that they carry in turn), a `postMessage` between windows, and the port that a
page gives a shared worker.

A process gives a port up when it sends a message that carries it: its gate notes that as it passes
the message on, also for a port that the process made. The port is the process's again only if the
first process hands it back. So a process that had a port cannot take it from who has it now. The
constellation, for its part, takes a port that is carried as sent off, and drops a request of the
sender to take it: else a process could ask for the port before it gives it away, and keep what
comes. A port that was not said to be sent off is noted as the sender's from then on: what waits for
it counts against the sender, and it is given up if the sender ends
([728](728-messages-for-a-port.md)).

A message is refused if it names another port to send it on (`MessagePortShipped`), to take it
(`CompleteMessagePortTransfer`), or carries one (`RerouteMessagePort`, `PostMessage`,
`ForwardDOMMessage`, `ConnectSharedWorker`, and what `MessagePortTransferResult` gives back). So a
process cannot hand a port to itself. Nor can it make the number of a port again that it has passed
on (`NewMessagePort`), or give one port back in the messages of two ports, which may go to two
processes. The refusal is counted, but it is not one of those that end a
process (check 50): a way to a process that is not noted would end an honest one.

**Not covered here:**

* A process that registered a service worker may name any port: what a service worker transfers to
  a page does not pass the first process. Service workers are off by default, and none is
  registered while they are (check 62).
* With service workers on, a page does not get back as its own a port that it sent to one.
* `EntanglePorts`, `DisentanglePorts` and the port that `RerouteMessagePort` sends into.
* The lists of the ports that a process was handed, and of those of its own that it has passed
  on, have no bound and only end with the process, also for ports that are closed.

Code: `constellation::only_ports_that_it_holds`, `ProcessRecord::hand_port` and `pass_port_on`,
`hand_ports` and `TransferState::carried` of the constellation. Tests:
`preck/broker/tests/port_holders.rs` (the rule), `components/constellation/port_transfer.rs` (the
state of a carried port; no test sends a dishonest message to the running constellation), and
`components/servo/tests/multiprocess/port_holders.rs` (honest pages that pass ports between two
processes of pages and one of a shared worker, and one that gets its own port back).
