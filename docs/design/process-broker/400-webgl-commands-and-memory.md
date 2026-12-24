<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 34, round 2 (#400, slice 3: what a command does with the first process's memory)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

The second review of slice 3 found that three kinds of `WebGLCommand` make GL in the first process read or write memory whose size or address the process chooses, and that the first process then ends with SIGSEGV in its WebGL thread. The rules of 34 that close them (in the gate: `PixelStorei` and the uploads; in the thread: the pack and unpack state, a short upload, a draw without an index buffer, an attribute pointer without an array buffer) were each taken out alone, and the tests of the check were run (`mutate10.py`, the same kind of script as in [the page on canvas, WebGL and GL players](400-canvas-webgl-gl-players.md): it edits the source, runs the tests, puts the file back, and fails if the text it edits is not found). All 11 mutants of the gate's rules and all 8 of the thread's were caught. The thread's tests (`components/webgl/webgl_thread.rs`, `on_a_context`) run the commands on a GL context of Mesa's software renderer in the test's own process (Linux only), so a rule that is taken out ends the test binary with SIGSEGV, which is how the first process died.

| Piece taken out | Caught by |
| --- | --- |
| 34: `PixelStorei` passes every name | `tests/webgl.rs`: `only_the_pack_state_may_be_set_with_pixel_storei` |
| 34: `PixelStorei` refuses `PACK_SKIP_PIXELS` | the same |
| 34: the data of `TexImage2D`, of `TexSubImage2D` or of `TexImage3D` is not measured (3 pieces) | `an_upload_whose_data_is_shorter_than_it_names_is_refused` |
| 34: an upload that is too short passes | the same |
| 34: an upload that GL would not take passes (a type that is none of GL's, an alignment other than 1, 2, 4 and 8) | the same |
| 34: the type that GL is called with is read as one byte a component | the same |
| 34: the last row of an upload is padded | the same |
| 34: an image of a pixel format that the thread cannot convert is accepted | the same |
| 34: `ReadPixels` does not set the pack state to 0 | `webgl_thread::tests::on_a_context::check_34_a_read_of_pixels_ignores_the_pack_state_that_the_process_set` (SIGSEGV) |
| 34: an upload does not set the unpack state to 0 | `check_34_an_upload_does_not_read_past_its_data` (SIGSEGV) |
| 34: a short upload is made, with no padding either | the same (SIGSEGV) |
| 34: `DrawElements` or `DrawElementsInstanced` with no element buffer is made (2 pieces) | `check_34_a_draw_or_a_pointer_without_a_buffer_does_not_reach_gl` (SIGSEGV) |
| 34: `VertexAttribPointer`, `VertexAttribPointer2f` or `VertexAttribIPointer` with no array buffer is made (3 pieces) | the same (SIGSEGV) |

With nothing changed all pass: the broker's tests, the 6 tests of the thread (3 that were there, 3 on a context), ten runs of the 3 thread tests, ten runs of `canvas`, `webgl`, `glplayer`, `gpu_descriptors`, `font_descriptors` and `namespace_descriptors` together; clippy `--deny warnings` for `preck-broker` with all targets and for `servo-canvas-traits` and `servo-webgl`. The smoke test: default 23/23, `--sandbox` 25/25, `--single-process` 15/15, and no `refused canvas::` or `refused webgl::` line, so the rules do not refuse what a page does (`webgl.html` and `canvas.html` upload, read back and draw).
