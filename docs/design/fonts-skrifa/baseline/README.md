<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The text web platform tests, with FreeType and with Skrifa

- **Date:** 10 and 11 December 2026
- **Issue:** [#102](https://github.com/Preckster/project-sisu/issues/102)
- **Builds on:** [the plan for replacing FreeType with Skrifa](../../fonts-skrifa.md), section 5 (level 3) and step 3, and the [SpiderMonkey baselines](../../boa-swap/baseline/README.md), whose way of counting and scripts this directory reuses

This directory holds what the text-related web platform tests do today with FreeType, the font backend on Linux, and what they do with the Skrifa backend (`--features skrifa_backend`, issues #101 and #104). Step 3 of the plan turns Skrifa on by default. Its pull request is to be compared with these files: a test that passes here must still pass there, or the pull request says which and why.

**In short.** Seven directories, 4,847 tests in the default selection (5,127 when the directories are named on the command line). With FreeType, **3,012 tests pass completely** (16,215 subtests, 11,231 of them pass), 6 time out and 1 crashes. With Skrifa the figures are the same: **no test passes with one backend and fails with the other.** Each configuration was run twice, and the only two tests whose result changed anywhere are tests that also changed between two runs of the same backend ([below](#what-differs-between-the-runs)).

## What was measured

Commit `222ebf5946e8537c4a981f617f190bdf31195ce9`, the tip of `dev` when the runs began (it includes the Skrifa backend's bitmap strikes and colour fonts, #104). Two **debug** builds of servoshell from that one checkout, made one after the other in the same tree:

| Build | Command | servoshell SHA-256 |
| --- | --- | --- |
| FreeType (the default) | `./mach build` | `918cf5e0775bd1419e76dafa1e3857d87284e1b7e827617d7a4480e1235b4e14` |
| Skrifa | `./mach build --features skrifa_backend` | `c030cc5816cd99eee7e8dc3b86f225e14d88f05b2bbed80df1bac7f75baaaf98` |

A copy of each binary was kept and given to `./mach test-wpt --binary`, because the team's builds share one tree and any other build replaces `target/debug/servoshell`. The two copies were told apart by what is in them: the Skrifa one contains the path `fonts/platform/skrifa/font.rs` (and `bitmap.rs`), the FreeType one contains no `platform/skrifa` path.

**The machine** is the one of the [SpiderMonkey baselines](../../boa-swap/baseline/README.md#web-platform-tests): a guest system that was allowed 8 cores, 12 GB of memory and 4 GB of swap, shared with other jobs that take turns, so the machine was not quiet. The test runner used 8 processes.

## What was run

`./mach test-wpt` with its defaults (`tests/wpt/include.ini`, test types `testharness`, `reftest`, `wdspec` and `crashtest`), with the seven directories of issue #102 named on the command line. Naming a directory also runs the tests under it that `include.ini` skips: here 280 tests, all of them in `css/css-inline`. The summaries leave those out (`--only`), so they count exactly the default selection, as the SpiderMonkey baselines do. [Without `--only`](#the-tests-that-include-ini-skips) they are 5,127 tests.

| Slice | Directories | Test ids | Time of one slice, with set-up |
| --- | --- | --- | --- |
| A | `css/css-text`, `css/css-text-decor`, `css/css-font-loading`, `css/WOFF2`, `css/css-inline` | 3,274 | 4 min 8 s to 4 min 19 s |
| B | `css/css-fonts`, `css/css-writing-modes` | 1,853 | 2 min 17 s to 2 min 30 s |

Each slice is its own `./mach test-wpt`, for example:

```sh
./mach test-wpt --processes 8 --binary KEPT/freetype/target/debug/servoshell --log-raw wpt-freetype-A.log \
    css/css-text css/css-text-decor css/css-font-loading css/WOFF2 css/css-inline
./mach test-wpt --processes 8 --binary KEPT/freetype/target/debug/servoshell --log-raw wpt-freetype-B.log \
    css/css-fonts css/css-writing-modes
```

and the same two with `KEPT/skrifa/...` in place of `KEPT/freetype/...`. They were run in this order: FreeType (run 1), Skrifa (run 1), FreeType (run 2), Skrifa (run 2). [`wpt-slices.txt`](wpt-slices.txt) has the times of the eight slices. The whole set is a little under 7 minutes of test time per run, so a single run holds the build system for no longer than one slice of the SpiderMonkey baselines did; most of the elapsed time of the eight slices (about 2 h 45 min, from the start of the first slice to the end of the last) was spent waiting for the lock behind other jobs.

## What the files say

| File | What it is |
| --- | --- |
| [`wpt-freetype.tsv`](wpt-freetype.tsv), [`wpt-freetype-run2.tsv`](wpt-freetype-run2.tsv) | FreeType, runs 1 and 2 |
| [`wpt-skrifa.tsv`](wpt-skrifa.tsv), [`wpt-skrifa-run2.tsv`](wpt-skrifa-run2.tsv) | Skrifa, runs 1 and 2 |

One line for each of the seven directories (`css/css-fonts`, not `css`: the summary script has a new option, `--depth 2`), then a line `TOTAL`. The columns are those of the [SpiderMonkey baselines](../../boa-swap/baseline/README.md#what-the-files-say): `tests`, `passed` (a reference test or crash test that reports `PASS`, or a script test whose harness reports `OK` and whose subtests all report `PASS`), `subtests`, `sub_passed`, `timeout`, `crash`, and `seconds` (the sum of the tests' own running times; the tests run in parallel, so this is not elapsed time). As there, "passed" means what the test reports now: it is **not** compared with `tests/wpt/meta`, so a test that Servo is known to fail counts as not passed.

## The totals

Run 1 of each backend (the figures of the `.tsv` files; run 2 is below).

| Directory | Tests | Passed, FreeType | Passed, Skrifa | Subtests passed, FreeType | Subtests passed, Skrifa |
| --- | --- | --- | --- | --- | --- |
| `css/WOFF2` | 298 | 292 | 292 | 0 of 0 | 0 of 0 |
| `css/css-font-loading` | 39 | 27 | 27 | 184 of 250 | 184 of 250 |
| `css/css-fonts` | 579 | 362 | 362 | 6,000 of 8,706 | 6,000 of 8,706 |
| `css/css-inline` | 172 | 96 | 96 | 338 of 611 | 338 of 611 |
| `css/css-text` | 2,089 | 1,456 | 1,456 | 3,510 of 4,853 | 3,510 of 4,853 |
| `css/css-text-decor` | 396 | 179 | 179 | 940 of 1,376 | 940 of 1,376 |
| `css/css-writing-modes` | 1,274 | 600 | 600 | 259 of 419 | 259 of 419 |
| **Total** | **4,847** | **3,012** | **3,012** | **11,231 of 16,215** | **11,231 of 16,215** |

Timeouts: 6 in both (`css/css-font-loading/font-face-reject.html`, `css/css-fonts/palette-values-rule-add.html`, `-add-2.html`, `-delete.html`, `-delete-2.html`, and `css/css-text/text-fit/selection-highlight-painting.html`). Crashes: 1 in both (`css/css-writing-modes/orthogonal-cell-rowspan-004.html`). The same six and the same one in all four runs, apart from the crash of run 2 below.

| | FreeType, run 1 | FreeType, run 2 | Skrifa, run 1 | Skrifa, run 2 |
| --- | --- | --- | --- | --- |
| Tests passed completely | 3,012 | 3,012 | 3,012 | 3,013 |
| Subtests passed | 11,231 | 11,231 | 11,231 | 11,231 |
| Tests that timed out | 6 | 6 | 6 | 6 |
| Tests that crashed | 1 | 2 | 1 | 1 |
| Time the tests ran (sum of the test's own times, s) | 1,690 | 1,675 | 1,678 | 1,698 |
| Time of the two slices, with set-up (s) | 401 | 398 | 390 | 396 |

## What differs between the runs

[`wpt_diff.py`](../../shaping-harfrust/measure/wpt_diff.py) of the shaping comparison compares two runs test by test and subtest by subtest, over all 5,127 ids that were run:

```sh
python3 docs/design/shaping-harfrust/measure/wpt_diff.py \
    --a freetype wpt-freetype-A.log wpt-freetype-B.log --b skrifa wpt-skrifa-A.log wpt-skrifa-B.log
```

| Compared | Tests that differ |
| --- | --- |
| FreeType run 1 with Skrifa run 1 | **0** |
| FreeType run 2 with Skrifa run 2 | 1: `css/css-font-loading/fontfaceset-worker-fontface-crash.html` is `CRASH` with FreeType, `PASS` with Skrifa |
| FreeType run 1 with FreeType run 2 (the noise of FreeType) | 2: the same test (`PASS`, then `CRASH`), and `css/css-fonts/font-feature-settings-descriptor-01.html` (`FAIL`, then `PASS`) |
| Skrifa run 1 with Skrifa run 2 (the noise of Skrifa) | 1: `css/css-fonts/font-feature-settings-descriptor-01.html` (`FAIL`, then `PASS`) |

So **in the two pairings of runs with the same number, no test passes with FreeType and fails with Skrifa**, and the one test that differs in run 2 fails with FreeType. Both tests that moved at all also moved between two runs of the same backend, so they are noise of the test setup and not an effect of the backend:

- `font-feature-settings-descriptor-01.html` failed in run 1 of both backends and passed in run 2 of both. It follows the run and not the backend; why was not looked into.
- `fontfaceset-worker-fontface-crash.html` crashed once in four runs, with FreeType in run 2. It is a test about a crash in a worker's `FontFaceSet`; it passed in the other three. One crash does not say that FreeType is the cause.

**What this says for step 3.** The Skrifa backend as it is now (advances, boxes and measurements of step 1, bitmap strikes and colour fonts of step 2) changes the outcome of no test of these directories that was not already changing from run to run. The figures cover 4,847 tests, of which 3,012 pass; they say nothing about the other 1,835, which do not pass completely under either backend (why was not looked into). **Not measured:** the pixels. These tests report pass or fail only, and a reference test whose two sides are both drawn with the same small error passes. The byte-for-byte comparison of rendered pages (level 2 of the plan's section 5) is the check for that.

## The tests that `include.ini` skips

Without `--only`, all that was run is counted: 5,127 tests, 3,058 passing completely under FreeType (16,473 subtests, 11,298 passing), 6 timeouts, 1 crash. The difference from the default selection is `css/css-inline`: 452 tests, 142 passing, against 172 and 96. FreeType and Skrifa agree on these too (the 0 differences above are over all 5,127).

## The raw logs

The raw logs are 8 files of JSON lines, 14 to 24 MB each, 153 MB together: `--log-raw` of the two slices of the four runs. They are not in the repository. Compressed together with `xz -9` they are 2.7 MB. They are not attached to the ticket, because the ticket's tools take an attachment only as text inside the message, and 3.6 MB of it does not fit; the `.tsv` files and the tables above are what they say, and the runs can be repeated in 7 minutes each. SHA-256 of the archive: `06e834efb641406cf1525f55ce38667652ba0c5f0fe6fb7490a47cdb8f4ba192`.

## How to repeat a run

From the root of a checkout of the commit above, after the two builds (see [building.md](../../../building.md)), with the binaries copied somewhere safe (`KEPT/freetype/target/debug/servoshell` and `KEPT/skrifa/target/debug/servoshell`, each with a link `KEPT/NAME/resources` to the checkout's `resources`):

```sh
# the ids of the default selection, for --only (a few minutes; it starts no browser)
.venv/bin/python docs/design/boa-swap/measure/wpt_list_tests.py | grep '^/' > ids.txt

# the two slices of one backend
./mach test-wpt --processes 8 --binary KEPT/freetype/target/debug/servoshell --log-raw ft-A.log \
    css/css-text css/css-text-decor css/css-font-loading css/WOFF2 css/css-inline
./mach test-wpt --processes 8 --binary KEPT/freetype/target/debug/servoshell --log-raw ft-B.log \
    css/css-fonts css/css-writing-modes

# the summary
python3 docs/design/boa-swap/measure/wpt_summary.py --depth 2 --only ids.txt ft-A.log ft-B.log > summary-freetype.tsv

# the comparison of two backends (here with sk-A.log and sk-B.log from the Skrifa binary)
python3 docs/design/shaping-harfrust/measure/wpt_diff.py --a freetype ft-A.log ft-B.log --b skrifa sk-A.log sk-B.log
```

`./mach test-wpt` exits with 1 whenever any test has an unexpected result, which Servo's tree always has; that is not an error of the run. For step 3, run the same four commands on the commit that turns Skrifa on, with a build that has the feature on by default and compare `TOTAL` and the output of `wpt_diff.py` with the FreeType columns here. A different number of processes, a release build or another machine moves the timeouts.

**Not measured:** the noise beyond two runs of each backend (the two tests above moved in two runs; a third and fourth run would show whether more do); a release build; any platform but Linux; the pixels (above).

## Step 3: the same slices with Skrifa as the default

- **Date:** 11 December 2026
- **Issue:** [#105](https://github.com/Preckster/project-sisu/issues/105), the pull request that turns `skrifa_backend` on by default on Linux

**In short.** With Skrifa as the default, **no test that passed in the baseline fails**, apart from one that crashes at random with either backend. Of 4,847 tests, 3,011 and 3,013 pass completely in the two runs (the baseline: 3,012 with FreeType, 3,012 and 3,013 with Skrifa). Every difference from the baseline is a test that also changes from run to run with the same binary.

**What was measured.** Commit `7a9a5cbecedd0aabe82d6616a2f4d649327124dc`, which has the code of the pull request that the two builds below use (the later commits of the branch change documents, and add the feature to the C API and to `preck-shell`, which servoshell does not use), on `dev` at `181627de`. Two debug builds of servoshell made from it, one after the other in the same tree, and kept as in the baseline:

| Build | Command | servoshell SHA-256 |
| --- | --- | --- |
| Skrifa, the new default | `./mach build` | `5bea3af6d36194d6a0afe54cae622075dca27e0ef1c3452c56ce5ded44137011` |
| FreeType, the fall-back | `./mach build --features freetype_backend` | `85ffa53edd195df98e9b3dfb9c20f8c61938bfd3da1453d26bc990b7d0c849ab` |

The Skrifa one contains the path `fonts/platform/skrifa/font.rs`; the FreeType one does not (the module is compiled, but nothing uses it). The slices, the number of processes and the machine are those of the baseline; the slices ran one after the other with other jobs taking the lock between them, in this order: Skrifa run 1, FreeType (fall-back), Skrifa run 2 ([`wpt-slices.txt`](wpt-slices.txt) has the times).

| File | What it is |
| --- | --- |
| [`wpt-skrifa-default.tsv`](wpt-skrifa-default.tsv), [`wpt-skrifa-default-run2.tsv`](wpt-skrifa-default-run2.tsv) | The default build, runs 1 and 2 |
| [`wpt-freetype-fallback.tsv`](wpt-freetype-fallback.tsv) | The build with `--features freetype_backend`, run 1, same commit |
| [`wpt-step3-repeats.txt`](wpt-step3-repeats.txt) | The three tests that moved, ten runs of each with each binary |

**The totals.**

| | FreeType, baseline run 1 | Skrifa, baseline run 1 | Skrifa default, run 1 | Skrifa default, run 2 | FreeType fall-back, same commit |
| --- | --- | --- | --- | --- | --- |
| Tests passed completely | 3,012 | 3,012 | 3,011 | 3,013 | 3,013 |
| Subtests passed | 11,231 | 11,231 | 11,230 | 11,231 | 11,231 |
| Tests that timed out | 6 | 6 | 6 | 6 | 6 |
| Tests that crashed | 1 | 1 | 2 | 1 | 1 |

The six timeouts are the same six tests as in the baseline, in every run. The crash that is in every run is `css/css-writing-modes/orthogonal-cell-rowspan-004.html`; the second crash of run 1 is the test below.

**What differs.** `wpt_diff.py`, over all 5,127 ids, as in the baseline:

| Compared | Tests that differ |
| --- | --- |
| Baseline FreeType run 1 with Skrifa default run 1 | 2: `css-font-loading/fontfaceset-worker-fontface-crash.html` (`PASS`, then `CRASH`), and one subtest of `css-fonts/variations/at-font-face-font-matching.html` (`Matching font-stretch: '110%' should prefer '105%' over '100%'`, `PASS`, then `FAIL`; the test as a whole never passed completely, because its seven `font-style: oblique` subtests fail in every run) |
| Baseline FreeType run 2 with Skrifa default run 2 | 1: `fontfaceset-worker-fontface-crash.html` (`CRASH`, then `PASS`) |
| Baseline Skrifa run 2 with Skrifa default run 2 | **0** |
| Skrifa default run 1 with run 2 (the noise of the new build) | 3: the two tests above, and `css-fonts/font-feature-settings-descriptor-01.html` (`FAIL`, then `PASS`, the test that also moved between the baseline runs) |
| Same commit, FreeType fall-back with Skrifa default, run 1 each | 3: the same three |

**Whether the three are noise.** [`wpt-step3-repeats.txt`](wpt-step3-repeats.txt): each of the three tests, ten times, with each binary, in one `./mach test-wpt --repeat 10`. The crash test passed 10 of 10 with Skrifa and crashed once in 10 with FreeType (it crashed once in four baseline runs, with FreeType). The font-stretch subtest passed 10 of 10 with both. `font-feature-settings-descriptor-01.html` failed once in 10 with Skrifa and never with FreeType in these ten runs, and failed in run 1 of both backends in the baseline and passed in run 2 of both, so it follows the run and not the backend (why was not looked into, as in the baseline). So no test has been seen to fail with Skrifa that does not also fail, in some run, with the same binary or with FreeType. **Not shown:** that the three tests have the same chance of failing with both backends; ten runs cannot show a difference between one in ten and none in ten.

**What else was run with the new default.** `cargo test -p servo-fonts` (the four tests of `font_context.rs` and the one of `font_template.rs`, with the Skrifa backend, because the crate's dev-dependency turns it on) and `cargo test -p preck-fonts-check` (nine tests, the comparison of the two backends on the test fonts, the variable font and the bitmap fonts): all pass. The page of section 5 of the plan (`preck/fonts-check/render-text-page.py`) rendered with the default build and with the fall-back build gives **the same file, byte for byte** (220,160 bytes, SHA-256 `229dae80f8a38a3b5bda8021a60328b12cd38f417e2d528a47effe54c94a243b`; `preck-fonts-check diff`: `0 of 512000 pixels differ`), and the title of the page says that all four font families loaded.

**The raw logs** are not in the repository: the six slices and the two repeat runs, 117 MB; compressed together with `xz -9` 2.1 MB, SHA-256 `648a39b1b8c68449ede207403b7ffe455e7405ad58a31e7945f85ec68f19d3da`. A first attempt at run 1 of the Skrifa build stopped after 962 of 3,274 tests of slice A, when its test runner's workers died (`FileNotFoundError` in `multiprocessing`; the container's `/dev/shm` had been recreated a few minutes after the run began, by something that was not looked into); it was stopped and run again from the start, and its log was overwritten.
