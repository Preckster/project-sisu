<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The web platform tests with the Linux lockdown (`--sandbox`)

- **Date:** 17 to 18 December 2026
- **Issue:** [#357](https://github.com/Preckster/project-sisu/issues/357)
- **Builds on:** [the web platform tests in several processes](../README.md) (#86), whose slices, tools and way of counting this reuses; the lockdown of [#92](https://github.com/Preckster/project-sisu/issues/92) and [#94](https://github.com/Preckster/project-sisu/issues/94); the next comparison of section 6 of [the design note](../../../process-split.md)

The whole suite, 63,968 tests, was run twice **without** `--sandbox` and twice **with** it (the lockdown of the content and worker processes), always in several processes (`--binary-arg=--multiprocess`), in the 19 slices of #86, with one build. **Run 1 of each mode is complete (63,968 tests). Run 2 is not**: three of its slices were killed at the memory limit of the build slot, again and again, so the figures that use run 2 cover the 48,659 tests that have a result in all four runs ([below](#the-memory-limit-of-the-build-slot)).

**Later ([#456](https://github.com/Preckster/project-sisu/issues/456), [refused-reads.md](refused-reads.md)).** Four things that this page leaves open were looked at again on 19 December, and the page is otherwise as it was written:

- The refused reads are the backtraces of panics. **"11 or 12 panics in each run" below is an undercount** by the tools of that time, which missed a panic whose message has neither "panicked at" nor "internal error" in it: the 52 tests with refusals alone have 39 to 48. What is argued from that count below (that the refusals need a second cause, and that the extra crashes cannot be panics because the count did not move) does not stand on it.
- `about-srcdoc.html`, `discard_iframe_history_1.html` and `idbcursor_iterating.any.serviceworker.html`, "not explained" below, have causes, and none is the lockdown's (for `about-srcdoc.html` the cause is a reading from the other).
- `fontfaceset-worker-fontface-crash.html` does not crash "every time with `--sandbox`": alone it crashed 7 times of 23 with it and 14 of 23 without.
- The lockdown now writes a refused call once for each process, and `slice_filter.py` keeps what a dying servoshell wrote.

## In short

- **With `--sandbox`, 151 fewer tests pass completely, 203 more crash and 23 more time out** (run 1, all 63,968 tests): 40,680 against 40,529 passed completely, 54 against 257 crashes, 1,269 against 1,292 timeouts. In run 2 (48,659 tests) it is the same: 29,135 against 28,999, 46 against 230 crashes. [Below](#the-four-runs).
- **140 tests pass completely in both runs without `--sandbox` and in neither with it** (the tests of all four runs), and 4 go the other way. **All 140 are about audio or video** (media elements, tracks, autoplay, `canPlayType`); 3 are `_mozilla` tests named after the media they use, the others have a media element or a media file in the source. Every run with `--sandbox` prints at its start that `media` is switched off in the content processes ("no audio or video is decoded in a content process"), and `canPlayType.html` goes from 66 to 19 subtests passed. So these 140 are the media switch, not something the lockdown refused. [Below](#the-tests-that-fail-only-with---sandbox).
- **The 203 more crashes in run 1 (207 tests crash with `--sandbox` and not without it, 4 the other way) are, as a reading from the logs and the source, the same media switch-off, and not panics or refusals**: 205 of the 207 end after the runner's wait of about 22 s or 72 s for a page that never gets its media events, and 202 have a media element or file in the test or in a script it loads, a `video-tag` subresource, or a name about media. The other 5 are two WebGL tests that crash by chance in either mode, the font-loading test of [#355](https://github.com/Preckster/project-sisu/issues/355) (the only one of the 207 with a refused call) and two that are not explained. The panics in the logs are 11 or 12 in every run, as many with as without `--sandbox`. [Below](#where-the-extra-crashes-come-from).
- **None of the 140 has a refused call in the lockdown's log.** The whole run logged 5,691 refused calls in 52 tests (run 1), all of three kinds: reads of the servoshell binary, of `libc.so.6` and of `/proc/self/maps`. 50 of those 52 tests give the same result in both modes. [Below](#what-the-lockdown-refused).
- **The lockdown does not change the panics**: 11 or 12 in the process output of each run, at the same three places as without it (`components/layout/flexbox/layout.rs` 8, `components/webgl/webgl_thread.rs` 3, `components/webdriver_server/actions.rs` 1 in three of the four runs).
- **Time:** the 19 slices took 13,693 s with `--sandbox` against 12,247 s without (+11.8 %) in run 1. The tests' own running times add up to 12 % more; the tests that crashed (each waits 22 s for "Browser not responding") account for about 5,200 s of that. Two slices took much longer: `s02` doubled and `d16` took 55 % longer. [Below](#time).
- **The container has 20 GB of memory now, and that is not what limited these runs**: since 15:50 on 18 December a build slot is held to 9 GB, and 3 of the 19 slices of run 2 never finished inside it (in both modes). **The test behind the 14:34 kill of 19.4 GB is `/html/canvas/element/manual/shadows/shadowBlur_gaussian_tolerance.1.html`**: run alone it grew to 5.3 GB in about 35 s and was killed at the slot's limit. [Below](#the-memory-limit-of-the-build-slot).
- **A debug build was used**, as in #86 (a release build was not made: it is hours of build in a shared container). The timeouts it hides or makes up do not change the comparison, because both modes ran the same binary.

## What was measured

Commit `1d2d29b388d4c9915c9a83a1d9b01114fbe5e355` (the tip of `dev` when the runs began, with #403's build cache and the lockdown of #92 and #94; the fixes and records of [#355](https://github.com/Preckster/project-sisu/issues/355) came to `dev` after it, so the tests that fail only in several processes were still failing in these runs). One **debug** build, SHA-256 of `servoshell` `c5460d2098c06e35ca2b187be6ce5ed288f4a03dd6f96775da2fef4e3ea020a1`, a copy of which was given to `./mach test-wpt --binary` for every run. Every run used `--processes 8`, in the 19 slices of [`slices.txt`](../slices.txt), each slice by [`run_slice.sh`](../run_slice.sh), several slices at a time by [`run_group.sh`](../run_group.sh). The flags: **without** = `--binary-arg=--multiprocess`; **with** = that and `--binary-arg=--sandbox`.

How the runs differ from #86's:

| | #86 (12 to 13 December) | These runs (17 to 18 December) |
| --- | --- | --- |
| Commit | `06876d9a` | `1d2d29b3` (a week of `dev` later) |
| Memory of the container | 12 GB | 20 GB, then, from 15:50 on 18 December, a **9 GB limit for each of two build slots** |
| Cores | 8 | 12 (the runner still used `--processes 8`) |
| Other jobs | took turns | took turns; from 15:50 on 18 December two slots were in use at once, so runs 2 were made under more load than runs 1 |
| Runs | one process twice, several processes twice | several processes without and with `--sandbox`, twice each |

**Not comparable with #86's figures.** Several processes without `--sandbox` gave 1,076 timeouts and 40,839 completely passed tests in #86 (run 1) and 1,269 and 40,680 here, with the same build type. [`wpt-compare-86.txt`](wpt-compare-86.txt) lists the 239 tests that passed in #86 and not now (cookies, `IndexedDB` cursors, `_mozilla/css/iframe`, ...) and the 80 that went the other way; they come from a week of changes on `dev` and the load of the day, and the 20 GB of memory cannot be told apart from them. What the ticket asks is the comparison **between the two modes of these runs**, which is made with one binary and one set of conditions.

## The four runs

Run 1 (all tests) and run 2 (the 48,659 tests that finished in every run):

| | Without, run 1 | With, run 1 | Without, run 2 | With, run 2 |
| --- | --- | --- | --- | --- |
| Tests that finished | 63,968 | 63,968 | 48,659 | 48,659 |
| Passed completely | 40,680 | 40,529 | 29,135 | 28,999 |
| Timed out | 1,269 | 1,292 | 934 | 946 |
| Crashed | 54 | 257 | 46 | 230 |
| Subtests passed | 2,071,216 of 2,199,151 | 2,069,940 of 2,197,871 | 2,026,918 of 2,140,898 | 2,025,921 of 2,139,928 |

([`wpt-compare-run1.txt`](wpt-compare-run1.txt) and [`wpt-compare-run2.txt`](wpt-compare-run2.txt) are `wpt_compare.py` on the pairs; [`mode-diff.txt`](mode-diff.txt) is `wpt_mode_diff.py` on the four runs, with the 48,659 tests. Run 1 passed completely only without `--sandbox`: 168 tests, only with it: 17. Run 2: 150 and 14.)

**Directories whose count of passed tests moved with the mode** (section 2 of `mode-diff.txt`; 12 of 51 directories, the others differ by one or two tests with the runs overlapping): `html` 3,511 and 3,513 without, 3,395 and 3,395 with (116 to 118 fewer, nearly all of the 140), `css` 13,475 against 13,473 and 13,472, `content-security-policy` 672 against 665 and 668, `mixed-content` 226 against 223, `_mozilla` 929 and 931 against 928, `custom-elements` 141 against 139, `resource-timing` 40 against 38, `webdriver` 113 against 111 and 112, `webaudio`, `infrastructure`, `mimesniff` one each, and `_webgl` one to four more with the lockdown (the noise of its timeouts).

**The noise** (section 5 of `mode-diff.txt`): the same mode does not always give the same result twice. 19 tests passed completely in one of the two runs without `--sandbox` and not in the other; 27 did so with it. Separately, 36 tests passed completely in one mode and not in the other in run 1 or in run 2 but not in both; those 36 are the ones that are left out of the 140, because a test that moves with the mode in only one of two runs cannot be told from noise.

## The tests that fail only with `--sandbox`

The 140 tests of section 3 of `mode-diff.txt` ([`only-sandbox.txt`](only-sandbox.txt), one line each, with what the runs reported: 118 `CRASH` in both runs, the rest `TIMEOUT`, `FAIL` or `OK` with fewer subtests passed; [`only-sandbox.tsv`](only-sandbox.tsv) has the same as a table). By directory: `html` 116 (`html/semantics/embedded-content/media-elements` has most), `_mozilla` 3, `content-security-policy` 6 (`media-src`), `css` 4, `custom-elements` 2, `mixed-content` 3, `resource-timing` 2, and one each in `fetch`, `infrastructure`, `mimesniff` and `webaudio`. Another 36 tests pass fewer subtests with `--sandbox` in both runs (section 4: `mixed-content/gen/*/audio-tag.https.html` go from 6 of 8 to 0, `canPlayType.html` from 66 to 19, and the WebGL video textures).

**Why.** `--sandbox` prints, when the first content process starts, `these are off in content processes: unminification_output_directory, media (no audio or video is decoded in a content process)`. A page that makes a media element and waits for its events then waits for ever, and the runner ends the test with "Browser not responding" after 22 s (`CRASH`) or at the test's own limit (`TIMEOUT`). One such test, `/resource-timing/initiator-type/video.html`, was run alone with `--sandbox` under `strace -f`: the run printed the note, the page's process then did nothing until the runner stopped it, and the lockdown logged **no refused call** (the 106 `SIGSYS` traps that `strace` shows are all `openat` calls that the lockdown answers by opening the file itself, `/sys/devices/system/cpu/...` and the cgroup's `cpu.max`; each succeeds). The test is `CRASH` in all four runs with `--sandbox` and `OK` in both without it. So this is the switch that the lockdown sets, and not a refusal; whether a media element should crash a page instead of failing to load is a question for the process split, not for this comparison.

**The tests that also fail in several processes without `--sandbox`** (#355) **are marked and not counted.** The list is the 79 tests that passed completely in both of #86's runs in one process and not in at least one of its two runs in several processes (25 of them in both; [`known-355.txt`](known-355.txt), made from the digests in [`../suite/digests`](../suite/digests)). One of the 140 is on it, `/mixed-content/tentative/autoupgrades/video-upgrade.https.sub.html` (the line in `only-sandbox.txt` says `see #355`). Nothing here fixes them.

## Where the extra crashes come from

Run 1 has **207 tests that `CRASH` with `--sandbox` and not without it**, and 4 that go the other way (257 − 54 = 203). [`wpt_sandbox_crashes.py`](../wpt_sandbox_crashes.py) groups them ([`crashes.txt`](crashes.txt); [`crashes.tsv`](crashes.tsv) has each test, its status in all four runs and the marker). The media marker is a **reading of the source** (the test's file, or the script it comes from, or a script it loads, has a media element, a media file, `canPlayType`, `autoplay` or a `video-tag` subresource); it is not a trace.

| Group | Tests | Media marker: test's own source / only in a script it loads / only in its name / none | Crash again with `--sandbox` in run 2 |
| --- | --- | --- | --- |
| 1. The 140 (they pass completely in every run without `--sandbox`, in none with it), the part that crashes | 118 | 115 / 2 / 1 / 0 | 118 of 118 |
| 2. In the 48,659, and not passing completely in every run without `--sandbox` (`OK` with failing subtests 45, `ERROR` 12, `TIMEOUT` 5, `FAIL` 4) | 66 | 61 / 5 / 0 / 0 | 64 of 66 |
| 3. In a slice that was killed in one run, so outside the 48,659 | 23 | 13 / 7 / 0 / 3 | 8 of the 8 that have a run 2 |

How long they took: **189 ended after about 22 s and 16 after about 72 s**, the runner's wait for a page that gives no sign ("Browser not responding"; the tests with the longer wait set a `long` timeout, as the `mixed-content` ones do). **Two ended sooner**: `/_webgl/conformance/extensions/angle-instanced-arrays-out-of-bounds.html` (2.4 s) and `fontfaceset-worker-fontface-crash.html` (81 ms).

**Reading, by cause** (the likely cause, not proved by a trace):

| Likely cause | Tests | Which |
| --- | --- | --- |
| **The media switch-off** (a page waits for the events of a media element that is never decoded) | **202** | 186 with a media element or file in their own source; 3 `mixed-content/gen/*/video-tag.https.html` (their source names the `video-tag` subresource and the shared helper `common.sub.js` builds a `video` element); 3 `fetch/orb/tentative/{known-mime-type,nosniff,status}.sub.any.html` (the shared `fetch/orb/resources/utils.js` makes an `audio` and a `video` element for each case); 7 `html/canvas/element/manual/imagebitmap/createImageBitmap-*` (the bitmap helper takes a video as one source); 2 in the 140 that load a helper (`media-elements/error-codes/error.html`, `document-write/contentType.window.html`); 1 named after the media it tests (`resource-selection-source-media-env-change.html`) |
| **WebGL tests that crash by chance, in either mode** | 2 | `_webgl/conformance2/uniforms/dependent-buffer-change.html` crashed in run 2 *without* `--sandbox` and in run 1 with it, and passed in run 2 with it; `_webgl/conformance/extensions/angle-instanced-arrays-out-of-bounds.html` crashed in run 1 with it only. (They load a WebGL helper that mentions video, so the marker above says `helper`; the runs say it is not that.) |
| **The font-loading test of #355** | 1 | `fontfaceset-worker-fontface-crash.html`, the only one of the 207 with a refused call; it also crashed without `--sandbox` in #86 ([above](#what-the-lockdown-refused)) |
| **Not explained** | 2 | `/html/browsers/origin/inheritance/about-srcdoc.html` and `/html/browsers/the-window-object/garbage-collection-and-browsing-contexts/discard_iframe_history_1.html`: `OK` in both runs without, `CRASH` after 22 s in run 1 with it, no result in run 2 with it (slice `sb-2` `d07`, which has `html/browsers`, was killed). No media in their source, no refused call. Run them alone to find out. |

**They are not panics, and not the lockdown's refusals.** The logs hold 11 or 12 panics in each run, the same three places with and without `--sandbox` ([`mode-diff.txt`](mode-diff.txt), section 6), so the 203 more crashes are not panics: one panic more or less in 200 more crashes would show. The panics at `components/layout/flexbox/layout.rs` are in script threads, which run in the content processes, and they are in the log, so a content process that panics does leave its message there. Only 1 of the 207 has a refused call in the lockdown's log. The crashes come with the note `media` is switched off in the content processes, the same note as for the 140.

## The 15 tests that fail only with `--sandbox` in run 1 and are outside the 48,659

The 140 are counted on the 48,659 tests that have a result in all four runs. Run 1 is complete, and 15 more tests passed completely in every run without `--sandbox` that has them and in no run with it, but one of their runs is a slice that was killed. [`only-sandbox-outside.txt`](only-sandbox-outside.txt) and [`only-sandbox-outside.tsv`](only-sandbox-outside.tsv) list them (`wpt_sandbox_trace.py --skip` the 48,659). **Every test that fails only with `--sandbox` in a complete run is now listed: 155, of which 140 in `only-sandbox.*` and 15 here.** Traced means a refused call in the lockdown's log while the test ran.

| Test | With `--sandbox` | Traced? | Likely cause (a reading) |
| --- | --- | --- | --- |
| `/css/css-font-loading/fontfaceset-worker-fontface-crash.html` | `CRASH`, `CRASH` | **traced**: 57 refused reads of the binary, 1 of `/proc/self/maps` | also crashed without `--sandbox` in #86; on the #355 list |
| `/IndexedDB/idbcursor_iterating.any.serviceworker.html` | `TIMEOUT` | not traced | none known (no media in the source; a service-worker test) |
| `/html/browsers/browsing-the-web/read-media/pageload-video.html` | `CRASH` | not traced | media (a video as a page) |
| `/html/browsers/origin/inheritance/about-srcdoc.html` | `CRASH` | not traced | **not explained** (no media in the source) |
| `/html/browsers/the-window-object/garbage-collection-and-browsing-contexts/discard_iframe_history_1.html` | `CRASH` | not traced | **not explained** (no media in the source) |
| `/html/canvas/element/manual/imagebitmap/createImageBitmap-premultiplyAlpha.html` | `CRASH` | not traced | media (the helper takes a video as one source) |
| `/largest-contentful-paint/animated/observe-video.tentative.html` | `CRASH`, `CRASH` | not traced | media |
| `/largest-contentful-paint/video-data-uri.html` | `CRASH`, `CRASH` | not traced | media |
| `/largest-contentful-paint/video-play-after-poster.html` | `CRASH`, `CRASH` | not traced | media |
| `/navigation-timing/dom-interactive-media-document.html` | `CRASH`, `CRASH` | not traced | media (a media document) |
| `/paint-timing/fcp-only/fcp-video-frame.html` | `TIMEOUT`, `TIMEOUT` | not traced | media |
| `/preload/link-header-preload-non-html.html` | `TIMEOUT` (3 of 5 subtests passed) | not traced | media (one subtest loads `white.mp4` as a document) |
| `/preload/single-download-preload.html` | `CRASH` | not traced | media |
| `/user-timing/measure_associated_with_navigation_timing.html` | `OK`, 7 of 8 subtests passed, in both runs | not traced | none known; on the #355 list (it also fails in several processes without `--sandbox` in #86) |
| `/webvtt/api/VTTRegion/non-visible-cue-with-region.html` | `CRASH`, `CRASH` | not traced | media (a text track on a video) |

So 1 of the 15 is traced and 14 are not; 10 are media tests, 2 are on the #355 list (the font-loading one and `user-timing`), 3 are not explained (`about-srcdoc`, `discard_iframe_history_1`, `idbcursor_iterating`).

## What the lockdown refused

[`wpt_lockdown.py`](../wpt_lockdown.py) reads the lines that the locked-down processes write (`preck-lockdown: content process 4242: openat("/etc/x") was refused (EPERM)`) and gives each to the test that was running on the runner's thread at that moment. Run 1 ([`sb-1.lockdown.txt`](sb-1.lockdown.txt), [`sb-1.lockdown.tsv`](sb-1.lockdown.tsv) per test):

| Refused call | Times | Tests |
| --- | --- | --- |
| `openat` of `.../bin/servoshell` (the browser's own file), content process | 5,130 | 33 |
| `openat` of `.../bin/servoshell`, worker process | 376 | 19 |
| `openat` of `/lib/x86_64-linux-gnu/libc.so.6`, content process | 108 | 23 |
| `openat` of `/proc/self/maps`, content process | 33 | 33 |
| `openat` of `libc.so.6`, worker process | 32 | 16 |
| `openat` of `/proc/self/maps`, worker process | 12 | 12 |

No `socket` and no `exec` was ever refused; no refusal is of a file the page asked for. 5,691 refusals in 52 tests; **50 of the 52 give the same result in both modes** (the lockdown is refusing something the process does not need). Every refused call comes with the same three reads in the same order (`/proc/self/maps`, then the binary many times): this is what a **panic's backtrace** does (it reads the binary and its map to name the frames), and the 33 tests with it include `_webgl/conformance2/...` where `components/webgl/webgl_thread.rs` panics in both modes. That reading is a guess; it was not traced in the code. **A panic is not the whole explanation**: the logs hold 11 or 12 panics in each run, and 52 tests have refusals, so most tests with refused reads do not have a panic of their own in the log. Something else that reads the binary and the map (for example a crash handler or a backtrace that is not a panic) would fit too. Which one it is was not looked at.

The two tests with a refusal and another result:

1. **`/css/css-font-loading/fontfaceset-worker-fontface-crash.html`**: `PASS` without in run 1 (and in both of #86's single-process runs), **`CRASH` with** in both runs, in 80 ms. It is not a test that fails only with `--sandbox`: it also crashed once without it, in #86's first several-process run (after 3,246 ms; it is on the list of #355, [`known-355.txt`](known-355.txt)). Its log has one refused read of `/proc/self/maps` and 57 refused reads of the binary, written between 53 and 68 ms after the test began, then the runner says its WebDriver script call failed (`window.__wptrunner_process_next_event is not a function`). A content process of the page dies at once; why is not in the log (the panic's own message was cut from the log by `slice_filter.py`, and the run was not repeated with it). The refusal comes before the crash, but it is not shown that it is the cause: the crash also happens without the lockdown, and 28 other tests with refusals crash in both modes.
2. **`/webdriver/tests/classic/execute_async_script/promise.py`** (and `execute_script/promise.py` in run 2): 13 of 20 subtests without, 12 of 20 with, 207 refusals (198 of the binary, 8 of `libc.so.6`, 1 of the map). One subtest differs in both runs.

The 140 tests of the previous section are **not traced**: `wpt_sandbox_trace.py` finds no refused call in any of them.

Of the 52 tests with a refused call (run 1), 28 crash in both modes (they are among the 54 that crash without `--sandbox`), 23 report `OK` in both, and 1 is `fontfaceset-worker-fontface-crash.html`. So the refusals are in tests that crash anyway or that do not change; none of them is in the 140.

## Time

Seconds from the start of a slice's `./mach test-wpt` to its end ([`slices-time.tsv`](slices-time.tsv), with the most content processes at one moment and, for the runs made with the memory sampler, the peak):

| | Without, run 1 | With, run 1 | Without, run 2 | With, run 2 |
| --- | --- | --- | --- | --- |
| 19 slices, run 1; 16 slices that finished in all four runs (in brackets) | 12,247 (9,516) | 13,693 (10,434) | 11,184 for 18 (9,786) | 12,495 for 17 (10,650) |
| Tests' own running times, all tests in the digest | 70,675 s | 79,229 s | | |
| Of that, in tests that crashed | 850 s (66 tests) | 6,006 s (258 tests) | | |

With `--sandbox` the 16 slices that finished in all four runs took 9.6 % longer in run 1 and 8.8 % in run 2, but the slices of the memory-limited runs 2 shared the machine with other jobs. The extra time is mostly crashed media tests at 22 s each (5,156 s of the 8,555 s more of test time, about 650 s of the 1,446 s more of slice time with 8 processes). `s02` (`html/semantics`, with the media-elements directory) went from 856 s and 804 s to 1,708 s and 1,716 s; `d16` from 1,136 s to 1,762 s (it has `webvtt` and `service-workers`). The content processes at one moment were 29 to 99 in both modes (the most, 99, was in `d04` and `d07` with `--sandbox`, run 2).

## The memory limit of the build slot

From 15:50 on 18 December each of the two build slots is held to **9 GB** (a cgroup limit; a command that goes over has its processes killed, and `./mach test-wpt` ends with 137). The runs before that (all of run 1, and the first slices of run 2) had no limit. Slices of run 2 that ran after it were killed at places that are not a pattern (`sb-2` `d01` after 68 s and 445 of its 2,341 tests, `s01` after 49 s, `d07` after 671 s, `nosb-2` `d16` after 873 s):

- **First attempts:** 6 slices were killed (`nosb-2` `d14`, `d15`, `d16`; `sb-2` `s01`, `d01`, `s02`), and after a rerun 8 of `sb-2` (`s01`, `s02`, `d01`, `d04`, `d07`, `d10`, `d13`, `d14`) and `nosb-2` `d16`.
- **With the memory sampler** (`run_slice.sh` writes `NAME.mem` now: the cgroup's anonymous memory every 2 s), 6 of those 8 finished: the peak of anonymous memory was 2.9 to 5.7 GB with up to 99 content processes at one moment (`s02` 5.7 GB, `d04` 3.8 GB, `d14` 3.5 GB, `d13` 3.0 GB, `d10` 3.0 GB, `d01` 2.9 GB).
- **Three slices were killed in every attempt (3 or 4) and are not in run 2:** `sb-2` `s01`, `sb-2` `d07`, `nosb-2` `d16`. The peaks that the sampler saw before the kill were 6.7 GB (`d07`) and 4.0 GB (`d16`), and the kill falls between two samples. They are left out of the digests, and of every figure that uses run 2 (48,659 tests are left).

So **the 20 GB the container now has did not help these runs**: what stopped them is the 9 GB of the slot, and a slice that holds up to 99 content processes at once, 5 to 7 GB of them anonymous memory, is near it. Before the limit no slice of run 1 or of the first slices of run 2 had a memory problem, and none of #86's runs had one with 12 GB. The timeouts did not change with the 20 GB in a way that can be shown: 1,076 timeouts in #86 and 1,269 here, but the commit and the load also differ ([above](#what-was-measured)).

### The test that was killed for memory (finding)

At 14:34 on 18 December the container's kernel killed a servoshell with 19.4 GB of anonymous memory. The test running then was **`/html/canvas/element/manual/shadows/shadowBlur_gaussian_tolerance.1.html`** (`html/canvas`, slice `s01`). Three things say so:

1. It started at 14:33:26 in `nosb-2-s01`, and "Browser not responding" was logged at 14:33:48. In every run that has it, here and in #86 (seven runs), it is a `CRASH` after 22.0 s (22,005 to 22,011 ms).
2. **Run alone** (`html/canvas/element/manual/shadows`, 4 tests, `--binary-arg=--multiprocess`, in a slot with the 9 GB limit): the other three tests of the directory ended in 0.3 to 0.4 s, and the memory of the slot rose while the fourth ran, from 0.5 GB at 24 s to **5.3 GB of anonymous memory at 58 s** (`mem` file, every 2 s), and the slot's limit then killed the run (exit 143, "slot 1 went over its memory limit of 9G").
3. `sb-2` `s01` (which has `html/canvas`) was killed at the limit in all four attempts, after 49 s in one of them.

So the test grew to 5.3 GB within about 35 s of its start, and the limit of the slot killed the run at about 60 s; without a limit it ends in the machine's OOM killer, and other jobs on the machine lose their processes with it. The cause in the engine was not looked for. It is a `manual` test of the canvas shadows; a skip or a memory limit of its own for it is a decision for the owner of the canvas tests.

## Follow-ups

1. **Media elements with `--sandbox`:** 140 tests (155 with the 15 of run 1 outside the 48,659; 36 more with fewer subtests passed) crash or time out because media is off in the content processes, and 202 of the 207 extra crashes of run 1 read the same way. Decide whether the lockdown should keep the media switch (then the tests need an expectation, or the page should get an error event instead of a wait of 22 s), or whether the decoder should run in a process of its own with the lockdown (the process split's step for media).
2. **A crash that happens with `--sandbox` every time and without it now and then:** `/css/css-font-loading/fontfaceset-worker-fontface-crash.html` (57 refused reads of the binary, then `CRASH` in 80 ms; once without `--sandbox` in #86); on the list of #355. Run it alone with the raw output of the content process. **Done in #456** ([refused-reads.md](refused-reads.md)): a panic of Servo's in a worker, by chance in both modes.
3. **The lockdown refuses reads at crashes** (the reads of `/proc/self/maps`, the binary and `libc.so.6`: 5,691 lines in 52 tests, 28 of which crash in both modes). They are harmless and long in a suite; either allow them (they are the "few files that describe the machine") or log them once for each process. What reads them is not known (a panic's backtrace fits, but the logs hold only 11 or 12 panics). **Done in #456** ([refused-reads.md](refused-reads.md)): the panic hook's two backtraces; they stay refused and are logged once for each process.
4. **The build slot's memory limit (9 GB) and the whole suite:** `s01`, `d07` and `d16` need more than a slot gives in some runs. Run the suite with fewer runner processes (`--processes 4`) or in smaller slices, or give a slot more for a whole-suite run. Until then the second run of each mode is missing three slices.
5. **`/html/canvas/element/manual/shadows/shadowBlur_gaussian_tolerance.1.html` crashes after 22 s in every run** and may use gigabytes of memory (see above); file it with the memory it needs.
6. **A release build** of both modes, to see whether the crashed media tests' 22 s and the 12 % more time are the same without a debug build's slowness. Not done here.
7. **`wpt_lockdown.py` and `slice_filter.py`:** the log keeps only the first lines of a failed test's message, so the output of the process that died is lost; the lockdown comparison would profit from keeping the panic's message for a crashed test. **Done in #456** ([refused-reads.md](refused-reads.md)): the output of the servoshell of each test that did not end well is kept.
8. **Three crashes or timeouts that are not explained:** `/html/browsers/origin/inheritance/about-srcdoc.html` and `/html/browsers/the-window-object/garbage-collection-and-browsing-contexts/discard_iframe_history_1.html` (`CRASH` with `--sandbox`, `OK` without, no media in the source, no refused call) and `/IndexedDB/idbcursor_iterating.any.serviceworker.html` (`TIMEOUT` with it). Run them alone with and without `--sandbox`. **Done in #456** ([refused-reads.md](refused-reads.md)): all three pass alone in both modes; a window that another test left, and the slow cursor of #355.

## How to repeat it

From the root of a checkout of the commit above, after `./mach build`, as in the [README of #86](../README.md#how-to-repeat-it); `$OUT/bin/servoshell` is a copy of the binary and `ids.txt` the list of the 63,968 test ids.

```sh
M=docs/design/process-split/wpt-multiprocess
# one group of slices of a run; RUN is nosb-1, sb-1, nosb-2 or sb-2
bash $M/run_group.sh nosb-1 '--binary-arg=--multiprocess' d10 d11
bash $M/run_group.sh sb-1 '--binary-arg=--multiprocess --binary-arg=--sandbox' d10 d11

# the digests of a run (leave out a slice whose status is 137), the tests that are in all four, and the figures
python3 $M/wpt_digest.py $OUT/logs/nosb-1-*.log.xz > nosb-1.digest        # and nosb-2, sb-1, sb-2
python3 $M/common_ids.py ids.txt $M/suite-sandbox/digests/*.xz > ids-common.txt
python3 $M/wpt_mode_diff.py --modes 'without --sandbox,with --sandbox' --only ids-common.txt \
    $M/suite-sandbox/digests/nosb-1.digest.xz $M/suite-sandbox/digests/nosb-2.digest.xz \
    $M/suite-sandbox/digests/sb-1.digest.xz $M/suite-sandbox/digests/sb-2.digest.xz
python3 $M/../probe/wpt_compare.py --only ids.txt 'without --sandbox, run 1' $M/suite-sandbox/digests/nosb-1.digest.xz \
    'with --sandbox, run 1' $M/suite-sandbox/digests/sb-1.digest.xz

# what the lockdown refused, the tests that fail only with --sandbox, and the time of each slice
python3 $M/wpt_lockdown.py --tsv sb-1.lockdown.tsv $OUT/logs/sb-1-*.log.xz     # not the slices that were killed
python3 $M/wpt_sandbox_trace.py --only ids-common.txt --tsv only-sandbox.tsv \
    --without nosb-1.digest,nosb-2.digest --with sb-1.digest,sb-2.digest --lockdown sb-1.lockdown.tsv,sb-2.lockdown.tsv
# the 15 more of run 1 (outside the 48,659), and the grouping of the extra crashes (TESTS = tests/wpt/tests of the checkout)
python3 $M/wpt_sandbox_trace.py --only ids.txt --skip ids-common.txt --tsv only-sandbox-outside.tsv \
    --without nosb-1.digest,nosb-2.digest --with sb-1.digest,sb-2.digest --lockdown sb-1.lockdown.tsv,sb-2.lockdown.tsv
python3 $M/wpt_sandbox_crashes.py --tests TESTS --ids ids.txt --common ids-common.txt --only-sandbox only-sandbox.tsv \
    --tsv crashes.tsv --without nosb-1.digest,nosb-2.digest --with sb-1.digest,sb-2.digest > crashes.txt
python3 $M/wpt_sandbox_times.py $OUT/logs > slices-time.tsv
```

| File | What it is |
| --- | --- |
| [`refused-reads.md`](refused-reads.md) | #456: who reads the refused files, and the causes of four results that this page leaves open |
| [`digests/`](digests) | the four runs cut down to one line per test, as #86's (the slices that were killed are left out) |
| [`mode-diff.txt`](mode-diff.txt) | `wpt_mode_diff.py` on the four runs, 48,659 tests |
| [`crashes.txt`](crashes.txt), [`crashes.tsv`](crashes.tsv) | the 207 tests that crash only with `--sandbox` in run 1, in groups, with a media marker and their status in the four runs |
| [`only-sandbox-outside.txt`](only-sandbox-outside.txt), [`only-sandbox-outside.tsv`](only-sandbox-outside.tsv) | the 15 tests that fail only with `--sandbox` in run 1 and are outside the 48,659, traced or not |
| [`wpt-compare-run1.txt`](wpt-compare-run1.txt), [`wpt-compare-run2.txt`](wpt-compare-run2.txt) | `wpt_compare.py`, without against with, run 1 (63,968 tests) and run 2 (48,659) |
| [`wpt-compare-86.txt`](wpt-compare-86.txt) | #86's several-process run 1 against run 1 without `--sandbox` here |
| [`only-sandbox.txt`](only-sandbox.txt), [`only-sandbox.tsv`](only-sandbox.tsv) | the 140 tests that fail only with `--sandbox`, with their results and the refused calls logged (none) |
| [`sb-1.lockdown.txt`](sb-1.lockdown.txt), [`sb-1.lockdown.tsv`](sb-1.lockdown.tsv), `sb-2.lockdown.*` | what the lockdown refused, in all and test by test |
| [`slices-time.tsv`](slices-time.tsv) | the seconds, the content processes and the memory of each slice in each run |
| [`../wpt_lockdown.py`](../wpt_lockdown.py), [`../wpt_sandbox_trace.py`](../wpt_sandbox_trace.py), [`../wpt_sandbox_times.py`](../wpt_sandbox_times.py), [`../wpt_sandbox_crashes.py`](../wpt_sandbox_crashes.py), [`../common_ids.py`](../common_ids.py) | the new tools |
