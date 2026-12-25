<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# When the engine's graphics device is lost

A design note for issue #1416. **Nothing of it is built.** What happens today is in [shell.md](../shell.md#the-engine-on-the-card).

With `--card-for-pages` the engine draws the pages on the graphics card. A driver update, sleep or a reset can take the card's device away, and WebRender stays on the device it was made with. The window has a device of its own and already replaces it.

## In short

The first process makes a new context and a new WebRender and gives it again everything that the old one held, from copies of its own. Content processes send nothing again, so the broker gets no new message from them. WebGL contexts are the exception: they are lost and restored as the WebGL specification says.

## 1. Noticing the loss

`RenderingContext` gets a question, "is the device lost?", asked before and after a frame is drawn and read back. There are three possible signs:

- making the context current fails with "context lost" (EGL's `EGL_CONTEXT_LOST`);
- `glGetError` answers `GL_CONTEXT_LOST`;
- `glGetGraphicsResetStatus` names a reset. It needs a context that was asked to report resets, and surfman does not ask for that (its `create_context` for EGL sets the version and the profile only).

**Not known yet:** which of the first two ANGLE on Windows and Mesa on Linux give without being asked. The first part finds this out. If neither is reliable, we take a copy of surfman that asks for reset notification (as `third_party/iced_wgpu` is our copy), and offer the change upstream later.

A panic of WebRender's renderer while the device is lost is caught and treated as the loss. A panic with a device that is not lost ends drawing as it does today (`drawing.rs`).

## 2. A new context

The embedder holds the `RenderingContext`, so it renews itself inside: a new method drops the surfman device, context and surface and makes new ones, as at the start. Only the context that the window uses (`SoftwareRenderingContext`) is in scope.

- **Windows:** the card again; if that fails, the processor (WARP).
- **Linux:** the card again. The processor cannot be had in the same run, because Mesa's choice stays with the display ([shell.md](../shell.md#software-on-linux)).
- **Neither:** try again at the next frame, a limited number of times. Then say that the browser has to be started again, as when a thread of WebRender has ended.

## 3. A new WebRender, and what it is given again

The painter keeps a record of what its WebRender holds. The new instance gets the same id namespace, so every font and image key stays valid and no content process has to know.

| What | Kept | Cost in memory |
| --- | --- | --- |
| Fonts | the `AddFont` of each, until it is removed | none expected: the bytes are shared (`Arc`) with WebRender |
| Font instances | their parameters | small |
| Images | descriptor and data as last updated; for an animated one, the frame that shows | none expected, shared as above |
| External images (WebGL, WebGPU, video) | descriptor and id | small |
| Display lists | the last one of each pipeline, until it is removed or the pipeline ends | **a second copy**; to be measured before and after |
| Scroll offsets, zoom, animated properties | already held by `WebViewRenderer` | none |

Order: fonts, instances, images, the embedded pages' display lists, the root display list, scroll offsets and properties, one frame. Then the count of frames that wait is set to zero and waiting screenshots are asked for again. Paint timings that were reported are not reported twice.

**Not chosen:** asking script and layout to send everything again. It needs a new request through every process, with each cache of keys emptied on the way, and a page that is busy in a script would stay blank.

## 4. WebGL, canvas, WebGPU, video

- **WebGL.** `isContextLost()` answers `false` today. On a loss the WebGL thread drops its device, contexts and swap chains for that painter and tells each context's page. The context answers `true`, `getError` gives `CONTEXT_LOST_WEBGL` once, other calls do nothing, its objects are invalid, and `webglcontextlost` is fired. Only if the page called `preventDefault()` is a new GL context made (same attributes, same id, so the same image key), and `webglcontextrestored` fired. The message goes from the first process to the content process.
- **Canvas 2D** is drawn by the processor. Its pictures are images in the record above.
- **WebGPU** has a device of its own, with `GPUDevice.lost`. Not changed here; the test shows that such a page does not end the browser.
- **Video drawn with GL** (`media_glvideo_enabled`, off by default) and **WebXR:** not covered.

## 5. Taking the device away in a test

The test page has pictures, text in a web font, a scrolled box, an embedded page and a WebGL canvas. Its picture before the loss and after it must be the same.

- **On both systems:** the software context gets a call for testing that throws its context away and reports it lost. This tries all of sections 2 to 4, but it is not a driver's loss.
- **Windows:** ANGLE may offer `GL_CHROMIUM_lose_context`, which would give a real lost context. To be tried in the first part.
- **Linux:** we know of no way to make Mesa's software renderer lose a device.
- **The window:** `--check --lose-card` takes the pages' device away as well.
- **On real computers:** a forced driver reset, a driver update and sleep, on both systems.

## 6. Parts

Each is a pull request of its own. Sizes are rough, in changed lines with tests.

| Part | Content | Size |
| --- | --- | --- |
| 1 | Noticing the loss, the renewed context, the call for testing; what ANGLE and Mesa report | 300 |
| 2 | The record, the new WebRender, the test without WebGL | 700 |
| 3 | WebGL lost and restored, the test with WebGL | 800 |
| 4 | The window: retries, the message, `--lose-card`, shell.md | 200 |
| 5 | The card as the default for pages | 50, and the trials |

Part 3 needs parts 1 and 2. Part 5 needs all of them and what section 7 says.

## 7. The card as the default for pages

**The first four parts do not make the card the default.** With the card, [its driver runs in the first process](../shell.md#the-engine-on-the-card), which holds the profile: that is a new way in for a website, and recovering from a lost device does not change it. The default waits until both of these hold:

- the card has been tried on real computers, on both systems;
- **either** the drawing of pages is in a process of its own, **or** the project's senior developer has written down what risk is left and why it is acceptable.
