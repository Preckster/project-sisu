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

A message is refused if it names another port to send it on (`MessagePortShipped`), to take it
(`CompleteMessagePortTransfer`), or carries one (`RerouteMessagePort`, `PostMessage`,
`ForwardDOMMessage`, `ConnectSharedWorker`, and what `MessagePortTransferResult` gives back). So a
process cannot hand a port to itself. The refusal is counted, but it is not one of those that end a
process (check 50): a way to a process that is not noted would end an honest one.

**Not covered here:**

* A port is not taken back from a process that has sent it on, which may ask for it again.
* A process that registered a service worker may name any port: what a service worker transfers to
  a page does not pass the first process. Service workers are off by default, and none is
  registered while they are (check 62).
* `EntanglePorts`, `DisentanglePorts` and the port that `RerouteMessagePort` sends into.
* The list of the ports that a process was handed has no bound, and only ends with the process,
  also for ports that are closed.

Code: `constellation::only_ports_that_it_holds`, `ProcessRecord::hand_port`, `hand_ports` of the
constellation. Tests: `preck/broker/tests/port_holders.rs` (the rule), and
`components/servo/tests/multiprocess/port_holders.rs` (honest pages that pass ports between two
processes of pages and one of a shared worker).
