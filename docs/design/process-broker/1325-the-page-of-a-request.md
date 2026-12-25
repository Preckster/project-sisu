<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The page that a request is for (#1325)

Part of check 19 of [the first process checks what a content process asks for](../process-broker.md).

A request names its page (`pipeline_id`). The network adds up the bytes of the `keepalive` requests of each page, at most 64 KiB at a time, and ends such a request some time after its page is gone. The content process writes the number, so the first process looks at it, for every request that is no navigation (a navigation has the narrower rule of [check 42](717-tab-of-a-request.md)).

| What the request names | What happens |
| --- | --- |
| A page that the constellation put into the process, also one that has gone | It is passed on as it is. A shared worker goes on naming the page that made it. |
| A number that the process made and that no page was given under | It is passed on. A `keepalive` request counts for one page that the first process keeps for all such numbers of the process. |
| Another number | Refused. |
| No page | Refused if it is a `keepalive` request, else passed on. The engine's requests all name a page. |

The process makes the numbers of its frames itself, and a frame may ask for something before the constellation has heard of it, so such a number cannot be refused. It cannot count for itself either: a process can make up any number of them. The frame's first `keepalive` requests may therefore count apart from its later ones.

A worker's manager has no namespace of its own, and a service worker's manager is given no page at all (it names the page that registered the worker). No number of theirs is refused; a `keepalive` request for a page that the manager was not given counts for the manager's one page. The network ends that one when the manager's record is closed, not when the registering page is gone.

Tests: `preck/broker/tests/request_pages.rs`.
