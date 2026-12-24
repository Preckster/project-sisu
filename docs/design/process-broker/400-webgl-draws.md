<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 34, round 3 (#400, slice 3: a draw reads buffers only)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

Since #1064 the thread keeps this state itself and no longer asks GL for it, and it checks more: [what a WebGL draw reads](../process-broker/1064-what-a-webgl-draw-reads.md). `a_draw_reads_only_buffers`, named below, is gone; its tests are kept.

The second review of round 2 found that refusing the two command sequences that set up a client array left the draw itself open: a draw reads an enabled attribute array that has no buffer at `first * stride` (an indexed draw at the index times the stride) from the pointer that was set, memory of the first process at an address that the process chooses. Now the WebGL thread looks at the state before every `DrawArrays`, `DrawArraysInstanced`, `DrawElements` and `DrawElementsInstanced` (`WebGLImpl::a_draw_reads_only_buffers`): the draw is made only if a program is in use and every enabled attribute array has a buffer. It also refuses a stride outside 0 to 255 in the three attribute-pointer commands (the script refuses the same). A page that is not taken over never sends such a draw, because WebGL makes both cases `INVALID_OPERATION` at the script.

Each piece was taken out alone (the thread's tests run on Mesa's software renderer):

| Piece taken out | Caught by (`components/webgl/webgl_thread.rs`) |
| --- | --- |
| 34: no program is required for a draw | `check_34_a_draw_with_no_program_or_an_enabled_array_without_a_buffer_is_not_made` |
| 34: an enabled array with no buffer is allowed | the same |
| 34: only attribute 0 is looked at | the same |
| 34: no array is looked at (the test is inverted) | the same |
| 34: `DrawArrays` or `DrawArraysInstanced` is not checked (2 pieces) | the same |
| 34: `DrawElements` or `DrawElementsInstanced` is not checked for its arrays (2 pieces) | the same (SIGSEGV of the test binary) |
| 34: a stride is not looked at; a stride of 256 is allowed; a negative stride is allowed (3 pieces) | the same |

Three of these survived the first form of the test. Mesa's software renderer skips a null client pointer when a program is in use, so no sequence of draws ends the process there: only a draw with no program dies. The test now also asks `a_draw_reads_only_buffers` of GL state for each attribute from 1 to `MAX_VERTEX_ATTRIBS` enabled and disabled, and for attribute 0 with no buffer, and the three are caught. All 11 are caught. With nothing changed the thread tests pass, ten runs of them pass, and clippy `--deny warnings` for `servo-webgl` is clean.
