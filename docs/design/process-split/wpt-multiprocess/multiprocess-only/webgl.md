<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `_webgl`: three tests that are too slow in several processes

- **Issue:** [#355](https://github.com/Preckster/project-sisu/issues/355), area 3 (follow-up 5 of [the whole-suite report](../README.md#follow-ups))
- **Date:** 18 December 2026
- **Servo files changed:** none. Recorded with its cause; the reason it is left is below.

## In short

- **Cause: every WebGL command that crosses the process boundary costs a socket message, and every call that needs an answer costs a round trip.** In several processes the WebGL thread is not in the page's process. A call that only sends a command (`bindBuffer`, `enable`) costs about 5 µs instead of 0.1 µs, and a call that waits for the answer (`readPixels`, `finish`) costs 28 to 125 µs instead of 1 to 3 µs. The three tests do tens of thousands of such calls in a loop, so a test that needs 0.4 to 2.8 s in one process needs 5 to 10 s or more in several.
- **It is not a hang and no message is lost.** With six times the time limit all three tests pass in several processes in a debug build, with the same subtest results as in one process (`gl-object-get-calls.html`: 365 of 367 pass in both modes).
- **Left, not fixed here:** the fix is to send WebGL commands in batches (as other browsers' command buffers do) and to send a batch before a call that waits for an answer. That changes how every WebGL call is sent and needs its own design and review. A smaller fix, a limit for the three tests that fits several processes, would hide a cost that real pages with many sync reads pay too.

## Measured

Build container, 3 tests, `./mach test-wpt [--multiprocess] _webgl/conformance2/state/gl-object-get-calls.html _webgl/conformance2/query/occlusion-query.html _webgl/conformance2/sync/sync-webgl-specific.html`.

| Test | debug, one process | debug, several | debug, several, limit × 6 | release, one process | release, several |
| --- | --- | --- | --- | --- | --- |
| `gl-object-get-calls.html` | 6.4 s | `TIMEOUT` (10.7 s) | 26.3 s, passes | 2.8 s | `TIMEOUT` (10.1 s) |
| `occlusion-query.html` | 1.0 s | `TIMEOUT` (10.4 s) | 12.1 s, passes | 0.5 s | 4.9 s |
| `sync-webgl-specific.html` | 1.4 s | `TIMEOUT` (14.4 s) | 15.0 s, passes | 0.4 s | 6.2 s |

(The limit of these tests is 10 s.) The cost of one call, in a release build, one page with a loop of 2,000 to 20,000 calls of each kind, two runs each (the runs agree to 10 %):

| Call | one process | several processes |
| --- | --- | --- |
| `readPixels` of 1 pixel (waits for the answer) | 2.8 to 2.9 µs | 115 to 125 µs |
| `finish` (waits for the answer) | 0.7 to 0.9 µs | 28 µs |
| `bindBuffer`, `enable`/`disable` (sends a command, no answer) | 0.0 to 0.1 µs | 4.5 to 5.1 µs |
| `getBufferParameter` with an enum that is not valid | 0.6 µs | 4.1 to 4.3 µs |
| `getError`, `getParameter(MAX_TEXTURE_SIZE)` (answered by the page itself) | 0.0 µs | 0.0 µs |

## Why the three tests

- `sync-webgl-specific.html` spins 20,000 times through `readPixels` plus `getSyncParameter`, twice ("a sync object is not signalled too early"). 40,000 `readPixels` at 115 to 125 µs is 4.6 to 5 s; the test measured 6.2 s.
- `occlusion-query.html` spins 20,000 times through `finish` plus `getQueryParameter` ("a query's result is not available too early"), both of which wait for the WebGL thread: 20,000 rounds of two round trips, which is about 245 µs a round in the measurement (4.9 s in a release build).
- `gl-object-get-calls.html` calls 25 times a `get…` function with every enum from 0 to 65,535 (`testInvalidArgument`), each followed by `getError`: about 1.6 million calls, each a command or an answer from the WebGL thread (about 4 µs each in several processes, 0.6 µs in one).

## What would fix it

1. **Batch the commands that need no answer.** The page keeps them in a buffer and sends the buffer when it is full, when a call needs an answer, and at the end of the task. One socket message then carries many commands. The tests above would cost about what they cost in one process plus one round trip per `readPixels`.
2. **Answer in the page what it can answer itself.** `getError` and `getParameter` of a constant already are. A `get…` call with an enum that the page can see is not valid does not need the WebGL thread (the 65,535-enum loop of `gl-object-get-calls.html`).
3. A round trip of 115 µs is high for a socket on one machine. How much of it is the wake-up of the thread in the other process and how much the copying of the pixels was not measured.

The pages that suffer are the ones that read from the GPU in a loop (`readPixels`, `getUniform`, `finish`). A page that draws, as most do, sends commands and pays the first row of the table above once per command.
