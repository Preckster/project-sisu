<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 36: the data of a WebGL buffer comes with its command (#779)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

`BufferData` and `BufferSubData` carried a channel, and the WebGL thread, which every page shares, read the data from it. A content process that kept the sending end and sent nothing held the thread for 5 seconds for each command, and for ever with half a message. Three ways out were compared:

| Way | What it costs | Why (not) |
| --- | --- | --- |
| **The data comes with the command** | Nothing: the same block of shared memory travels one message earlier, and the script makes no channel for it any more | **Taken.** `TexImage2D` and the other uploads always did it. There is nothing left to wait for, so there is no time limit to choose and none to get round |
| The process's gate reads the data and passes it on in a channel of its own | A channel for each command, and a second message | The wait moves to the process's own thread, but a wait remains, with a limit that has to be chosen |
| A total waiting time for each process, after which it is refused and ended | A clock for each process | The other pages still wait until the total is used up, and half a message has no limit in time in the thread that reads it |

**The commands.** These two were the only ones of the 227 `WebGLCommand`s, and of all `WebGLMsg`s, that carried a receiver; the canvas thread's messages carry none. What other messages of a content process carry one is in section 6.0 (a display list, the body of a request).

**What a process can still do.** A command in the old form, or with no data, does not read: the gate refuses it and counts it (check 34). A command of which only half is sent stops the thread that reads it, which is the process's own `Gate:webgl`; its own WebGL then stands still, and no other. That follows from the code; no test sends half a command (point 2 of #645).

`check_36_a_process_that_keeps_the_data_of_its_commands_back_delays_only_itself` (`preck/broker/tests/webgl_data.rs`, Linux and Windows, channels between processes) has one process send 20 such commands, ten of each kind, and keep the sending ends. A second process asks the WebGL thread for 50 answers meanwhile, and each must come within **1 second**. The thread is a stand-in, which reads the data as the real one does, in the new form and in the old.

| Piece changed | Caught by |
| --- | --- |
| 36: `BufferData` carries a receiver again | `check_36_a_process_that_keeps_the_data_of_its_commands_back_delays_only_itself` |
| 36: `BufferSubData` carries a receiver again | the same test |
