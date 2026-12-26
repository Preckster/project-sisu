<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The whole run of the web platform tests on both builds

- **Issue:** part of [#1817](https://github.com/preck-dev/project-sisu/issues/1817); 10-3 of [milestones 6 to 10](milestone-6.md)
- **Date:** 26 December 2026, both builds of `dev` at `de77a2ec`, on Linux, on GitHub's machines ([the run](https://github.com/preck-dev/project-sisu/actions/runs/51896766416))
- **Belongs to:** [how far it is to the switch](distance.md), section 1, the first two lines of the gate

**The run is older than the first part of structured cloning (#1836) and the first dedicated workers (#1847).** Both are on `dev` since, so today's figures should be better. How much was not measured.

## 1. In brief

| Question | Answer |
| --- | --- |
| How many directories have the gate's 95 %? | **53 of 96.** 43 are below. A directory with fewer than 100 subtests may lack five ([milestones 6 to 10](milestone-6.md), section 7, point 4). |
| How much passes in all? | 1,791,283 of the 2,016,713 subtests that pass on SpiderMonkey's build, 88.82 %. Without `wasm/` it is 98.11 %. |
| Why are the 43 below? | **The parts that are missing already have issues:** structured cloning, workers, modules, windows of another origin, WebAssembly. If the tests that wait for them passed, all 43 would be at 95 % or more. |
| Does a directory need an issue of its own? | **No.** Two smaller things have none yet: the base64 methods of `Uint8Array`, and tests in which Boa's build is too slow or stops answering (section 3). |
| Does a test crash on Boa only? | **Yes, 5** (section 3). 32 more crash on both builds, and 12 on SpiderMonkey's only. |

Worker variants are not in these figures. SpiderMonkey's build passes 79,835 subtests in 3,880 of them, and Boa's none, because no worker started on it. They count from milestone 7 on.

## 2. The directories below 95 %

Subtests that pass on SpiderMonkey's build, how many of those pass on Boa's, and what the missing ones wait for. The numbers are those of the milestones: 6a buffers, 6c modules, 6d structured cloning, 6e windows of another origin, 7 workers, 8 WebAssembly.

| Directory | SpiderMonkey | Of those on Boa | Share | Missing | Waiting for |
| --- | ---: | ---: | ---: | ---: | --- |
| `wasm/` | 191,016 | 11 | 0.00 % | 191,005 | 8: 191,003, 6d: 1, 6c: 1 |
| `referrer-policy/` | 8,736 | 920 | 10.53 % | 7,816 | 6d: 6,056, 6e: 710, 7: 674, 6c: 354, 6d or 6e: 22 |
| `content-security-policy/` | 3,304 | 2,068 | 62.59 % | 1,236 | 7: 825, 6d: 283, base64: 65, 8: 31, 6e: 14, 6c: 9, 6d or 6e: 6, not known: 2, others: 1 |
| `workers/` | 990 | 42 | 4.24 % | 948 | 7: 891, 6d: 53, 6e: 4 |
| `trusted-types/` | 3,571 | 2,650 | 74.20 % | 921 | 6c: 617, 7: 182, 6d: 115, others: 5, 6d or 6e: 1, base64: 1 |
| `fetch/` | 5,267 | 4,370 | 82.96 % | 897 | 6d: 490, 6c: 196, 7: 84, not known: 78, 6e: 23, 6d or 6e: 20, too slow: 6 |
| `touch-events/` | 923 | 124 | 13.43 % | 799 | 6d: 799 |
| `cookies/` | 1,037 | 257 | 24.78 % | 780 | 6d: 777, 6e: 3 |
| `IndexedDB/` | 1,224 | 567 | 46.32 % | 657 | 6d: 644, 7: 8, 6e: 4, 6d or 6e: 1 |
| `mixed-content/` | 2,033 | 1,512 | 74.37 % | 521 | 6d: 271, 7: 228, 6c: 20, 6d or 6e: 2 |
| `pointerevents/` | 1,137 | 692 | 60.86 % | 445 | 6d: 445 |
| `import-maps/` | 394 | 13 | 3.29 % | 381 | 6c: 314, 6d: 66, 7: 1 |
| `upgrade-insecure-requests/` | 713 | 400 | 56.10 % | 313 | 7: 242, 6d: 54, 6e: 15, 6d or 6e: 2 |
| `preload/` | 897 | 651 | 72.57 % | 246 | 6d: 195, 6c: 48, 6d or 6e: 2, not known: 1 |
| `webmessaging/` | 221 | 34 | 15.38 % | 187 | 6d: 150, 6e: 18, 7: 15, 6d or 6e: 4 |
| `streams/` | 1,439 | 1,320 | 91.73 % | 119 | 6d: 104, 7: 6, 6a: 5, 8: 4 |
| `domparsing/` | 933 | 843 | 90.35 % | 90 | 6d: 90 |
| `acid/` | 88 | 0 | 0.00 % | 88 | 6d: 88 |
| `fullscreen/` | 223 | 135 | 60.53 % | 88 | 6d: 88 |
| `close-watcher/` | 100 | 19 | 19.00 % | 81 | 6d: 80, 6e: 1 |
| `xhr/` | 1,506 | 1,429 | 94.88 % | 77 | 7: 44, 6d: 25, 6d or 6e: 5, 6e: 3 |
| `secure-contexts/` | 80 | 6 | 7.50 % | 74 | 6d: 36, 7: 23, 6d or 6e: 11, 6e: 4 |
| `uievents/` | 251 | 185 | 73.70 % | 66 | 6d: 66 |
| `cookiestore/` | 327 | 273 | 83.48 % | 54 | 6d: 25, 7: 20, 6e: 9 |
| `screen-wake-lock/` | 56 | 2 | 3.57 % | 54 | 6d: 54 |
| `FileAPI/` | 894 | 841 | 94.07 % | 53 | 6e: 38, 6d: 6, 7: 5, 6a: 4 |
| `cors/` | 387 | 340 | 87.85 % | 47 | 6e: 46, 6d: 1 |
| `x-frame-options/` | 156 | 111 | 71.15 % | 45 | 6d: 24, 6e: 18, 7: 3 |
| `infrastructure/` | 153 | 115 | 75.16 % | 38 | 6d: 35, 6e: 2, not known: 1 |
| `encoding-detection/` | 72 | 42 | 58.33 % | 30 | 6d: 30 |
| `clipboard-apis/` | 116 | 87 | 75.00 % | 29 | 6d: 29 |
| `intersection-observer/` | 334 | 305 | 91.31 % | 29 | 6d: 14, 6d or 6e: 11, 6e: 4 |
| `notifications/` | 96 | 72 | 75.00 % | 24 | 6d: 23, 7: 1 |
| `focus/` | 30 | 7 | 23.33 % | 23 | 6d: 15, 6d or 6e: 5, 6e: 3 |
| `subresource-integrity/` | 262 | 240 | 91.60 % | 22 | 6d: 22 |
| `largest-contentful-paint/` | 111 | 90 | 81.08 % | 21 | 6d: 20, 7: 1 |
| `eventsource/` | 108 | 88 | 81.48 % | 20 | 7: 20 |
| `old-tests/` | 34 | 14 | 41.17 % | 20 | 6d: 20 |
| `inert/` | 74 | 59 | 79.72 % | 15 | 6d: 15 |
| `resource-timing/` | 237 | 223 | 94.09 % | 14 | 6d: 10, 7: 4 |
| `geolocation/` | 105 | 93 | 88.57 % | 12 | 6d: 12 |
| `permissions/` | 82 | 75 | 91.46 % | 7 | 6d: 6, 7: 1 |
| `paint-timing/` | 71 | 65 | 91.54 % | 6 | 6d: 5, others: 1 |

**How sure the last column is.** `wasm/` aside, 17,393 subtests are missing in these directories:

| Subtests | How the cause was found |
| ---: | --- |
| 13,487 | The test's own messages name the missing part |
| 3,736 | The browser's output during the test names it, or the kind of test and its source show what it uses (a worker, a message from a frame). Another fault may hide behind it |
| 88 | A cause of its own: 66 base64, 9 buffers (6a), 6 too slow, 7 others (the file and the column in a report of the content security policy, how a built-in function is written as text, one time of a first paint) |
| 82 | Not known. 78 of them are in five tests of `fetch/` that open a window |

The gate counts top directories. Inside those that meet it there are parts far below, for the same reasons: `html/` has 95.51 %, and `html/browsers/` in it 58.77 %.

## 3. What has no issue yet, and the crashes

**The base64 methods of `Uint8Array`.** `toBase64` is not in our Boa, and neither are `fromBase64`, `toHex` and `fromHex`. 66 subtests fail in tests that call `toBase64`, 65 of them in `content-security-policy/`. A page that uses it gets `TypeError: not a callable function`.

**The five tests that end as `CRASH` on Boa only:**

| Test | What happens |
| --- | --- |
| `preload/modulepreload.html` | A panic in `Document::asap_script_loaded`, the one of [#1866](https://github.com/preck-dev/project-sisu/issues/1866) |
| `_webgl/conformance/glsl/misc/shader-uniform-packing-restrictions.html` | No answer after 72 seconds. SpiderMonkey's build needs 45, so it may only be slow |
| `_webgl/conformance/rendering/multisample-corruption.html` | No answer after 22 seconds; 3 on SpiderMonkey's build |
| `_webgl/conformance2/rendering/vertex-id-large-count.html` | No answer after 22 seconds; 1.3 on SpiderMonkey's build |
| `html/browsers/sandboxing/sandbox-inherited-from-required-csp.html` | No answer after 22 seconds; 0.4 on SpiderMonkey's build. Its frames are refused structured cloning and the window of another origin first |

In the last four nothing panicked: the test runner writes `CRASH` when the browser does not answer it at the end of the time.

**Tests that run out of time** on Boa and not on SpiderMonkey, with no missing part in their output: the three `big-*-body` tests of `fetch/content-encoding/` (6 subtests; about 2 seconds on SpiderMonkey's build, over 15 on Boa's), and six tests of `_webgl/` (331 subtests; two of the six lose none). Whether they are slow or stand still was not looked at.

## 4. What this does not say

1. **One run of each build.** Tests that time out can differ from run to run, and the four without an answer were not repeated.
2. **A test that gets its missing part may fail for another reason afterwards.** Only the next run shows it.
3. **Reference tests without script are left out.** They have the same status on both builds ([`reftests-on-boa.md`](reftests-on-boa.md)).
4. **Linux only,** and debug builds, in which Boa itself is optimised.

## 5. How to repeat it

[`measure/whole_run.sh`](measure/whole_run.sh) is a job by hand in four parts ([Jobs by hand](../../checks/jobs-by-hand.md)). SpiderMonkey's two parts took up to 2 hours and 12 minutes, Boa's 3 hours and 29 minutes. Then, with the logs of all parts:

```sh
python3 docs/design/boa-swap/measure/wpt_both_builds.py --sm sm-*.log.gz --boa boa-*.log.gz \
    --every-directory --least 95 --causes 45
```

It prints the shares, the crashes, and the causes that the messages name. The causes in the browser's output and in the tests' sources were looked up beside it.
