<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The process split: what Servo does today, and what the sandbox needs

- **Status:** proposed; it becomes the plan when its pull request is merged
- **Date:** 10 December 2026
- **Issue:** [#54](https://github.com/Preckster/project-sisu/issues/54)
- **Builds on:** the roadmap's [Sandboxing](../../ROADMAP.md#sandboxing) and [Architecture](../../ROADMAP.md#architecture) sections, [decision record 0001](../decisions/0001-servo-fork-layout.md), [headless.md](../headless.md) and [the plan for the Boa swap](boa-swap.md)

The roadmap runs page content in separate processes from the start of phase 1 ("run multi-process from day one. This is the part that is hard to add later.") and gives the design in two sentences: "Untrusted page code runs in content processes with almost no permissions. A small trusted broker process handles files, network and graphics for them." Servo has a multi-process mode. This document says what that mode does today, measured on Linux and read for Windows, what it lacks for the roadmap's design, how it meets the Boa swap, and which steps come next.

**What was looked at.**

| | |
| --- | --- |
| This repository | commit `7a576a2` of the branch of this document. Its engine code is `dev` at `775045d`, which is Servo's at the baseline `5118b4a` plus the WebDriver address option of #46: nothing else under `components/` or `ports/` differs from Servo. |
| `ipc-channel` | 0.23.1, the version in `Cargo.lock` |
| `gaol` | 0.2.1, the version in `Cargo.lock`; it is also the newest, published on 16 October 2019[2] |

Paths without a link are in this repository, with the line numbers of that commit. Paths into `ipc-channel` and `gaol` are inside those crates as published.[3][4] Everything under [What was run](#2-what-was-run) can be repeated with the scripts in [`process-split/probe/`](process-split/probe/); their output is in [`process-split/results/`](process-split/results/).

## In brief

| Question | Answer |
| --- | --- |
| Does the multi-process mode work? | On Linux, for pages, yes: scripts, `fetch`, cookies and storage, frames from two sites, a second tab, workers, canvas and WebGL gave the same text and the same screenshot, byte for byte, as in one process. The headless smoke test passes in both modes on Linux. On Windows it passed in both modes once and then failed once in several processes, by a fault of the test itself, which is repaired ([2.6](#26-windows)). What happens when a process dies does not work, and shutting down ended with a panic in two runs of three ([2.3](#23-what-the-probe-found-on-linux)). The mode is off by default and little used. Of 653 web platform tests on messaging, workers, storage and cookies, 13 passed in one process only, all of them service worker tests that crash in several processes, and none the other way round ([2.5](#25-a-slice-of-the-web-platform-tests)). |
| What runs where? | The first servoshell process keeps the window, the constellation, the network, storage, the font service, painting, WebGL and canvas. Each content process, a second copy of servoshell, has the script thread, layout and style, the JavaScript engine and the media library. One content process is made per tab and site, so a frame from another site already gets its own. |
| Is that the roadmap's shape? | The outline is: a content process asks the first process for network, storage and painting, and holds no TCP socket. The substance is not: nothing confines a content process, and the first process believes whatever a content process tells it. |
| Is there a sandbox? | Not a working one. Servo's `--sandbox` exists for macOS and for Linux on x86, through `gaol`. On Linux the content process was killed by `gaol`'s own system call filter before it loaded anything, and servoshell then hung without a message. On Windows there is no code at all: the option ends the content process with a panic. |
| What is missing? | Sixteen gaps, listed with their source locations in [section 4](#4-what-the-sandbox-design-needs-that-is-missing). The large ones: no confinement on Windows; the Windows transport needs a handle to the other process; content processes open font files and start programs themselves; the first process checks nothing a content process claims; a killed first process leaves its content processes running; a killed content process leaves a dead tab. |
| What comes first? | Use and test the mode everywhere now (this pull request starts that), fix what breaks when a process dies, then put process creation behind a crate of ours so that the lockdown has one place to live. [Section 6](#6-the-steps-as-proposed-issues) has thirteen proposed issues. |
| What does it mean for the Boa swap? | The engine already runs only in content processes when the mode is on, so the swap and the split do not collide. Three things tie them: Boa builds must be tested in several processes, structured cloning and window proxies cross process boundaries today, and the ban on new machine code can only be switched on in a process that holds no SpiderMonkey. |

## 1. What issue #54 asks for, and where it is

| Issue #54 asks for | Where |
| --- | --- |
| servoshell and `preck-headless` run multi-process on Linux; what works and what breaks | [2](#2-what-was-run) |
| How it works on Windows | [2.6](#26-windows) and [3.5](#35-on-windows) |
| The processes and channels involved | [3](#3-what-runs-where-today) |
| What the sandbox design needs that is missing, each gap with its source location | [4](#4-what-the-sandbox-design-needs-that-is-missing) |
| How it interacts with the Boa swap | [5](#5-how-it-meets-the-boa-swap) |
| The steps as proposed issues | [6](#6-the-steps-as-proposed-issues) |
| The risks | [7](#7-risks) |
| The smoke test run multi-process too | [2.4](#24-the-headless-smoke-test) |

## 2. What was run

### 2.1 Where, and on which commit

Commit `7a576a234fadf476a99b395f007d6afded83d4f8` of this branch, built with `./mach build` (a debug build of servoshell) and `./mach build -p preck-headless`, on Debian 13, x86-64, with no display and no graphics card; servoshell renders in software there. The commits after it add this document and the results, make `probe.py` replace one more path in what it prints ([section 8](#8-how-to-repeat-it)), and make the smoke test wait for a page that finishes late ([2.6](#26-windows)). [`results/environment.txt`](process-split/results/environment.txt):

```text
commit:     7a576a234fadf476a99b395f007d6afded83d4f8
changes:    0 file(s) differ from the commit
system:     Linux x86_64, kernel 7.0
            Debian GNU/Linux 13 (trixie)
display:    none
servoshell: Version: Servo 0.9.0-7a576a234f
namespaces: an ordinary user can make user, mount and process namespaces and mount a tmpfs in them
servoshell processes left running at the end: 0
```

The system the builds run in puts one system call filter of its own on every process in it. The probe therefore prints the number of filters of a process next to its own: a process with one filter has none from Servo.

The whole of `run.sh` was run three times while this document was written, as the probe's scripts were being finished. The results kept are those of the last run, on the commit above. Where the runs differed, the text says so.

### 2.2 The commands

```sh
./mach build
./mach build -p preck-headless
docs/design/process-split/probe/run.sh OUT_DIR
```

`run.sh` writes the environment, runs [`probe.py`](process-split/probe/probe.py) and then the headless smoke test in both modes. `probe.py` starts servoshell four ways, each time with no window, a WebDriver server on the loopback address and a throw-away profile:

| Mode | servoshell is started with | File |
| --- | --- | --- |
| `single` | no option: one process, the default | [`linux-single.txt`](process-split/results/linux-single.txt) |
| `multi` | `--multiprocess` | [`linux-multi.txt`](process-split/results/linux-multi.txt) |
| `sandbox` | `--multiprocess --sandbox` | [`linux-sandbox.txt`](process-split/results/linux-sandbox.txt) |
| `force-ipc` | `--force-ipc`: one process, with the channels of several | [`linux-force-ipc.txt`](process-split/results/linux-force-ipc.txt) |

In each mode it loads the pages of [`probe/pages/`](process-split/probe/pages/) from a web server of its own, which answers as `127.0.0.1` and as `localhost`: two sites to the browser. After each step it reads from `/proc` which processes exist under servoshell, their threads, their memory, their open files and sockets, their namespaces and system call filters, and the memory that holds machine code and comes from no file. Then it kills the process of a shared worker, shuts down through WebDriver, and in three more runs kills the content process of a page, kills servoshell itself, and runs `servoshell --exit --output` without WebDriver.

### 2.3 What the probe found on Linux

| Step | One process | `--multiprocess` | `--multiprocess --sandbox` |
| --- | --- | --- | --- |
| Start, `about:blank` | 0 content processes | 1 content process | The content process ends at once ([below](#servos-own-sandbox-does-not-start)) |
| 1. A page with a script, `fetch`, a cookie and local storage | Text as expected; screenshot 22,514 bytes | The same text; the same 22,514 bytes; 2 content processes | No answer to the first WebDriver request within 40 s |
| 2. A page with a frame from its own site and one from another site | Both frames report to the page with `postMessage` | The same; 3 content processes: the other site's frame has its own | not reached |
| 3. A second tab on the first tab's site, then on another site | Works | Works; 5, then 6 content processes; 3 again when the tab is closed | not reached |
| 4. Workers | Dedicated and shared worker answer. The service worker fails with "Failed to obtain a storage key" | The same, the same failure; the shared worker has a process of its own, the dedicated worker is a thread of the page's process | not reached |
| 5. 2D canvas and WebGL | Both give the pixel that was drawn | The same; the `Canvas` and `WebGL` threads are in the first process | not reached |
| 6. Kill the shared worker's process | no such process | servoshell goes on, and the page and its shared worker work when loaded again. But a thread of the first process panics ([G12](#4-what-the-sandbox-design-needs-that-is-missing)), and the first process grew from 269 to 1,089 MiB | not reached |
| 7. Shut down through WebDriver | Ends in 0.0 s, exit code 0 | Ends in 0.3 s with **exit code 101** and two more panics, about graphics contexts that were not destroyed. No process is left. In the first of the three runs it ended with exit code 0 | not reached |
| 8. Kill the content process of the page | no such process | The tab is lost: its title gives "no such window", a script in it times out, a screenshot gets no answer within 20 s, and it cannot be navigated again. The tab's other content process is gone too ([G11](#4-what-the-sandbox-design-needs-that-is-missing)) | not reached |
| 9. Kill servoshell | no content processes | Both content processes were still running 15 s later, with process 1 as their parent ([G10](#4-what-the-sandbox-design-needs-that-is-missing)) | not reached |
| 10. `servoshell --exit --output`, no WebDriver | Exit code 0 after 0.5 s; picture 22,514 bytes | The same | Still running after 60 s; no picture |

`--force-ipc` behaves as one process does in every step.

**What works in several processes:** everything in steps 1 to 5 and step 10. The six pictures (two per working mode) are the same file: 22,514 bytes, SHA-256 `ba87f593…a9b6a9ae` in every one.

**What breaks, and is the mode's doing:** steps 6, 8 and 9, which are what happens when a process dies; the shutdown of step 7, which was clean in one process in all three runs and ended with exit code 101 in several processes in two of them; and all of the `sandbox` column. Why step 7 fails was not looked into. It comes after the panic of step 6 in the same servoshell, so the probe cannot say whether a servoshell that lost no process shuts down cleanly every time. Step 10, a fresh servoshell that loads one page and exits by itself, ended with exit code 0 in several processes in every run.

**What fails in every mode, and is not the mode's doing:** registering a service worker, with the preference `dom_serviceworker_enabled` on and `--temporary-storage`. It fails the same way in one process. So the probe says nothing about service workers; the web platform tests do ([2.5](#25-a-slice-of-the-web-platform-tests)).

The growth of the first process in step 6, by about 820 MiB at the moment of the panic, was seen in all three runs, and again by the same amount when the sandbox failed. Its cause was not looked into. A debug build that reads its own debugging information to print a panic is one candidate.

#### Servo's own sandbox does not start

With `--sandbox`, the first process starts the content process through `gaol`. `gaol` forks a helper, which makes new user, process, network, mount and other namespaces and forks again; that second child becomes the content process (`gaol`, `platform/linux/namespace.rs:215-250`). The content process then confines itself: a root directory of its own, no capabilities, and a system call filter (`components/servo/servo.rs:1474-1477` and `1550-1554`). What the probe saw, from [`linux-sandbox.txt`](process-split/results/linux-sandbox.txt), with lines left out at `[…]`:

```text
-- processes after start, with about:blank open
  main process 4020664: 53 threads, 170 MiB
  […]
  process 4020719: ended and not collected by its parent (state Z); seccomp mode 2, 1 seccomp filter(s), no_new_privs 0
  content process 4020720: 1 thread, 70 MiB
    threads: servoshell
  => 1 content process(es)

== 1. Load one page (script, fetch, storage)
  FAILED: POST /session: no answer within 40 s
  printed by servoshell and its content processes:
    | UnregisterReporter: 'system-content-4020720' name is unknown (thread MemoryProfiler, at components/profile/mem.rs:100)
  […]
-- processes after the failure
  main process 4020664: 52 threads, 993 MiB
  […]
  process 4020719: ended and not collected by its parent (state Z); seccomp mode 2, 1 seccomp filter(s), no_new_privs 0
  process 4020720: ended and not collected by its parent (state Z); seccomp mode 3, 2 seccomp filter(s), no_new_privs 1
  => 0 content process(es)
```

- Process 4020719 has only the system's filter, so it is taken to be `gaol`'s helper. Process 4020720 is the content process: alive at the first look, with one thread, and dead at the second.
- It ended with two filters, its own on top of the system's, and with seccomp mode 3. Mode 3 is not a mode a program can ask for: the kernel sets it on a task at the moment a filter kills it.[1] So `gaol`'s filter was installed and then killed the process. Which system call it was killed for was not established; that needs the kernel's audit log, which the build environment does not give.
- The filter is a list of what is allowed: 21 system calls, 5 more for reading files, and `open`, `ioctl`, `socket`, `clone` and `madvise` with certain arguments; everything else kills the process (`gaol`, `platform/linux/seccomp.rs:110-146` and `224-288`). The crate's last release is from 2019. The list lacks, among others, `openat` and `clone3`, which today's C library uses to open a file and to start a thread.
- The namespaces themselves are not the cause: the environment lets an ordinary user make them and mount a `tmpfs` inside (the `namespaces` line of `environment.txt`). In the second run the probe caught the content process a moment later, already confined: "its own user, pid, net, mnt, ipc, uts" namespaces, two filters, `no_new_privs 1`.
- servoshell prints nothing about the content process, only the panic of a thread that trips over its absence ([G12](#4-what-the-sandbox-design-needs-that-is-missing)). It does not exit and does not answer: the WebDriver request waits for a page that never comes, and `--exit --output` ran until it was killed.

### 2.4 The headless smoke test

`preck-headless` now takes `--multiprocess` and passes it to servoshell ([headless.md](../headless.md#in-several-processes)). With it, the smoke test has one more check: a page must really run in a content process, and no content process may be left when the engine has stopped. [`smoke-single.txt`](process-split/results/smoke-single.txt) ends with `smoke: 6 passed, 0 failed`, and [`smoke-multi.txt`](process-split/results/smoke-multi.txt) is:

```console
$ target/debug/preck-headless smoke --multiprocess
ok    fetch.html
ok    hello.html
ok    layout.html
ok    text.html
ok    a page that cannot be loaded is reported as an error
ok    multi-process: the page runs in a content process, and none is left behind
ok    isolation: a second run shares no cookies, storage or cache
smoke: 7 passed, 0 failed
exit code: 0
```

A check that can only pass proves little, so it was also run against a `preck-headless` built without the line that passes the option on, `command.arg("--multiprocess");` in `preck/headless/src/shell.rs`. [`smoke-multi-control.txt`](process-split/results/smoke-multi-control.txt):

```console
$ target/debug/preck-headless smoke --multiprocess
ok    fetch.html
ok    hello.html
ok    layout.html
ok    text.html
ok    a page that cannot be loaded is reported as an error
FAIL  multi-process: the page runs in a content process, and none is left behind
        servoshell was started with --multiprocess, but it has no content process: the page ran in the servoshell process itself
ok    isolation: a second run shares no cookies, storage or cache
smoke: 6 passed, 1 failed
exit code: 1
```

The pages pass there too, which is why the check exists.

Both build jobs of the automated checks run the smoke test in both modes from this pull request on ([checks.md](../checks.md)). The program's own unit tests, `cargo test --locked -p preck-headless`, passed on the same commit: 20 and 3 tests.

### 2.5 A slice of the web platform tests

The four directories of the web platform tests that lean most on what the split touches (`webmessaging`, `workers`, `webstorage`, `cookies`; 653 tests) were run once in each mode, with four test processes, and compared test by test with [`wpt_compare.py`](process-split/probe/wpt_compare.py). Each run took about four minutes. [`results/wpt-compare.txt`](process-split/results/wpt-compare.txt), with twelve more lines like the first of the list left out at `[…]`:

```text
$ ./mach test-wpt --processes 4 --log-raw single.log webmessaging workers webstorage cookies
$ ./mach test-wpt --processes 4 --binary-arg=--multiprocess --log-raw multi.log webmessaging workers webstorage cookies
$ python3 docs/design/process-split/probe/wpt_compare.py 'one process' single.log 'several processes' multi.log
one process: 653 tests finished, 562 passed completely, 16 timed out, 2 crashed; 4502 subtests, 4233 passed
several processes: 653 tests finished, 549 passed completely, 16 timed out, 16 crashed; 4454 subtests, 4187 passed

passed completely with one process and not with several processes: 13
  /workers/Worker-base64.any.serviceworker.html  (several processes: CRASH)
  […]

passed completely with several processes and not with one process: 0
```

- **All 13 are service worker tests, and all 13 crash.** So does a fourteenth service worker test, which did not pass completely in one process either. None of the 14 crashed in one process. The log of the multi-process run has 12 panics of the thread `SvcWorkerManager`: "PipelineNamespaceInstaller should have a request_sender setup", at `components/shared/base/id.rs:163`. In several processes the service worker manager runs in a process of its own ([3.2](#32-when-a-content-process-is-made)), and the panic says that this process has nothing set up to ask the constellation for a namespace of ids. This is proposed issue 13.
- **The panic of G12 is common.** The same log has 19 panics of the thread `MemoryProfiler` at `components/profile/mem.rs:100`, the one of step 6 of the probe.
- **Nothing else was found**: the same 653 tests finished, the same 16 timed out, the same 2 crashed in both runs (a panic at `components/script/dom/globalscope/globalscope.rs:962`), and no test passed only in several processes.

One pair of runs cannot tell a test that fails now and then from one that the mode breaks. Here the 14 crashes come with 12 panics at one line of a process that only this mode starts, which leaves little doubt for them. The whole suite, 63,968 tests, takes about three hours per run ([the baseline of the Boa swap](boa-swap/baseline/README.md)) and was not run in several processes; that is proposed issue 2.

`./mach test-wpt` has an option `--multiprocess`. It was not used, and it turned out in issue #86 that it does nothing: the line at `python/wpt/run.py:112-113` that should add `-M` never does, because the runner has already set the arguments for the binary to an empty list. The runs above passed `--binary-arg=--multiprocess`, and one minute into the second run 18 processes started with `--content-process` were counted. [The record of #86](process-split/wpt-multiprocess/README.md) has the count with and without the option.

### 2.6 Windows

Nothing can be run on Windows in the build environment. Two things were done instead.

- **The Windows check ran it.** The job `Windows build and test` of this pull request built servoshell and `preck-headless` on a `windows-2022` runner (Windows Server 2022) and ran the smoke test in both modes. On the first commit of this branch, `0806d10`, run [48497007728](https://github.com/Preckster/project-sisu/actions/runs/48497007728) printed:

  ```console
  target\debug\preck-headless.exe smoke --multiprocess
  ok    fetch.html
  ok    hello.html
  ok    layout.html
  ok    text.html
  ok    a page that cannot be loaded is reported as an error
  ok    multi-process: the page runs in a content process, and none is left behind
  ok    isolation: a second run shares no cookies, storage or cache
  smoke: 7 passed, 0 failed
  ```

  So on Windows a page loads, runs script, fetches and paints in a content process, and the content processes end when servoshell is shut down through WebDriver.
- **The same check failed the second time, and the smoke test was at fault.** On commit `0366895`, whose Rust code is the same, run [48505052404](https://github.com/Preckster/project-sisu/actions/runs/48505052404) printed `FAIL  fetch.html`, "the page text does not contain "Fetched: Grüße from the test server (3 items)"", in several processes; the run in one process, a minute earlier in the same job, passed. `fetch.html` writes that text when a `fetch` is answered, and a page's load event does not wait for a `fetch`. The smoke test read each page once, straight after the load event. That is a race, in every mode and on every system, which the test had won in every run seen before. From the commit after `0366895` on, the test reads a page until its rules hold, and the test server holds that answer back for 300 ms so that every run takes the late path ([headless.md](../headless.md#the-smoke-test)). With the waiting taken out again, the page fails on Linux in both modes, and the text it reads is "Waiting for data.json".

  What the failure says about the mode is little: one run of two is not a measurement. It fits that an answer from the network has one more hop to a page in a content process, from the first process to the content process.
- **The source was read**; see [3.5](#35-on-windows).

Not tried on Windows: frames, tabs, workers, what happens when a process dies, and anything with a window.

## 3. What runs where today

### 3.1 The processes

The mode is compiled in by the feature `multiprocess`, which servoshell has on by default (`ports/servoshell/Cargo.toml:47`). It is off when the program runs (`components/config/opts.rs:256`) and is switched on with servoshell's `-M` or `--multiprocess` (`ports/servoshell/prefs.rs:489-491`). The same program serves as both kinds of process: the first process starts a content process by running its own executable again with `--content-process` and the name of a channel (`components/constellation/sandboxing.rs:169-171`, `239-241` and `262-264`), and servoshell's `main` hands that case to `servo::run_content_process` before it does anything else (`ports/servoshell/desktop/cli.rs:28-31`).

What each process runs, as its threads show (the kernel cuts a thread's name at 15 characters):

| Process | Threads seen | What they are |
| --- | --- | --- |
| The first process | `servoshell` | The embedder: the event loop, the window, here also the WebDriver server (`WebDriverHttpSe`, `webdriver dispa`, `webdriver serve`) |
| | `Constellation` | The constellation: it owns the tabs, frames and navigation and starts everything else |
| | `ResourceManager`, `tokio-runtime-N` | The network: HTTP, cookies, the cache, `file:` addresses |
| | `WebStorageManag`, `IndexedDBManage`, `ClientStorageTh`, `CacheStorageThr` | Storage. Two of each: one for ordinary browsing and one for private browsing, which is held in memory |
| | `SystemFontServi` | The list of the system's fonts |
| | `WRRenderBackend`, `WRSceneBuilder#`, `WRWorker#N`, `PaintTimerThrea`, `llvmpipe-N` | Painting with WebRender; `llvmpipe` is the software renderer of this machine |
| | `WebGL`, `Canvas` | WebGL and the 2D canvas of every page |
| | `Bluetooth`, `MemoryProfiler`, `router-proxy` | Bluetooth, the memory profiler, and the thread that passes messages from channels to their receivers |
| A content process | `Script#N` | The script thread: the DOM, the JavaScript engine, layout |
| | `StyleThread#N`, `JS Helper` | Style in parallel; SpiderMonkey's helper threads |
| | `FetchThread`, `BackgroundHangM`, `router-proxy` | The page's side of network requests; the watcher for a hung script; message passing |
| | `GStreamerBacken` | The media library, started in every content process |
| | `WW:…` | A dedicated worker of the page |
| The shared worker's process | `SharedWorkerMan`, `SWW:…` | The shared worker; no script thread |

In one process all of these are threads of servoshell.

Measured with one page open, in a debug build ([`linux-multi.txt`](process-split/results/linux-multi.txt), "processes with one page open"):

- **Size.** The first process had 53 threads and 235 MiB resident; the two content processes had 19 and 20 threads and 147 and 162 MiB. The same page in one process: 67 threads, 308 MiB.
- **Sockets.** The content processes held 30 and 34 Unix sockets, all of the kind `ipc-channel` uses, and **no TCP or UDP socket**. The first process held 81 of those sockets, and one listening TCP socket, the WebDriver server's.
- **Files and programs.** One content process had a font file open, `/usr/share/fonts/X11/Type1/P052-Italic.pfb`. The first content process had started another program, GStreamer's `gst-plugin-scanner`.
- **Confinement.** None. Every process had the user's ids, the namespaces and the root directory of the script that started servoshell, and no filter but the system's.
- **Machine code that comes from no file.** Each content process had 2 such mappings, 64 KiB in all, neither of them writable and executable at once. The first process, which holds no JavaScript engine in this mode (`components/servo/servo.rs:1067-1071`), had 18, with 10,340 KiB, one of them writable and executable at once. It had 3, with 12 KiB, before it painted a page (the `sandbox` run). The software renderer compiles its drawing code and is the likely owner; that was not established.

### 3.2 When a content process is made

The constellation keeps one event loop for each pair of a tab (more exactly, a group of windows that can reach each other) and a site, the registrable domain of the address (`components/constellation/constellation.rs:934-1010`; `components/shared/net/pub_domains.rs:201`). In several processes an event loop is a process (`components/constellation/event_loop.rs:107-112`). So:

- a frame from the page's own site shares the page's process, and a frame from another site gets its own (step 2);
- two tabs on one site are two processes (step 3);
- a tab starts with a process for `about:blank`, and that process was still there after the tab had gone to a site (steps 1 and 3): a tab on one site was two processes. When the second tab went on to another site, the process of the site it left stayed as well. Why they stay was not traced in the source;
- a document with a sandboxed origin always gets a new one (`constellation.rs:941-946`);
- a shared worker gets a process of its own (`components/constellation/sharedworker.rs:95-99`), and so does a service worker manager (`constellation.rs:2869-2883`).

This is close to what the roadmap calls site isolation, "one content process per website", and places later. But it is a way of dividing work, not a boundary: nothing stops one content process from asking for another site's data ([G7](#4-what-the-sandbox-design-needs-that-is-missing)).

### 3.3 How a content process starts

1. The constellation makes the channels the new event loop needs and puts their ends into one value, `InitialScriptState` (`event_loop.rs:76-105`; the type is at `components/shared/script/lib.rs:476-524`).
2. It makes a one-shot server, a named meeting point, and starts the program again with `--content-process <name>` (`sandboxing.rs:166-176` on Windows and on ARM, `223-248` elsewhere). The environment is inherited. (Since #570 it is not: [section 3.7](#37-the-environment-of-a-child).)
3. It **waits** for the child to connect (`sandboxing.rs:178`, `250`), then sends one message with everything: the channels, a copy of all options and all preferences (`event_loop.rs:163-173`).
4. The child connects, receives the message, sets its options and preferences from it, enters the sandbox if asked, starts the JavaScript engine and the media library, and runs the script thread until it is told to exit (`servo.rs:1461-1522`).
5. A "lifeline" channel tells the constellation when the process is gone: its receiving end reports an error when the child's end closes (`event_loop.rs:160-161` and `175-178`; `constellation.rs:1229` and `1264-1270`).

### 3.4 The channels

Everything a content process does outside itself goes through the channels of `InitialScriptState`:

| A content process talks to | Through | For |
| --- | --- | --- |
| The constellation | `script_to_constellation_sender`, and back | Navigation, frames, messages to other windows, history, focus, and much else: the type `ScriptToConstellationMessage` (`components/shared/constellation/from_script_message.rs:670`) |
| The embedder, directly | `script_to_embedder_sender` | Dialogs, the clipboard, permission prompts, notifications: `EmbedderMsg` (`components/shared/embedder/lib.rs:481`) |
| The network | `resource_threads` | Every request, cookies, the cache: `CoreResourceMsg` (`components/shared/net/lib.rs:818`) |
| Storage | `storage_threads` | Local and session storage, IndexedDB, the Cache API |
| Painting | `cross_process_paint_api` | Display lists, images, fonts for WebRender |
| WebGL, canvas, WebGPU | `webgl_chan`, and channels asked from the constellation (`constellation.rs:6729-6736`, `2390`) | Drawing commands; the drawing happens in the first process |
| The font service | `system_font_service` | Which fonts exist and where their files are |
| The rest | the profilers, developer tools, Bluetooth, the WebXR registry, the hang monitor, the lifeline | |

The transport is `ipc-channel`. On Linux a channel is a pair of Unix sockets of the kind `SOCK_SEQPACKET`; other channels and shared memory (`memfd`) travel inside messages as file descriptors (`ipc-channel`, `src/platform/unix/mod.rs:112`, `306`, `1212`). The meeting point of step 2 is a socket with a name in a new temporary directory (`unix/mod.rs:704-711`). In one process the same code uses in-memory channels, unless `--force-ipc` is given (`components/shared/base/generic_channel/mod.rs:41-46`).

### 3.5 On Windows

Read from the source, not run, except for the smoke test of [2.6](#26-windows).

- **Starting a content process** is the plain branch of `sandboxing.rs:150-182`: the same executable, `--content-process`, no sandbox. This is the branch every system without `gaol` takes.
- **`--sandbox` cannot work.** The first process ignores the option on Windows and starts the child as above. The child receives the options, sees `sandbox`, and calls a function that is a panic on Windows: "Sandboxing is not supported on Windows, iOS, ARM, RISC-V targets and android." (`servo.rs:1475-1476` and `1556-1568`). The function that would build the sandbox's rules ends the process (`sandboxing.rs:133-148`).
- **The transport is named pipes**, `\\.\pipe\rust-ipc-<a random id>`, made with no security descriptor of their own and closed to other machines (`ipc-channel`, `src/platform/windows/mod.rs:143-166`, `363-368`). The id is what goes on the child's command line.
- **A channel or shared memory inside a message is a handle**, and a handle means something only in the process that holds it. `ipc-channel` solves this from the sender's side: the sender opens the receiving process with the right to duplicate handles, `OpenProcess(PROCESS_DUP_HANDLE, …)`, and copies its handle into it (`windows/mod.rs:1344-1352`, `1425-1430`); a receiver that finds handles meant for another process does the same in reverse (`windows/mod.rs:267-273`). So each side holds, at times, a handle to the other process. See [G8](#4-what-the-sandbox-design-needs-that-is-missing).
- **Fonts.** A content process asks Windows' own font system for the system fonts (`components/shared/fonts/font_identifier.rs:212-240`, `components/fonts/platform/windows/font.rs:155`). Servo's source says what that will need: "an approach that we'll likely need to take when the renderer moves to a sandboxed process" (`components/fonts/platform/windows/font.rs:5-7`).

### 3.6 The sandbox Servo has

One option, `-S` or `--sandbox` (`ports/servoshell/prefs.rs:530-532`), meaningful only with `--multiprocess`, and one library, `gaol`, which Servo's project wrote and last released in 2019.[2] `gaol` has code for Linux, macOS and FreeBSD and none for Windows. Servo compiles it in for macOS, and elsewhere for neither Windows, Android, iOS or OpenHarmony nor ARM or RISC-V processors: in practice, Linux on x86 (`components/constellation/Cargo.toml:70-71`; the conditions in `sandboxing.rs:8-20`).

- **The rules** are a list of what a content process may read: `/dev/urandom`, the embedder's resource files, and on macOS the system's fonts (`sandboxing.rs:56-131`).
- **On Linux** `gaol` starts the child in new namespaces, and the child then moves into an empty root directory with those paths mounted into it, drops its capabilities, limits the size of the files it may write, and installs the system call filter of [2.3](#servos-own-sandbox-does-not-start) (`gaol`, `platform/linux/namespace.rs`, `misc.rs`, `seccomp.rs`).
- **It is entered late and by the child itself**: after the child has received every channel and all options (`servo.rs:1470-1477`). A child that skips the call is not confined.
- **It does not start today**, as measured.

So the roadmap's lockdown has no base to build on in Servo. What Servo gives is the split and the channels.

### 3.7 The environment of a child

This section is of the code since issue #570, not of the commit that the rest of section 3 describes.

What is in a process's environment is in its memory: whoever can read that memory can read it, and no lockdown can hide it. A proxy address can hold a password; other variables hold the user's name, the home directory or a token that some program put there. So `preck-process` gives a child **the variables on a written list and no others**, with and without `--sandbox`. A variable that is not on the list is dropped. The list is in [`preck/process/src/environment.rs`](../../preck/process/src/environment.rs), and `Launcher::spawn` applies it to every kind of child, so a new kind (the media process, #460) has it without doing anything.

**What the list protects against, and what not.** It keeps the variables out of the child's *own* memory: a fault that lets a page read that memory, or a dump of the child, does not show them. It does **not** protect against code that runs in the child. On Linux the child runs as the same user as the first process, so without `--sandbox` that code can read the first process's environment, proxy password included, from `/proc/<first process>/environ`. With `--sandbox` a kernel rule over paths takes the file away (issue #621, below); the lockdown is still a test tool and not a boundary.

| Variables | System | Why a child needs them |
| --- | --- | --- |
| `TZ` | all | The time zone, when the person set one. |
| `TZDIR` | Linux | Where the time zone database is, on a system that keeps it elsewhere. |
| `LANG`, `LANGUAGE`, `LC_ALL`, `LC_ADDRESS`, `LC_COLLATE`, `LC_CTYPE`, `LC_IDENTIFICATION`, `LC_MEASUREMENT`, `LC_MESSAGES`, `LC_MONETARY`, `LC_NAME`, `LC_NUMERIC`, `LC_PAPER`, `LC_TELEPHONE`, `LC_TIME` | Linux | The language and formats: `navigator.language`, `Intl`, and the C library. Each is named; there is no rule for everything that begins with `LC_`. |
| `LD_LIBRARY_PATH` | Linux | Without it the program does not start on an installation that keeps its libraries in a place of its own. |
| `XDG_RUNTIME_DIR`, `PULSE_SERVER`, `PIPEWIRE_REMOTE`, `PIPEWIRE_RUNTIME_DIR` | Linux | Only for a child that is not locked down: such a content process plays sound itself, and these say where the sound server is. A locked down one cannot reach the server. |
| `GST_PLUGIN_PATH`, `GST_PLUGIN_SYSTEM_PATH`, `GST_PLUGIN_SCANNER`, `GST_REGISTRY`, each also with `_1_0` | all | Where GStreamer finds its plug-ins, on an installation that has to say it. |
| `SystemRoot`, `SystemDrive`, `windir` | Windows | Windows and its libraries find their own files through them. |

`PRECK_WINDOWS_LOCKDOWN` is not on the list: it is not inherited but set by the lockdown's `prepare`, which runs after the list is applied, and `--sandbox` does not read the first process's own.

One Windows lockdown adds a variable there too. In an AppContainer that has a profile (`appcontainer` or `lpac` with `profile`, which `--sandbox` does not use), `CreateProcessW` fails with error 203 without `LOCALAPPDATA`, so `prepare` passes it for these; Windows points it at the container's folder. That path holds the user's name, which an AppContainer as a later layer has to take into account.

**What a content process asks for** was measured on Linux (a debug build of servoshell with SpiderMonkey and GStreamer, x86-64, no sound server and no display): every `getenv` of the content processes of the smoke test and of a page that uses `Intl`, several scripts, audio, video and WebGL. Besides the variables of the table it asked for the home directory and the `XDG_*_HOME` directories; settings of the sound libraries (`PULSE_*`, `PIPEWIRE_*`, `ALSA_*`, `ALSOFT_*`, `JACK_*`, `AUDIODEV`) and `DISPLAY`; settings of GStreamer and its plug-ins (more `GST_*`, `LIBVA_*`, `VK_*`, `LADSPA_PATH`, `LV2_PATH`, `FREI0R_PATH`, `ORC_*`); debugging switches of SpiderMonkey, GLib and the C libraries (`JIT_OPTION_*`, `JS_GC_*`, `G_*`); and a few others, none of which a page needs in order to show. It asked for **no `FONTCONFIG_*` variable**. They are not passed, so a person who chooses a sound device or a video decoding driver with one of them gets the default in a content process. The Windows list was not measured: it is what Windows needs to start a program, and the Windows check runs the smoke test with it.

**Developer builds and release builds.** A build with debug assertions also passes `RUST_BACKTRACE`, `RUST_LIB_BACKTRACE`, `RUST_LOG`, `RUST_LOG_STYLE`, `RUST_MIN_STACK`, `GST_DEBUG`, `GST_DEBUG_NO_COLOR`, `PRECK_LOCKDOWN_STACKS` and `SERVO_TEST_CONTENT_PROCESS_LIST` (Servo's multi-process test), and on Windows `PATH`, `TEMP` and `TMP` (a developer's build finds GStreamer's libraries on the path). **A release build passes none of these**: `RUST_LOG` and `RUST_BACKTRACE` then have no effect on a content process. On Windows a release build has its libraries beside the program.

**What is not passed, and what that changes.** `HOME`, `USER`, `LOGNAME`, `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, the `XDG_*_HOME` directories, `PATH`, `TEMP` and `TMP` (the last three in release builds), the display's variables and every proxy variable. The proxy is used by the first process only, and the preferences that hold it are not given to a content process either (issue #94). A library that asks for the home directory and finds no `HOME` asks the system's list of users. So a person who moved `HOME` or `XDG_CACHE_HOME` elsewhere finds that GStreamer in a content process that is not locked down keeps its list of plug-ins in the usual home directory, and that a content process does not see a PulseAudio cookie that is only in the other one. Fonts are not affected: the first process finds them and hands the content process the path of each.

**What is passed and can tell something.** These are only there when the person or their system set them, and the first process cannot pass a finished result in their place, because libraries read them inside the child: a path in the home directory in `LD_LIBRARY_PATH`, `TZ`, `TZDIR` or a `GST_*` variable; the number of the user in `XDG_RUNTIME_DIR`; the address of a sound server in `PULSE_SERVER` (the last two only in a child that is not locked down). The language and the time zone are what a page is told anyway. This list does not hide the home directory from a process that can read the system's list of users or open files: that is the lockdown's work.

**Tests.** `preck-headless smoke` starts the engine with a made-up secret in `http_proxy`, `HTTPS_PROXY` and a variable of an unknown name, and reads `/proc/<pid>/environ` of each content process (Linux). That is the environment the process was started with: a variable that a program sets later, or a value that arrives in a message, never appears there. Unit tests of `preck-process` hold the list, and on Windows the block that `CreateProcessW` is given.

**Why the first process is not made non-dumpable (issue #621).** On Linux, `prctl(PR_SET_DUMPABLE, 0)` in the first process would stop other processes of the user from reading its `environ`, `maps`, `mem`, `fd`, `cwd`, `exe` and `root` under `/proc`, with no lockdown. **The first process does not do this, in any build.** It was measured on Debian 13 (kernel 7.0, Yama `ptrace_scope` 1) with small programs that switch it off the same way, not with the browser:

| Looked at | With the process not dumpable |
| --- | --- |
| Another process of the user reads `/proc/<pid>/` | `environ`, `maps`, `mem`, `auxv`, `fd`, `cwd`, `exe` and `root` are refused. `cmdline` and `status` are still read |
| The desktop's portals (`xdg-desktop-portal` 1.20.3) | **Every call is refused**: `AccessDenied: Portal operation not allowed: Unable to open /proc/<pid>/root` |
| Sound: PulseAudio 17.0, and PipeWire 1.4.2 through `pipewire-pulse` and its own protocol | No change in what a client was allowed to do. `pipewire-pulse` writes a line that it could not look whether the client is a Flatpak |
| Core dump | None is written |
| A debugger | `gdb` and `strace` that start the program work as before. Attaching to the running program was refused both with and without it, by Yama; where Yama allows attaching, this would refuse it |
| A backtrace that the process prints of itself from a signal handler | No change |
| The process's own `/proc/self` | `maps`, `smaps`, `statm`, `status`, `exe` and `fd` open as before; `environ`, `auxv`, `mem` and `io` are refused |

The price is the portals. The file dialogues of servoshell and of the window ask the portal first (the crate `rfd`). When the portal refuses, `rfd` runs the program `zenity` instead, so on a system without `zenity` there is no file dialogue, and elsewhere it is not the desktop's own. That was read in `rfd` 0.18.0; no dialogue was opened here. Anything else that the first process will ask a portal for is refused in the same way.

And without a lockdown it would protect little. A content process that has been taken over then opens any file that the user can, the profile among them, and reads `environ` of the user's other processes, where the same proxy variables usually are, because the whole session has them. So the protection is the lockdown's work: a lockdown that is to be a boundary refuses `/proc` of every other process. Ask again if the first process no longer talks to a portal itself.

**The lockdown refuses `/proc` of other processes (issue #621).** A content or worker process under `--sandbox` on Linux takes over the media process's rule over paths ([454-media-process.md, 8.3](process-broker/454-media-process.md#83-what-the-media-process-may-open-and-call), `preck/process/src/media_lockdown.rs`), with a list of its own:

| Taken over from the media process's lockdown | Its own, or not taken |
| --- | --- |
| A new user, mount and network namespace with an empty root that holds the listed paths, read-only; Landlock where the system refuses that; no start where neither works | The list: the files that the lockdown already opens for a child ([process-lockdown-linux.md, 2.6](process-lockdown-linux.md#26-the-files-that-describe-the-machine)), and, one file each, the capacity of every core. Nothing of `/proc/self/task`, and not the processor limit of its control groups, which the first process tells it (issue #938). No plug-ins and no registry |
| No new privileges; no descriptor from before but the two outputs and the channels to the launcher; no capability left in the namespace | The system call filter has a list of its own, since issue #937 an allow list on the same common base ([2.9](process-lockdown-linux.md#29-the-allow-list)); the two outputs and, under Landlock, `stat` of any path stay open ([process-lockdown-linux.md, 2.5](process-lockdown-linux.md#25-the-rule-over-paths)) |
| One thread when it starts | Limits of its own on the address space and, in a mount namespace only, on the number of threads |

So the first process's `environ`, `maps`, `cmdline`, `fd` and `cwd` do not exist for a locked-down content process (mount namespace) or are refused (Landlock), and the same holds for every other process's. **What this does not change:** without `--sandbox` they can all be read. The test is `a_content_process_cannot_read_the_first_process_through_proc` in `preck/process/tests/linux_lockdown.rs`.

## 4. What the sandbox design needs that is missing

The design, from the roadmap: content processes "with almost no permissions"; "a small trusted broker process" that "handles files, network and graphics for them"; on Windows, "AppContainer, restricted tokens, job objects and mitigation policies"; later, one content process per website; while Boa has no compiler, content processes that "forbid creating new machine code". Each gap between that and today:

| | Gap | Today, and where | What the design needs |
| --- | --- | --- | --- |
| G1 | **No confinement on Windows** | The plain start, `sandboxing.rs:150-182`; the option is a panic, `servo.rs:1556-1568`; no rules, `sandboxing.rs:133-148` | The whole Windows lockdown of phase 2, and before it a place in the code where a process is started with restrictions |
| G2 | **The Linux confinement is dead code** | `gaol` 0.2.1: the filter kills the content process ([2.3](#servos-own-sandbox-does-not-start)); `gaol`, `platform/linux/seccomp.rs:110-146` | A lockdown layer of our own for each system. `gaol` cannot be the base: it has no Windows part and no release since 2019 |
| G3 | **A content process that fails to start hangs the browser, silently** | The constellation thread waits for the child without a limit, `sandboxing.rs:178` and `250`; start-up failures are `expect`s, `sandboxing.rs:166-176`, `223-246`; measured in [2.3](#servos-own-sandbox-does-not-start) | A start that can fail: an error to the embedder, within a time limit. A lockdown makes failed starts ordinary |
| G4 | **Content processes open font files themselves** | `components/shared/fonts/font_identifier.rs:70-75` (Linux), `131-140` (macOS), `212-240` (Windows); `components/fonts/platform/freetype/font.rs:98-99`; a content process with a font file open was seen ([3.1](#31-the-processes)) | The broker hands over font data, as shared memory or a handle. On Windows the content process must also stop asking the system's font service; Servo's own note is at `components/fonts/platform/windows/font.rs:5-7`. **Linux: done in #93** ([process-fonts.md](process-fonts.md)); Windows: the design note in its section 4 |
| G5 | **Content processes use files and programs in other places** | Uploaded forms are written to and read from temporary files, `components/script/fetch/mime_multipart.rs:355`, `components/script/fetch/body.rs:979`. Debugging aids read a script from disk and start `js-beautify`, `components/script/dom/html/scripting/htmlscriptelement.rs:1471`, `components/script/unminify.rs:45`. The profilers write files, `components/profile/mem.rs:121`, `components/profile/time.rs:228`, `components/profile/trace_dump.rs:39` | None of these in a content process: through the broker, or switched off there. **Linux: done in #94** ([process-other-files.md](process-other-files.md)): a multipart body is read in memory, the profilers already run in the first process, and the unminify aids are off under `--sandbox` |
| G6 | **The media library runs in every content process** | `media_platform::init()` at `servo.rs:1483` and `1527`; a content process started a second program, `gst-plugin-scanner` ([3.1](#31-the-processes)); the library makes a cache directory, `components/media/backends/gstreamer/player.rs:489`; the window's graphics context is handed to content processes for video, `event_loop.rs:101`, `components/media/media-thread/lib.rs:83-92` | The roadmap's media process. Until the media swap: no media library in a content process when it is confined. **Done in #94** ([process-other-files.md, 3](process-other-files.md#3-media-decoding-g6)): the dummy backend in a locked-down content process; the media process is a proposed issue there |
| G7 | **The first process believes what a content process says** | A content process names the address whose cookies it wants, `components/shared/net/lib.rs:833-887`; the origin whose storage it wants, `components/shared/storage/webstorage_thread.rs:31-58`, `indexeddb.rs:643-662`, `client_storage.rs:153-182`; builds its own requests, `file:` ones included, `components/shared/net/lib.rs:819`; and can read and set the clipboard or raise prompts, `components/shared/embedder/lib.rs:493-567`. Every content process holds copies of the same sending ends (`event_loop.rs:79-104`), so the receiver cannot tell which process a message came from | The broker knows which process sent a message and which sites that process may speak for, and refuses the rest. Without this, a confined content process still reads every cookie |
| G8 | **On Windows the transport needs a handle to the other process** | `OpenProcess(PROCESS_DUP_HANDLE, …)` on the other process, `ipc-channel`, `src/platform/windows/mod.rs:273` and `1349`. Microsoft's warning on that right: "if process A has a handle to process B with PROCESS_DUP_HANDLE access, it can duplicate the pseudo handle for process B. This creates a handle that has maximum access to process B."[5] The meeting point is a named pipe found by name, with the default security descriptor, `windows/mod.rs:143-166` | A content process that cannot open the broker's process at all. The broker copies handles into and out of its children itself, and gives a child its first channel as an inherited handle, not a name |
| G9 | **The broker is not small** | One process holds the embedder, the constellation, the network, storage, fonts, painting, WebGL, canvas, WebGPU and WebDriver: the thread list of [3.1](#31-the-processes); `servo.rs:1103-1138`, `1376-1408` | The roadmap already puts network and graphics in the broker. What it must then accept is that the broker parses what pages send: HTTP, shaders, drawing commands, fonts. See [R1](#7-risks) |
| G10 | **Content processes outlive the first process** | Measured in step 9. Nothing ties their lives together: a plain `spawn`, `sandboxing.rs:170-176`, `239-247` | A content process ends when the broker does, whatever ended it: on Windows a job object that kills its processes when it is closed, which the lockdown needs anyway; on Linux the parent-death signal |
| G11 | **A content process that dies leaves a dead tab** | The lifeline only takes the process off a list, `constellation.rs:1310`. The loss is noticed when a message cannot be sent, `constellation.rs:3331-3345`, and the crash page that follows did not come up: "crash page crashed", `constellation.rs:3425-3427`. Measured in step 8 | The lifeline reports the loss at once; the embedder is told which tab; the tab shows a page saying so and can be reloaded. A confined process that is killed for breaking a rule dies exactly like this |
| G12 | **Taking a dead process off the list is not safe** | It unregisters a memory reporter that only processes with a script thread registered, `components/constellation/process_manager.rs:75-84` against `servo.rs:1492`; the profiler panics on an unknown name, `components/profile/mem.rs:97-101`. Measured in step 6 and in every `sandbox` run. A sandboxed child is never waited for, `process_manager.rs:30-33`, and stays as a zombie | Every kind of child is registered, unregistered and collected the same way |
| G13 | **A content process gets every option and preference** | `event_loop.rs:169-170`. The options carry paths: the storage and cache directories, a certificate file, a hosts file (`components/config/opts.rs:65-78`) | Only what a content process needs. **Done in #94** ([process-other-files.md, 6](process-other-files.md#6-the-options-and-preferences-that-a-content-process-receives-g13)): written lists, held to the code by tests |
| G14 | **A content process is the whole browser** | The program is started again as itself, `sandboxing.rs:169`, `228`, `239`; the entry is in servoshell, `ports/servoshell/desktop/cli.rs:28-31`. Our own interface would have to take `--content-process` too, and a content process would carry the interface's code | The embedder names the program that is a content process. A small one, with no interface in it, is easier to confine and to reason about |
| G15 | **Machine code is made in content processes** | SpiderMonkey's compilers are on by default (the feature `js_jit`, `ports/servoshell/Cargo.toml:48`), and the engine is started in each content process, `servo.rs:1479`. Each content process held memory with machine code from no file ([3.1](#31-the-processes)) | The ban of the roadmap. It waits for the Boa swap; see [section 5](#5-how-it-meets-the-boa-swap) |
| G16 | **The mode is off by default and thinly tested** | `opts.rs:256`. One test in the tree starts a content process, `components/servo/tests/multiprocess.rs`. Android, OpenHarmony and iOS have no content processes at all, `ports/servoshell/egl/android/mod.rs:178`, `ports/servoshell/egl/ohos/mod.rs:292`, `sandboxing.rs:256-260` | "Multi-process from day one": our tools use it by default and every check runs it. A mode nobody runs breaks with each merge of Servo |

Not a gap, but worth knowing: the split into one process per tab and site ([3.2](#32-when-a-content-process-is-made)) is more than phase 1 asks for. It makes G7 larger, because the broker has to know which process holds which site, and it costs memory ([R4](#7-risks)).

## 5. How it meets the Boa swap

**The engine is already where the design wants it.** With the mode on, the first process does not start a JavaScript engine at all (`servo.rs:1067-1071`), and each content process starts its own (`servo.rs:1479`). The seam of the swap, `preck-js`, sits below the script thread and moves with it. Nothing in the swap has to know about processes, and nothing in the split has to know which engine runs.

**But the swap is measured in one process.** Every figure in [boa-swap.md](boa-swap.md) and its baseline comes from the default mode, where the engine shares a process with the network and painting. From now on a Boa build has to pass the smoke test in both modes, and the milestones that touch the points below need a test in several processes.

| Point of contact | Today | What it means for the swap |
| --- | --- | --- |
| Structured cloning | A message between a page and a frame from another site, or a shared worker, crosses a process boundary as bytes that SpiderMonkey wrote (boa-swap.md, 4.4). Step 2 and step 4 of the probe do exactly this | The format our serialiser writes is read by another process. `frames.html` and `workers.html` of the probe are ready-made tests for milestone 6d |
| Window proxies | A frame from another site lives in another process; the page holds a stand-in for its window | The `WindowProxy` of milestone 6e must also work when the other window is not in the process. Run `html/browsers/origin/cross-origin-objects/` in several processes |
| No new machine code | SpiderMonkey makes machine code in every content process (G15) | The ban belongs to the process, not to the engine: it is set when a content process starts (Windows `ProhibitDynamicCode`, Linux `PR_SET_MDWE`; boa-swap.md, 4.8). It can be switched on only in a build whose content processes hold no SpiderMonkey, so it is tied to the Boa build of the seam. The plan there has the test run "the content process's own start-up and a page load under the ban" from milestone 4; issue 6 below gives that a place to switch the ban on |
| Wasmtime | Not there yet | The interpreter runs under the ban; compiled code does not (boa-swap.md, 2.3 and 4.8). A compiler in phase 3 needs a process of its own kind, so the code that starts processes should be written for several kinds from the start. Servo's has three already (`sandboxing.rs:30-36`) |
| A script that never ends | Each content process has its own hang monitor, and the constellation only logs what it reports (`constellation.rs:1322-1326`) | Boa needs a change to interrupt running script (boa-swap.md, milestone 7). With processes there is a second way out: the broker ends the process. That needs G11 first |
| Memory | 147 to 165 MiB resident for a content process with a small page, in a debug build with SpiderMonkey | One engine per tab and site. Boa's figure per process is not known and belongs in the swap's measurements |
| Two worlds on one page (extensions) | Both worlds are in the page's content process | No effect on the split |

**Order.** The two jobs can run side by side. The only hard dependency is the ban on machine code, which needs both. The only shared file is `components/servo/servo.rs`, where a content process starts.

## 6. The steps, as proposed issues

In order. Issues 1 to 5 and issue 13 need no design decision and can start now. Issue 6 is the one the rest of the sandbox work stands on. No issue was filed; each is written so that it can be.

**1. Make several processes the default of our tools.**
`preck-headless` starts servoshell with `--multiprocess` unless told otherwise, and has `--single-process`. The smoke test keeps running both ways.
- [ ] `preck-headless load`, `element`, `webdriver` and `smoke` run with content processes by default; `--single-process` gives the old behaviour.
- [ ] Both build jobs run the smoke test in both modes, and the multi-process check is part of the default run.
- [ ] `docs/headless.md` says so.

**2. Run the web platform tests in several processes and record the difference.**
The slices of `docs/design/boa-swap/baseline/`, with `--binary-arg=--multiprocess`.
- [ ] A results file like `wpt-default.tsv` for the multi-process run, and the output of `wpt_compare.py` for the whole suite.
- [ ] Every directory whose count of passed tests differs is listed, and the tests that differ in two runs out of two are named as broken by the mode.
- [ ] It is established whether `./mach test-wpt --multiprocess` starts content processes (see [2.5](#25-a-slice-of-the-web-platform-tests)).

**3. Content processes end with the first process (G10).**
- [ ] Step 9 of `probe.py` reports no content process 1 second after servoshell is killed, on Linux.
- [ ] A test on Windows, run by the Windows check, kills servoshell and finds no `servoshell.exe` it started.
- [ ] The files of Servo's that changed are listed in the pull request.

**4. A dead content process is reported, and the tab can be reloaded (G11, G12).**
- [ ] Step 8 of `probe.py`: after the kill, the title request answers within 5 seconds, and navigating the tab again loads the page.
- [ ] The embedder's `notify_crashed` is called once, for the right tab; a test in `components/servo/tests/` shows it.
- [ ] Step 6 prints no panic, and no zombie is left under servoshell.
- [ ] Step 7 ends with exit code 0 in ten runs of ten, or the cause of the exit code 101 is written down and filed.

**5. A content process that cannot start is an error, not a hang (G3).**
- [ ] `servoshell --headless --multiprocess --sandbox --exit <address>` ends within 30 seconds with an exit code that is not 0 and a message that names the content process. Today it runs until it is killed.
- [ ] The same when the program named for the content process does not exist.

**6. Put the starting of processes behind a crate of ours.** (Done in issue #90: [process-launch.md](process-launch.md).)
A crate under `preck/` owns: starting a child of a given kind (content, worker, later media), its first channel, its lifetime, and the hook where a lockdown is applied before any page data reaches it. Servo's `spawn_multiprocess` and `run_content_process` call it. `gaol` goes. A design note in the pull request settles the name and the interface.
- [ ] `gaol` is no longer in `Cargo.lock`; `--sandbox` either goes or is routed to the new crate, and says clearly when it does nothing.
- [ ] The embedder can name the program that serves as content process (G14); servoshell passes itself.
- [ ] The lockdown hook runs before the child receives its channels, and a test shows the order.
- [ ] The smoke test passes in both modes on Linux and Windows; the list of Servo's files that changed is in the pull request.

**7. A transport on Windows that needs no handle to the other process (G8).** (Done in issue #91: [decision record 0004](../decisions/0004-windows-transport.md). `ipc-channel` comes from a fork of ours in which handles pass through the first process, and a child inherits its first channel. What [section 3.5](#35-on-windows) and the row for G8 say about the transport is the state before that.)
Changes to `ipc-channel`, carried as decision record 0003 carries Boa, or another transport for the process boundary; the issue starts with that decision.
- [ ] A test starts a content process under a token that cannot open the first process, and the smoke test passes with it.
- [ ] No call to `OpenProcess` is reachable from a content process; a check in the tree fails if one appears.
- [ ] The first channel reaches the child as an inherited handle.

**8. A test lockdown on Linux.** (Done in issue #92: [process-lockdown-linux.md](process-lockdown-linux.md); the work list for steps 9 and 10 is its [section 5](process-lockdown-linux.md#5-the-work-list-for-93-and-94).)
Not a security boundary: a tool to make the gaps below testable where we can iterate fast. A system call filter that makes opening files, making sockets and starting programs fail with an error, and the ban on new machine code where the engine allows it, applied through the hook of issue 6 by an option.
- [ ] With the option, a content process that opens a file gets an error and the run's log names the path; nothing is killed.
- [ ] The smoke test is run with it and the failures are recorded as the work list for issues 9 and 10.

**9. Fonts through the broker (G4).** (Done in issue #93: [process-fonts.md](process-fonts.md).)
- [ ] Under the test lockdown of issue 8, a page with text renders, and the pixel checks of the smoke test pass.
- [ ] `probe.py` shows no font file among a content process's open files.
- [ ] For Windows, a design note on replacing the system font service in content processes, with the Chromium approach that Servo's comment points to as the reference.

**10. No other files, programs or media library in a content process (G5, G6, G13).** (Done in issue #94: [process-other-files.md](process-other-files.md).)
- [ ] Under the test lockdown, uploading a form with a file works, and the debugging aids and profilers either work through the first process or say that they are off.
- [ ] No content process starts another program: `probe.py` shows no child of a content process.
- [ ] A content process receives only the options and preferences on a written list.

**11. The broker checks what a content process asks for (G7).**
Security-critical: second review. Each content process gets channels of its own, so that the receiver knows the sender, and the constellation records which sites a process holds.
- [ ] A test content process that asks for the cookies or the storage of a site it does not hold is refused, and the event is logged.
- [ ] The same for a `file:` request from a page that is not a `file:` page, and for clipboard reads without a user action.
- [ ] A table in the pull request lists every message type that crosses the boundary and says whether it is checked, with the unchecked ones filed as follow-ups.

**12. The Windows lockdown (phase 2 of the roadmap).** (The design, the probe and the plan of the audit are in issue #96: [process-lockdown-windows.md](process-lockdown-windows.md). The lockdown itself is not built. Since issue #270 `--sandbox` on Windows is the pieces of it that today's engine runs under, in place of the test token of issue 7; they are not the token that the design proposes, and what is in the way of that is the rest of that note's [work list](process-lockdown-windows.md#7-the-work-list).)
Listed for completeness; it starts when issues 6 and 7 are done. AppContainer or a restricted token, a job object, the mitigation policies, and the ban on new machine code once the content process holds no SpiderMonkey.
- [ ] A design document with a probe like this one, run on a Windows runner.
- [ ] The independent audit the roadmap asks for is planned before anything is called security-first.

**13. Service workers start in several processes.**
Found by the slice of the web platform tests ([2.5](#25-a-slice-of-the-web-platform-tests)), after the list above was ordered; it belongs with issues 3 to 5.
- [ ] The 14 tests named `*.any.serviceworker.html` that crashed in 2.5 give the same results in several processes as in one, in two runs of two.
- [ ] The log of such a run has no panic at `components/shared/base/id.rs:163`.
- [ ] The files of Servo's that changed are listed in the pull request.

## 7. Risks

| | Risk | What would resolve it |
| --- | --- | --- |
| R1 | **The broker parses what pages send.** Network, WebGL shaders, canvas commands, fonts and WebGPU all run in the one trusted process (G9). A flaw there is outside every sandbox. On a machine that renders in software, the broker also made machine code of its own ([3.1](#31-the-processes)). | The roadmap's choice stands for phase 1. Record it for the audit, keep the Rust swaps of those parts on schedule (they remove C and C++ from the broker), and revisit a separate process for graphics when the lockdown exists. |
| R2 | **The mode is Servo's least used path.** Four defects were found in one day (G3, G10, G11, G12), a fifth shows at shutdown ([2.3](#23-what-the-probe-found-on-linux)), a sixth stops service workers, and the option that the test runner has for the mode was not trusted ([2.5](#25-a-slice-of-the-web-platform-tests)). Each monthly merge of Servo can break it again. | Issues 1 and 2: we run it everywhere, and the smoke test fails when a page stops running in a content process. |
| R3 | **The Windows transport (G8).** The fix is in a dependency Servo's project owns. Carrying a changed `ipc-channel` is a second fork to keep. | Issue 7 decides before any lockdown work on Windows starts. Whether such a change is ever offered to the project that owns the crate is for the owner to decide; today we open no pull requests outside our own repository (decision record 0001). |
| R4 | **Memory and process count.** One process per tab and site, more for pages the tab has left, at about 150 MiB each in a debug build. A page with frames from ten sites is at least eleven processes. | Measure a release build with real pages before choosing a policy. Fewer, larger content processes are possible in phase 1, since site isolation is "later" in the roadmap. |
| R5 | **Every fix here changes Servo's files.** `sandboxing.rs`, `event_loop.rs`, `process_manager.rs`, `servo.rs` and the font code are Servo's, and each change costs at every merge (decision record 0001). | Issue 6 moves the logic into a crate of ours and leaves calls behind. Each pull request lists the Servo files it touches. |
| R6 | **Fonts on Windows under a lockdown.** A content process uses the system's font service today (G4), and Servo's own comment expects that to need replacing once the process is confined. How much of it a confined process can still reach was not measured. | The design note of issue 9, before phase 2. The Skrifa swap of the roadmap removes the system's rasteriser from the picture, not its font list. |
| R7 | **Only the smoke test has run on Windows.** Frames, tabs, workers and process death are untested there. | A `probe.py` for Windows, as part of issue 3 or 12. |
| R8 | **A sandbox that looks finished.** A process split with a lockdown but without G7 confines a process that can still ask for everything. | Issue 11 is not optional, and the roadmap's audit comes before any public claim. |

## 8. How to repeat it

From the root of a checkout, on Linux:

```sh
./mach build
./mach build -p preck-headless
docs/design/process-split/probe/run.sh OUT_DIR                    # everything of 2.2 to 2.4; about 5 minutes
python3 docs/design/process-split/probe/probe.py OUT_DIR multi    # or one mode only
```

The slice of the web platform tests of 2.5:

```sh
./mach test-wpt --processes 4 --log-raw single.log webmessaging workers webstorage cookies
./mach test-wpt --processes 4 --binary-arg=--multiprocess --log-raw multi.log webmessaging workers webstorage cookies
python3 docs/design/process-split/probe/wpt_compare.py 'one process' single.log 'several processes' multi.log
```

`probe.py` needs Linux, Python 3 and nothing else. Process ids, ports and the names of temporary directories differ from run to run. In the files of `results/` the checkout's path and the profile's path are replaced by `<checkout>` and `<profile>`, which `probe.py` does itself. The home directory of the user who built servoshell, which two panic messages of `linux-multi.txt` name, was replaced by `<home>` by hand after the run; `probe.py` does that too from the commit after the one that was measured, and nothing else in it changed.

## Sources

- [1] https://github.com/torvalds/linux/blob/v6.12/kernel/seccomp.c — Linux 6.12, `kernel/seccomp.c`: `SECCOMP_MODE_DEAD` is `SECCOMP_MODE_FILTER + 1`, "Not exposed in headers: strictly internal use only", and is set where a filter's verdict kills the task (lines 32-33, 1044 and 1319)
- [2] https://crates.io/crates/gaol — crates.io: `gaol`, versions and dates
- [3] https://docs.rs/crate/gaol/0.2.1/source/ — `gaol` 0.2.1 as published
- [4] https://docs.rs/crate/ipc-channel/0.23.1/source/ — `ipc-channel` 0.23.1 as published
- [5] https://learn.microsoft.com/en-us/windows/win32/procthread/process-security-and-access-rights — Microsoft Learn: Process Security and Access Rights (the warning on `PROCESS_DUP_HANDLE`)
