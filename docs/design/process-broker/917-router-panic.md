<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A panic in a callback of the router (#917)

Part of [the checks of the first process](../process-broker.md), and the second line of defence behind [the routes of the router](835-unreadable-messages.md).

**What happens.** `ipc-channel`'s router reads many channels on one thread. Our fork (topic `callback-panic` in its `PRECK.md`) catches a panic in a callback. It writes a line to standard error with the type of the route's messages and what the panic said, drops the callback with what it holds, and never calls it again. The other routes go on. A panic in the drop of a callback is caught too. The route's channel stays open: what its writer sends is read and dropped, and the writer is not told.

**The release build unwinds.** No profile of the root `Cargo.toml` sets `panic`, and the release and production builds take no flag that does, so a panic unwinds and is caught. A build with `panic = "abort"` would end at the panic itself; this change would do nothing there. A panic hook that ends the program also comes first: `servoshell` does so with `--hard-fail` and one process, which the web platform tests use.

**A test run does not pass over it.** With `PRECK_IPC_ROUTER_PANIC=abort` in the environment, the process is ended after the line. The Linux and Windows build workflows and the jobs by hand set it. The release workflow does not. A test run by hand has to set it itself. A content process inherits it where its environment is inherited.

**What a caught panic leaves behind**, for the callbacks of [the table](835-unreadable-messages.md), found by reading them. No panic is known in any of them. The locks of `preck-broker` that they take are recovered when poisoned, and the others are `parking_lot`'s, which are not poisoned.

| Callback | What is left, and what then does not happen |
| --- | --- |
| A WebSocket's actions | The connection's task sees its actions end and closes the connection, **without telling the page** that it failed or closed. |
| A request body's chunks | The body is given up: a streamed one ends in an error, so the server can tell that it did not get all of it, and a body that is collected first is not sent. The sender that says whether the body failed is dropped without saying so, and the network takes that with a warning: **an answer that the server gave early can still reach the page.** |
| A service worker manager's channel for namespaces (`admit_relay`) | The sender towards the constellation is dropped, and that manager's later requests get no answer. The thread that asks waits for ever, as its installer holds a sender of the answer's channel itself, and so does every thread of that process that asks after it. |
| The handle of a cache | The handle's reference to the cache is let go. What the page asks through this handle is not answered: the sender for the answer is closed, and the promise does not settle. |
| The handle for the body of an opaque response | The handle's way to the body is dropped, and who asks through it gets no answer. Nothing in the engine asks today. |
| Painting's channel of a content process | Everything that this process says to painting is dropped: its pages are no longer drawn. A sender in a dropped message is closed. A count in the process's record can stay one off, which affects that process only. |
| The embedder's callback with one process | Nothing that a page says to the embedder arrives. |
| A storage connection | The connection is destroyed and the backend is told, as when a page goes away. |
| The developer tools' channels | Each content process and each shared worker manager has a channel of its own: the developer tools hear nothing more from that one. The script threads of the first process share one: the developer tools hear nothing more from any of their pages. |
| A shared worker manager's lifeline, a thread | The constellation takes the manager as ended. |
| `route_preserving_errors` | The receiving queue is closed. Its reader may take that as the end of its source; the constellation treats it as a fault that ends its thread. The callback only passes a value on. |
| Painting's own channel | Messages to painting through this channel are dropped. |
| The routes of a process's own router (`answers.rs`) | The stream's sender is closed, so the process sees the answer stream end. |
| `watching` (`resource.rs`) | The request gets no more answers. |
| The window's answer to a permission question | The question is counted as closed first. The page gets no answer. |
| WebXR's and geolocation's callbacks | No further change of a device, or no position, is reported to that page. |
| A download | The events of the download end without "done" or "failed", and the fetch is not cancelled. |
| The memory reporters | That reporter is not heard from again. |
| The fetch thread's answers | One route for every fetch of the process: none of them gets an answer any more. |
| A request body made from a string | That body is never sent, and its request waits. |

None of these leaves a lock held or poisoned that another process's work needs. In the rows in bold a page can take what it sees as right: a WebSocket that says nothing as one that is open, and an early answer as one to the whole body. A route that can panic there should be mended in the callback, as #835 did.

**Tests.** The fork's `src/router_tests.rs`, which the Windows checks run at the pinned commit. Linux runs them with the mutants in a job by hand.
