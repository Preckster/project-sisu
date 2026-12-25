<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# An answer that breaks off (issue #1359)

An answer breaks off when the connection or the HTTP/2 stream ends before the body does: before its `Content-Length`, its last chunk or the end of its stream. The engine reports it as a network error. A body with neither a length nor chunks over HTTP/1.1 says nothing about its end and is taken as far as it came.

## What Chrome and Firefox do

Measured on Linux with Chromium 156 and Firefox 162, headless, against a local server, once with a length that is not reached and once with chunks that do not end. Both ways gave the same result. The pictures were PNGs of which three quarters arrived.

| What broke off | Chromium | Firefox | Here |
| --- | --- | --- | --- |
| Classic script | not run, `error` | not run, `error` | the same |
| Stylesheet | not used, `error` | not used, `error` | the same |
| Picture | `error` | `load`, shows what arrived | as Chromium |
| Page in a frame | keeps what arrived, loads | keeps what arrived, loads | the same |
| `fetch()` | the body is rejected with a `TypeError` | the same | the same |
| `XMLHttpRequest` | `error` | `error` | the same |

## Where the engine does something else

- An `EventSource` whose stream breaks off connects again.
- Audio and video play what arrived, as before: nothing asks again for the rest, and a server may give up on a paused video.
