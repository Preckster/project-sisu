<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A seek before the length is known (issue #1488)

## What the specification says

The [seek algorithm](https://html.spec.whatwg.org/multipage/#dom-media-seek):

- Before the metadata (`HAVE_NOTHING`), setting `currentTime` sets the default playback start position, and the element goes there once it has the metadata.
- After that, the new position is moved into one of the `seekable` ranges. If there is no range, the seek ends and nothing happens. Which ranges there are is left to the browser.
- A resource whose length is not known has the `duration` Infinity.

## What Chrome and Firefox do

Measured on Linux with Chromium 156 and Firefox 162, headless, against a local server with range requests: a WebM video of 20 seconds that names no length, sent whole and with its last 40 per cent 8 seconds late, and a seek to 8 seconds, once on `loadedmetadata` and once while it plays.

| | Chromium | Firefox |
| --- | --- | --- |
| `duration` before the end has arrived | Infinity | the end of what has arrived, and it grows |
| `seekable` then | from 0 to Infinity | from 0 to that `duration` |
| The seek | kept and carried out | kept and carried out |

A WebM that names its length in the header, and an Ogg video, have their length at `loadedmetadata` in both, also when the end is late.

## Here

As Chromium: `duration` is Infinity and, when the server answers range requests, `seekable` runs from 0 to Infinity, so a seek is carried out. `TimeRanges.end()` can therefore answer Infinity. A server without range requests leaves only the buffered ranges, as before.

A paused element of unknown length gives its player up like any other when others need it, and goes on where it was.
