<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `storage_local_setitem_quotaexceedederr.window.html`: slow in a debug build, in both modes

- **Issue:** [#355](https://github.com/Preckster/project-sisu/issues/355), area 5 (follow-up 8 of [the whole-suite report](../README.md#follow-ups))
- **Date:** 18 December 2026
- **Servo files changed:** none. Nothing to fix; recorded with the figures.

## In short

- **The test is slow in a debug build and not in a release build, in one process as well as in several.** It fills `localStorage` with 1 KB values until the quota is exceeded, which takes thousands of `setItem` calls in a loop.
- **The limit is 10 s and the debug build needs 6.8 s in one process and 7.8 s in several**, so a loaded machine can push it over the limit in either mode. A release build needs 3.2 to 3.3 s in one process and 3.6 to 4.0 s in several, well inside the limit.
- **Several processes add about 10 to 20 %** (a call that crosses the process boundary costs a message and an answer), not the 2.5 times or more of the WebGL calls ([`webgl.md`](webgl.md)): the work done for each call is large compared with the message. The `getItem` loop below shows the message alone: it is about six times slower in several processes, but it is 0.02 to 0.1 ms a call.
- **Left as it is:** it does not fail in either mode on an unloaded machine, and a release build is the build a user runs. If it is flaky in a regression run of a debug build, give it a longer limit (`timeout: long` in its metadata file); that is a change of the test's configuration and not needed now.

## Measured

Build container, `./mach test-wpt [--multiprocess] webstorage/storage_local_setitem_quotaexceedederr.window.html`, one test at a time.

| Build | one process | several processes |
| --- | --- | --- |
| debug | 6.8 s | 7.8 s |
| release, run 1 | 3.3 s | 4.0 s |
| release, run 2 | 3.2 s | 3.6 s |
| release, run 3 | 3.2 s | 3.6 s |

The test passes (`OK`) in all eight runs. A loop of 1,000 `setItem` calls of 1 KB in a debug build takes 216 ms in one process and 331 ms in several (0.22 and 0.33 ms a call); 1,000 `getItem` calls take 18 and 107 ms.
