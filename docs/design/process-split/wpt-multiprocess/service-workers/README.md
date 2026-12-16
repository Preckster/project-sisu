<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Service workers in several processes

- **Date:** 12 December 2026
- **Issue:** [#97](https://github.com/Preckster/project-sisu/issues/97); step 13 of [the state of the process split](../../../process-split.md) (#54), section 6
- **Builds on:** [the pilot slice of #86](../README.md#the-pilot-slice), which found the crash again

The 14 tests named `*.any.serviceworker.html` that passed in one process and crashed, later timed out, in several. They now give the same results in both, in two runs of two, and no log has the panic at `components/shared/base/id.rs:163`.

## Two faults, not one

1. **The panic.** The service worker manager runs in a process of its own in several-process mode. Its thread, `SvcWorkerManager`, asks the constellation for a pipeline namespace (`PipelineNamespace::auto_install`). A process only knows whom to ask if something in it has called `PipelineNamespace::set_installer_sender`. A script thread does it; the shared worker manager does it with a sender it is given; the service worker manager was given none. So the thread reached the `unreachable!` at `id.rs:163` ("PipelineNamespaceInstaller should have a request_sender setup"). In one process the script thread has set the sender for everything.
2. **The process that ended at once.** With only the first fault repaired, the panic was gone and the same 14 tests still timed out ([`mode-diff-namespace-only.txt`](mode-diff-namespace-only.txt)). The log said nothing about why; at shutdown the constellation warned "Exit service worker manager failed … Broken pipe", which fits a process that was no longer there. Reading `run_content_process` (`components/servo/servo.rs`) showed why: the branch for a service worker manager called `content.start()`, which starts the manager's thread and returns; then the function returned and the process ended, with the thread and the lifeline channel in it. The branches for a script event loop and for a shared worker both wait for their thread. This one did not.

## What changed

Five files of Servo's, listed as the issue asks:

| File | Change |
| --- | --- |
| `components/shared/constellation/from_script_message.rs` | `SWManagerSenders` has a `namespace_request_sender`, as `SharedWorkerManagerSenders` has. `ServiceWorkerManagerFactory::create` returns the manager's thread (`Option<JoinHandle<()>>`). |
| `components/constellation/constellation.rs` | One line: gives the manager the constellation's `namespace_ipc_sender`. |
| `components/script/dom/serviceworker/serviceworker_manager.rs` | `create` calls `PipelineNamespace::set_installer_sender` before it starts the thread, and returns the thread. The warning when the thread cannot start stays. |
| `components/constellation/serviceworker.rs` | `start` returns a `RunningServiceWorkerManager`: the thread and the lifeline. Its `join` waits for the thread and then closes the lifeline. In one process the caller drops it, as before. |
| `components/servo/servo.rs` | The service worker branch of `run_content_process` joins the manager's thread, then calls `FetchThread::exit()`, as the shared worker branch does. |

Upstream Servo's `main` (commit `3addaad3`, 12 December 2026, 03:55 UTC) has neither fix: `SWManagerSenders` has no sender for namespaces, and `UnprivilegedContent::ServiceWorker` still calls `content.start::<ServiceWorkerManager>()` and returns. So nothing could be taken from upstream. Neither changes what happens in one process.

## What was measured

Three builds, all debug, `./mach build`, copied before the runs so that other jobs could not change them:

| Build | Commit | servoshell SHA-256 |
| --- | --- | --- |
| before | `dev` at `f9b7f2d6` | `f1c4a1dadfae64fa38d16e4f559667b3df8079412d11bc40e90ed38106a53d54` |
| namespace only | `dev` and the first fault repaired | `b2aea19258899c5cb1b6f660dbfb24de2901cbb102db3a9ca9584d8c1eabc656` |
| after | both faults repaired, on the same `dev` (the pull request adds only a line-wrap of one `use`, and is rebased on a later `dev`) | `efd4275a1c460ad588df9416c3abea2aab18d68cbd8cb791a0e5ae67682a1753` |

The slice is the pilot slice of #86: `cookies`, `webmessaging`, `webstorage` and `workers` (653 tests finished in every run), `./mach test-wpt --processes 8`; several processes add `--binary-arg=--multiprocess`. The runs were made with [`run_slice.sh`](../run_slice.sh) on the shared 8-core build machine. One process was run twice with the **after** build (the change does nothing in one process), several processes twice with each build.

**The 14 tests, and the one next to them.** [`service-worker-tests.txt`](service-worker-tests.txt) has one row for every test named `*.any.serviceworker.html` in the slice, and the status of each run (the subtests that passed in brackets). There are 15: the 14 and `/webmessaging/message-channels/historical.any.serviceworker.html`, which reports `ERROR` in every run in both modes and is unchanged.

| Build, mode | Run 1 | Run 2 | The 14 tests the same as in one process | Panics at `id.rs:163` |
| --- | --- | --- | --- | --- |
| after, one process | 14 of 14 as below | 14 of 14 | (reference) | 0 and 0 |
| before, several | 13 `TIMEOUT`, `exposure` `TIMEOUT` | the same | 0 of 14 in both runs | 3 and 7 |
| namespace only, several | the same | the same | 0 of 14 in both runs | 0 and 0 |
| **after, several** | **14 of 14 the same** | **14 of 14 the same** | **14 of 14 in both runs** | **0 and 0** |

In one process, 13 of the tests are `OK` with every subtest passed, and `exposure.any.serviceworker.html` is `OK` with 1 of 2 subtests (in both modes, before and after the change). With the **after** build in several processes every one of the 15 rows is identical to the one-process row, in both runs.

**The whole slice** ([`mode-diff-after.txt`](mode-diff-after.txt), `wpt_mode_diff.py` on the four runs of the **after** build): 653 tests finished in every run. In one process 562 passed completely in both runs; in several processes 561 in both, with 4,501 subtests and 4,233 passed in all four. The workers directory has 320 tests passed completely in all four runs (307 in several processes before the change, [`mode-diff-before.txt`](mode-diff-before.txt)). The one test that differs in both pairs of runs is `/webstorage/storage_local_setitem_quotaexceedederr.window.html`, which sits on its 10 s limit in debug builds in either mode, as [part 1](../README.md#the-pilot-slice) found; a second webstorage test (`localstorage-about-blank-3P-iframe-opens-3P-window.partitioned.html`) changed between the two several-process runs, and is noise. Both are outside this issue. Content processes were really started: at most 43 and 48 at once, and 528 and 536 different ones seen, in the two several-process runs; none in one process.

## What was not checked

- **Windows.** Linux only, as the pilot slice.
- **A slice around the service worker tests that is wider than `workers`, `webmessaging`, `webstorage` and `cookies`.** The full comparison is #86 part 2. The `service-workers` directory of the suite was not run here.
- **The manager's process at shutdown.** `run_slice.sh` kills any servoshell that is left after a run and does not say whether it had to; whether a manager process is left behind was not checked separately. A manager process that the constellation has to kill was not tried.

## How to repeat it

From the root of a checkout, with `OUT` set to a results directory and the binary at `${OUT}/bin/servoshell` (see `run_slice.sh`):

```console
$ bash docs/design/process-split/wpt-multiprocess/run_slice.sh single-1 "" cookies webmessaging webstorage workers
$ bash docs/design/process-split/wpt-multiprocess/run_slice.sh multi-1 "--binary-arg=--multiprocess" cookies webmessaging webstorage workers
```

Run each twice. Then, from this directory:

```console
$ python3 ../wpt_mode_diff.py logs/final-single-1.log.xz logs/final-single-2.log.xz logs/final-multi-1.log.xz logs/final-multi-2.log.xz
$ python3 sw_tests_table.py single-1=logs/final-single-1.log.xz single-2=logs/final-single-2.log.xz final-multi-1=logs/final-multi-1.log.xz final-multi-2=logs/final-multi-2.log.xz
```

The `logs` directory has the eight logs, cut down by `slice_filter.py` and compressed. A panic in a run shows as a `process_output` line in its log: `xzcat logs/before-multi-2.log.xz | grep -c 'id.rs:163'` prints 7, and the same for `final-multi-2.log.xz` prints 0.
