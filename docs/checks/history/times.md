<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# How long the checks took

History: times, memory and disk of earlier runs, as they were written then. What the checks do now is in [the automated checks](../../checks.md#automated-checks-and-branch-protection).

The six checks start together, so the time a contributor waits is that of the slowest, which is one of the two build and test checks (18 to 24 minutes, [below](#before-and-after-issue-477)). The first table and the runs under it are older, from before the two jobs ran in parts.

## The six checks

Measured on pull request #30 itself (https://github.com/Preckster/project-sisu/pull/30), the run of 9 December 2026 that started at 18:38 UTC, on GitHub-hosted runners (4 cores and 16 GB of memory for both `ubuntu-24.04` and `windows-2022`; the figures differ by a few minutes from run to run, see below).

| Job | Time | Where it went |
| --- | --- | --- |
| `Style` | 2 min 26 s | as before: the checkout, the tools, Rust and `./mach test-tidy` |
| `Dependencies` | 1 min 14 s | as before |
| `Sign-off` | 23 s | as before |
| `Clippy` | 8 min 21 s | checkout 22 s, tools and `./mach bootstrap` 160 s, `./mach clippy` 313 s |
| `Linux build and test` | 19 min 33 s | checkout 27 s, tools 2 s, `./mach bootstrap` 172 s, `crown` 2 s, **build 625 s**, Servo's smoke test 7 s, headless program 10 s and its smoke test 6 s, script tests 7 s, **unit tests 307 s**, `cargo test -p preck-headless` 1 s |
| `Windows build and test` | 31 min 40 s | checkout 58 s, tools 8 s, Rust 49 s, `.\mach fetch` and GStreamer 187 s, `crown` 7 s, **build 874 s**, Servo's smoke test 4 s, headless program 16 s and its smoke test 12 s, **unit tests 672 s** |
| **Wait for all six** | **31 min 44 s** | from the pull request being pushed to the last check finishing |
| **Runner time, all six** | **63 min 37 s** | 2:26 + 1:14 + 0:23 + 8:21 + 19:33 + 31:40, of which 31:40 is Windows |

Where the time goes in the two build jobs: the build itself is about half (46% on Windows, 53% on Linux), compiling and running the unit tests is a quarter to a third (the tests run in 39 s on Linux, 1,117 of them, and in 176 s on Windows, 1,109 of them with one skipped; the rest is compiling them), and the preparation takes under a fifth.

**The figures vary.** Seven runs of the jobs were made while this page was written, each with the jobs as they were at the time:

| Run (what was different) | `Linux build and test` | `Windows build and test` | `Clippy` |
| --- | --- | --- | --- |
| 1. Full debugging information; `./mach bootstrap` compiles `cargo-binstall` | 28 min 47 s (build 10 min 38 s, tests 11 min 47 s) | 46 min 31 s (build 13 min 25 s, tests 28 min 15 s) | 20 min 12 s (the `apt` mirror took 9 min) |
| 2. `cargo-binstall` downloaded, `apt` mirror preferred | 23 min 35 s (build 11 min 24 s, tests 8 min 11 s) | build 18 min 9 s; cancelled by the next push during the tests | 8 min 35 s |
| 3. As 2, with line tables only (the setting the jobs now have) | 17 min 43 s (build 9 min 10 s, tests 5 min 30 s) | 32 min 28 s (build 15 min 54 s, tests 10 min 44 s) | 7 min 50 s |
| 4. As 3, with the headless smoke test (issue #5) and the report of disk and memory (the table above) | 19 min 33 s | 31 min 40 s | 8 min 21 s |
| 5. As 4, with the documents of this page added (the jobs unchanged) | 14 min 36 s | 26 min 25 s | 10 min 5 s |
| 6. As 5, after merging `dev` again (the jobs unchanged; a fast runner for Windows: build 8 min 20 s, tests 8 min 24 s) | 16 min 54 s | 21 min | 7 min 51 s |
| 7. As 6, on the final head of pull request #30 (only documents changed) | 16 min 36 s | 26 min 20 s (build 11 min 41 s, tests 9 min 23 s) | 7 min 14 s |

For the choice of line tables only, one more run measured the Windows build at 11 min 41 s and its unit tests at 9 min 31 s with that setting, on a separate copy of the workflow. The build of the same code on Windows has taken between 8 min 20 s and 18 min 9 s on different runners, so the figures above are not a promise. At that time one could expect 15 to 20 minutes on Linux and 21 to 35 on Windows.

## Before and after issue #477

Issue #477 asked for a pull request's checks to finish in about 20 minutes and not 40, without dropping a test, and set 25 minutes for the slowest check on three runs in a row. Measured as the time from the start of a run to the end of its last job, with the figures of the Actions API (it includes the wait for a runner, a few seconds here, and the last job that waits for the parts, under a minute on a runner of its own).

**Before.** Three green pull request runs of each workflow with every step in one job, 21 December 2026, on the branches `boa/445-reftests` and `fix/511-answers-do-not-block-first-process` (each with its own change to the code):

| Run (workflow run id) | Linux | Windows |
| --- | --- | --- |
| 1 (`50890615226`, `50890615075`) | 37.1 min | 26.1 min |
| 2 (`50893373212`, `50893373225`) | 41.2 min | 41.9 min |
| 3 (`50878380922`, `50878380947`) | 41.0 min | 41.1 min |
| **Median** | **41.0 min** | **41.1 min** |

**After.** Three runs of the changed workflows on pull request #478, 21 and 22 December 2026 (commits `55cc8ce7e`, `1226b85cc` and `bfd89c066`; the last two are empty, so the code and the restored cache are the same in all three and the differences are the runners'):

| Run (workflow run id) | Linux, wall | Linux parts (build, unit, engines, pages, Boa) | Windows, wall | Windows parts (build, window, unit) |
| --- | --- | --- | --- | --- |
| 1 (`50913375985`, `50913376042`) | 21.5 min | 13.3, 18.7, 20.9, 12.8, 11.7 | 17.0 min | 15.3, 14.9, 16.9 |
| 2 (`50917786680`, `50917786072`) | 20.3 min | 15.5, 15.0, 20.1, 14.5, 12.3 | 23.4 min | 14.0, 17.5, 23.2 |
| 3 (`50923178364`, `50923178198`) | 17.8 min | 15.5, 17.2, 15.7, 15.4, 9.8 | 23.5 min | 14.4, 15.8, 23.3 |
| **Median** | **20.3 min** | | **23.4 min** | |

The median went from 41.0 to 20.3 minutes on Linux and from 41.1 to 23.4 on Windows. The slowest of the six checks took 21.5, 23.4 and 23.5 minutes in the three runs: under the 25 of the issue, not always the 20 that it hoped for. The long parts are the engine tests on Linux and the unit tests on Windows (`.\mach test-unit`).

**These three runs do not have the tests of the glue on Boa** (issue #447), which `dev` got while this change was in review. They run in the part `servoshell on Boa`, which had the most time to spare: it took 9.8 to 12.3 minutes in the three runs, and the step took 260 to 401 s on its own pull request.

In run 2 one test of the Linux engine tests part failed, so `Linux build and test` was red: `a_short_file_is_stopped_sooner_than_the_limits_say` (`preck/js-measure/tests/run.rs`) with Boa allows 30 seconds and took about 31 on a slow runner. The test is from `dev`, not from this change, and every step of the part still ran, so the time of the run is counted. It passed in runs 1 and 3; its limit is close to what a debug Boa build needs.

**The build cache hit rate of each part** ("Report the build cache"; the figures of run 3; those of runs 1 and 2 are within half a point; all three restored the cache that the old single job saved on the push of commit `d7bb532e` to `dev`):

| Part | Rust compiles that hit the cache | Rust misses |
| --- | --- | --- |
| Linux, build | 98.3% | 18 |
| Linux, unit tests | 65.3% | 439 |
| Linux, engine tests | 42.1% | 577 |
| Linux, page tests | 52.9% | 371 |
| Linux, servoshell on Boa | 0.0% (C and C++: 72%) | 858 |
| Windows, build | 99.9% | 1 |
| Windows, window | 70.0% | 242 |
| Windows, unit tests | 61.1% | 350 |

The Boa part is not meant to hit: nothing of a Boa build is saved ([above](../build/parts.md#the-parts-of-the-two-build-workflows)). In run 1 the Linux unit-test part, and in run 3 the Linux build part, also missed 228 C and C++ compiles; why was not looked into.

The parts start with an empty `target` and so ask `sccache` for every crate they need, where the one job asked only for the crates that an earlier step had not already built (Cargo reuses what is in `target`). The crates that the build part compiles with `crown` are in the cache, and hit. The likely reason for the misses of the others (this was not tested): the same crates compiled without `crown`, which is what the unit tests, the window and the page tests do, have another compiler for `sccache` (`crown` and `rustc`), so another hash, and the one job never asked for them, because Cargo took the crate that the build step had made. **The cache saved by the old single job therefore has no entry for them, and the runs above pay for that.** The job that saves the cache after a push to `dev` now keeps what the parts compiled (the Boa part's excepted), so after the first push to `dev` with this change the unit, window, engine and page parts should hit more often and be faster. That has **not** been measured: a pull request cannot save the cache. If the first pull requests after that push do not show higher rates, the cause is in this paragraph.

**What is not shorter.** The runner time of a run is longer, not shorter: the Linux parts add up to 74 to 77 minutes and the Windows parts to 47 to 55, against 37 to 41 and 26 to 42 minutes in one job each, because each part checks out, restores the cache and installs the system packages or fetches the crates again, and tests compile crates that the one job had already built. The repository is public, so GitHub-hosted runners are free for it, but on a Gitea runner that would count. The wall times above were measured with almost no waiting for a runner; they can be longer when several pull requests run together, because one push to a pull request takes 17 runners and all pull requests share what GitHub runs for the account at once (about 60 jobs on 23 December 2026).

## Runner usage

| | `Linux build and test` | `Windows build and test` | `Clippy` |
| --- | --- | --- | --- |
| Runner | `ubuntu-24.04`, 4 cores, 16 GB, 145 GB disk (57 GB used at the start) | `windows-2022`, 4 cores, 16 GB, `D:` for the code and the build output | `ubuntu-24.04`, as for Linux |
| Memory, peak | 6,529 to 6,966 MiB in use over four runs, the file cache not counted (6,966 on the final head) | 11,822 to 15,631 MiB in use over four runs, out of 16,379 MiB: the lowest memory available was 4,077, 3,031, 4,557 and **748 MiB** (see below) | 4,563 to 4,612 MiB over four runs |
| Disk added by the job | 36 GB: `target/` 27 GB, the rest the system packages, the Rust toolchains and the crates | 43 GB on `D:`, at the end | 9 GB (`target/` 2.9 GB) |
| Disk left at the end | 52 GB of 145 GB | 118 GB free on `D:`, 82 GB free on `C:` | 80 GB of 145 GB |

No runner ran out of memory or disk. The margins are: **memory on Windows**, which is small, and **disk on Linux**, where the job used a little under half of the 88 GB the runner has free at the start.

**Memory on Windows, plainly.** Four runs measured it (the measurement was added in run 4, and the sampling is every five seconds, so a shorter dip may have been missed). The lowest memory available, out of 16,379 MiB, was:

| Run | Lowest available | In use at the peak |
| --- | --- | --- |
| 48376366359 (run 4) | 4,077 MiB | 12,302 MiB |
| 48383471592 (run 5) | 3,031 MiB | 13,348 MiB |
| 48390934152 (run 6) | 4,557 MiB | 11,822 MiB |
| 48395214466 (run 7, the final head of pull request #30) | **748 MiB** | **15,631 MiB, about 95%** |

So the job has come within about 0.7 GiB of the runner's memory, and between runs the lowest figure varied by a factor of six. The counter, Windows' "Available MBytes", counts the file cache that Windows can give back as available, so 748 MiB is a real squeeze, not a failure: every one of the four runs passed. We do not know which step the dips came from; the job reports only the lowest figure. Treat the Windows job as one that could fail for lack of memory on a bad run, and look at it first when it does. On Linux the margin is wide (at most 6,966 MiB of 16 GB, in four runs).

**Cost.** GitHub rounds each job up to a whole minute when it counts billable time, which makes 3 + 2 + 1 + 9 + 20 + 32 = 67 minutes for one set of runs. This repository is public, and standard GitHub-hosted runners are free for public repositories, so the number GitHub reports as billable is 0 for each of the three build runs (`gh api repos/preck-dev/project-sisu/actions/runs/<id>/timing`). On a private repository, Windows minutes count twice. On Gitea runners the cost will be whatever those runners cost: allow about 155 minutes of runner time, about 51 of them on Windows, for each push to a pull request (since issue #477; the 67 above is from before the parts), and a Windows runner is needed, which Gitea has to be given.

## The three fast checks

Measured on pull request #17 itself (https://github.com/Preckster/project-sisu/pull/17), first run, commit `e6dbff3`, on GitHub-hosted `ubuntu-24.04` runners.

| Job | Time | Where it went |
| --- | --- | --- |
| `Style` | 2 min 11 s | checkout 22 s, tools 2 s, Rust 19 s, `./mach test-tidy` 82 s |
| `Dependencies` | 1 min 15 s | checkout 24 s, tools under 1 s, Rust 20 s, `cargo deny` 26 s |
| `Sign-off` | 8 s | checkout 5 s, check under 1 s |

A second run, on a throwaway pull request with a badly formatted Rust function (run 48340685342), took 2 min 41 s for `Style`, 1 min 19 s for `Dependencies` and 10 s for `Sign-off`. Expect the first figure to vary by about 30 seconds from run to run.

The check on direct engine calls added one step to `Style` (pull request #47, run 48382787004): the step took 1 s, and `Style` took 2 min 11 s as a whole, which is what it took before. On a throwaway pull request that adds an import to a file that is not on the list (run 48382833215), `Style` failed after 28 s, at that step, and the log named the file.

The licence pages added two steps to `Dependencies` (pull request #277, run 48902437588): installing `cargo-about` took under 1 s, and the check that the pages are up to date took 5 min 30 s. `Dependencies` then took 6 min 48 s as a whole. The time is `cargo about` reading the licence files of the packages of each program (`Cargo.lock` has 1,282 in all), once for each of the three programs and for each of the two variants of Boa.
