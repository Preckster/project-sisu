<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 35: a content process has no GL video player (#840)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

Four ways out of the wait of the thread that paints were compared:

| Way | What it costs | Why (not) |
| --- | --- | --- |
| **The window's GL context and the channel to the player thread stay in the first process** | Nothing that worked: the context is an address, which means nothing in another process | **Taken.** There is no player to wait for, so there is no time limit to choose. It is also what [section 8.3 of the media page](454-media-process.md#83-what-the-media-process-may-open-and-call) had decided for the media process (#460), and does not have to wait for it |
| The thread that paints waits for a short time | A limit that a slow honest player can miss, and a count of the misses for each process | Work for a path that cannot show a picture |
| The gate answers in the player's place when the player is late | The same, on another thread | The same |
| Wait for the media process | Nothing now | The fault would stay until then, and the media process makes raw frames only |

It is done where the value leaves the process, and not in the constellation, so that no other message can carry it out by mistake.

| Piece changed | Caught by |
| --- | --- |
| 35: `WindowGLContext` is serialized field by field again | `check_35_the_gl_context_and_the_player_thread_do_not_reach_a_content_process` |

**Not run:** a page with GL video, in one process or in several. The machines that run the tests have no GL context for it.
