<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 36 (#400, slice 4: the senders that a process writes into a message)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

Each rule of check 36 was taken out alone, or put back as it was (`unwrap` of a send), and the tests of its crate run (`mutate12.py`, 35 changes). All 35 are caught. (The three rows about the data of a buffer command are history: since #779 there is no wait, and the two tests that they name are gone, see [the page on the data of a WebGL buffer](779-webgl-buffer-data.md).)

| Piece changed | Caught by |
| --- | --- |
| 36: the WebGL thread `unwrap`s a send again, in 7 places of different kinds (`GetContextAttributes`, `Finish` through a helper that is given the sender, `CreateBuffer`, `DrawingBufferWidth`, `GetShaderPrecisionFormat`, `ReadPixels`, `GetBufferSubData`) | `check_36_an_answer_into_a_sender_with_no_receiver_does_not_end_the_thread` (`components/webgl/webgl_thread.rs`, on a GL context; the thread panics and the test binary ends) |
| 36: the data of a buffer command is read with `recv().unwrap()` | `check_36_a_buffer_command_whose_data_never_comes_changes_nothing_and_ends_nothing` |
| 36: the thread waits for ever for the data of a buffer command | the same test **does not finish**: it was ended by the 15 minute limit of the run (exit 124). A hang is what the rule is for; no test names it |
| 36: the wait for the data is 5 minutes and not 5 seconds | `check_36_the_thread_waits_a_bounded_time_for_the_data_of_a_buffer_command` |
| 36: `GetBufferSubData` does not look for a null map | `check_36_a_range_of_a_buffer_that_it_does_not_have_is_answered_empty` (the test binary aborts, `slice::from_raw_parts` of null) |
| 36: `GetBufferSubData`'s refusal is not answered | the same |
| 36: `ReadPixels` has no bound on the size; takes any format; takes any type; does not answer a refusal (4 pieces) | `check_36_a_read_of_pixels_that_is_not_one_is_answered_empty` |
| 36: a command is run whatever its images are | `check_36_a_command_with_an_image_that_is_not_whole_does_not_end_the_thread` (`components/canvas/canvas_paint_thread.rs`) |
| 36: `DrawImage` and `PutImageData` are not looked at; the size of an empty image is not bounded; a pattern is not looked at (3 pieces) | `check_36_only_a_command_whose_images_are_whole_is_run` and the one above |
| 36: `StrokeText`'s pattern is not looked at | `check_36_only_a_command_whose_images_are_whole_is_run` (it survived the first form: the test only tried `FillRect`; it now tries each of the five commands that take a style, with a whole and a short pattern) |
| 36: a rectangle that is not the size of its image is put (`CanvasData::put_image_data`) | `check_36_a_command_with_an_image_that_is_not_whole_does_not_end_the_thread` |
| 36: `is_whole` does not compare the length; does not look at the end of the memory; counts 3 bytes a pixel (3 pieces) | `check_36_a_snapshot_is_whole_only_if_its_memory_holds_its_pixels`, `check_36_only_a_command_whose_images_are_whole_is_run` and the test above (`components/canvas/canvas_paint_thread.rs`); `check_36_a_shared_snapshot_is_whole_only_if_its_range_lies_in_its_memory` (`components/pixels/snapshot.rs`) |
| 36: the web storage thread `unwrap`s a send again, at each of 9 places (`Length`, `Key`, `Keys`, `SetItem` of a new value, of the same value and of a page whose storage cannot be opened, `GetItem`, `RemoveItem`, `Clear`) | `an_answer_into_a_sender_with_no_receiver_does_not_end_the_thread`, and for the page whose storage cannot be opened `an_answer_for_a_page_whose_storage_cannot_be_opened_does_not_end_the_thread` (`components/storage/tests/webstorage.rs`; the test binary aborts) |

Two survived the first run and got a test: the `StrokeText` pattern (above) and the refusal of a `SetItem` for a page whose storage cannot be opened, which no test reached; the new test puts a file where that origin's database directory would be, so that opening it fails, and shows that the request is answered with a refusal before it sends one with a dead sender. The file manager's task and the embedder's gamepad callbacks have no test (they need the file picker and a gamepad); their change is the same `if let Err`. With nothing changed, the tests of the four crates pass, ten runs of the thread tests pass, clippy `--deny warnings` for the three crates (`servo-webgl`, `servo-canvas-traits`, `servo-canvas`) is clean, and the smoke test passes in all three modes (23, 25 and 15 pages).
