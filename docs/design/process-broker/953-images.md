<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Which images a process has (#953)

Checks 18, 33 and 34 of [the first process checks what a content process asks for](../process-broker.md).

WebRender takes it for granted that an image which is changed is there, and the keys of a window are one series of numbers for every process that holds a page of it. The record (`preck/broker/src/images.rs`) follows each key from the moment the first process gives it to a process:

| The key is | How it got there | What the process may do |
| --- | --- | --- |
| unused | the answer to `GenerateImageKey`, or a batch | add an image with it (`AddImage`, `AddImages`), **or** give it to one canvas or WebGL context (`SetImageKey`); ask painting to wait for it |
| added | the process added its image | change and delete the image; ask painting to wait for it |
| drawn | a canvas or a context has it, whose thread adds, changes and deletes the image | ask painting to wait for it |
| deleted | the process deleted its image; or its canvas or context got another key, or is gone | nothing. A message about it was on its way: it is left out, and not counted |
| of a window that is gone | the key was given twice. Painting answers each request for a key of such a window with the same number | nothing. It is left out, and not counted |

Anything else is refused and counted: a key that the process was not given, one of another window than the message is for (a wait only leaves it out, see below), a second use. A message with several updates is worked out first, in order, and is passed on whole or not at all, but for the updates that are late. The record remembers the last 65,536 deleted images of a process (`MOST_DELETED_IMAGES`).

**Two gates, one key.** `UpdateImages` is read on the router's thread, and `SetImageKey` by the threads of the canvas and WebGL gates. Whoever uses a key first has it: each rule looks at the key and marks it under one lock.

**A process that has ended** may still send what it had on its way to painting, the deletion of its images above all: painting would keep them otherwise.

**The wait for a canvas.** A page draws a canvas in another thread, and asks painting to hold the next frame back until the picture is there (`DelayNewFrameForCanvas`). The gate passes the keys that the process has. A key that is not used yet is one of them, because the `SetImageKey` that uses it goes another way and may be read later. A key of the process that is of **another window** is left out and not counted, as a deleted one is: a canvas keeps its key when a script moves it into a document of another window, and that document would never be drawn again if the message were refused, because it waits for painting's answer. (The canvas does not show in the other window: its pictures go to the first one.) That a picture then really comes cannot be asked of the gate, so, with the process split, **the window holds a frame back for one second at most** (`CANVAS_IMAGE_WAIT` in `components/paint/painter.rs`), counted from the moment the frame was first wanted, whatever is asked for in the meantime. After that it draws the canvases as they were, tells the pages that waited to go on, and draws a late picture when it comes. A process that always announces and never sends can so still slow its window, with every tab in it, down to one new frame a second; scrolling and other pages' input are not held back by it. **A screenshot** waits no longer than the frame does: with the process split, when a canvas needs more than a second for its picture (a slow first WebGL frame, a machine under load), the screenshot can show the page without that picture. If late pictures held it back, a process could stop it for good. **With every page in the first process there is no limit**, as in Servo: there the engine's own threads announce the picture and send it, and a slow one holds the frame and the screenshot back until it is there.

**A context that got a second key** (`WebGLThread::handle_set_image_key`) had its first image deleted and no second one added, and the next swap of buffers updated the second. Now each key gets its image. A page's script gives a context one key.

**An image without pixels** is refused and counted (`check_image_descriptor`), so the engine does not send one. A `bitmaprenderer` canvas adds its image as one transparent pixel as soon as it has a key, and sends such a pixel again when a page gives it an empty `ImageBitmap`, or none (issue #1086, `imagebitmaprenderingcontext.rs`). It does not delete its image then, because the key could not be used again. The image is deleted when the context is collected, which is together with its canvas, and at the latest when the script thread of its page ends (issue #1128). A picture of another size takes the place of the old one.

What each test is there to catch, one change of the code at a time (the results are in [pull request 989](https://github.com/preck-dev/project-sisu/pull/989)):

| Piece changed | Caught by |
| --- | --- |
| An image that was not added may be changed; a key is used for two images | `check_18_only_an_image_that_the_process_added_is_changed_or_deleted` |
| A late message is passed on, or refused; the rule passes a late update; a deletion is not recorded | `check_18_a_message_about_an_image_that_was_just_deleted_is_not_a_fault` |
| Only the first image of a bundle is recorded | `check_18_each_image_of_a_bundle_is_added` |
| The window of a key is not compared in an update | `check_18_an_image_is_sent_to_its_own_window` |
| The window of a key is not compared in a wait; a wait that names a key of another window is refused | `check_18_a_wait_leaves_out_the_canvas_of_another_window` |
| The gate does not check an update, or a wait | `check_18_two_processes_of_one_window_do_not_touch_each_others_images`, and others |
| Painting waits for a deleted image, or does not wait for an unused key | `check_18_painting_waits_only_for_images_that_the_process_has` |
| A key given twice is a key as any other | `check_18_a_page_whose_window_is_gone_is_not_at_fault` |
| The keys have no bound; a deleted image makes no room, or is never forgotten | `deleted_images_make_room_and_the_oldest_is_forgotten` |
| A message changes the image of a canvas; one key twice in a message; the key of a canvas is not marked; another key, or the end of the canvas, leaves its image | `check_33_an_image_key_is_for_one_canvas_and_for_nothing_else` |
| The rule does not look again after the check; a key that was taken since then is given to a canvas | `check_33_two_gates_do_not_use_one_image_key` |
| A process that has ended may use a key, for a canvas or for a context; a late key is given to a context | `check_33_a_late_image_key_is_dropped_and_not_counted`, `check_34_a_late_image_key_is_dropped_and_not_counted` |
| The key of a context is not marked; another key, or the end of the context, leaves its image | `check_34_an_image_key_is_for_one_context_and_for_nothing_else` |
| The wait has no end, or lasts a minute; a new frame puts its end off | `a_frame_waits_for_a_canvas_image_for_a_second_and_not_longer` |
| The limit holds with every page in one process too | `with_every_page_in_one_process_a_frame_waits_until_the_image_is_there` |
| The timer of the wait is never free again, or runs beside another; it wakes nobody | `the_timer_of_a_wait_wakes_the_event_loop_once_for_each_wait` |
| A late picture is not drawn; a deleted image is still late; an older picture ends the lateness | `a_canvas_image_that_comes_late_is_drawn` |
| The second key of a context gets no image | `each_image_key_of_a_context_gets_an_image` |
| A `bitmaprenderer` canvas sends an empty bitmap, keeps its old image after one, or asks for no new frame | `test_bitmaprenderer_after_an_empty_bitmap_in_one_process`, `test_bitmaprenderer_after_an_empty_bitmap_in_several_processes` (`components/servo/tests/multiprocess/bitmaprenderer.rs`) |
| The image of a `bitmaprenderer` canvas stays when the canvas is collected, or when its page ends | `test_bitmaprenderer_canvases_that_go_in_one_process`, `test_bitmaprenderer_canvases_that_go_in_several_processes` (the same file) |

**Not checked:** WebGPU, whose thread takes a key without a gate (F35; off by default). The images that a display list names are checked too: [their page](1421-images-of-its-own.md).
