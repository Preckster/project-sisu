<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The web platform tests in several processes: part 1

- **Date:** 11 and 12 December 2026
- **Issue:** [#86](https://github.com/Preckster/project-sisu/issues/86), **part 1 of 2** (the pull request says `Refs #86`, not `Closes`)
- **Builds on:** [the state of the process split](../../process-split.md) (#54), section 2.5 and section 6, step 2; the [SpiderMonkey baselines](../../boa-swap/baseline/README.md), whose slices, summary script and way of counting this directory reuses

Issue #86 asks for the whole suite, 63,968 tests, run twice in one process and twice in several. That is about 12 hours of test time on a build system that lets one job work at a time, so it is split. **This part** answers the question the issue puts first (does `./mach test-wpt --multiprocess` start content processes?), makes the tools for the whole run, and runs one slice of four directories in both modes twice, to show that the tools work and what the difference looks like. **Part 2** is the whole suite, with the tools of this directory. Nothing in the acceptance criteria of #86 is claimed as done except the third.

## In short

- **`./mach test-wpt --multiprocess` does not start content processes.** The servoshell that the runner starts has no `--multiprocess` on its command line, and no process with `--content-process` appears in a run of 51 to 60 seconds, twice. The option `--binary-arg=--multiprocess` does: 31 content processes ten seconds in, at most 34 at one moment, 236 different ones in one run of 51 seconds. [Below](#does-mach-test-wpt---multiprocess-start-content-processes).
- **The pilot slice** (`cookies`, `webmessaging`, `webstorage`, `workers`; 631 tests) was run in both modes twice, and then in both modes twice again. Both sets of four runs give the same count of passed tests in `cookies` and `webmessaging`, and in `workers` **13 fewer in several processes: 13 service worker tests that pass completely in both runs in one process and in neither run in several.** One more test, a local storage test that needs about 10 seconds, differs in the second set and not in the first: it is at the edge of its time limit in both modes and is not counted as broken by the mode. [Below](#the-pilot-slice).
- **The service worker tests are still broken in several processes**, as [2.5](../../process-split.md#25-a-slice-of-the-web-platform-tests) found them. They now time out where they crashed then, with the same panic at `components/shared/base/id.rs`, and a fourteenth service worker test (`exposure.any.serviceworker.html`) goes from "1 of 2 subtests pass" to a timeout.
- **The runner hung once** in about nine runs in several processes (and in none of ten in one process): six tests before its end were never started, and it had to be stopped after 25 minutes. [Below](#the-runner-that-did-not-end).

## What was measured

Commit `d74ed062bc3d7afe6e69f364add23e7c79674c2e`, the tip of `dev` when the work began. One **debug** build, `./mach build` with the default features, servoshell SHA-256 `e0d984f66e3642763e933edccdeeaae52f9fb2d8c9865283484ed29cc0acecc9`. A copy of the binary was given to `./mach test-wpt --binary` for every run, as in the [font baselines](../../fonts-skrifa/baseline/README.md#what-was-measured), so that the builds of other jobs in the shared tree could not change it. Every run used `--processes 8`. The machine is the one of the [SpiderMonkey baselines](../../boa-swap/baseline/README.md#web-platform-tests): a guest system with 8 cores, 12 GB of memory and 4 GB of swap, shared with other jobs that take turns, so it was not quiet.

**What the build includes** of the work since the [state of the process split](../../process-split.md) was written:

| Issue | In the build? | Used by these runs? |
| --- | --- | --- |
| #89, a content process that cannot start is an error | Yes | Yes, it is the start of every content process |
| #90, processes started behind `preck-process` | Yes | Yes: every content process is started by it |
| #87, content processes end with the first process | Yes | Yes (no content process was left behind after a run) |
| #88, a dead content process is reported | Yes | Yes, in the sense that it is in the code that ran; no test made it fire |
| #92, the test lockdown on Linux | Yes | **No.** It is switched on by `--sandbox`, and no run used that option. These runs are content processes with no lockdown. |
| #91 and #243, the Windows transport | Yes | **No.** Linux only. |

## Does `./mach test-wpt --multiprocess` start content processes?

**No.** [`investigate/results.txt`](investigate/results.txt) has the figures; [`investigate.sh`](investigate.sh) makes them. The same slice (`cookies` and `webstorage`) was run three ways, twice each, and a sampler counted the processes whose command line has `--content-process`, once a second:

| Command | `--multiprocess` on the command line of the servoshell the runner started | Content processes ten seconds in | Most at one moment (runs 1 and 2) |
| --- | --- | --- | --- |
| `./mach test-wpt …` | no | 0 | 0 and 0 |
| `./mach test-wpt --multiprocess …` | **no** | **0** | **0 and 0** |
| `./mach test-wpt --binary-arg=--multiprocess …` | yes | 31 | 34 and 32 |

**Why.** `python/wpt/run.py:112-113` reads `if multiprocess: kwargs.setdefault("binary_args", ["-M"])`. `setdefault` only sets a key that is not there, and the runner's own command line parser has already put an empty list under `binary_args` (`tests/wpt/tests/tools/wptrunner/wptrunner/wptcommandline.py:245-246`, `default=[]`). So `-M` is never added, with or without other arguments. (Section 2.5 of the design note said it was added "only if no arguments for the binary were set before"; it is not added at all.) The code after it appends `--pref=…` arguments to the same list, which is why those do arrive.

**The way that does:** `--binary-arg=--multiprocess`. It is the option that the 2.5 runs used. Every run in this directory that says "several processes" used it, and the count of content processes in the table of the pilot slice is the evidence that it worked. A fix of `run.py` is a [follow-up](#follow-ups); it is one line, and it is Servo's file, so it was not made here.

## The pilot slice

The four directories of [2.5](../../process-split.md#25-a-slice-of-the-web-platform-tests): `cookies`, `webmessaging`, `webstorage` and `workers`, named on the command line of one `./mach test-wpt`. The tests that `tests/wpt/include.ini` selects are **631**; naming the directories also runs 22 that it skips, which the summaries leave out (`--only`), as the SpiderMonkey baselines do. The runs were made in this order: one process, several processes, one process, several processes, each run with the same binary. The command of the several-process runs adds `--binary-arg=--multiprocess`.

| | One process, run 1 | One process, run 2 | Several, run 1 | Several, run 2 |
| --- | --- | --- | --- | --- |
| Tests that finished | 631 | 631 | 631 | 631 |
| Passed completely | 559 | 559 | 545 | 545 |
| Subtests | 4,375 | 4,375 | 4,327 | 4,327 |
| Subtests passed | 4,167 | 4,167 | 4,121 | 4,121 |
| Timed out | 16 | 16 | 30 | 30 |
| Crashed | 2 | 2 | 2 | 2 |
| Elapsed, with the manifest update | 176 s | 189 s | 152 s | 208 s |
| Most content processes at one moment | 0 | 0 | 44 | 39 |
| Different content processes seen, sampled once a second | 0 | 0 | 578 | 576 |

Files: [`pilot/wpt-single.tsv`](pilot/wpt-single.tsv), [`wpt-single-run2.tsv`](pilot/wpt-single-run2.tsv), [`wpt-multi.tsv`](pilot/wpt-multi.tsv), [`wpt-multi-run2.tsv`](pilot/wpt-multi-run2.tsv) (one line per directory, in the format of `wpt-default.tsv`); [`pilot/wpt-compare.txt`](pilot/wpt-compare.txt) (the output of `wpt_compare.py`, run 1 against run 1 and run 2 against run 2); [`pilot/mode-diff.txt`](pilot/mode-diff.txt) (the output of `wpt_mode_diff.py` over the four runs); [`pilot/logs/`](pilot/logs) (the logs, cut down by `slice_filter.py` and compressed with `xz`: 47 KB each). The figures can be made again from the logs with the commands [below](#how-to-repeat-it).

**The first set of four runs.** The pilot was run once before, in the same order, with the same binary, and the runs of the table above are a repeat of it, made because the first set's logs did not keep the panic messages (the cut-down log has kept them since). The first set's logs are `pilot/logs/first-*.log.xz` and its comparison is [`pilot/mode-diff-first-set.txt`](pilot/mode-diff-first-set.txt). Its figures are the same, to one test: passed completely 558, 558, 546 and 545 (one process twice, several twice), timed out 16, 16, 29 and 30. The test that differs is the one in the last row of the next table. Everything below is true of both sets unless it says otherwise.

**Directories whose count of passed tests differs between the modes:**

| Directory | Tests | Passed, one process (runs 1, 2) | Passed, several (runs 1, 2) | Subtests passed, one process | Subtests passed, several |
| --- | --- | --- | --- | --- | --- |
| `workers` | 340 | 320, 320 | 307, 307 | 1,579 | 1,533 |
| `webstorage` | 54 | 48, 48 (first set 47, 47) | 47, 47 (first set 48, 47) | 1,273 | 1,273 |
| `cookies` | 67 | 40, 40 | 40, 40 | 1,036 | 1,036 |
| `webmessaging` | 170 | 151, 151 | 151, 151 | 279 | 279 |

(The last two do not differ; they are in the table so that the slice adds up to its 631 tests.) `workers` is the one directory that the mode moved: its two runs of one mode agree, in both sets, and lie on one side of the other mode's. `webstorage` moves by one test in both directions between the sets, which is the noise of the runs.

**Tests that differ in both pairs of runs** (passed completely in both runs in one process and in neither run in several processes; none the other way round, in either set): **13 in both sets**, and a fourteenth in the second set only.

| Test | Several processes | Likely cause |
| --- | --- | --- |
| 13 tests named `*.any.serviceworker.html` in `workers` (`Worker-base64`, `Worker-constructor-proto`, `Worker-custom-event`, `Worker-replace-event-handler`, `Worker-replace-global-constructor`, `Worker-replace-self`, `WorkerNavigator-hardware-concurrency`, `WorkerNavigator`, `examples/general`, `importscripts_mime`, `interfaces/WorkerGlobalScope/location/returns-same-object`, `interfaces/WorkerGlobalScope/self`, `interfaces/WorkerUtils/importScripts/catch.sub`) | `TIMEOUT` in all four runs | The panic of proposed issue 13: "PipelineNamespaceInstaller should have a request_sender setup", thread `SvcWorkerManager`, `components/shared/base/id.rs:163`, 3 and 4 times in the two runs of the second set and never in one process. [The same 13 tests crashed in 2.5.](../../process-split.md#25-a-slice-of-the-web-platform-tests) In several processes the service worker manager runs in a process of its own, and it has nothing set up to ask the constellation for a namespace of ids. |
| `/webstorage/storage_local_setitem_quotaexceedederr.window.html` (second set only) | `TIMEOUT` in both runs, with its one subtest passing | **Not broken by the mode.** The test fills `localStorage` until it is refused and needs about 10 s, which is its limit: in the second set it took 9.2 s in one process (run 1) and 10.9 s in several; in the first set it timed out in both one-process runs and in the second several-process run, and passed in the first. Eight runs, four of each mode: one process OK, OK, `TIMEOUT`, `TIMEOUT`; several processes OK, `TIMEOUT`, `TIMEOUT`, `TIMEOUT`. A mode could make it a little slower (that is a reading of the times, not a measured cause), but this slice cannot tell. |

One more test is lost without passing in one process: `/workers/semantics/multiple-workers/exposure.any.serviceworker.html` has one of two subtests passing in one process and times out in several (the same service worker cause). Nothing passes completely only in several processes. The panics at `id.rs` are the only ones in the logs of the second set.

**What differs for 2.5's 653 tests:** the same 13 tests, but then they crashed (16 crashes in all) and now they time out (2 crashes, 30 timeouts). The crashes of 2.5 are gone and the timeouts are new, between commit `7a576a2` and this one. Which of the changes in between did it was not looked for. The other crashes, two in `webmessaging`, are the same in both modes.

### The runner that did not end

In one attempt at the second several-process run of the second set, the runner stopped making progress near the end. 625 of the 631 tests had finished (the last started 193 s after the first); the last six, all in `workers`, were never started (`semantics/reporting-errors/002.html`, `semantics/structured-clone/shared.html`, `shared-worker-from-blob-url.window.html`, `shared-worker-in-data-url-context.window.html`, `shared-worker-partitioned.tentative.html`, `worker-request-animation-frame.html`), and `./mach test-wpt` did not end. Its servoshell was started again and again for the 25 minutes it was left running, until it was stopped by hand, and a servoshell that was left behind kept the build system's lock until it was ended too. The results of that run were thrown away and the run was made again (it ended in 208 s). The log of the stopped run is kept as [`pilot/logs/multi-stopped.log.xz`](pilot/logs/multi-stopped.log.xz). It happened **once in about nine runs in several processes** (the 5 attempts at the pilot's several-process runs, 3 of the investigation and one short run) **and in none of ten runs in one process** (4 of the pilot, 6 of the investigation, in which `--multiprocess` changes nothing). That is too little to say that the mode causes it. Part 2 needs a time limit for each slice for that reason, and [`run_slice.sh`](run_slice.sh) has one (`SLICE_TIMEOUT`, 30 minutes by default); it also ends a leftover servoshell, because one that stays behind keeps the lock of the build system.

## What part 2 has to do

Run the 19 slices of [`slices.txt`](slices.txt) (the default slices of the SpiderMonkey baselines, `s01`, `s02`, `d01` to `d17`) four times: one process, several processes, one process, several processes, with [`run_slice.sh`](run_slice.sh), then make `wpt-single.tsv`, `wpt-single-run2.tsv`, `wpt-multi.tsv` and `wpt-multi-run2.tsv` with `wpt_summary.py`, the output of `wpt_compare.py` for the whole suite, and the output of `wpt_mode_diff.py`. What to expect from the pilot:

- **Test time:** the SpiderMonkey baseline took 2 h 52 min of test time over 19 slices. The pilot's several-process runs were no slower than its one-process runs (152 and 208 s against 176 and 189 s), so four runs are about 12 hours of test time, and more with the set-up of each slice (about a minute for the copy of the checkout, one to two for the update of the manifests).
- **Elapsed time is much longer, because the build system is shared.** The pilot's four runs held the lock for about 12 minutes in all, and took about an hour from the first start to the last end, because each had to wait for other jobs. Four whole runs in 76 slices (19 × 4) will take days of elapsed time, not hours, unless the lock is given to them. The slices are the same size as the baseline's, 10 to 15 minutes each, so that no job waits long behind one.
- **Disk:** the cut-down logs are small (47 KB for a slice of 631 tests; the raw logs of the baseline were 1.4 GB). For the whole suite the cut-down logs of one run are of the order of 50 to 100 MB, mostly `encoding`. Pull them out of the build system and delete them there after each slice.

## Follow-ups

For the orchestrator to turn into tickets; none was created.

1. **`./mach test-wpt --multiprocess` does nothing** (`python/wpt/run.py:112-113`, [above](#does-mach-test-wpt---multiprocess-start-content-processes)). A fix is to add `-M` to the list whatever it holds, and a test that counts the content processes of a short run belongs with it, so that it cannot go quiet again (design note G16).
2. **The 14 service worker tests** of this slice (13 that passed in one process, and `exposure.any.serviceworker.html`): still the work of proposed issue 13 of the design note. Its criteria say the 14 tests that crashed "give the same results in several processes as in one"; they now time out instead, and the panic that the criteria name is unchanged.
3. **`storage_local_setitem_quotaexceedederr.window.html`** needs about 10 s in a debug build, which is its time limit, in both modes. It will show up as a difference in any pair of runs. A longer limit for it in a debug build, or a look in a release build, would stop that.
4. **The runner that did not end** in one of nine runs: if part 2 sees it again, look at what the servoshell that was started again and again is waiting for, and at why the last six tests were never started.
5. **Part 2** itself (the whole suite) and the criteria of #86 that depend on it.

## How to repeat it

From the root of a checkout of the commit above, after `./mach build`. `$OUT` is a directory for results, and `$OUT/bin/servoshell` a copy of the binary.

```sh
# the list of test ids for --only (a few minutes; it starts no browser)
.venv/bin/python docs/design/boa-swap/measure/wpt_list_tests.py | grep '^/' > ids.txt

# does the option start content processes?
bash docs/design/process-split/wpt-multiprocess/investigate.sh

# one slice of a run, one process and then several (the second argument is the options of ./mach test-wpt)
bash docs/design/process-split/wpt-multiprocess/run_slice.sh single-1-p01 '' cookies webmessaging webstorage workers
bash docs/design/process-split/wpt-multiprocess/run_slice.sh multi-1-p01 '--binary-arg=--multiprocess' cookies webmessaging webstorage workers

# the comparison of four runs (a run in slices: give the logs of its slices separated by commas)
python3 docs/design/process-split/wpt-multiprocess/wpt_mode_diff.py --only ids.txt \
    pilot/logs/single-1.log.xz pilot/logs/single-2.log.xz pilot/logs/multi-1.log.xz pilot/logs/multi-2.log.xz
python3 docs/design/process-split/probe/wpt_compare.py --only ids.txt 'one process' pilot/logs/single-1.log.xz 'several processes' pilot/logs/multi-1.log.xz
```

`ids.txt` is not in the directory (4 MB); it holds the 63,968 ids of the default selection, as in the SpiderMonkey baselines. `./mach test-wpt` exits with 1 whenever a test has an unexpected result, which Servo's tree always has.

| File | What it is |
| --- | --- |
| [`run_slice.sh`](run_slice.sh) | one slice of a run: the tests, the sampler of content processes, the cut-down compressed log |
| [`slice_filter.py`](slice_filter.py) | cuts a raw log down to the test results and the panics |
| [`wpt_mode_diff.py`](wpt_mode_diff.py) | four runs against each other: directories, tests that differ in both pairs, noise, panics |
| [`investigate.sh`](investigate.sh) | the question of whether `--multiprocess` starts content processes |
| [`slices.txt`](slices.txt) | the slices of the whole suite |
| [`../probe/wpt_compare.py`](../probe/wpt_compare.py) | two runs against each other (it now reads several logs for a run, compressed logs, and `--only`) |

**Not measured:** the whole suite; a release build; any platform but Linux; a run with `--sandbox` (the test lockdown of #92), which the design note's section 6 asks for under issues 9 and 10 and which would be the next comparison.
