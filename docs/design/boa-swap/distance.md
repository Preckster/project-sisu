<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# How far it is to the switch

- **Issue:** [#1817](https://github.com/preck-dev/project-sisu/issues/1817)
- **Belongs to:** [milestones 6 to 10 as issues](milestone-6.md); the gate is in [the plan](../boa-swap.md), section 5, milestone 10
- **Date:** 26 December 2026. Unless a row says otherwise, both builds of `dev` at `fbfedb3397`, on Linux, on GitHub's machines

## In brief

| Question | Answer |
| --- | --- |
| Could Boa be switched on today? | **No.** Modules, structured cloning, workers and WebAssembly are missing, and pages use them. |
| Which parts are nearly there? | **6a and 6b:** their five directories pass 91 to 100 % of what SpiderMonkey's build passes, above the 90 % that the plan asks of the milestone. |
| Which are far away? | 6c (modules) passes 0.6 to 6.5 %, 6d (structured cloning) 0 to 46 %, 7 (`workers/`) 4 %, 8 (`wasm/`) 0.3 and 2.5 %. 6e (windows across origins) is between, at 18 to 73 %. |
| Is it many faults or few? | **Few.** Of the 5,384 missing subtests, 4,663 (86 %) name one of five missing parts: WebAssembly, structured cloning, workers, modules, the window of another origin. |
| What helps the most? | **Structured cloning (6d-1):** 1,465 subtests name it, about 255 of 6e's wait for it too, and no test in a worker can report without it. |
| Does Boa's build crash more? | Not in these directories: no test ends as `CRASH` on it. |
| And speed? | @@SPEED@@ |

## 1. The gate, line by line

| The gate asks | Today | Met? | What closes it |
| --- | --- | --- | --- |
| In every directory at least 95 % of the subtests that SpiderMonkey's build passes | Measured for the directories of milestones 5 to 8 only (section 2) | **No** | Milestones 6 to 8, then the whole run (10-3) |
| No test crashes that does not crash on the baseline | In the directories of section 2: none | **So far** | The whole run (10-3) |
| Real pages load, scroll and navigate; a first slice of the target sites on both builds | No target site was ever loaded on Boa's build, and the browser window cannot be built on it | **Not measured** | 10-1 and 10-2 |
| The kernels take no more than 3 times SpiderMonkey without compilers | @@KERNELS_LINE@@ | @@KERNELS_MET@@ | @@KERNELS_CLOSE@@ |
| The content process loads pages under the ban on new machine code | On Linux the build-check page does, in CI. On Windows it was not tried | **In part** | 10-4 |
| No "not yet ported" mark is left | 12 in the scripting crates and the stand-in, 10 in `script_bindings` and the generator's output | **No** | Milestones 6 and 7. The missing `WebAssembly` object has no mark, so a count of 0 would not show it |

Met before and not measured again here: the reference tests without script have the same status on both builds, [21,065 of 21,065](reftests-on-boa.md).

## 2. The web platform tests

Subtests that pass on SpiderMonkey's build, and how many of those pass on Boa's, compared by name. The share is rounded down.

| Part | Directory | Tests | SpiderMonkey | Of those on Boa | Share |
| --- | --- | ---: | ---: | ---: | ---: |
| 5 | `console/`, `dom/`, `html/dom/`, `html/webappapis/timers/` | 1,291 | 130,512 | 130,404 | 92 to 99.9 % ([at `afd87562`](milestone-5-check.md)) |
| 6a | `encoding/` | 1,272 | 1,139,733 | 1,139,721 | **99.99 %** |
| 6a | `FileAPI/` | 74 | 894 | 841 | **94.07 %** |
| 6a | `fetch/api/body/` | 3 | 37 | 37 | **100 %** |
| 6b | `streams/` | 103 | 1,439 | 1,320 | **91.73 %** |
| 6b | `fetch/api/response/` | 33 | 286 | 271 | **94.75 %** |
| 6c | `the-script-element/module/` | 116 | 356 | 23 | 6.46 % |
| 6c | `the-script-element/json-module/` | 18 | 165 | 1 | 0.60 % |
| 6c | `the-script-element/css-module/` | 18 | 60 | 1 | 1.66 % |
| 6c | `import-maps/` | 59 | 394 | 13 | 3.29 % |
| 6d | `html/infrastructure/safe-passing-of-structured-data/` | 33 | 404 | 9 | 2.22 % |
| 6d | `html/webappapis/structured-clone/` | 3 | 155 | 0 | 0 % |
| 6d | `webmessaging/` | 144 | 221 | 34 | 15.38 % |
| 6d | `IndexedDB/` | 240 | 1,224 | 567 | 46.32 % |
| 6e | `html/browsers/the-window-object/` | 104 | 576 | 304 | 52.77 % |
| 6e | `html/browsers/origin/cross-origin-objects/` | 19 | 131 | 23 | 17.55 % |
| 6e | `html/browsers/windows/` | 55 | 88 | 64 | 72.72 % |
| 7 | `workers/` | 263 | 990 | 42 | 4.24 % |
| 8 | `wasm/jsapi/` | 170 | 1,230 | 4 | 0.32 % |
| 8 | `wasm/webapi/` | 42 | 283 | 7 | 2.47 % |

**Worker variants are not in the table.** They are the same tests run again in a worker, and no worker starts on Boa, so none of them passes. In the directories of 6a to 8, SpiderMonkey's build passes 24,209 subtests in them. They count from milestone 7 on.

**Crashes:** none on Boa's build in these directories. Four tests crash on SpiderMonkey's build and not on Boa's.

### What is missing, by cause

Subtests that pass on SpiderMonkey's build only, without worker variants. A part that is missing on Boa is one cause, however a test shows it.

| Part | Missing | The causes |
| --- | ---: | --- |
| 6a | 65 | 37 another origin's window (`6e`), 16 structured cloning (`6d`), 5 workers (`7`), 4 a `RangeError` in one test, 2 time out, 1 other. **None of them is about buffers** |
| 6b | 134 | 94 structured cloning (`6d`), 23 not run in one test, 6 workers (`7`), 5 "not a callable function" in one test, 4 `WebAssembly` (`8`), 2 time out |
| 6c | 937 | 479 a module script is refused, 250 `import()` is refused, 90 structured cloning (`6d`), 43 not run, 12 workers (`7`); 63 fail in ways to look at once modules run |
| 6d | 1,394 | 1,256 structured cloning, 43 in one test of `IndexedDB/` that ends early, 35 workers (`7`), 24 not run, 12 another origin's window (`6e`), 11 time out, 13 others |
| 6e | 404 | 97 another origin's window, 273 in tests that time out or are not run, 34 others. **About 255 of the 273 are in tests whose windows report by message, so they wait for `6d` and not for `6e`** (counted by what the tests' sources use) |
| 7 | 948 | 852 no worker starts, 72 not run, 16 time out, 4 another origin's window (`6e`), 3 structured cloning (`6d`), 1 other |
| 8 | 1,502 | 1,405 `WebAssembly` is not defined, 71 follow from it in two tests, 26 others |

## 3. The kernels

@@KERNELS@@

## 4. What this does not say

1. **Nothing about the other directories.** The gate covers all that the baseline has. The whole run on both builds is issue 10-3 ([`measure/whole_run.sh`](measure/whole_run.sh)); how many tests elsewhere wait for the same causes is not known before it.
2. **Nothing about pages.** A share of a test directory does not say whether a site works. Issue 10-2 looks at the sites.
3. **Linux only.** What CI runs on Windows is in [milestone 5's check](milestone-5-check.md), section 6.
4. **One run of each build.** How much two runs of the same build differ was not measured. Tests that time out can differ from run to run.
5. **The baseline is SpiderMonkey's default build,** not the one with its compilers off that the plan names, because the latter runs no WebAssembly ([milestones 6 to 10](milestone-6.md), section 7, point 2). In the plan's own measurement the two differ almost only in `wasm/`.

## 5. How to repeat it

[`measure/distance.sh`](measure/distance.sh) makes all of it, as a job by hand in four parts ([Jobs by hand](../../checks/jobs-by-hand.md)) or part by part on your own machine:

```sh
for part in 1 2 3 4; do mkdir -p /tmp/out/$part; JOB_PART=$part JOB_RESULTS=/tmp/out/$part docs/design/boa-swap/measure/distance.sh; done
python3 docs/design/boa-swap/measure/wpt_both_builds.py --sm /tmp/out/1/sm.log.gz \
    --boa /tmp/out/2/boa-first.log.gz /tmp/out/3/boa-second.log.gz --causes 25 --directory encoding FileAPI fetch/api/body
```

`--directory` chooses the rows, and the causes are those of the chosen directories. `--least 95` ends with an error if one is below 95 %. `--every-directory` takes all top directories, for the whole run.

The figures above come from three jobs, because the owners of 6a and 6b had begun theirs: [6a](https://github.com/preck-dev/project-sisu/actions/runs/51887682499), [6b](https://github.com/preck-dev/project-sisu/actions/runs/51887690096), and [the rest](https://github.com/preck-dev/project-sisu/actions/runs/51888124697), whose script had the directories of 6c to 8 only. `distance.sh` as it is here, with 6a and 6b in it, was not run in one piece. All are debug builds with four test processes, except the kernels, which are release builds.
