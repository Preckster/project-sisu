<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The build cache: figures and measurements

History: figures of issues #403 and #592, as they were written then. How the cache works now is in ["The build cache"](../build-cache.md#the-build-cache).

## The figures of issue #403

Median of five runs of each job, on pull requests with a small change, before and after. **Before:** the five last pull request runs on 17 December, before this change. **After:** five runs of the changed workflows on a branch of this issue. Each run is one base commit plus one small change to a source file, a different one each time (see the second table): the five were pushed in turn, each read the cache that the base commit had saved, the way a pull request reads the cache of `dev`, and wrote nothing (the save steps were skipped, as they are for a pull request). Only runs that passed with every step run (or skipped by the step's own condition: the saves, and on Windows the publish steps that only a push to `dev` runs) are counted. The issue's own figures, from the last 50 runs, are 47 minutes (90th percentile 62) for Linux and 39 (47) for Windows.

| Job time, minutes | Linux | Windows |
| --- | --- | --- |
| Before: the five runs | 67.2, 50.2, 47.5, 65.5, 55.7 | 36.6, 44.7, 51.3, 43.2, 43.3 |
| **Before: median** | **55.7** | **43.3** |
| No cache (the first runs; the base commit's run also saved) | 65.9, 63.0, 69.8 | 39.7, 58.1 |
| After: the five runs | 25.8, 27.3, 30.8, 27.8, 27.2 | 23.7, 30.7, 27.3, 23.4, 22.9 |
| **After: median** | **27.3** | **23.7** |

The five changes of the "after" runs, and what each cost (job minutes and the share of the Rust compiles that hit the cache, from `sccache --show-stats` in each run):

| Small change | Linux | Windows |
| --- | --- | --- |
| A warning of `preck-process` (a library of the window and the broker) | 25.8, 98.22% | 23.7, 98.91% |
| A debug message in `script` (the largest crate) | 27.3, 98.76% | 30.7, 99.15% |
| A typo in a debug message of `net` | 30.8, 99.16% | 27.3, 99.03% |
| A debug message in `layout` | 27.8, 99.50% | 23.4, 99.40% |
| The message of an assertion in a test of `preck-blocker` | 27.2, 98.76% | 22.9, 99.88% |

An earlier set of runs on empty commits (no change to any source file, the best case for a compiler cache) gave the same medians, 27.3 and 23.7, but with failed runs among them, so it is not the figure used. With a real change the slowest run of each job is 5 to 8 minutes slower than the fastest (Linux 25.8 to 30.8, Windows 22.9 to 30.7): the runners differ (the `./mach bootstrap` step alone took 2.2 to 10.5 minutes on Linux before), and the time of a run depends a little on how many crates sit above the one that changed. All ten runs passed. One Windows run (the test of the preck-blocker message) stopped for 28 minutes in the step `preck-shell --check-place`, which had no time limit of its own then (the job's is 150 minutes); it was cancelled and the run was repeated on the same commit and the same cache, and the repeat (22.9) is the figure.

Where the time went, in one run of each (minutes; the steps that are not listed are the same before and after; the "after" run is the median run of the five):

| Step | Linux before | Linux after | Windows before | Windows after |
| --- | --- | --- | --- | --- |
| Make room on the disk (new) | | 2.2 | | |
| Restore the cache (new; only a push to `dev` saves) | | 1.4 | | 0.7 |
| `./mach bootstrap`, or `.\mach fetch` and GStreamer | 2.3 | 3.1 | 3.1 | 2.7 |
| Build | 6.7 | 3.4 | 12.1 | 2.6 |
| Build the browser window | 2.7 | 2.0 | 5.7 | 1.5 |
| `./mach test-unit` | 4.9 | 4.0 | 11.4 | 7.6 |
| Tests with SpiderMonkey (`cargo test`, two steps) | 17.4 | 3.2 | | |
| The rest | 10.7 | 8.0 | 13.0 | 8.6 |
| **Job** | **44.7** | **27.3** | **45.3** | **23.7** |

The test steps that remain are linking the test programs and running the tests, which no compiler cache can take away. On Windows the `./mach test-unit` step is still 7.6 minutes.

**The cache size, measured.** After the first run of each job the folder was 4.5 GB (Linux, 4,330 compiles stored) and 3.0 GB (Windows, 2,520). Left to grow, the Linux folder was 5.7 GB and the Windows folder 4.6 GB after four runs, with entries in them that nothing asks for any more; hence the two limits of that time, 5 GiB on Linux and 3500 MiB on Windows. With the limits, the caches that the runs wrote were 5.3 GB (Linux) and 3.5 GB (Windows). GitHub removes caches over the 10 GB lazily, the least recently used first, so the total can stand above 10 GB for a while after a push. Which cache it keeps is its choice, hence the deleting of older caches (see ["The build cache"](../build-cache.md#the-build-cache)).

**Left for later.** `./mach bootstrap` (the system packages, 2 to 10 minutes) could be cached; it was left out because `apt` packages need root to restore and the gain varies with the runner. The `Clippy` job (8 minutes) compiles the same crates with other flags, which `sccache` cannot share; it was left out of this issue's scope, which names the two build jobs.

## The caches in real runs (issue #592)

This section and the trial figures below are from the time of the shared cache.

Read from the runs of `dev` and of pull requests from 22 December 2026, 05:35, to 23 December, 11:30 (all times here are UTC), and their job logs. No run was started for this.

**Waiting runs of `dev`.** Each of the three workflows had 49 pushes, several times three within ten minutes (for example at 10:38, 10:43 and 10:46 on 23 December). No two runs of one workflow had jobs at the same time. Three runs of one workflow were unfinished at once only for up to 3 seconds, while GitHub cancelled the waiting run that a new push had replaced.

**The caches after three pushes.** For each system, the last three pushes before 11:30 that saved a cache each ended with the older cache deleted. At 11:30 `dev` had one Linux cache (5,255,155,838 bytes) and one Windows cache (3,563,048,484 bytes), each the newest saved. With the small caches of [code scanning](../code-scanning.md#code-scanning) the repository held 9.15 billion bytes in caches; GitHub's limit is 10 GB.

**We can be left without a cache, and were.** A run does not say when GitHub removes a cache, so the causes below are read from the order of events.

| System | No cache | Jobs that found none | What came before |
| --- | --- | --- | --- |
| Linux | 22 December, from between 09:33 and 09:39 until 12:58 | 96, in 22 runs | A new Linux cache was saved at 09:28 and a new Windows cache at 09:35, while the older ones were still there: the jobs that delete them waited for a runner. By 09:39 both Linux caches were gone, the one saved 11 minutes before included. |
| Windows | 23 December, until 04:01 (found missing at 03:06; last found on 22 December, 14:36) | 12, in 4 runs | The job that deletes the older Linux cache was cancelled (22 December, 15:14), so two Linux caches stayed beside the Windows cache. |

So GitHub does not always keep the cache that was saved last. The time between a save and the deleting was 8 to 68 minutes for the 13 saves before 09:30 on 23 December whose older caches were deleted, and 31 seconds to 5 minutes for the 7 saves after, as the wait for a runner shrank. A short time makes a loss less likely but does not rule it out. For two caches of each system to fit in 10 GB, one Linux and one Windows cache together would have to stay under 5 GB, against 8.8 GB now; a higher limit costs money. Neither was done.

Two other kinds of miss have nothing to do with the deleting. On 23 December between 08:30 and 09:30, 11 Linux jobs found the cache, gave up downloading it (`Failed to restore: The operation was aborted`) and compiled without one, while other jobs restored it. And one Windows job on 22 December at 07:06 found none, although others did around that time. Why was not looked into. Since then every restore is tried once more when it found no key: a download that is given up only warns, so the next step, "Restore the build cache, second try", asks again before the job compiles without a cache. It also runs when there is no cache at all, which then costs a few seconds; a second try that is given up too adds what the first one took (the 11 downloads of that hour ended after 20 to 57 s). On 24 December a job run by hand waited 10 minutes for a download that then ended with `Server failed to authenticate the request` and no cache (run 51546452404). The `Style` check failed if a restore had no second try.

**Five pull requests before and after jobs stopped waiting.** From about 10:00 on 23 December jobs started almost at once (median wait for a runner 22 seconds in that hour, against 10 to 52 minutes in each of the seven hours before). The rows are the last five pull requests whose runs of both systems started before 09:00 and passed, and the first five that started after 10:00 and passed. The rates are `sccache`'s "Cache hits rate (Rust)" in percent. "Longest part" is the time of the slowest part of a run, without waiting; "result" is from the start of the run to the end of its last job; both are in minutes. The Boa parts are left out of the rates (nothing of a Boa build is saved; 0% on Linux, 3% on Windows). "-" is a part that could not download the cache.

| Pull request | Linux: build, unit, engines, pages | Windows: build, window, unit | Longest part: Linux, Windows | Result: Linux, Windows |
| --- | --- | --- | --- | --- |
| 679 | 44, 41, 42, 38 | 53, 44, 49 | 39.2, 23.5 | 106, 62 |
| 704 | -, 41, -, 38 | 53, 44, 49 | 41.4, 23.9 | 88, 69 |
| 676 | 44, 41, 42, 38 | 53, 44, 49 | 32.6, 23.9 | 76, 68 |
| 722 | 44, 41, 42, - | 53, 44, 49 | 40.4, 18.8 | 69, 54 |
| 712 | 44, 41, 42, 38 | 53, 44, 49 | 30.6, 24.6 | 67, 50 |
| **Median before** | | | **39.2, 23.9** | **76, 62** |
| 715 | 44, 85, 95, 72 | 76, 61, 56 | 19.5, 22.9 | 26, 26 |
| 739 | 44, 100, 100, 87 | 79, 67, 56 | 20.6, 19.9 | 24, 21 |
| 731 | 44, 100, 100, 87 | 79, 67, 56 | 18.2, 22.4 | 20, 25 |
| 685 | 44, 99, 100, 87 | 79, 67, 56 | 20.5, 21.6 | 23, 25 |
| 686 | 44, 98, 99, 85 | 79, 65, 56 | 16.8, 23.8 | 25, 25 |
| **Median after** | | | **19.5, 22.4** | **24, 25** |

The two groups differ in more than the wait: their caches were of different commits, and some parts of the earlier five had a download that was given up. The rates are well under the 98% and more that [the figures of issue #403](#the-figures-of-issue-403) saw with a cache of the base commit, most of all in the Linux build part and on Windows. Why was not tested. One thing seen: at each save the Linux folder held 6.2 to 10.1 billion bytes and was cut to 5 GiB, oldest files first, so not everything that the parts compile is kept.

## What was stored before (issue #592)

On 23 December 2026 there were about 105 GB, 57 GB of it what the parts had handed on to the jobs that save the caches.

The downloads made before the retention was shortened keep their 30 days.

## Measurements of the parts' own stores

**Measured on Linux** (23 December 2026, on a branch for the trial only: a store made from nothing at commit `eaf180b978`, used to build `1a6559c8d0`, eight commits later; run 51357735583 made it, run 51364367845 built both ways side by side):

| Step | As before (the shared cache) | With its own store |
| --- | --- | --- |
| Getting the compiled crates | restore 32 s | download 63 s, unpacking 6 s |
| The tests of the glue on Boa | 8 min 42 s (without `sccache`) | 3 min 43 s |
| `./mach build --features boa` | 8 min 22 s | 3 min 56 s |
| **Together** | **17 min 36 s** | **8 min 48 s** |

In the workflow a push to `dev` also spends the time of packing and uploading. The two runs were on two runners, and one run each: the figures of a single part vary by a few minutes between runners.

The store is 1.77 GB (3,164 files); packing and uploading it took 14 s. With it 96% of the compiles hit, and 91% of the Rust ones (992 of 1,089), both counted over the two steps together. What still misses or cannot be kept, of the 3,090 compile requests of the two steps together: 97 Rust compiles that missed (the eight commits changed code), and the calls that `sccache` does not keep, among them 207 of `-MM` (C dependency lists), 154 binaries and 63 proc macros; linking is done every time.

**Measured on Windows** (23 December 2026, run 51428985710: each way built `f9ae90fb99` on one runner, with `target` removed before; the store was made from nothing at `30f7e0cb97`, a few merges older):

| Compiles of | As before (the shared cache) | With its own store | Saved |
| --- | --- | --- | --- |
| `servoshell on Boa` | 804 s, 3% of the Rust compiles hit | 411 s, 95% | 6 min 33 s |
| `build, smoke tests, crates` | 580 s, 82% | 453 s, 95% | 2 min 7 s |

The Boa part's store was 1.49 GB. In this trial a store of its own saved the Windows build part less than the three minutes that issue #592 asks, so it got one only when the shared cache went away ([below](#what-each-part-saves)).

**Measured on the Linux build part** (23 December 2026, run 51454760247: each way built `3bbd0f2c06` on one runner, with `target` removed before; the store was made from nothing at `c0c5bb8b04`, a few merges older):

| Compiles of | As before (the shared cache) | With its own store | Saved |
| --- | --- | --- | --- |
| `build, smoke tests, window` (`crown` and the three builds) | 540 s, 56% of the Rust compiles hit | 344 s, 89% | 3 min 16 s |

The store was 1.75 GB when made and 2.25 GB after the newer commit was built with it; packing took 15 s. The tests of the part were not run in the trial.

**Why 2 GiB on Linux** (24 December 2026). With a limit of 3 GiB the store `linux-boa` grew from 1.77 GB to 3.22 GB, which is that limit, and fetching it took 72, 152 and 178 s in three runs (51492520798, 51476352594 and 51467207665), against 22 to 46 s in most runs at 1.8 GB. In the store of run 51491333641 the build had written or read only 1.77 GB (3,162 of 3,659 files). `sccache` drops the files that were used longest ago first, so a limit of 2 GiB keeps all of those, with about 0.37 GB to spare. That the hits stay the same is worked out from the times of the files; it was not built with the smaller limit. The next build (run 51507380530) bears this out: of the 3.19 GB in its store it had written or read 1.77 GB, and 88.8% of its Rust compiles hit. It added 374 MB, so the room to spare is about what one build adds. In the trial above, the store of the Linux build part was 1.75 GB after one build and 2.25 GB after the newer commit, which is over the new limit of 2.15 GB, so there the files used longest ago are dropped. Its first store on `dev` was 1.75 GB (run 51507380530). A limit of 1.5 GiB would be too small for either.

**The first runs with the 2 GiB limit** (24 December, UTC). The limit stays. Run 51535145204, the first push run with it, fetched stores made before it (92.95% of the Rust compiles hit in the build part and 94.86% in the Boa part; fetched in 83 and 145 s) and uploaded the first ones made under it (2.15 GB each). The second, run 51551403469, fetched those: 87.8% in the build part (70 s) and 90.0% in the Boa part (31 s). A third had not run when this was written, so pull request jobs stand beside them:

| Part | Store it fetched | Jobs | Rust hits | Fetch time |
| --- | --- | --- | --- | --- |
| `build, smoke tests, window` | made under the limit (run 51535145204) | 16 | 87.5 to 88.2%, median 87.9 | 29 to 101 s, median 61 |
| the same, the same morning | made before it (run 51529234286, 2.75 GB), `dev` at `b9728bc592` or later | 12 | 86.6 to 88.2%, median 88.1 | 43 to 190 s, median 73 |
| the same, the same morning | made before it (run 51529234286), `dev` at `a6ddfeef96` | 3 | 92.6 to 93.0% | 48 to 163 s |
| `servoshell on Boa` | made under the limit (run 51535145204) | 8 | 89.8 to 90.2% | 36 to 93 s |

Before the limit the figures were 88.6% (build) and 88.8 to 89.8% (Boa). The build part is 0.7 points under its figure. The limit is not the cause: with the same old, larger store, the same morning, the jobs on `dev` at `a6ddfeef96` hit 92.6 to 93.0% and those on newer commits about 88%. The drop came with what `dev` gained in between (`eeab42c00e`, which changes `Cargo.lock`, and `b9728bc592`).

<a id="what-each-part-saves"></a>**What each part saves** (24 December 2026). Under two minutes, a part would get no store. The checks of the pull request that made these stores ran six parts with no compiled crates at all (runs 51608923228 and 51608923226). Beside them are the medians of the same parts with the shared cache, 21 to 23 December. So the difference is what compiled crates of an older commit saved; a store of the part's own is taken to save at least as much, which was not measured. It is one run for each part, and the workflows and `dev` changed between the two sides, so read the minutes as rough.

| Part | With the shared cache (median of jobs) | With nothing (one job) | Difference | Folder after that build | Limit on a push to `dev` |
| --- | --- | --- | --- | --- | --- |
| Linux `unit` | 17.7 min (91) | 27.8 min | 10 min | 1.9 GiB | 2500 MiB |
| Linux `engines` | 17.1 min (41) | 46.6 min | 29 min | 2.7 GiB | 3500 MiB |
| Linux `pages` | 14.1 min (42) | 25.9 min | 12 min | 1.1 GiB | 1500 MiB |
| Windows `build` | 26.0 min (92) | 39.1 min | 13 min | 1.5 GiB | 2 GiB |
| Windows `window` | 16.5 min (94) | 40.5 min | 24 min | 1.3 GiB | 1800 MiB |
| Windows `unit` | 21.2 min (94) | 29.3 min | 8 min | 1.3 GiB | 1800 MiB |

All six keep a store. The other limits are 2 GiB for the Linux `build` and `boa` parts (why: "Why 2 GiB on Linux", above) and 1800 MiB for the Windows `boa` part (its folder was 1.2 GiB after a build from nothing). A pull request uploads nothing and keeps the wider limits, 5 GiB on Linux and 3500 MiB on Windows. The new limits have not run on `dev` yet: look at the hit rates of the first runs that fetch stores made under them.

## The longest part, before and after (issue #592)

Five pull requests each; the longest part of a run, without waiting, in minutes. **Before** is 23 December, shortly after 10:00 UTC (the pull requests 715, 739, 731, 685 and 686 of [the table above](#the-caches-in-real-runs-issue-592)). **After** is 24 December, with the stores of Windows Boa and of the Linux build part (#975).

| System | Before | Median | After (runs) | Median |
| --- | --- | --- | --- | --- |
| Linux | 19.5, 20.6, 18.2, 20.5, 16.8 | 19.5 | 22.0, 20.4, 24.5, 23.5, 29.5 (51515592360, 51515819580, 51516080538, 51516625491, 51517118462) | 23.5 |
| Windows | 22.9, 19.9, 22.4, 21.6, 23.8 | 22.4 | 31.3, 31.2, 31.0, 27.9, 29.2 (51518785773, 51519277852, 51519813465, 51520998524, 51521682890) | 31.0 |

The longest part did not get shorter: more was added to it than the stores took away. On Linux the steps of `build, smoke tests, window` show this. The columns are medians in seconds of five pull requests of 23 December, 20:30 to 21:10 UTC (runs 51430435334, 51427013716, 51426911167, 51425962981, 51424981515), of the 38 that passed between 22:00 and 03:45 UTC without a store, and of the five after (the first four Linux runs above and 51517118462).

| Step | 23 December evening | Without a store, later | With the store |
| --- | --- | --- | --- |
| Getting the compiled crates | 54 | 53 | 33 |
| `./mach build` | 408 | 367 | 336 |
| `./mach build -p preck-shell` | 197 | 178 | 198 |
| The three smoke runs together | 209 | 434 | 452 |
| `preck-shell --check-typing` under `strace` | not there yet | 44 | 46 |
| The part | 1,194 | 1,429 | 1,403 |

- **The smoke test takes twice as long.** #839 added three cases to the four checks "Back over a frame": each went from 8 to 24 seconds (#971), and they run in all three smoke runs, which is over 3 minutes. Five more checks came too. The typing step (#551) is another 45 seconds.
- **The store saves less here than it did in the trial.** The Rust hits went from 63 to 70% (five of the runs without a store) to 88.5 to 88.6%, but the two builds together took about as long as before: 367 and 178 seconds against 336 and 198. The same build takes from 4.5 to 6 minutes on different runners, more than what the store saves. Why the 3 minutes of the trial do not show was not found out.

**The three largest steps** of that part, with the store: `./mach build` (336 s), `./mach build -p preck-shell` (198 s) and the headless smoke test (159 s; with `--sandbox` and `--single-process`, which follow it, 452 s).

**What could take five minutes off** (as worked out before any of it was tried; the first was done since, and takes 195 and 228 s for the one step on Linux and 246 s on Windows, one Windows run, against about 450 and 527 s):

- Run the three smoke runs side by side in one step. They take 452 s one after another, and the longest is about 160 s, so at most 4.9 minutes less. Most of a check is waiting, and each run looks only for the content processes of its own engine; whether four cores are enough for all three at once has to be measured.
- Or give the browser window a part of its own (its build, 198 s, and the steps that run it). That needs no change to any test but one more runner for each push. By the figures of eight later runs (51557524602 to 51560501583) it does not pay: the new part would set itself up and compile the engine itself, about 12 minutes on that runner (worked out, not tried: its set-up, plus the time of `./mach build`, plus the window's checks), to take about 5 minutes off the check (median 316 s). It would use about 6 minutes more runner time than the window takes now.
- Either way the whole check gets shorter by less than the part does when another part becomes the longest. In the five runs after, the unit tests took 16 to 29.5 minutes, the engine tests 14 to 18 and the page tests 14 to 21.

## The stores with their limits (issue #592)

Read on 25 December 2026 from runs of 24 December (UTC), after each part had its own store on `dev`. No run was started for this.

**Runs in quick succession.** From 22:38:21 to 22:47:15, seven pushes to `dev` (`66f58f98d7` to `ee8c623269`): in both build workflows each waiting run was cancelled when the next push came.

**The stores after three pushes.** The Linux push runs 51657287871, 51669066250 and 51676530487 each ended with the older stores deleted. Afterwards the repository held one store of each of the nine parts, 19.3 GB together (and for some minutes a second one of a part whose next run was under way).

**Linux push runs.** The Rust hits of the `build` part were 87.9, 90.8 and 93.2%, of the `boa` part 88.2, 92.9 and 95.0%, and fetching took 30 to 63 s. Before the limit they were 88.6% and 88.8 to 89.8%: the limits of these two stay.

**Five pull requests** (1158, 1212, 1220, 1236 and 1342; the runs of both systems passed). Rust hits in percent, "longest part" in minutes without waiting.

| Pull request (runs) | Linux: build, unit, engines, pages, boa | Windows: build, window, unit, boa | Longest part: Linux, Windows |
| --- | --- | --- | --- |
| 1158 (51670396124, 51670396148) | 90.8, 93.7, 96.4, 94.1, 97.5 | (93.2), 94.3, 98.0, 97.7 | 27.3, 31.4 |
| 1212 (51670303324, 51670303341) | 90.8, 93.7, 96.4, 94.1, 99.9 | (93.2), 94.3, 99.7, 99.5 | 23.9, 30.7 |
| 1220 (51671039998, 51671039973) | 99.8, 99.9, 100, 99.9, 99.9 | (93.2), 94.3, 99.7, 99.5 | 20.8, 30.3 |
| 1236 (51670386048, 51670385916) | 90.6, 93.5, 100, 94.0, 99.5 | 75.2, 94.1, 94.2, 99.2 | 25.4, 28.1 |
| 1342 (51670385875, 51670385721) | 90.8, 93.8, 100, 94.1, 99.5 | 75.5, 94.3, 94.3, 93.6 | 26.2, 30.4 |
| **Median** | | | **25.4, 30.4** |

The figures in brackets are not of the whole job: 487 compile requests of about 2,290, those after the smoke tests. The two smoke steps before them took more than 10 minutes together, after which the `sccache` server ends by itself and a new one counts from nothing. In the other two runs they took less, and the report is whole.

Fetching a store took 16 to 144 s on Linux and 21 to 99 s on Windows.

**The Windows `build` part on `dev` gained nothing from its store.** In the push runs 51667897611 and 51677264814 it fetched a store, and `.\mach build` took 950 and 1,104 s, against 877 s in run 51657287949, which had no store, and 298 to 485 s in the five pull requests, which had the store of that run. The report of these two runs covers only what was compiled after the smoke tests (about 700 requests of 2,500: the browser window and the tests of the crates); of that, 0.00% of the Rust compiles hit (491 misses each). A push to `dev` also builds the browser window there, so it writes more than a pull request does, and the folder ended at its limit of 2 GiB. The likely cause, read from this and not tried: `sccache` drops the files that were used longest ago first, which are the ones that the next build asks for first, so each miss drops what the next compile needs. A pull request has a wider limit and drops nothing: it missed only what the store had lost already (253 and 256 Rust compiles in the two whole reports). In all five the folder ended at 2.5 GiB, which is about what a push to `dev` needs. The limit of this part is now 3500 MiB. That it brings the hits back has not been run: a push to `dev` shows it from the second run after the change.

**The Windows `build` part with the 3500 MiB limit** (25 December 2026). It gains from its store again. The first two push runs of `dev` that finished this part after the change:

| Windows `build, smoke tests, crates` on `dev` | First: run 51700333036 (`de271b2e3d`) | Second: run 51715768816 (`79059590f7`) |
| --- | --- | --- |
| Store fetched | of run 51696055753, made under 2 GiB (2.2 GB, 91 s) | of the first run (3.7 GB, 149 s) |
| Rust hits, of the whole job | 50.93% | 99.51% (6 misses in all, C and C++ included) |
| `.\mach build` | 444 s | 125 s |

So both figures that issue #592 expected of the second run hold: Rust hits well above 0, and `.\mach build` under 500 s instead of about 1,000. The first run hit less and built more slowly than the second; the merge of Servo in it changed `Cargo.lock`. The second is a favourable case, with no change to `Cargo.lock` since the first, and it is one run. The store it uploaded is 3.6 GB, about the limit, so there is little or no room to spare.

**The longest Linux part now.** Medians of the same five runs. Of `build, smoke tests, window`, the three largest steps are `./mach build` (320 s), the three smoke runs side by side (295 s) and `./mach build -p preck-shell` (173 s); the check of what leaves past a proxy takes 165 s and the typing check about 60 s. Of the unit tests, which were the longest in two of the five runs, they are `./mach test-unit` (796 s), the tests of `preck-broker` (229 s) and `./mach bootstrap` (163 s). What could take time off the first, not tried: run the proxy and typing checks beside the smoke runs, at most about 3.7 minutes. Five minutes need a step moved to another part as well, and the check as a whole gets shorter by less when another part is then the longest.

**The proxy and typing checks beside the smoke runs** (25 December 2026). They now run in one step with the three smoke runs, and the browser window is built before it.

| Seconds, Linux `build, smoke tests, window` | Before: median of 14 jobs | After: run 51700247131 |
| --- | --- | --- |
| Check of what leaves past a proxy | 166 | with the next line |
| The three smoke runs side by side | 342 | 357 for all five |
| Typing check | 58 | with the line above |

Before is the 14 jobs that passed in runs started from 00:29 to 01:14 UTC (51694271426 to 51700098712); the three steps together took about 566 s. So about 3.5 minutes less, as worked out above. After is one run. In it the smoke runs took 302 to 355 s each, the proxy check 172 s and the typing check 110 s, about twice its time alone, which costs nothing because it ends long before the smoke runs.

In that run the longest step of the part is still this one (357 s), then fetching the store (189 s, unusually slow), `./mach build` (145 s) and `./mach bootstrap` (132 s). The longest Linux part is now the unit tests (1,187 s); `build, smoke tests, window` took 1,113 s, the Boa part 1,087 s, the engine tests 1,065 s and the page tests 973 s.
