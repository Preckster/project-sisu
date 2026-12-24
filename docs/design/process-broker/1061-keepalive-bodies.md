<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A `keepalive` body of a page that is gone (#1061)

The network reads a request's body from the process of its page. A `keepalive` request outlives the page, and the process with it. So the bytes of such a body, at most 64 KiB, go along in the message (`RequestBody::kept`), and the network sends them from there, after a redirect too. The gate passes such a request on although the process has ended, with its stream closed. A content process writes those bytes itself, as it writes the chunks of any body, so they give it nothing new to say.

The gate may read such a request only after the constellation has collected the process, when nobody can be answered. Other late messages are dropped. An honest `keepalive` request is checked and passed on all the same, with an answer that the first process throws away, at most 64 for each process. Nothing is passed on for a process that was ended for breaking the rules (check 50).

A kept body that is longer than 64 KiB when it is read from a message is taken as not kept.
