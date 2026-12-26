<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The answer about a port transfer is taken from the router that was sent the port (#1600)

When a global takes a message port, the first process sends the messages that waited for the port to
the global's router. The global answers that it took the port, or gives the messages back if the port
has gone on meanwhile.

The first process now keeps, for as long as the answer is out, which router it sent them to. An
answer from any other router, or about a port for which no answer is out, is refused and leaves the
port as it is. The refusal is counted, but it is not one of those that end a process (check 50):
the messages that are not held yet (below) can change a port's record, so that an honest process's
answer is refused through nothing that it did. It is to count towards that once they are held. An answer about a port that no longer exists is ignored, not counted.
A global always names the router that the messages came to, also when it manages no port any more.

**Not covered here:** who may ask to take a port ([check 65](1600-port-holders.md)), and the other
messages that name a port.

Code: `components/constellation/port_transfer.rs`. Tests: its unit tests (the rule, and that a
refusal does not end the process), and
`components/servo/tests/multiprocess/port_returns.rs` (honest pages that send a port on before the
messages for it have arrived).
