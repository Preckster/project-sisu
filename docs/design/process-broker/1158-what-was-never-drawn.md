<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# WebGL: attachments that were never drawn to, blits, and the time for new textures (#1158)

GL leaves much undefined that WebGL defines: what a new renderbuffer holds, and what a blit writes where it has no source. This page says how the browser fills these gaps. For textures see [the page of #1142](1142-textures-without-data.md), for shaders [the page beside this one](1158-shader-languages.md).

## A renderbuffer that nothing was drawn to

A page has to read zeros from it. GL gives it memory as it is, so the browser clears it before the first command that reads the framebuffer or draws to it. The script knows which renderbuffers these are, and the WebGL thread clears them (`InitializeFramebuffer`).

* **Whatever the page has set.** `glClear` leaves out an attachment that is not among the draw buffers, does nothing while `RASTERIZER_DISCARD` is on, and is undefined for a format of integers. So the thread names the attachments as draw buffers itself, switches the discard off, and clears each one with the call for its kind of numbers. Then it puts back what the page has set.
* **Only what was never written.** The script names each color attachment. An image beside it keeps its pixels.
* **Only what was cleared counts as cleared.** The thread answers whether all of it is cleared. It asks GL first whether the framebuffer is complete, because GL clears nothing otherwise, and the script does not know everything (the number of samples, for example). If the answer is no, the page's command gives `INVALID_FRAMEBUFFER_OPERATION`, and the next one tries again.
* **Depth and stencil count apart**, because a framebuffer can hold a renderbuffer that has both for one of them only.

The answer costs one wait for the thread, once for each storage that a renderbuffer gets.

## A blit from outside of the framebuffer

`blitFramebuffer` may name a source that is not wholly in the framebuffer that is read. WebGL leaves those pixels of the destination as they are.

The script computes which pixels have their source inside: a pixel counts by its center. The thread then lets the blit write only these, with a scissor, and only where the page's own scissor allows it. The two rectangles go to GL unchanged. Smaller ones would have to have whole numbers for their corners, and the image would be stretched in another way.

## Which image is attached

* **Two images are the same only if they are the same object.** GL gives the name of a deleted renderbuffer or texture to a new one, also while a framebuffer still holds the deleted one. The script compared the names.
* **A deleted image is never attached by its name.** The name can belong to a new object that nothing was drawn to. A page that attaches a deleted renderbuffer or texture gets `INVALID_OPERATION`. In WebGL 1 a framebuffer that was not bound keeps a deleted image; where the images for depth and stencil would be attached again, the script takes the deleted one out instead, and the page finds the point empty.
* **A side of a cube map keeps its side.** In WebGL 1 the script attaches the images for depth and stencil again after one of them went. It named the cube map and not the side, which GL refuses.

## The time for new textures

`texStorage2D` and `texStorage3D` make a texture with a few bytes of a command, and the thread fills it with zeros, which can take long. The thread is shared by all pages. **A context has 1 second for this at once, and gets back a quarter of the time that passes** (`FillingBudget` in `components/webgl/webgl_thread.rs`). So in the long run its new textures take at most a quarter of the thread's time.

A texture for which no time is left is not used: it samples black, and the log says why ([how it is taken away](1142-textures-without-data.md#a-texture-that-could-not-be-filled)). With the figures of the other page, 1 second is enough for more than 1 GiB of textures on Mesa's software renderer.

`texImage2D` is not counted. There the page's own process makes and sends every byte, zeros too, so it is held up by its own work first.

## Tests

* `components/webgl/webgl_thread.rs`: the clearing, for bytes and both kinds of integers, with every choice of draw buffers and with the discard; what is not cleared; the blit with and without the page's scissor; the pixels with a source, compared one by one for all small rectangles; the budget.
* `components/servo/tests/webgl_copy.rs`: the same from a page, on a renderer of Mesa that does not clear new memory, and which image is attached. Mesa is told there to give the names of deleted objects to new ones, as other drivers do.

## What is left

* A page with many contexts has the time for textures once for each of them.
* A driver that takes a call and does the work later is not measured.
* What is computed by the script (the pixels of a blit, which attachments need clearing) is not checked by the thread. A process that has been taken over can leave it out (F34).
* `invalidateFramebuffer` lets a driver forget pixels. The browser does not clear them.
