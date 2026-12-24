<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 34: two messages that made the WebGL thread wait (#858)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

The second review of #779 found two more messages with which one content process could stop the WebGL thread, and WebGL with it for every page.

**`WebXRCommand::CreateLayerManager`.** The thread waited in `factory_receiver.recv()` for a factory that only the first process makes, on a channel that never closes. The gate let a process send the command, up to 16 managers. But no content process ever does: a session's device lives in the first process, and sends these six commands with the thread's own sender (`WebXRBridgeGrandManager`). Now:

- **The gate refuses all six `WebXRCommand`s** as the first process's own. What the record kept of layer managers is gone with that. A process could also have taken the factory of another process's session; it cannot any more.
- **The thread does not wait** (`try_recv`). The first process sends the factory before the command, so it is there when the command is read. Without one the answer is an error.

**`ClientWaitSync`.** The gate let any time limit through. The thread cut the number down to an `i32`, and `glow` made a `u64` of it again: `0xFFFFFFFF` became `TIMEOUT_IGNORED`, a wait without end. Now:

- **The gate refuses a limit above `MAX_CLIENT_WAIT_TIMEOUT_WEBGL`**, and so does the thread, which answers `WAIT_FAILED`. The page, the gate and the thread take the limit from one constant. A limit that passes reaches the driver with its value.
- **The constant is 0 and no longer 1 second.** With 1 second a process could still send any number of waits that are allowed, one after another, for a fence that is not signalled, and every page would stand behind them. With 0 there is nothing to wait for: a page asks whether the fence is signalled, and asks again later. The WebGL 2.0 specification allows a limit of 0, and Chromium has it. **What a page sees:** `getParameter(MAX_CLIENT_WAIT_TIMEOUT_WEBGL)` is 0, and `clientWaitSync` with a longer limit is `INVALID_OPERATION`, as in Chromium.

**The number of a sync.** GL's own name of a sync is a pointer, the only name of a GL object that is not a number which the driver looks up. The thread told a process that pointer, and gave the driver whatever number the process sent back in `IsSync`, `ClientWaitSync`, `WaitSync`, `GetSyncParameter` or `DeleteSync`. Mesa looks for the pointer among its syncs before it uses it; what other drivers do is not known, and one that does not look would read memory of the first process at an address that the process chose. Now the thread keeps the syncs of each context in a table (`Syncs`) and hands out numbers of its own, counted from 1 for each context and never used twice. A number that is not in the table is answered as no sync (`IsSync` false, `ClientWaitSync` `WAIT_FAILED`, `GetSyncParameter` 0, the other two do nothing), and the driver does not see it. The script sends only numbers that it was given, so a page sees no difference.

**What is left.** `Finish` and `ReadPixels` still wait until the GPU has done what was sent to it, for a page's script as for a process that has been taken over: heavy drawing holds the thread up for every page. And a texture can keep the thread busy (F39 (i)).

**Could a page reach them, with one process?** By reading, not by a test:

- `CreateLayerManager`: no. No script sends it, and a page's immersive session has the first process make the factory first.
- A `ClientWaitSync` without end: no. The script refused a limit above 1 second, and every number up to that fits an `i32`. But a page could make the thread wait for up to 1 second for each call, one after another, as long as its fence was not signalled. That is over with the limit of 0.

**Every other number of a content process that the WebGL thread casts** (`webgl_thread.rs`, by reading):

| Where | The cast | What it does to the number |
| --- | --- | --- |
| `IsSync`, `ClientWaitSync`, `WaitSync`, `GetSyncParameter`, `DeleteSync`: the sync | none since #858; it was `u64` to a pointer | The driver was given it as an address. Now it is looked up in the context's table, and the driver gets the pointer that GL itself made, or nothing |
| `WaitSync`, the time limit | `i64` to `u64` | -1 becomes `TIMEOUT_IGNORED`, the only value that GL takes and the only one that the script sends. GL answers any other with an error. The wait is the GPU's and not the thread's |
| `BufferSubData`, the offset; `CopyBufferSubData`, both offsets and the size; `BindBufferRange`, offset and size | `isize` or `i64` to `i32` | **Cut down.** A number of more than 31 bits becomes another place in the same buffer, or a negative one, which GL refuses. GL checks the range that it is given against the buffer. A page can reach this with `bindBufferRange`, whose offset the script does not hold against the size of the buffer; it then binds another part of its own buffer |
| `ReadPixelsPP`, the offset; `TexImage2DPBO`, the offset | `u32::try_from` | A number that does not fit is refused, and so is one outside of the buffer (#910) |
| `VertexAttribPointer`, `VertexAttribPointer2f`, `VertexAttribIPointer`, `DrawElements`, `DrawElementsInstanced`, the offset | `u32` to `i32`, which `glow` makes a pointer of | From 2 GiB on it becomes a very large offset. A buffer must be bound (check 34). For the two draws the offset must lie in it (#910); for the others that is GL's to check |
| `Scissor`, the size; `TexImage2D`, `TexImage3D`, `TexSubImage2D`, the compressed uploads, `TexStorage2D` and `TexStorage3D`: level, levels, width, height, depth | `u32` to `i32` | From 2^31 on it becomes negative, and GL refuses it. The data of an upload is measured with the `u32` before (check 34). For `TexStorage2D` and `TexStorage3D` see F39 (i) |
| The alignment of an upload | `u32` to `i32` | Only 1, 2, 4 and 8 pass; for `TexImage2DPBO` GL refuses the others |
| The length of compressed data | `usize` to `i32` | A message has at most 2 GiB of shared memory; GL compares the length with the size of the image |
| The location in the `GetUniform…` commands, the draw buffer in the `ClearBuffer…` commands | `i32` to `u32`, and back in `glow` | Nothing |
| `GetBufferSubData`, offset and length | `i32::try_from` | A number that does not fit is refused (check 36) |
| The names in `GetParameter…`, `GetTexParameter…`, `GetInternalFormatIntVec` | an enum to `u32` | Nothing: only the values of the enum read |

The table says what a cast does to a number. What GL does with a number that arrives whole is F34 (b).

**Tests.** `preck/broker/tests/webgl_waits.rs` (Linux and Windows, channels between processes) has one process send each message while a second one asks the WebGL thread for 50 answers, each of which must come within **1 second**. The thread is a stand-in that waits where the real one did. The thread's own half is tested on the real thread (`components/webgl/webxr.rs`) and on a GL context (`webgl_thread.rs`).

| Piece changed | Caught by |
| --- | --- |
| 34: the gate passes the WebXR commands | `check_34_a_process_that_asks_for_a_layer_manager_does_not_stop_the_webgl_thread`, `check_34_the_webxr_commands_are_the_first_processs_own` |
| 34: the gate passes every `ClientWaitSync` | `check_34_a_process_that_waits_for_a_fence_without_end_does_not_stop_the_webgl_thread` |
| 34: the gate refuses the limit itself | the same (its control) |
| 34: the thread waits for a layer manager again (`recv`) | `check_34_the_thread_does_not_wait_for_a_layer_manager_that_nobody_makes` |
| 34: the thread cuts the time limit down again | `check_34_a_wait_for_a_fence_is_no_longer_than_the_page_is_told` |
| 34: the thread takes every limit that fits an `i32` | the same, and `check_34_the_time_limit_of_a_wait_keeps_its_value_or_is_refused` |
| 34: the thread gives the driver a number that is not in the table of syncs | `check_34_a_number_that_is_no_sync_does_not_reach_gl` |
| 34: a deleted sync stays in the table | the same |
