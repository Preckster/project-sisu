<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Reference tests that time out at random in several processes

- **Date:** 16 December 2026
- **Issue:** [#354](https://github.com/Preckster/project-sisu/issues/354), from follow-up 2 of [the whole-suite runs](../README.md) (#86)
- **Servo file changed:** `components/paint/painter.rs` (one call and its comment, in `Painter::update_epoch`). Nothing else of Servo's.

## In short

- **The cause:** a screenshot request can be left waiting for ever in the renderer. Script says it is ready at epoch N and the renderer is told about epoch N by a different message over a different channel; when the first arrives before the second, the request sees epoch N-1, goes on waiting, and **nothing looks at it again** when epoch N arrives. The WebDriver server gives up after its own ten seconds (`SCREENSHOT_TIMEOUT`), and the runner reports `TIMEOUT`. In one process no run had such a timeout; in several processes about 1 test in 200 to 350 had.
- **The fix:** `Painter::update_epoch` looks at the waiting screenshot requests once it has stored the epoch (one call).
- **The result**, 13,835 tests of `css/CSS2`, `css-flexbox`, `css-grid`, `css-text` and `css-writing-modes`, two runs each:

| | Tests that timed out, run 1 | Run 2 | Timed out after about 10 s (screenshot) | Timed out in one run and not in the other |
| --- | --- | --- | --- | --- |
| One process | 4 | 4 | 0 and 0 | 0 |
| Several processes, **before** the fix | 45 | 70 | 41 and 66 | **107** |
| Several processes, **after** the fix | **4** | **4** | **0 and 0** | **0** |

The four that time out in every run, in both modes, are the same four tests. After the fix, 11,061 tests pass completely in each of the six runs, in both modes; the other counts (crashes: 8 in every run) are the same too. [`digests/`](digests) has the six runs, one line per test (`wpt_digest.py`).

## The trace

One timing-out test, from the raw log of a run of `css/css-flexbox` in several processes, on a debug build with [`screenshot-trace.patch`](screenshot-trace.patch). The patch only prints a line (`SHOT ...`, to standard error, which the runner keeps in its raw log) where a screenshot request changes hands. [`stuck_screenshots.py`](stuck_screenshots.py) finds the requests that never finish and the test that timed out ten seconds later; its output for the first run is [`trace-nofix-1.txt`](trace-nofix-1.txt).

```
browser on port 55981, request at 1797406282434; ten seconds later the test ended with TIMEOUT: /css/css-flexbox/flexbox-mbp-horiz-001-reverse.xhtml
  +     0 ms  SHOT paint: request_screenshot for WebViewId(PainterId(1), (0,1))
  +     0 ms  SHOT constellation: asked (1,116) for screenshot readiness
  +     1 ms  SHOT script: got readiness request for (1,116)
  +     1 ms  SHOT script: (1,116) ready at Epoch(5)
  +     1 ms  SHOT constellation: readiness response from (1,116)
  +     1 ms  SHOT paint: readiness reply WebViewId(PainterId(1), (0,1)) {(1,116): Epoch(5)}
  +     1 ms  SHOT paint: waiting on display lists: expected {(1,116): Epoch(5)}, have [((1,116), Some(Epoch(4)))]
  +     1 ms  SHOT paint: update_epoch (1,116) Epoch(5)
  + 11575 ms  SHOT paint: update_epoch (1,1) Epoch(1)      (the next test's page)
```

Read from the top: the renderer asks the Constellation, the Constellation asks the page's script thread, the script thread says it is ready at epoch 5, the Constellation tells the renderer, and the renderer has epoch 4 of that page's display list. The very next line is `update_epoch ... Epoch(5)`: the news that epoch 5 has been sent comes **after** the reply, and the renderer does nothing with it. The request stays in the phase "waiting for display lists" (`ScreenshotRequestPhase::WaitingOnPipelineDisplayLists`), which only `prepare_screenshot_requests_for_render` leaves, and that was called when a frame was generated or on a reply, never on `update_epoch`. An idle page makes no more frames, so ten seconds later the WebDriver server answers "Timed out waiting to take screenshot" (a `timeout` error, which the runner turns into `TIMEOUT`; this is why these tests all took 10.0 to 10.7 s, and why the timeouts of reference tests took exactly ten seconds, not the test's own limit).

**Every unexpected timeout of three runs of `css/css-flexbox` in several processes (2, 4 and 3 of them) was such a request**, matched by the time (the end of the test is the request plus 10.000 s), and none of three runs with the fix had one:

| `css/css-flexbox`, several processes, one build, the fix switched on or off by an environment variable for the test | Unexpected timeouts | Screenshot requests that never finished |
| --- | --- | --- |
| Without the fix, runs 1, 2, 3 | 2, 4, 3 | 2, 4, 3 |
| With the fix, runs 1, 2, 3 | 0, 0, 0 | 0, 0, 0 |

(The env variable and the extra lines were only in the build that took the traces; the pull request has the one call and no variable.)

## Why several processes

A page's script sends the display list and then `UpdateEpoch` straight to the renderer (`PaintMessage::UpdateEpoch`). The readiness answer goes script, then Constellation, then renderer. These are different routes with no fixed order between them, and in a content process each message crosses an IPC channel; the answer through the Constellation can arrive first, and it did for 41 and 66 of the 13,835 tests (about 1 in 340 and 1 in 210). In one process none of the 8 timeouts of the two runs was one of these (all four of them are the same, and none took about 10 s). That the order is kept in one process is a reading of the counts, not something that was traced.

## Files

| File | What it is |
| --- | --- |
| [`screenshot-trace.patch`](screenshot-trace.patch) | the trace lines, made against `dev` without the fix (`git apply` it there; it also has a test switch `SHOT_FIX=1` that turns the fix on, for an A/B run on one binary) |
| [`stuck_screenshots.py`](stuck_screenshots.py) | finds the screenshot requests that did not finish in a raw log, and the test that timed out |
| [`trace-nofix-1.txt`](trace-nofix-1.txt) | its output for the first run without the fix |
| [`digests/`](digests) | the six runs of the table, one line per test |

## How it was measured

Debug build of this branch's parent (`dev` at the time) with the trace patch for the traces and the A/B runs; a clean debug build with the fix for the runs "one process" and "after". Every run: `bash docs/design/process-split/wpt-multiprocess/run_slice.sh NAME FLAGS css/CSS2 css/css-flexbox css/css-grid css/css-text css/css-writing-modes` with `--multiprocess` for several processes (it works since #353), 8 test processes, 8 cores, 12 GB, with other jobs on the machine. The "before" runs used the trace build with the fix off, so that the code is the same as `dev` apart from the printed lines. Run order: before, before, then (one process, after) twice. The counts are `wpt_digest.py` counts of the runs' logs; the runner's own list of unexpected timeouts (`TIMEOUT [expected PASS]`) is 41 and 66 before, 0 and 0 after, 0 and 0 in one process.

**Not measured:** the rest of the suite (the 5 directories above hold most of the reference tests that were noisy in #86: `css/CSS2` 29, `css-flexbox` 18, `css-grid` 14, `css-text` 12, `css-writing-modes` 9 of the 119 tests that differed between two runs), a release build, and any platform but Linux. There is no test that fails without the fix other than a run of reference tests in several processes: the race is between two threads of two processes, and the renderer has no seam for a unit test of it.
