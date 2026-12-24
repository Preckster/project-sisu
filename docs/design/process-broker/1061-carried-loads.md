<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A load that a frame in another process asks for (#1061)

A frame that goes elsewhere by itself (`location = ...`, a link without a target) asks the constellation, and the constellation sends the load to the page that embeds the frame, which sends it back as `ScriptLoadedURLInIFrame`. With content processes the two pages can be in different processes (a sandboxed frame, a frame of another site). The load that comes back then names a creator and an initiator that the embedding page's process does not hold, and check 14 refused it: the frame never went.

The constellation therefore notes on the embedding page's record every load that it sends there (`carry_load`). A `ScriptLoadedURLInIFrame` for the same iframe, address, creator, initiator and method, with a body only if one was sent, is passed once without looking at the creator and the initiator. Every other load is checked as before.

**What is left open.** The embedding page's process can change what is not compared, the headers and the bytes of a body, in the one load that it was sent, and the request is then made with the framed page's origin as its initiator.

## A `keepalive` body of a page that is gone (#1061)

The network reads a request's body from the process of its page. A `keepalive` request outlives the page, and the process with it. So the bytes of such a body, at most 64 KiB, go along in the message (`RequestBody::kept`), and the network sends them from there, after a redirect too. The gate passes such a request on although the process has ended, with its stream closed. A content process writes those bytes itself, as it writes the chunks of any body, so they give it nothing new to say.

The gate may read such a request only after the constellation has collected the process, when nobody can be answered. Other late messages are dropped. An honest `keepalive` request is checked and passed on all the same, with an answer that the first process throws away, at most 64 for each process.
