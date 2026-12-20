<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The web platform tests in several processes

- **Date:** 11 to 16 December 2026 (the whole-suite runs were made from 12 to 13 December)
- **Issue:** [#86](https://github.com/Preckster/project-sisu/issues/86). Part 1 (the question of `--multiprocess`, the tools and a pilot slice) is merged; this is part 2, the whole suite.
- **Builds on:** [the state of the process split](../../process-split.md) (#54), section 2.5 and section 6, step 2; the [SpiderMonkey baselines](../../boa-swap/baseline/README.md), whose slices, summary script and way of counting this directory reuses

The whole suite, 63,968 tests, was run **twice in one process and twice in several**, in the 19 slices of the SpiderMonkey baselines, with one build. Every one of the 76 slice runs finished and every run has all 63,968 tests.

## In short

- **`./mach test-wpt --multiprocess` started no content process when these runs were made; `--binary-arg=--multiprocess` did.** (Fixed afterwards by [#353](https://github.com/Preckster/project-sisu/issues/353): `--multiprocess` now adds `-M` itself, and `test_multiprocess_option.py` counts the content processes of a short run with and without the option. The runs below used `--binary-arg=--multiprocess`, which still works.) Counted in part 1 (0 against 31 ten seconds in) and again in all 38 slice runs in several processes: between 32 and 64 content processes at one moment in each slice, about 31,800 different ones sampled once a second over a whole run, and none in the 38 slice runs in one process. [Below](#does-mach-test-wpt---multiprocess-start-content-processes).
- **The whole suite is almost the same in both modes.** One process: 40,904 and 40,903 tests passed completely. Several processes: 40,839 and 40,843. That is **60 to 65 fewer (0.1 % of the tests)**, 74 to 79 more timeouts, the same crashes (57 and 56 in both modes), and about 370 fewer subtests passed of 2.07 million. [Below](#the-four-runs).
- **Six of 95 directories moved:** `IndexedDB`, `_webgl`, `cookiestore` and `css` have fewer tests that pass in several processes, `_mozilla` too by one or two. `fetch` has one more. [Below](#directories-whose-count-differs).
- **25 tests pass completely in both runs in one process and in neither in several.** They are in a few groups (the cookie store, IndexedDB cursors, three WebGL tests, and 4 single ones). **2 tests go the other way.** [Below](#tests-that-differ-in-both-pairs-of-runs).
- **The 13 service worker tests of part 1 are fixed.** `workers` has the same count of passed tests in all four runs (320), and the panic at `components/shared/base/id.rs` is gone. [#97](https://github.com/Preckster/project-sisu/issues/97) landed between the pilot and this run.
- **Several processes are much noisier for reference tests.** 110 tests passed completely in one of the two runs in several processes and not in the other, 84 of them because of a `TIMEOUT` (86 of the 110 are in `css`, mostly `CSS2`, `css-flexbox` and `css-text`); in one process it is 27 tests, 3 of them timeouts. [Below](#the-noise-of-the-runs).
- **Window, popup and fullscreen tests:** 228 tests in these areas gave the same result in all four runs, except one that crashed once (in one process) and timed out in the other three runs. No sign of a mode effect. The re-measure on dev with #107 was made afterwards by [#356](https://github.com/Preckster/project-sisu/issues/356): **the difference is not real** (see [below](#window-and-fullscreen-tests-the-question-from-107)).

## What was measured

Commit `06876d9a4e172915f60af7e383930d38ed3e1a4e`, the tip of `dev` when the runs began (it has #97, service workers in several processes, and everything of part 1; it does **not** have #107, which was merged later). One **debug** build, `./mach build` with the default features, servoshell SHA-256 `dc1b2d784eaba48f0dda29426f9e6e372a4b9eb96e64c0498bfba018c0720311`. A copy of the binary was given to `./mach test-wpt --binary` for every run, so that the builds of other jobs in the shared tree could not change it. Every run used `--processes 8`. The runs were made in the order one process, several processes, one process, several processes, each as 19 slices (`slices.txt`), one after the other. The machine is the one of the [SpiderMonkey baselines](../../boa-swap/baseline/README.md#web-platform-tests): 8 cores, 12 GB of memory, shared with other jobs that take turns, so it was not quiet. The several-process runs add `--binary-arg=--multiprocess`.

**What the build includes** of the work since the [state of the process split](../../process-split.md) was written:

| Issue | In the build? | Used by these runs? |
| --- | --- | --- |
| #89, a content process that cannot start is an error | Yes | Yes, it is the start of every content process |
| #90, processes started behind `preck-process` | Yes | Yes: every content process is started by it |
| #87, content processes end with the first process | Yes | Yes (no content process was left behind after a run) |
| #88, a dead content process is reported | Yes | Yes, in the sense that it is in the code that ran; no run was checked for the report |
| #97, service workers in several processes | Yes | Yes, and it fixes the 13 service worker tests of part 1 |
| #92, the test lockdown on Linux | Yes | **No.** It is switched on by `--sandbox`, and no run used that option. These runs are content processes with no lockdown. |
| #91 and #243, the Windows transport | Yes | **No.** Linux only. |

**A fix of the runner made while the runs were going.** Something on the shared build machine empties `/dev/shm` now and then, also in the middle of a run. The test runner keeps its named semaphores there, and when they go it cannot start new browsers (`sem_unlink` errors, then `Max restarts exceeded`) and the rest of the slice is never run, in one process as well as in several. It hit 4 slice runs; each was thrown away and made again, and [`run_slice.sh`](run_slice.sh) now runs a slice in a mount namespace with a `/dev/shm` of its own. The driver also refused any result that finished in under 30 seconds or says `Max restarts exceeded`. All 76 results used here have every test of their slice (each run has all 63,968 tests, and no result used says `Max restarts exceeded`). One of them (`single-2-d06`) has `sem_unlink` errors in the runner's output, but all 2,107 tests of its slice finished.

## Does `./mach test-wpt --multiprocess` start content processes?

**No.** This is the finding of part 1 and nothing since has changed it ([`investigate/results.txt`](investigate/results.txt), [`investigate.sh`](investigate.sh)). `python/wpt/run.py:112-113` reads `if multiprocess: kwargs.setdefault("binary_args", ["-M"])`; `setdefault` only sets a key that is not there, and the runner's own parser has already put an empty list under `binary_args` (`tests/wpt/tests/tools/wptrunner/wptrunner/wptcommandline.py:245-246`, `default=[]`). So `-M` is never added.

| Command | `--multiprocess` on the servoshell command line | Content processes ten seconds in | Most at one moment |
| --- | --- | --- | --- |
| `./mach test-wpt …` | no | 0 | 0 and 0 |
| `./mach test-wpt --multiprocess …` | **no** | **0** | **0 and 0** |
| `./mach test-wpt --binary-arg=--multiprocess …` | yes | 31 | 34 and 32 |

**The way that does:** `--binary-arg=--multiprocess`. Every whole-suite run called "several processes" used it, and its sampler counted the processes of the tested servoshell whose command line has `--content-process` once a second ([`suite/slices-time.tsv`](suite/slices-time.tsv) has the most for every slice):

| | One process, run 1 | Several, run 1 | One process, run 2 | Several, run 2 |
| --- | --- | --- | --- | --- |
| Most content processes at one moment, over the slices | 0 | 64 | 0 | 58 |
| Different content processes seen (sampled once a second, summed over the slices) | 0 | 31,990 | 0 | 31,579 |
| Test time of the 19 slices, from start of the first test to the end of the run's command | 3.00 h | 3.13 h | 2.97 h | 3.13 h |

The sampler anchors its pattern to the servoshell that is being tested, so a `grep` or another sampler on the machine is not counted (a note of the review of part 1).

## The four runs

| | One process, run 1 | One process, run 2 | Several, run 1 | Several, run 2 |
| --- | --- | --- | --- | --- |
| Tests that finished | 63,968 | 63,968 | 63,968 | 63,968 |
| Passed completely | 40,904 | 40,903 | 40,839 | 40,843 |
| Timed out | 997 | 999 | 1,076 | 1,073 |
| Crashed | 57 | 56 | 57 | 56 |
| Subtests | 2,199,573 | 2,199,642 | 2,199,373 | 2,199,325 |
| Subtests passed | 2,073,144 | 2,073,109 | 2,072,773 | 2,072,733 |
| Sum of the tests' own running times | 55,537 s | 55,476 s | 61,254 s | 60,758 s |

(The totals of [`wpt-single.tsv`](suite/wpt-single.tsv) count every subtest result, as `wpt_summary.py` does, so they are a few more than these, which count subtests by name, as `wpt_compare.py` does.) The several-process runs take 4 to 5 % longer from the start of a slice to its end and the tests themselves about 10 % longer in their own time. Files: [`suite/wpt-single.tsv`](suite/wpt-single.tsv), [`wpt-single-run2.tsv`](suite/wpt-single-run2.tsv), [`wpt-multi.tsv`](suite/wpt-multi.tsv), [`wpt-multi-run2.tsv`](suite/wpt-multi-run2.tsv) (one line per directory, in the format of the baseline's `wpt-default.tsv`); [`suite/wpt-compare.txt`](suite/wpt-compare.txt) (`wpt_compare.py`, run 1 against run 1 and run 2 against run 2), [`wpt-compare-single.txt`](suite/wpt-compare-single.txt) and [`wpt-compare-multi.txt`](suite/wpt-compare-multi.txt) (the two runs of one mode against each other); [`suite/mode-diff.txt`](suite/mode-diff.txt) (`wpt_mode_diff.py`, the four runs); [`suite/slices-time.tsv`](suite/slices-time.tsv); [`suite/digests/`](suite/digests) (the runs, cut down to one line per test, 600 KB each). The figures can be made again from the digests with the commands [below](#how-to-repeat-it).

## Directories whose count differs

Directories (the first part of a test's path) whose count of tests that passed completely is not the same in all four runs. The first columns are the count of passed tests in run 1 and run 2 in one process, then in several processes.

| Directory | Tests | One process (1, 2) | Several (1, 2) | Reading |
| --- | --- | --- | --- | --- |
| `IndexedDB` | 820 | 546, 545 | 536, 535 | fewer in several processes: 9 tests, [below](#tests-that-differ-in-both-pairs-of-runs) |
| `_webgl` | 2,939 | 1,094, 1,094 | 1,091, 1,091 | fewer in several processes: 3 tests, and 300 fewer subtests |
| `cookiestore` | 76 | 67, 67 | 58, 58 | fewer in several processes: 9 tests |
| `css` | 30,430 | 19,771, 19,774 | 19,735, 19,733 | fewer in several processes: **36 to 41, nearly all sporadic timeouts** (one test is persistent, the rest is the [noise](#the-noise-of-the-runs) of several processes) |
| `_mozilla` | 1,255 | 948, 948 | 946, 947 | fewer in several processes, by 1 to 2 (not persistent) |
| `fetch` | 969 | 661, 661 | 662, 662 | one more in several processes (not persistent) |

In 14 more directories the count moves by one or two tests with the runs of the two modes overlapping, or the passed tests are the same and a few subtests differ (`html`, `focus`, `beacon`, `xhr`, `mathml`, `intersection-observer`, `dom`, `preload`, `sanitizer-api`, `webdriver` and others; the verdicts are in [`mode-diff.txt`](suite/mode-diff.txt)). 75 directories have the same counts in all four runs; this includes `workers`, `cookies`, `webstorage` and `webmessaging`, the pilot's four.

## Tests that differ in both pairs of runs

Tests that passed completely in **both** runs in one process and in **neither** in several processes: **25**. The reasons below are readings of the logs and times, not causes that were traced in the code; this ticket records and does not fix.

| Tests | Several processes | Likely cause |
| --- | --- | --- |
| 9 in `cookiestore` (`change_eventhandler_for_no_name_*` ×3, `cookieStore_delete_arguments` ×2, `cookieStore_set_limit` ×2, `cookieStore_special_names` ×2; `.https.any.html`, `.any.serviceworker.html` and `.window.html`) | `TIMEOUT`, always at the first subtest that uses a cookie with **no name** (for example "Set max-size name-less cookie"); the earlier subtests pass | A hang, not slowness: in one process these tests need 0.2 s and in several the subtest never answers (10 s limit reached, the later subtests `NOTRUN`). Name-less cookies may take another way through the cookie store or its change events than the others, so that a reply or an event is lost between the processes; this was not traced. |
| 9 in `IndexedDB` (`interleaved-cursors-small` and `-large` as `.any.html`, `.worker`, `.sharedworker` and `.serviceworker`, and `idbcursor_iterating.any.sharedworker.html`) | `TIMEOUT`; `-large` runs the whole 60 s, `-small` leaves 2 of 3 subtests passing | For the interleaved-cursor tests probably **slowness**: they open 100 or 250 cursors and ask each for its next item, and in one process `-large` needs 24 to 27 s of its 60 s limit, so several round trips per item through a process boundary could be enough to miss the limit (not measured). `idbcursor_iterating.any.sharedworker.html` is different: 2.5 s in one process, a timeout at 10 s in several, so a hang of the shared worker (the same worker kind that passes in `workers`). |
| 3 in `_webgl` (`conformance/state/gl-object-get-calls.html`, `conformance2/query/occlusion-query.html`, `conformance2/sync/sync-webgl-specific.html`) | `TIMEOUT`, with all subtests that ran passing but one | A WebGL call or an answer of the WebGL thread that does not come in several processes (the tests are about state queries, occlusion queries and sync objects). `gl-object-get-calls.html` needs 3 s in one process. Not looked at further. |
| `/css/filter-effects/crashtests/fecomponenttransfer-tablevalues-crash.html` | `CRASH` in both runs | A crash test that passes in one process and crashes in several; the process that dies is not in the log. |
| `/html/browsers/browsing-the-web/navigating-across-documents/refresh/same-document-refresh.html` | `OK` with its only subtest failing ("Same-Document Referrer from Refresh": the original page's load did not give the expected URL) | Not traced. The log has only the failing assertion (the original page loaded with another URL than expected). |
| `/html/semantics/embedded-content/the-iframe-element/iframe-loading-lazy-nav-location-replace-cross-origin.html` | `OK`, its only subtest failing | Not traced. A cross-origin navigation of a lazy iframe; the log has only the failing assertion. |
| `/html/webappapis/microtask-queuing/queue-microtask-exceptions.any.worker.html` | `ERROR` ("boo") with its one subtest passing | Not traced. The thrown error ("boo") reaches the harness of the worker as an uncaught error in several processes, and the test is `OK` in one. |

**2 tests go the other way** (pass completely in both runs in several processes, in neither in one): `/css/css-flexbox/flexbox-align-self-horiz-001-block.xhtml` (`FAIL` in one process, twice) and `/html/browsers/browsing-the-web/navigating-across-documents/navigation-unload-same-origin-fragment.html` (`OK`, its subtest failing in one process). The first is an `.xhtml` reference test that the review of #107 also found flipping between two builds that should be the same; read it as noise. The second is a navigation test like the two `html` tests above, the other way round; the cause is not known.

**One test passes fewer subtests in both runs in several processes** and in neither run completely in either mode (`/_webgl/conformance2/state/gl-object-get-calls.html`: 365 of 367 in one process, a timeout with 86 of 87 in several), the same WebGL cause as above. [`mode-diff.txt`](suite/mode-diff.txt) has all of it with the results of the other mode.

## The noise of the runs

`wpt_mode_diff.py` counts the tests that did not give the same result in the two runs of one mode:

- **One process: 27 tests** passed completely in one run and not in the other (14 and 13), 3 of them by a timeout. It is spread over `html`, `css`, `fetch`, `xhr`, `_webgl`, `mathml` and a few more.
- **Several processes: 110 tests** (53 and 57), **84 of them by a `TIMEOUT`**, 86 in `css`, among them 28 in `css/CSS2`, 16 in `css-flexbox`, 9 in `css-text` and 6 in `css-writing-modes`; those directories are almost all reference tests. A test that times out in one run passes in the next, and the tests are not the same, so this is a rate: **about 40 tests in a run of 64,000 time out at random in several processes, against 1 to 2 in one process.** This is the difference that matters most for using the mode in a regression run, because it hides the persistent differences (25 of them) in the totals: a run in several processes has 74 to 79 more timeouts than one in one process, and about half of them are this noise.
- A possible cause is the wait of the runner for a reference test's screenshot, which in several processes needs a frame that comes from a content process, but nothing here shows it. It is the second follow-up. **Traced and fixed afterwards by [#354](https://github.com/Preckster/project-sisu/issues/354)**: it was the screenshot request, see [`reftest-timeouts/`](reftest-timeouts/README.md).

## Window and fullscreen tests: the question from #107

The review of #107 found that the window, popup and fullscreen tests lost the browser ("Browser not responding") 13 times against 4 in about 500 runs after and before its change, and asked whether that is real, in one process and in several. **The first run of part 2 answered the part that it could; [#356](https://github.com/Preckster/project-sisu/issues/356) made the rest. The plain answer is in the next section: it is not real.**

### The re-measure (#356): not real

The 228 tests (217 paths on the command line, `window-remeasure/win-args.txt`; the ids are in `window-remeasure/win-ids.txt`) were run 20 times with each of four combinations, on a build of `dev` **without** #107 (`06876d9a`, the parent of #107's merge) and on one **with** it (`fc40bf5d`), each in one process and in several (`--binary-arg=--multiprocess`). Every run is a whole `./mach test-wpt` run, so every combination has 20 × 228 = 4,560 test results; the runs were made one after another on one machine (the shared build container), the four combinations in turn for each number. In the runs in several processes 31 to 36 content processes were seen at once at most (none in one process), so the option did what it should. A crash is a result of `CRASH`; in all of them the runner wrote "Browser not responding, setting status to CRASH" (no panic line was in any log). The tool is [`wpt_window_counts.py`](wpt_window_counts.py); its output is in [`window-remeasure/counts.txt`](window-remeasure/counts.txt) and the cut-down logs of the 80 runs are in [`window-remeasure/logs/`](window-remeasure/logs).

| Build | Mode | Test results | `CRASH` | Per pass | Passes with a crash | Different tests that crashed |
| --- | --- | --- | --- | --- | --- | --- |
| without #107 | one process | 4,560 | 29 | 1.45 | 20 of 20 | 19 |
| with #107 | one process | 4,560 | 35 | 1.75 | 20 of 20 | 26 |
| without #107 | several processes | 4,560 | 30 | 1.50 | 20 of 20 | 20 |
| with #107 | several processes | 4,560 | 27 | 1.35 | 20 of 20 | 17 |

| Compared | `CRASH` results | Fisher exact test (two-sided) |
| --- | --- | --- |
| #107 against none, one process | 35 against 29 | p = 0.53 |
| #107 against none, several processes | 27 against 30 | p = 0.79 |
| one process against several, without #107 | 29 against 30 | p = 1.00 |
| one process against several, with #107 | 35 against 27 | p = 0.37 |

**Answer: the 13 against 4 is not real.** With #107 there are 35 and 27 crashes against 29 and 30 without it, in the two modes; it is a few more in one process and a few fewer in several, and neither is more than chance. A three-fold rise like the 13 against 4 would have given about 90 against 30 here. The two modes do not differ either, with or without #107. What the runs do show is that these tests lose the browser about 1.5 times in each pass of 228, whatever the build and the mode: every pass of every combination had at least one, and they are spread over 17 to 26 different tests, almost all of them window, popup, `window.open` and `BarProp` tests that crashed in one to four of the 20 passes (the most often: `BarProp.window.html`, 4 passes in one process without #107; `window-open-invalid-url.html`, 4 passes in several with #107, see the list in `counts.txt`). The other non-passing results are the same too: 15.5 `TIMEOUT` per pass (309 to 311 in 20 passes in each combination), one `FAIL` and one `ERROR` in each pass.

Two things this does not settle. The rate is **about 0.65 % of the results** (29 in 4,560), far above the 1 in 912 of the first run of part 2 (above) and the 4 in 500 of #107's review; the build of the first run was an earlier commit of `dev` than the `without #107` build here, and why the rate is higher was not looked into. And one of the 27 `CRASH` results in several processes with #107 has no "Browser not responding" line (26 lines), which is the only difference between the two counts in the logs; it was not looked at either. Neither changes the answer, which is that #107 is not the cause.

Both builds are `dev` of 12 December 2026, before #353 and #354 (the reference-test fix); neither matters to these tests, which are not reference tests.

The first run of part 2, for comparison:

- **What the first run had:** 228 tests whose path or name has `fullscreen`, `BarProp`, `window-open` or `popup` (the cut-down logs have no message text, so they are chosen by name). On dev **without** #107, in both modes and both runs, all 228 give the same status except `/html/browsers/the-window-object/window-open-windowfeatures-values.html`, which crashed once (one process, run 1) and timed out in the other three runs. No other crash among them in 912 test results. 17 of the 228 end in a timeout, an error or a crash in each run, the same ones every time apart from that test (popup tests that time out, and one `ERROR`).
- **So there is no sign that several processes lose the browser more often in these tests**: no crash in either run in several processes. It is also a rate of 1 in 912 before #107, far below the 4 in 500 the reviewer saw (with the test set and repeats that review chose, which are not these).
- **What it did not have:** the run on dev **with** #107 and many repeats; one pass of 228 tests has too few crashes to see a difference of 13 against 4 either way. That is the re-measure above.

## What part 1 found, kept

The [pilot slice](pilot/) (`cookies`, `webmessaging`, `webstorage`, `workers`; 631 tests, built from `d74ed062`) found 13 `workers/*.any.serviceworker.html` tests that pass in one process and time out in several, with a panic at `components/shared/base/id.rs:163` (a service worker manager that had no namespace of ids in its own process). In this run they pass in both modes: **#97 fixed them**. The pilot's other findings are in [`pilot/mode-diff.txt`](pilot/mode-diff.txt) and are unchanged: `webstorage/storage_local_setitem_quotaexceedederr.window.html` needs about 10 s in a debug build, which is its limit, and flips in both modes. In the whole suite it passed in all four runs (8.4 to 8.7 s in each).

**The runner that did not end** (part 1: one of about nine several-process runs stopped making progress near its end) was **not seen again** in 76 slice runs; no slice reached its time limit (the longest took 1,815 s of the 3,600 s given), so the limit of `run_slice.sh` was not used.

**Panics in the process output** ([`mode-diff.txt`](suite/mode-diff.txt) section 6) are the same in both modes except for the name of the thread: 8 at `components/layout/flexbox/layout.rs` (in one process in a `StyleThread`, in several in a `Script` thread), 3 at `components/webgl/webgl_thread.rs`, and 1 at `components/webdriver_server/actions.rs` in three of four runs. None comes from the mode. The one `id.rs` panic of part 1 is gone.

## Follow-ups

For the orchestrator to turn into tickets; none was created.

1. **The re-measure on dev with #107**, asked for in the ticket. **Done in [#356](https://github.com/Preckster/project-sisu/issues/356)**: 20 passes of the 228 tests in each mode, with and without #107; the 13 against 4 is not real ([above](#the-re-measure-356-not-real)).
2. **Reference tests time out at random in several processes** (about 40 a run, against 1 to 2 in one process; [above](#the-noise-of-the-runs)). Find what the runner waits for in these tests: the first thing to look at is the screenshot request. Until it is fixed, the mode cannot be used for a regression run of the suite without a rerun of every test that times out. **Done in [#354](https://github.com/Preckster/project-sisu/issues/354)** (the cause is a screenshot request that the renderer never looks at again; one call in `components/paint/painter.rs` fixes it; in `css/CSS2`, `css-flexbox`, `css-grid`, `css-text` and `css-writing-modes` the timeouts in several processes went from 45 and 70 to 4 and 4, the same as in one process): [`reftest-timeouts/`](reftest-timeouts/README.md).
3. **`cookiestore`: 9 tests hang on the first name-less cookie in several processes** (a lost reply or event). The smallest is `cookieStore_set_limit.https.any.html`, 7 of 10 subtests passing against 10 of 10. **Done in [#355](https://github.com/Preckster/project-sisu/issues/355):** the cause and the fix are in [`multiprocess-only/cookiestore.md`](multiprocess-only/cookiestore.md).
4. **`IndexedDB`: `idbcursor_iterating.any.sharedworker.html` hangs, and the interleaved-cursor tests (8) are slower than their limit**; time the cursor round trips in several processes. **Done in [#355](https://github.com/Preckster/project-sisu/issues/355):** it was not a hang but a cost that grew with every step (each step sent every record of the cursor's range through the process boundary); the cause and the fix are in [`multiprocess-only/indexeddb.md`](multiprocess-only/indexeddb.md).
5. **`_webgl`: three tests time out in several processes** at a query or sync call (`gl-object-get-calls.html`, `occlusion-query.html`, `sync-webgl-specific.html`). **Recorded in [#355](https://github.com/Preckster/project-sisu/issues/355), not fixed:** not a hang; each WebGL command that crosses the process boundary costs a message (about 5 µs against 0.1 µs) and each call that waits for an answer a round trip (28 to 125 µs against 1 to 3 µs), and the tests make tens of thousands to 1.6 million of them; with six times the limit all three pass. The fix is to send commands in batches: [`multiprocess-only/webgl.md`](multiprocess-only/webgl.md).
6. **`fecomponenttransfer-tablevalues-crash.html` crashes in several processes** and passes in one; get the output of the content process that dies (design note G, the dead-process report of #88 should show it). **Recorded in [#355](https://github.com/Preckster/project-sisu/issues/355), not fixed:** no process dies; the runner gives up on a page that needs 28 s instead of 10 s in a debug build (`Browser not responding, setting status to CRASH`), and in a release build the test passes in both modes (1.0 s and 2.6 s): [`multiprocess-only/crash.md`](multiprocess-only/crash.md).
7. **`./mach test-wpt --multiprocess` does nothing** (`python/wpt/run.py:112-113`): a fix is to add `-M` to the list whatever it holds, with a test that counts the content processes of a short run (design note G16). Servo's file, so not changed here. **Done in [#353](https://github.com/Preckster/project-sisu/issues/353):** `python/wpt/run.py` (the only Servo file changed) adds `-M` unless the list already has `-M` or `--multiprocess`, and [`test_multiprocess_option.py`](test_multiprocess_option.py) runs one short test with `--multiprocess` (at least one content process), without it (none) and with both the option and `--binary-arg=--multiprocess` (one `-M` on the command line). Before the fix the first of these failed with 0 content processes.
8. **A longer limit for `storage_local_setitem_quotaexceedederr.window.html` in a debug build**, or a look in a release build; it needs about 10 s, which is its limit. **Done in [#355](https://github.com/Preckster/project-sisu/issues/355), nothing to change:** in a release build it needs 3.2 to 3.3 s in one process and 3.6 to 4.0 s in several, and it passes in both modes in a debug build too (6.8 s and 7.8 s): [`multiprocess-only/localstorage.md`](multiprocess-only/localstorage.md).
9. **The sandbox is not covered.** Run the same suite with `--sandbox` (the lockdown of #92), the next comparison of section 6 of the design note. **Done in [#357](https://github.com/Preckster/project-sisu/issues/357):** [`suite-sandbox/`](suite-sandbox/README.md).

## How to repeat it

From the root of a checkout of the commit above, after `./mach build`. `$OUT` is a directory for results, and `$OUT/bin/servoshell` a copy of the binary. `ids.txt` is the list of the 63,968 test ids of the default selection (4 MB, not in the directory).

```sh
# the list of test ids for --only (a few minutes; it starts no browser)
.venv/bin/python docs/design/boa-swap/measure/wpt_list_tests.py | grep '^/' > ids.txt

# does the option start content processes?
bash docs/design/process-split/wpt-multiprocess/investigate.sh

# one slice of a run, one process and then several (the slices are in slices.txt)
M=docs/design/process-split/wpt-multiprocess
bash $M/run_slice.sh single-1-d12 '' container-timing css/css-align css/css-fonts css/css-gaps css/cssom html/dom pointerevents workers
bash $M/run_slice.sh multi-1-d12 '--binary-arg=--multiprocess' container-timing css/css-align css/css-fonts css/css-gaps css/cssom html/dom pointerevents workers

# the cut-down logs of the slices of a run, put together as one line per test
python3 $M/wpt_digest.py single-1-*.log.xz > single-1.digest

# the figures, from the digests that are in the repository
python3 $M/wpt_mode_diff.py --only ids.txt $M/suite/digests/single-1.digest.xz $M/suite/digests/single-2.digest.xz \
    $M/suite/digests/multi-1.digest.xz $M/suite/digests/multi-2.digest.xz
python3 $M/../probe/wpt_compare.py --only ids.txt 'one process, run 1' $M/suite/digests/single-1.digest.xz \
    'several processes, run 1' $M/suite/digests/multi-1.digest.xz
python3 docs/design/boa-swap/measure/wpt_summary.py --only ids.txt $M/suite/digests/multi-1.digest.xz

# the window, popup and fullscreen tests (#356), 20 passes, with the two builds in $OUT/bin-a (without #107)
# and $OUT/bin-b (with it); then the counts
bash $M/window-remeasure/window_passes.sh 1 20
python3 $M/wpt_window_counts.py $M/window-remeasure/win-ids.txt $OUT/logs   # or $M/window-remeasure/logs
```

| File | What it is |
| --- | --- |
| [`run_slice.sh`](run_slice.sh) | one slice of a run: the tests (in a private `/dev/shm`), the sampler of content processes, the time limit, the cut-down compressed log |
| [`slice_filter.py`](slice_filter.py) | cuts a raw log down to the test results, the panics, the lockdown's lines and what the servoshell of a test that did not end well wrote |
| [`test_log_tools.py`](test_log_tools.py) | the test of `slice_filter.py`, `wpt_digest.py`, `wpt_lockdown.py` and the panic count of `wpt_mode_diff.py` on a small raw log (needs nothing built) |
| [`wpt_digest.py`](wpt_digest.py) | cuts the logs of a run's slices down to one line per test (and its panics), 600 KB for the suite |
| [`wpt_mode_diff.py`](wpt_mode_diff.py) | four runs against each other: directories, tests that differ in both pairs, noise, panics |
| [`investigate.sh`](investigate.sh) | the question of whether `--multiprocess` starts content processes |
| [`test_multiprocess_option.py`](test_multiprocess_option.py) | counts the content processes of a short `./mach test-wpt` run with and without `--multiprocess` (needs a built servoshell, `SERVOSHELL=...`; Linux only) |
| [`slices.txt`](slices.txt) | the slices of the whole suite |
| [`suite/`](suite) | the figures of the whole suite: digests, tsv files, comparisons, time of each slice |
| [`window_tests.py`](window_tests.py) | makes the list of the 228 window, popup and fullscreen tests and the paths to give `./mach test-wpt` |
| [`wpt_window_counts.py`](wpt_window_counts.py) | counts crashes and "Browser not responding" in the repeated runs of those tests, with a Fisher exact test between the four combinations |
| [`window-remeasure/`](window-remeasure) | #356: the test list, `window_passes.sh` (the passes), `counts.txt` (the figures) and the cut-down logs of the 80 runs |
| [`pilot/`](pilot) | part 1: the pilot slice |
| [`../probe/wpt_compare.py`](../probe/wpt_compare.py) | two runs against each other (reads several logs for a run, compressed logs, digests and `--only`) |

`./mach test-wpt` exits with 1 whenever a test has an unexpected result, which Servo's tree always has. The raw logs of the whole suite were not kept (the cut-down logs of one run are 20 MB compressed; the digests are the form that is kept).

**Not measured:** a release build; any platform but Linux; a run with `--sandbox` (done in [#357](suite-sandbox/README.md)); the cause of any difference in the code (the reasons above are readings of the logs).
