<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 18: the images that a content process gives to painting (#909)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

**Who sends an external image.** `SerializableImageData` has two forms: pixels, and the number of an external image, which stands for something that a thread of the first process owns. Read, sender by sender:

| Sender | Where it runs | What it sends |
| --- | --- | --- |
| WebGL (`WebGLThread::update_webrender_image_for_context`, `handle_set_image_key`) | a thread of the first process, with painting's own sender | external |
| WebGPU (`components/webgpu/canvas_context.rs`) | a thread of the first process, with painting's own sender | external |
| Video (`MediaFrameRenderer::render`) | the page's process | external only for a frame that is a GL texture, and only once the thread of the GL players has given the player a number. A content process has no channel to that thread (check 35), so there it is pixels |
| 2D canvas (`components/canvas/canvas_data.rs`) | a thread of the first process, with painting's own sender | pixels |
| Images, `ImageBitmapRenderingContext` (`components/net/image_cache.rs`, `imagebitmaprenderingcontext.rs`) | the page's process | pixels |
| Masks (`components/layout/display_list/mask.rs`) | the page's process | pixels, many images in one block (`AddImages`) |

So no content process sends one honestly, and the gate refuses them all. With every page in the first process there is no gate, and GL video works as before.

**The descriptor.** What it says of the pixels is compared with how many there are (`check_image_descriptor`), for `AddImage`, `UpdateImage` and each image of an `AddImages`. A frame of an animated image (`UpdateImageForAnimation`) says where it lies in pixels that painting has kept; the gate does not know how many those are, so the painter compares the two itself (`animation_frame`), and leaves out a frame that does not lie within them.

| Field | What is asked |
| --- | --- |
| `format` | R8, BGRA8 or RGBA8: what the senders above use |
| `size` | both sides above 0 |
| `stride` | none, or at least a row of pixels |
| `offset` | not below 0; with the rows, it ends within the data and within 2^31 - 1 bytes, which is what WebRender counts to |

**Not checked:** the image keys, which are numbers of the window and not of the process (F19 (b)); how many images a process has and how much they hold together (#719); the flags of a descriptor (opaque, mipmaps), the `Epoch` of an `UpdateImage` and whether an image is said to be animated, which are the page's to say; and that a bundle holds as many bytes as its images need: `ImageBundle::iter` ends at the first image whose bytes are not all there.

**An external image that is not known** (it was never made, it is gone, or nothing in this window answers for its kind) is left out of the frame: `WebRenderExternalImageHandlers::lock` answers `Invalid`, and `unlock` goes by what was locked. An image that is removed between the two is still unlocked at its handler. A GL video player that is gone, or that has no frame, is left out in the same way: each request for a frame has a channel of its own, which closes when the request is dropped (`GLPlayerExternalImages::lock_player`).

Each piece was changed alone:

| Piece changed | Caught by |
| --- | --- |
| 18: an external image passes; `AddImage`, or `UpdateImage`, is not looked at | `check_18_an_external_image_is_the_first_processs_own` |
| 18: pixels are not compared; the images of an `AddImages` are not looked at, or only the first | `check_18_an_image_lies_within_its_data` |
| 18: only the first update of a message is looked at | `check_18_an_external_image_is_the_first_processs_own` |
| `check_image_descriptor`: every format; a width or a height of 0 and below; an offset below 0, or not counted; a short stride, or the stride not counted; the last row counted in full; more than 2^31 - 1 bytes; the length not compared (10 changes) | `a_descriptor_whose_data_does_not_hold_the_image_is_refused`, `a_descriptor_whose_data_holds_the_image_is_accepted` |
| The painter does not compare the frame of an animated image | `a_frame_of_an_animation_lies_within_its_image` |
| An unknown external image goes to a handler; one that was removed while it was locked is not unlocked | `an_external_image_that_is_not_known_is_left_out` |
| Painting keeps a sender of the channel that it waits on; the end of the thread of the players is a panic | `painting_does_not_wait_for_a_player_that_is_gone_or_has_no_frame` (`tests/external_images.rs`) |

**Not run:** a page with GL video (as for [the page on the GL video player](840-gl-video-player.md)), and what WebRender draws in the place of an image that is left out.
