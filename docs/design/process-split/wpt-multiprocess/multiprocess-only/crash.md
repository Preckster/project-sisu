<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `fecomponenttransfer-tablevalues-crash.html`: not a crash, a slow page that the runner gives up on

- **Issue:** [#355](https://github.com/Preckster/project-sisu/issues/355), area 4 (follow-up 6 of [the whole-suite report](../README.md#follow-ups))
- **Date:** 18 December 2026
- **Servo files changed:** none. Recorded with its cause; the reason it is left is below.

## In short

- **No process dies.** The report's `CRASH` is the test runner's own word for "the browser did not answer in time". The log of the run says it: `Browser not responding, setting status to CRASH`, 22 s after the test started, with no output of any process and no exit of the browser. In several processes the page needs **28 to 29 s** (the same page needs 9.7 s in one process) in a debug build, longer than the runner waits.
- **In a release build the test passes in both modes:** 1.0 s in one process, 2.6 s in several. The test is `PASS` in both, and the page is the same.
- **The page is hard on the engine in both modes.** It sets a 16,777,220-value `tableValues` attribute (a 33 MB string) on an SVG filter primitive and asks for the layout of the page. A copy of the page built by script, run in the harness, takes the same time in both modes for each step (building the string 12 ms, `setAttribute` 133 to 136 ms, the layout `offsetHeight` 6.45 s in a debug build, two animation frames 0.58 s). So the extra 19 s of the page opened by itself in several processes is not in one of those steps.
- **Left, not fixed here, and why:** the test passes in a release build, which is the build a user runs, and nothing was found that is wrong in the message path (the run under `strace` sent no message over 1 MB). The cause of the extra time in a debug build was not found. Follow-up: sample where the content process and the first process spend their time in this page with a profiler (a sampler of the threads by `ps` showed the first process's `router-proxy` and resource threads each at about 4 s of CPU, and the content process at 18 s of CPU against 9 s for the one process, which does not say what they were doing).

## Measured

Build container, `./mach test-wpt [--multiprocess] css/filter-effects/crashtests/fecomponenttransfer-tablevalues-crash.html`, and the page opened by itself with `servoshell --headless [-M] --exit`.

| Build | one process | several processes |
| --- | --- | --- |
| debug, in the runner | `PASS`, 8.7 s | `CRASH` ("Browser not responding") at 22.0 s |
| debug, the page by itself | 9.7 s (peak memory 487 MB) | 28.5 to 29.2 s (peak 406 MB) |
| release, in the runner | `PASS`, 1.0 s | `PASS`, 2.6 s |

## What was ruled out

- **A dead content process:** the page opened by itself in several processes ends normally, 28 to 29 s later, with the content process still running at every second of the way.
- **A large message between the processes:** the same run under `strace` sent no message over 1 MB between the processes.
- **A slow step in the page:** the steps above take the same time in both modes.
