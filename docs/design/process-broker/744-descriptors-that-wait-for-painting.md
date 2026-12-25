<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# What waits for painting is in the process's share (#744)

Check 59 of [the first process checks what a content process asks for](../process-broker.md), and
the end of F45. It builds on [the budget of check 55](532-descriptor-budget.md).

**One rule for every descriptor of a message for painting while it waits.** It is taken from the
process's share when the router has read the message, and given back when painting has taken it or
it has become data. Over the share the message is refused whole, and the refusal is not one that
ends the process (check 50).

**The process does not hear of it, so what it says later is no fault.** The images that a refused
`UpdateImages` adds, and the font of a refused `AddFont`, are marked as lost. Later updates and
deletes of such an image, and instances of such a font, are left out and not counted; the rest of
their message passes.

| In the message | Count | Given back |
| --- | --- | --- |
| The two receivers of a `SendDisplayList` | 2 | When the process's `Gate:paint` has read the information and the data, or has given the list up |
| A region of shared memory of `UpdateImages` or `AddFont` | 1 each | When the region is dropped: painting copies the bytes and drops it, or the message is dropped |
| The sender of a `GenerateImageKey` | 3 (check 55) | When painting has answered |

The count of a region goes with the region (`GenericSharedMemory::hold`), so it cannot be given
back while the descriptor is open. **No copy is made before the message waits** any more; #713
copied every picture and font on the router thread, which all processes share, and what waited
became memory of the first process without a bound (#719). What waits is now at most the share of
descriptors in number; its size in bytes is still not bounded (#719).

**What an honest page can lose.** A process that is alone has at least half of the budget (3,072 of
6,144 at a limit of 8,192) for what waits and what it asks for together. A page that sends more
pictures than that while painting reads none of them loses the rest.

**A process whose gates cannot be made is not started.** What the first process makes for a process
that starts (channels, gates and their threads, the ways to painting and to the embedder) was made
with `expect` on the constellation's thread. Now the record notes the first failure
(`ProcessRecord::start_failure`), what is returned in its place leads nowhere and cannot be given
to another process, and the constellation does not start the process: the embedder is told, as for
any process that cannot be started. A worker's manager whose channels could not be made cannot be
given them, so its start fails too.

**Not covered.** The channels that the constellation makes for a service worker manager
(off by default) are still made with `expect`. What painting itself keeps of a picture is memory
and no descriptor. Service worker managers hold painting's own unchecked sender (F21).
