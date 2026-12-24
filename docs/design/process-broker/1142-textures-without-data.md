<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A WebGL texture that is made without data (#1142)

A page can make a texture and give no data for some or all of it. WebGL then asks for zeros, and GL does not: it leaves the texels undefined. So the zeros are ours to put there. This holds with one process as with several.

| How the texture is made | Who puts the zeros there |
| --- | --- |
| `texImage2D`, `texImage3D` with `null` | The script sends zeros as the data |
| `texStorage2D`, `texStorage3D` (WebGL 2) | The WebGL thread fills every level, layer and side after GL has made the texture. **New:** the compressed formats (S3TC) too, in blocks. A format that cannot be uploaded in parts (ETC1) is refused before GL is asked |
| `copyTexImage2D` of a rectangle that is not wholly in the framebuffer | **New:** the script makes the texture of zeros and copies only what lies in the framebuffer |

`copyTexSubImage2D` is clipped in the same way. The texels that it has no pixels for keep what they hold.

## A texture that could not be filled

The thread asks the driver for its error after the filling. If there is one, or the filling took too long, the page does not get to use the texture (`withdraw_texture` in `components/webgl/webgl_thread.rs`):

* it is unbound from every texture unit, and taken out of every framebuffer, also of those that are not bound;
* `BindTexture`, `FramebufferTexture2D` and `FramebufferTextureLayer` take it for no texture, until the page deletes it.

It is not deleted at once, because GL could give its name to another texture while the page still has this one. The page is not told: a draw with the texture samples black, as with a texture that is not complete. The log says why.

## How long it may take

The WebGL thread is shared by all pages, and draws for none of them while it fills a texture. **It fills one texture for at most 1 second** (`MOST_FILLING_TIME`); the clock is read before each band of at most 1 MiB (or one row, if that is longer). A texture that takes longer is not used.

Measured with Mesa's software renderer in a debug build, on a busy machine:

| Texture | Time |
| --- | --- |
| 4096 × 4096, `RGBA8` (64 MiB) | 0.04 to 0.05 s |
| 8192 × 8192, `RGBA8` (256 MiB) | 0.14 to 0.23 s |
| 8192 × 8192, `RGBA32F` (1 GiB) | 0.56 to 0.88 s |
| 16384 × 16384, `RGBA8` (1 GiB) | 0.55 to 0.80 s |

## Errors that are cleared

GL keeps an error until it is asked. A command that wants to know its own error (`TexStorage…`, `LineWidth`) clears the older ones first, and each is now written to the log.

## Tests

* `components/webgl/webgl_thread.rs`: every format that a page can ask for, in all four kinds of texture, is filled with something else and then with zeros, and each level is read back. The software renderer clears new memory itself, so a test that only looks at a new texture would pass without us. Others look at a filling that fails, one that has no time, what the page can still do with the texture, and the log.
* `components/servo/tests/webgl_copy.rs`: a page copies over the edges of the framebuffer and from beside it, in WebGL 1 and 2. On Linux it chooses the renderer of Mesa that does not clear new memory.

## What is left

* The limit is for one texture. A page can make many, one after the other, as it can send much drawing (F39).
* The data of `texImage2D` goes to the driver in one call, which is not interrupted.
* The clipping of the copies is the script's. The thread does not know the size of a page's framebuffer, so a process that has been taken over can send a copy that is not clipped (F34).
* The tests ran on Mesa's software renderers.
