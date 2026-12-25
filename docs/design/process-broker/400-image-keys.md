<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Checks 33 and 34, round 2 (#400, slice 3: an image key is one that the first process gave the process)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

The second review of slice 3 found that an image key was accepted if it was of a window that the process holds a page of, and that the keys of a window are shared by every process that holds a page of it (a frame of another site is another process). In one process the second review gave a second canvas the first canvas's key and then its own: the canvas thread deleted the first key from WebRender, and the first canvas vanished from the page; across processes the same two commands delete or overwrite another page's image in the tab. Now the record holds the keys that the first process gave each process (`ProcessRecord::hold_image_keys`, `holds_image_key`): the answer to its `GenerateImageKey` passes through the first process once more (`gpu::interpose`, as an answer for a canvas does) and is recorded before the process has it, and each batch that the constellation sends to a page for `GenerateImageKeysForPipeline` is recorded before it is sent (`EventLoop::hold_image_keys`). Checks 33 and 34 require one of these. At most `MOST_IMAGE_KEYS` = 2^20 are recorded for a process (since #953 without those whose image is deleted), and none may be used after it ends. The font keys are still checked by window (F19 (b)); the keys of `UpdateImages` are the process's own since #953 ([which images a process has](../process-broker/953-images.md)).

Each piece was taken out alone:

| Piece taken out | Caught by (`tests/canvas.rs`, `webgl.rs`) |
| --- | --- |
| 33: a key is accepted if it is of a window that the process holds a page of (the rule before this round) | `check_33_an_image_key_is_one_that_the_first_process_gave_the_process` and `check_34_an_image_key_is_one_that_the_first_process_gave_the_process` |
| 34: the WebGL `SetImageKey` does not look at the key (the reviewer's mutant, which survived every test of the first round: only the context was looked at) | `check_34_an_image_key_is_one_that_the_first_process_gave_the_process` (two processes of one window; a context that the process holds, a key of the other process, of no process and of another window refused; its own passes) |
| 33: the keys that are recorded are not bounded | `check_33_the_keys_that_are_recorded_are_bounded_and_not_kept_when_the_process_ends` |
| 33: keys are recorded for a process that ended | the same |
| 33: the keys of a process that ended are kept | the same |
| 33: the key that painting answers a request with is not recorded | `check_33_a_key_that_painting_answers_a_request_with_is_recorded_as_the_processs_own` |

**The record is in the engine's path.** The three places that give a process a key were taken out of the code, one at a time, built into `servoshell`, and the smoke test run (`mutate_engine3.py`): without the record of a batch, 19 passed and 4 failed (`canvas.html` and the check that no content process was refused), with `refused canvas::SetImageKey: it named the image key #1:85, which the first process did not give it` in the log; without the record of the answer to `GenerateImageKey`, or with neither, `webgl.html` and the check of refusals failed, with the same line. `canvas.html` now loads an image before its last five canvases, so that their keys come from the batch that the first process sent; before, every canvas of the page took its key from a request of its own, and a page of the smoke test could not tell that the batch was recorded. With nothing changed all pass: smoke default 23/23, `--sandbox` 25/25, `--single-process` 15/15, with no `refused canvas::` or `refused webgl::` line.
