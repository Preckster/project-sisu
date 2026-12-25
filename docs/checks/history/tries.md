<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Earlier figures, trials and faults

History, as it was written then. What the checks do now is in [the automated checks](../../checks.md#automated-checks-and-branch-protection).

## From [build/linux.md](../build/linux.md)

Three faults put in one at a time were each caught: the place not given to the engine when the profile changes, the engine told that nothing is in front of the page, and a latitude beyond 90 that is kept. The check also failed, at its last step, on the window as it was before this issue, where Back did not leave Settings for a tab that had no earlier page.

At the time the check was written, the file was equal to the last part of [`results/census-as-it-is.txt`](../../design/accessibility-page-content/results/census-as-it-is.txt), which was measured at `71d2d19`: Servo had not moved in a way that this tree can see.

The full information made the Windows unit tests take 28 min 15 s, against 10 min 44 s without it, and the Windows build 13 min 25 s and 18 min 9 s (two runs), against 11 min 41 s and 15 min 54 s. On Linux the build went from 10 min 38 s and 11 min 24 s to 9 min 10 s, and the unit tests from 11 min 47 s and 8 min 11 s to 5 min 30 s (see [How long they take](../../checks.md#how-long-they-take)).

## From [workflows.md](../workflows.md)

On 23 December 2026 the closing jobs of superseded runs stood in a queue of over 100 jobs, and 8 such runs were cancelled by hand.

**Seen on `dev`** (24 December 2026, UTC): merges at 18:14:05, 18:17:24 and 18:19:25 and one more at 18:23:06. In each of `Clippy`, Linux and Windows the run of 18:11:15 went on, the runs of the first three merges were cancelled while they waited, and the newest one waited (Linux runs 51641237155 and 51643098650).

Until issue #592 every push had a group of its own, so that no badge turned red (issue #162), and on 22 December 2026 nine Linux and Windows runs of `dev` waited or ran at once while pull requests waited behind them.

It was added after run 48581087451, in which a download of the GStreamer package from Servo's `servo-build-deps` release failed with HTTP 502 ("Bad Gateway") and `Windows build and test` failed for it, on a push to `dev`, with no change of ours.

The watcher of the checks (the bullet above) found the cause of that hang on 23 December 2026: one statement read the preferences twice and held the lock of the first reading, so a change that came in between stopped both. It is mended (`pref!` lets go of the lock before it gives the value back; `components/config/tests/pref_lock.rs` holds it to that).

## From [drafts.md](../drafts.md)

On 24 December 2026 at 09:57, 38 of the 66 Linux and Windows builds that ran or waited were for drafts, and finished pull requests waited behind them.

## From [sign-off.md](../sign-off.md)

For the first two, GitHub used the pull request's description as the message of the squash and the trailers were not carried over. For the third, the call in the merge command that reads the commits answered HTTP 503, the message was built without the trailers, and the merge went ahead; the merge command now stops in that case (`CONTRIBUTING.md`).

## From [what-runs.md](../what-runs.md)

The reading of the window through UI Automation: 21 seconds, and 2 more for its tests (run 48690976561); the keyboard questions added no more than a second (run 48710545800; see [the time it adds](../../checks.md#the-windows-tree-of-the-browser-window)).

The SpiderMonkey build of `mozjs`'s glue running again inside `compile_fail` (620 s) was seen in run 48729775625. With the same arguments as the step the SpiderMonkey `compile_fail` takes 11.6 s in CI (five runs of `rustc` against the engine's crates), and the step 617 s against 557 s before issue #142, the difference being the compiling of `preck-dom-check` and its tests (run 48762223484).

It replaced, with issue 14 of milestone 4, the ratchet of the lists of files that did not build yet ([Clippy](../../checks.md#clippy)). The cost of the step is in the pull request of issue #443.

## From [clippy.md](../clippy.md)

**Until issue 14 this step was a ratchet** (issue 1 of the milestone, decision D2): `cargo check` of `script` ended with status 101 while files did not build, and a script compared the files with an error with lists of the files that did not build yet, one list for each issue of the milestone (`docs/design/boa-swap/measure/boa-not-yet/issue-NN.txt`), and failed for a file that had an error and was on no list, and for a listed file that had none, so that a list only shrank. The last lists, 17 files of issue 3 (tracing) and one of issue 4, were emptied by issue 14, which also fixed the errors that stood behind them in `layout`, `servo` and `servoshell` (there were none: those crates name no engine) and in the stand-in; the lists, the ratchet, `script_on_boa.py manifests` and `stand-ins` and `script_on_boa.sh` are gone, and a file that stops building on Boa fails the step.

There were 75 warnings of `servo-script` on Boa when issue 14 was written.

## From [dependencies.md](../dependencies.md)

The libraries beside the program that imported `OpenProcess` when the step was added were `gio-2.0-0.dll` and `libwinpthread-1.dll`, which came with GStreamer; since issue #269 the programs are built without GStreamer and no library of it is beside them, so those two are gone from the list, and what is left to read is ANGLE and Microsoft's runtime. The lockdown of issue #96, whose [work list](../../design/process-lockdown-windows.md#7-the-work-list) had them as item 6, no longer has them to deal with in a published build.

## From [build-cache.md](../build-cache.md)

With both set, every crate that has not changed hits: with no change at all, 99.9% of the Rust compiles in the runs that followed (the only misses were `servoshell`, below, and a few small ones of `thiserror`, `proc_macro2` and `anyhow`); with a small change to one crate, 98.2 to 99.9% (the crate that changed and the crates above it miss).

Until 24 December Python on Windows read them as cp1252, a commit title with a character that cp1252 does not have stopped the fetch step, and the Windows Boa part compiled from nothing (seen in the `dev` runs 51581413758 and 51595751514, 0% of the Rust compiles hit).

The download of a store took 63 s in the trial.

## From [web-platform-tests.md](../web-platform-tests.md)

On the hosted runner the four directories (749 tests) took 442, 445 and 514 seconds in three runs of one debug build, so 7 to 9 minutes on top of the build; no result differed between the three. In the first run of the part with the step, the tests took 460 seconds and the whole part 16 minutes, under the limit of 30, so `dom/nodes/` stays in every run.

## From [style-steps.md](../style-steps.md)

the files with a `use js::` statement (797), the distinct items imported (571), the share of all imports made by the 8 most imported items (51.7%; the plan's "50%" is the half that these 8 are the fewest items to reach, which the check prints on its own line), the 49 files that import from the engine's API, and the 4 that call it by path.
