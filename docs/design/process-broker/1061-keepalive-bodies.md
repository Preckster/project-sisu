<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A `keepalive` body of a page that is gone (#1061)

The network reads a request's body from the process of its page. A `keepalive` request outlives the page, and the process with it. So the bytes of such a body, at most 64 KiB, go along in the message (`RequestBody::kept`), and the network sends them from there, after a redirect too. The gate passes such a request on although the process has ended, with its stream closed. A content process writes those bytes itself, as it writes the chunks of any body, so they give it nothing new to say.

The gate may read such a request only after the constellation has collected the process, when nobody can be answered. Other late messages are dropped. An honest `keepalive` request is checked and passed on all the same, with an answer that the first process throws away. After the record is closed every request is decided in one place, whether it has a reply sender or not: only a `keepalive` request that is answered into a callback (never a prefetch), is no navigation and whose body, if it has one, came with it is passed on, at most 64 for each process, and nothing for a process that was ended for breaking the rules (check 50). The others are dropped and not counted.

A kept body that is longer than 64 KiB when it is read from a message is taken as not kept.

A `keepalive` request that still waits for its turn ([#532](532-descriptor-budget.md)) when the fetch thread of its process ends is sent then, without a turn (#1509); the others that wait are dropped with the process. The 64 KiB of the standard and the budgets are held to in the first process, as for any request, and of those that it reads after the close it passes on at most 64.

What is passed on after the close is on no list of requests that the close cancels, so it is cancelled 30 s after it was passed on, and so is a `keepalive` request whose record closed while it was being passed on. A late one is paid for from the descriptor budget as long as the network holds it, and what a closed process holds counts against its site ([#532](532-descriptor-budget.md)).
