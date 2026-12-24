<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A keepalive request that is read after its process is collected (#1332)

**The fault.** A tab that is closed tells its frames with `pagehide` and `visibilitychange`, and a
page often sends a beacon from each. The process of a frame of another site has nothing left to do
after the last one and ends. The constellation hears that the frame's page has exited on one channel
and collects the process; the request is on another channel, to the network's gate. When the gate
read it after the record was closed, it could no longer answer into the sender in it, and dropped it
as an honest message that comes late (#780). The beacon was never sent. It showed as a test that now
and then missed the last beacon, `c-hidden`
(`test_frames_of_a_tab_closed_by_the_page_are_told_in_several_processes`).

**The rule.** `resource::late` passes on a `Fetch` that the process had the right to send if it is
`keepalive`, has no body and is no navigation. The network answers into a sender of the first
process that drops what it gets. The names of kept answers and the tab are treated as for any
request (checks 12 and 42), and what the process wrote to say whom to tell of an unreadable message
is taken out.

**What it does not do.**

- A request **with a body** is still lost when it is read late: the network asks the process for the
  body, chunk by chunk, and the process has ended. The same holds for a body that has not been
  asked for when the process ends.
- A redirect of a `manual` redirect mode is the process's to follow, so it is not followed.

Test: `a_late_keepalive_request_goes_on` (`preck/broker/tests/late.rs`).
