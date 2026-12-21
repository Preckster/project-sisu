<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 4: the scripting crates build on Boa, broken into issues

- **Status:** proposed; it becomes the breakdown when its pull request is merged
- **Date:** 18 December 2026
- **Issue:** [#425](https://github.com/Preckster/project-sisu/issues/425)
- **Builds on:** [the plan](../boa-swap.md), sections 3, 4.1, 4.6 to 4.9, 5 (milestones 4 and 10) and 8; [milestone 2's check](milestone-2-check.md) (#149), section 7; [milestone 3 broken into issues](milestone-3.md) (#292) and [its check](milestone-3-check.md) (#317), section 8; [the global interfaces](global-interfaces.md) (#316), "Known limits for milestone 4"; [the baseline](baseline/README.md), the list of reference tests without script

The plan gives milestone 4 one paragraph of work and one of check: the scripting crates build on Boa, and a page without script renders the same picture on both builds. This document turns that into 19 issues, each one pull request. It records what milestones 2 and 3 taught that bears on it (section 1), the decisions made to get from the plan to issues (section 2), the places where the plan's text does not hold as written, with evidence (section 3), and a first measurement, made by the compiler, of which files of the four scripting crates do not build on Boa and what they lack (section 4). Section 6 says which issues five developers can take side by side and which files each one owns; section 7 has the issues, ready to file.

**What was looked at.** `dev` at `b4c066e3` (the merge of #317) with the measuring script of this document on top (`bf2cd090`); the four scripting crates (`script` 880 Rust files, `script_bindings` 88, `script_webcrypto` 37, `script_webgpu` 46: 1,051); the census of direct engine calls (`etc/ci/engine_calls.txt` and `engine_calls_by_path.txt`); the manifests of the crates above `script` (`layout`, `servo`, `servoshell`); `mach`'s handling of features (`python/servo/command_base.py`); the executors of the web platform tests (`tests/wpt/tests/tools/wptrunner/wptrunner/executors/`); the stand-in (`preck/js/src/boa/`). Source paths without a link are in this repository. Everything counted was counted by the compiler through the script in [`measure/`](measure/script_on_boa.py), and section 10 gives the commands. Not counted by a script: the sizes of the issues (a judgement) and the facts that section 10 says were read from the code.

## In brief

| Question | Answer |
| --- | --- |
| What is the milestone, in issues? | **Nineteen**, in section 7: the Boa build's features and a ratchet in CI (1), the generator and `script_bindings` with every web feature (2), tracing (3), the engine and its runtime (4), a realm and a global for a window (5), `WindowProxy` (6), eight issues that each take one area of `script` and the two crates beside it to a Boa version that compiles, with stubs where a later milestone ports the path (7 to 13), servoshell building on Boa (14), the pictures and the page under the ban (15, 16), the two measurements that milestones 2 and 3 handed on (17, 18), and the check (19). |
| How big is it? | **The compiler finds 284 errors in 78 files** (72 of the 1,051 written by hand, and 6 generated; section 4), with every web feature on, and a measurement-only stand-in for two errors of `script_bindings`. After the first slice: 273 in 75. `script`: 194 errors in 64 files; `script_webgpu`: 82 in 10 (73 of them in two generated files); `script_webcrypto`: 8 in 4; `script_bindings`: 10 in 2, all with a web feature on. **This is a floor:** rustc does not type-check what it could not resolve, and does not borrow-check a crate that has errors, so more appear as names are added (section 4.5). |
| The 49 files that call the engine's API? | 53 by the census today (49 by import, 4 by path), listed with their size in section 4.3: **34 fail, 19 build already** (17 of them `script_bindings`'s, which milestone 3 ported). |
| Does the stand-in carry the files that call no engine function (plan, risk R1 and wall observation 2)? | **So far, yes: 38 of those 998 files fail (3.8%), against the wall at 30%.** Eleven of the 38 lack only a name that `script_bindings` gates to SpiderMonkey (8: `temp_cx` and the like) or a `Finalize` that one macro writes (3); section 4.4. It is a floor too. |
| Which come first? | **1, 2, 3, 4 and 9, side by side** (section 6): they touch disjoint files. 2, 3 and 9 merge after 1, and 4 after 1, 3 and 9, because it uses names that 3 and 9 add (section 6.1). 3 is small; its first part landed with this document. The critical path is 1, then 4 with 9 beside it, then 5, 6, 14, 16 and 19. |
| Can a first slice land with the document? | **Yes, one line.** Script's own `unsafe_no_jsmanaged_fields!` now writes `Finalize` as `script_bindings`'s does; it is nothing on SpiderMonkey. It removes 11 of the 194 errors of `script`, and 3 files build (section 9). The measurement lands as a script. |
| Does Boa have to change? | **No**, for this milestone (section 5). Nothing that the compiler reports is about Boa's own interface. `function-realm` (milestone 3's check) is first needed when script runs in a frame, which is milestone 5's; `interrupt` stays milestone 7's, `foreign-buffers` 6a's, `host-objects` 6e's. |
| Does the plan hold? | In outline, yes. **Ten places do not hold as written** (section 3). The two that cost most: `./mach build --features boa` builds SpiderMonkey, with its compilers (item 2); and a page without script still runs the engine: a realm, a global, a `WindowProxy`, a wrapper for every node and a microtask checkpoint after every task, so "creating the engine, a realm and a global" is working code and not a stub (item 4). The pull request proposes the changed text for the plan's milestone 4 and its wall observation 2. |

## 1. What milestones 2 and 3 taught that bears on milestone 4

| Finding | Where | What it means for milestone 4 | Issue |
| --- | --- | --- | --- |
| The check of `script_bindings` on Boa is `--no-default-features --features boa`: with both features on, `preck-js` gives SpiderMonkey ("`spidermonkey` wins"). Only `script_bindings` has the two features. | [milestone-3.md](milestone-3.md), section 3, item 4; [stand-in-slice-1.md](stand-in-slice-1.md), row 17 | Every crate above it that names a scripting crate must take it without its default feature and hand the engine down, up to `servoshell`, or the Boa build is SpiderMonkey's. | 1 |
| The check of milestone 3 ran `script_bindings` with no web feature. | [milestone-3-check.md](milestone-3-check.md), section 2 | With the web features of a real build (`subtlecrypto`, `webxr`) it does not build on Boa: 10 errors (section 4.1). | 2 |
| The concrete bindings of `script` (`CGConcreteBindingRoot`, `CGDomObjectWrap`, the lists of `DomTypeHolder`) were not compiled. | [milestone-3-check.md](milestone-3-check.md), section 8, item 1 | **They compile**, except three bounds of `WindowProxy` in `DomTypeHolder.rs` (section 4.2). The concrete bindings of `script_webgpu` and `script_webcrypto` do not: the Boa back end writes them as SpiderMonkey's (76 errors). | 2, 6 |
| The page world's wrapper is made when an object is reflected (D4 of milestone 2), at about 1.4 µs and 300 bytes. Interface objects are defined eagerly in each realm (D7 of milestone 3): 5.8 ms and 5.0 MB for the page's realm. | [milestone-2-check.md](milestone-2-check.md), section 4; [interface-objects.md](interface-objects.md) | A page without script reflects every node that the parser makes and defines every interface of its realm. "Pages without script render" exercises the whole generated identity and `Wrap`, and `define_all_exposed_interfaces` must run when a window's realm is made. | 5, 18 |
| Every global is its own world today (`next_global_world`, `preck/js/src/boa/dom/wrap.rs:535`); a same-origin frame or the next document would get world 1, 2, …, and `Reflector::get_jsobject` would be null for its objects. | [global-interfaces.md](global-interfaces.md), "Known limits for milestone 4"; milestone 3's check, section 8, item 5 | The decision is taken here (D6) and carried out in issue 5. | 5 |
| `script` has to change in known places: `throw_dom_exception` to `throw_error`; `trace_roots` and the 17 callers of `as_ref_slice`; the places that take a pointer before `from_box`; `DomObject` bounds; `type_id()`; the custom element registry; the realm creation that calls `define_all_exposed_interfaces`. | Milestone 3's check, section 8, item 8, and its pages | Each is given to the issue that owns the file (section 7). | 4, 5, 6, 8, 9 |
| The stub count does not read `preck/js`, where one stub (`6a`, `buffers.rs`) is. | Milestone 3's check, section 3 | The count of this milestone has to read `script`, `script_webcrypto`, `script_webgpu` and `preck/js` as well; it becomes the plan's starting figure. | 1, 19 |
| A real `Node` has not been measured; `size_of.rs` has no assertions for the Boa build. | [milestone-2-check.md](milestone-2-check.md), section 7 | Needs `script` to build on Boa, so after issue 14. | 17 |
| The glue of the real interfaces compiles and has never run; the check's figures (time, memory, size) are to be repeated for `script`. | Milestone 3's check, sections 7 and 8, items 3 and 4 | Issue 18 runs it in tests; issue 19 repeats the figures. | 18, 19 |
| `function-realm` is needed when a callback made in one realm is called from another; it shows "when a second realm exists, which a same-origin frame is". | Milestone 3's check, section 8, item 6 | Nothing is called in milestone 4 (no script runs). It stays the orchestrator's, for milestone 5 (section 5). | none |
| Two unused imports under SpiderMonkey in `components/script_bindings/import.rs` (lines 33 and 36). | Milestone 3's check, section 8, item 9 | Left to issue 2, which owns `script_bindings`'s Boa side and its imports. | 2 |
| The first monthly merge changed `weakref.rs` so that a weak reference may name a parent type of the object's class, which the Boa twin (`components/script_bindings/boa/weakref.rs`) does not copy; and it replaced `MutNullableDom::if_is_some` with `is_some`, which the stand-in's `MutNullableDom` lacks. "Whether the new behaviour has to be matched shows in milestone 4." | The plan, section 10 (#426) | The compiler did not report either in this measurement. Issue 3, which owns the weak references of `script`, checks both and matches them. | 3 |

## 2. Decisions made here

The plan leaves these open or does not see them. They are written down once, so that no issue decides them again, and each issue that depends on one repeats it.

**D1. The Boa build is the default build with the engine swapped.** `./mach build --features boa` builds `servoshell` with its default features (`default_base`, the web features, `media-gstreamer`) **without `js_jit`**, with `boa` and not `spidermonkey`. `script`, `script_webcrypto`, `script_webgpu`, `servo` and `servoshell` get the features `spidermonkey` (default) and `boa`, as `script_bindings` has them; each crate that names a scripting crate (`layout`, `servo`, `tests/unit/script`, and the root's workspace entries) takes it with `default-features = false` and hands its own choice down, so that one `--features boa` at the top reaches `preck-js`. `mach` rewrites the features for `--features boa` as it already does for `--media-stack dummy` (`command_base.py`, lines 785 to 796: `--no-default-features` and the default list without `js_jit`). `js_jit` turns on `preck-process`'s `engine-makes-machine-code`, which lifts the ban on new machine code; it never goes with `boa`. `crown` is not run on Boa (milestone 2, D5). SpiderMonkey stays the default until milestone 10.

**D2. Progress is a ratchet in CI, with one list of files for each issue.** The files that do not build on Boa are listed, one file of the list for each issue of section 7, in `docs/design/boa-swap/measure/boa-not-yet/issue-NN.txt` (NN is this document's number), as section 7 gives them. A step of the Clippy-style job runs the Boa check of `script` with every web feature (`--message-format=json`, `--keep-going`) and `script_on_boa.py ratchet`, which fails when a file has an error and is in no list, and when a file is listed and has none. So a list only shrinks, and a change on SpiderMonkey that breaks the Boa build of a file that built is caught on the pull request that makes it. The monthly merge may add files to a list, and says so. Issue 14 removes the lists and the step becomes a plain `cargo check` that passes.

*Whose list a pull request edits.* A pull request edits its own list, and other issues' lists in two cases only, because its change alters what the compiler sees in files it does not own: (a) it **removes from any list the files that its change makes build** (issue 3's names make the stream files of list 8 and `htmlslotelement.rs` of list 9 build without an edit); (b) it **adds to the owner's list the files that its change makes fail**: a name added can bring out errors that the compiler could not see before in a file that built (section 3, item 9), and a file that is in no issue's row goes to the list of the issue whose change made it fail. It edits nothing else in those files. Its text names each file it moved, from which list to which, and the owner's issue is told in a comment; a file that fails after its owner's issue is merged gets a follow-up issue, proposed in the pull request. So the ratchet stays strict, and the pull request that changes the count also changes the lists, in the same commit.

**D3. A path that a later milestone ports is a stub, and the stub names the milestone.** `js::boa_stub!("<what>", "<marker>")`, which compiles and panics with the file and the line, as the plan's "one macro" asks, with the marker of the milestone that ports it: `5`, `6a` to `6e`, `7`, `8` or `9`, never an issue of this milestone. `measure/stub_count.py` reads `script`, `script_webcrypto`, `script_webgpu` and `preck/js` as well (issue 1); its count at issue 19 is the plan's starting figure, and from then on it only falls. **A stub must not be on the path of a page without script:** issues 15 and 16 run pages, and a panic there is a failed check, not a stub to leave.

**D4. New names of the stand-in go into one module for each issue.** Many issues need names of `js` that Boa lacks (section 4.2), and `preck/js/src/boa/jsapi.rs`, `rust.rs` and `glue.rs` would be edited by all of them. Issue 1 makes empty modules `preck/js/src/boa/script/<area>.rs`, one for each issue that adds names (their names are in section 6), and re-exports each one's `jsapi`, `wrappers2`, `glue`, `jsval`, `rust` and `gc` items from the module of `js` where `mozjs` has them, with a glob. Each issue then edits only its own module. A name that two areas need is added once, by the issue that section 6.1 gives it to, and every other issue with a file that uses it merges after that one, **unless** the use is on a path that a later milestone ports (running a script or a module, cloning, interrupting script): then the file's owner puts the use under `spidermonkey`, writes the stub of D3 in its place, and needs nothing of the other issue. Section 6.1 lists every name that files of two areas lack, who adds it, and which uses wait and which are stubbed. Milestone 3's D4 still holds: SpiderMonkey's glue interface (its tables, hooks, proxy traps and class flags) is not offered; a file that uses it gets a Boa version of the items that do.

**D5. Servo's text is edited as little as possible.** A file of `script` that needs a Boa version keeps SpiderMonkey's text and puts `#[cfg(feature = "spidermonkey")]` on the items that change; the Boa items are written beside them, under `#[cfg(feature = "boa")]`, in the same file when they are short, and in a file under `components/script/boa/` that mirrors the file's path when they are not (milestone 3 did the same with `components/script_bindings/boa/`). Gating is done inside the file, not on its `mod` line, so that `lib.rs` and the `mod.rs` files are not edited by several issues. Each pull request gives the lines it added and removed in Servo's own files, as milestone 3's issue 1 did for `codegen.py`, because the monthly merge (plan, R8) meets them.

**D6. The `Window`s of a page share the page world; only isolated worlds get a number of their own.** Milestone 3's check asked whether a same-origin frame, or the next document after a navigation, is world 1, 2 and so on (section 1). It should not be: in the plan's 4.7 a world is an isolated world of one page, and same-origin frames share one wrapper for each DOM object in browsers (identity and expandos). So every page global, and every worker's global on its own thread, is `PAGE_WORLD`, and `next_global_world` is replaced by a counter that only the worlds of milestone 9 take. A wrapper's prototype is taken from the realm of the object's global (the global given to `reflect_dom_object`), not from "the world", because two realms of one world have two sets of prototypes. Frames of different origins in one process also share `PAGE_WORLD`; they meet only at `WindowProxy` and `Location`, which is the plan's 4.6 and milestone 6e. Issue 5 carries this out, with a test of two same-origin windows and one node.

**D7. The JavaScript debugger is not built on Boa.** The plan says the debugger of the developer tools "is switched off on Boa from milestone 4 and removed" at milestone 10 (risk R13). On Boa, `components/script/dom/debugger/` is left out under `boa`, and the `devtools` feature builds without it; the developer tools' other parts stay. Issue 10.

**D8. Every feature of the default build is built on Boa, `webgpu` included.** WebGPU's array buffer over memory that Boa does not own (`datablock.rs`) is the stand-in's one `6a` stub already; the rest of `script_webgpu` builds. Leaving a feature out of the Boa build would make a second set of features to keep building until milestone 10.

**D9. The pictures are taken with Servo's legacy executor.** `./mach test-wpt` with the product `servo` uses WebDriver, which runs script in the page before every reference test (`executorwebdriver.py`, line 1444, `execute_script` at the start of `do_test`), so it cannot run on Boa before milestone 5. `./mach test-wpt --legacy` (product `servo_legacy`, `executorservolegacy.py`, `screenshot` at line 247) starts `servoshell --exit --output` for each test and runs no script. Both builds are run with `--legacy`, so the comparison is like with like.

**D10. Who edits which files** is section 6. Where two issues need the same file, one of them owns it and the other merges after it; no issue edits a file another issue owns while that issue is open.

## 3. Where the plan does not hold as written

**1. The counts (plan, milestone 4, Work; wall observation 2).** The plan has "the 961 files that import no function of the engine's API" and "the 49 that do", of 1,010. Today the four crates have **1,051** Rust files (the merge of Servo of 16 December and milestone 3's new files), and the census of direct engine calls has **53**: 49 that import `js::rust::wrappers2`, `js::rust::wrappers` or `js::glue`, and 4 that call them by path (`etc/ci/engine_calls_by_path.txt`). The rest is **998**. *What changes:* the plan's text gets the figures of today, and section 4 lists the 53.

**2. `./mach build --features boa` builds SpiderMonkey, with its compilers (plan, milestone 4, Goal).** Only `script_bindings` has an engine feature; `script` and the two crates beside it take `js` with its default feature, which is SpiderMonkey, and `layout` and `servo` take `script` with its defaults, so `boa` would be on beside `spidermonkey`, and `spidermonkey` wins. `servoshell`'s `default_base` holds `js_jit`, and `servo`'s `js_jit` turns on `preck-process`'s `engine-makes-machine-code` (`components/servo/Cargo.toml`, line 82), which lifts the ban on new machine code in content processes (`preck/process/src/lockdown.rs`, line 121). *What changes:* D1, issue 1.

**3. "The scripting crates build" is not only `script` (plan, milestone 4, Goal).** Milestone 3's check built `script_bindings` with no web feature. With the web features of a real build it does not build on Boa: **9 errors** where a dictionary of `SubtleCrypto` holds an `ArrayBuffer` member (`Option<typedarray::ArrayBuffer>`, a `TypedArray` on the stack, which has no `Trace`), in the generated `SubtleCryptoBinding.rs`, and **1** where `Finger`'s trace in `components/script_bindings/trace.rs` (line 296) is written in the form that asks for `Finalize`, which `Hand`'s (written with `mark_custom:`) does not. The concrete bindings of `script_webgpu` and `script_webcrypto` are written as SpiderMonkey's (76 errors). *What changes:* issue 2, and the CI step of milestone 3 runs with every web feature.

**4. A page without script still runs the engine (plan, milestone 4, Work: "Creating the engine, a realm and a global for a window").** The plan's sentence reads as a small part of the work. On a page with no script element, `script` still makes a runtime for the script thread, a realm and a global for the `Window` with every interface object defined (D7 of milestone 3), a `WindowProxy` for its browsing context (`components/script/event_loop/script_window_proxies.rs`, line 144), a wrapper for every node that the parser reflects (D4 of milestone 2), and runs a microtask checkpoint after each task (`perform_a_microtask_checkpoint`, `script_thread.rs`, line 4617). Promises are made by objects that a page can have without script (`fontfaceset.rs`, line 94, for one). None of that can be a stub (D3). *What changes:* issues 4, 5, 6 and 8 make these paths work, not only compile; issues 15 and 16 prove it.

**5. The reference tests cannot be run with Servo's default executor (plan, milestone 4, Check).** D9: the WebDriver executor runs script before each test. The list of tests without script, [`baseline/script-free-reftests.txt`](baseline/script-free-reftests.txt) (21,066 of 26,195), holds one test marked `reftest-wait`, which waits for script and cannot finish; the baseline's README says milestone 4 should leave it out. *What changes:* issue 16 runs `--legacy` on both builds, without that one test.

**6. "A page load passes under the no-new-machine-code ban" needs the content process and the test lockdown (plan, milestone 4, Check; 4.8).** The ban is set only in a content process, so only with `--multiprocess`, and only when the build has not lifted it (item 2); `servoshell --sandbox` (`-S`, `ports/servoshell/prefs.rs`, line 535) asks for the test lockdown, which includes the ban on Linux. *What changes:* issue 15's command is `servoshell --multiprocess --sandbox --headless --exit --output …` on the Boa build, and its test fails if the content process did not start under the ban.

**7. What the checks of milestones 2 and 3 handed on is not in the plan's text.** The real `Node` and `size_of.rs` (milestone 2's check, section 7), the real glue running, the figures for `script`, the worlds and the changes in `script` (milestone 3's check, section 8). *What changes:* issues 5, 17, 18 and 19, and the plan's check names them.

**8. The debugger is switched off "from milestone 4" in the plan's milestone 10, and not in milestone 4's work.** *What changes:* D7, issue 10.

**9. The count is a floor, not the size.** rustc does not type-check an expression whose names it could not resolve (it gives them an error type and says nothing more about them), and `cargo check` does not borrow-check a crate that has errors at all. So the 284 errors of section 4 are what the compiler could see past the first missing name of each place. The size of the work shows as names are added, and D2's lists are how it is followed; issue 14 gives the first figure without the floor. A file that builds now can still fail later, when a name of another file it uses changes type.

**10. Wall observation 2 measures "files that had to be edited", and a file that builds today may still be edited.** The measurement here is of files that fail; a file is also edited when an issue changes an item that other files use (for example the bounds of `DomObject`, section 1). *What changes:* issue 19 counts, from `git diff` of the milestone, the files of the 998 that were edited, which is the plan's measure, beside the files that failed at the start (38).

## 4. A first measurement: which files fail, and what they lack

### 4.1 How it was measured

`script_bindings` is the only crate that has the two features, so the measurement gives the other three the same features first, in a checkout that is thrown away ([`measure/script_on_boa.py`](measure/script_on_boa.py) `manifests`), and then asks `cargo check` for its messages as JSON, crate by crate. `script_on_boa.py report` takes each error of the four crates, finds the crate's file it is in (following macro expansions back), and groups the files by what they lack. [`measure/script_on_boa.sh`](measure/script_on_boa.sh) runs the whole of it; section 10 gives the commands.

Two errors of `script_bindings` would stop everything behind it (item 3 of section 3), so the measurement puts two edits in their place, **for the measurement only** (`script_on_boa.py stand-ins`): `Finger`'s trace in the form `Hand`'s has, and a `Trace` that traces nothing for a `TypedArray` on the stack. The second is not a fix (issue 2 makes a dictionary member keep its buffer). And `script` is checked **without `script_webcrypto` and `script_webgpu`** (`manifests --without-webcrypto`, which also takes out the `webgpu` feature), so that it is reached whatever those two do; the one error that this causes in `script` itself (`components/script/dom/webcrypto/mod.rs`, line 14, a path into the left-out crate) is seen on SpiderMonkey too, with the same command, and is the only error there, so it is subtracted. The two crates are checked on their own.

| Run | Command (the engine and features; all `--no-default-features`) | Result | Time, largest process |
| --- | --- | --- | --- |
| 1 | `servo-script-bindings`: `boa` and every web feature, without the stand-ins | 10 errors (9 `subtlecrypto`, 1 `webxr`) | (run 1) |
| `sb` | the same, with the stand-ins | builds | 55 s, 1.8 GiB |
| `webcrypto` | `servo-script-webcrypto`: `boa,subtlecrypto` | 8 errors in 4 files | 41 s, 1.5 GiB |
| `webgpu` | `servo-script-webgpu`: `boa` | 82 errors in 10 files | 70 s, 1.6 GiB |
| `scriptA` | `servo-script`: `boa`, `brotli-compression-stream`, `webgl`, `webxr`, `gamepad`, `devtools` | 195 errors in 65 files (194 in 64 without the subtracted one) | 90 s, 1.7 GiB |
| `scriptmin` | `servo-script`: `boa` alone | 190 errors in 64 files | 43 s, 1.5 GiB |
| `scriptsm` | `scriptA`'s command with `spidermonkey` | 1 error (the subtracted one) | 7 min 17 s, 3.0 GiB |

The times are of checks that stop at the first crate with errors, after earlier runs in the same tree, on a shared host (load average 10 to 32); they are not the cost of a check of `script` on Boa, which issue 19 measures when it builds. The web features change little: `scriptA` has five errors more than `scriptmin`, all `devtools` (the console and the debugger).

### 4.2 By crate, and by what the files lack

`report` on the four runs together (`sb`, `webcrypto`, `webgpu`, `scriptA`), and run 1 for `script_bindings`'s two files:

| Crate | Rust files | Files with an error | Errors |
| --- | ---: | ---: | ---: |
| `script` | 880 | 64 (63 written by hand, and the generated `DomTypeHolder.rs`) | 194 |
| `script_bindings` (run 1) | 88 | 2 (the generated `SubtleCryptoBinding.rs`, `trace.rs`) | 10 |
| `script_webcrypto` | 37 | 4 (`subtlecrypto.rs`, three generated concrete bindings) | 8 |
| `script_webgpu` | 46 | 10 (8 written by hand, `ConcreteInheritTypes.rs`, `ConcreteBindings/WebGPUBinding.rs`) | 82 |
| **The four crates** | **1,051** | **80** (73 written by hand, 7 generated) | **294** |

Without `script_bindings`'s run 1, which the stand-ins stand for: **284 errors in 78 files** (72 written by hand, 6 generated), the figure of the rest of this document. The table below is `report`'s, less the one subtracted error.

What the files lack, by the first thing the compiler names (a file can be in more than one row; "alone" is the files with nothing else; one row for each module of `js` where the name would be in `mozjs`):

| What is lacking | Files | Alone | Errors |
| --- | ---: | ---: | ---: |
| a name of `js::jsapi` | 34 | 7 | 45 |
| a name of `js::rust::wrappers2` (the engine's functions) | 29 | 4 | 32 |
| a name of `script_bindings` or of the generated code (SpiderMonkey-only items, the concrete bindings of the two crates) | 20 | 11 | 56 |
| a trait that a type does not have (`E0277`): mostly `Finalize`, which Boa's `Trace` asks for | 20 | 10 | 32 |
| a name of `js::rust` | 17 | 3 | 20 |
| another name that does not resolve (mostly `D` in `script_webgpu`'s generated `ConcreteInheritTypes.rs`, 35) | 16 | 3 | 58 |
| a name of `js::glue` | 13 | 0 | 13 |
| a name of `js::jsval` (`PrivateValue`) | 5 | 0 | 5 |
| other errors of types (`E0599` 3, `E0046` 3, `E0053` 3, `E0252` 5, `E0038` 1, `E0050` 1) | 9 | 3 | 16 |
| a name of `js::gc`, `js::offthread`, `js::jsid`, the crate root | 7 | 1 | 7 |

125 names do not resolve, counting the first name of each error, as `report` does (`names`, which reads every name of an import, finds 314 in run 4, 63 of them in more than one file). The ones that most files lack: `js::jsapi::CallArgs` (7 files), `root_from_object` of `script`'s own `conversions.rs` (5), `js::jsval::PrivateValue` (5), `script_bindings::script_runtime::temp_cx` (4 files by import, 2 by path), `js::jsapi::HandleObject` (3), `js::rust::ParentRuntime` (3), `js::rust::wrappers2::JS_ParseJSON` (3), and 16 names that two files lack each. Section 6.1 says which issue adds each name that files of two issues lack.

### 4.3 The 53 files that call the engine's API directly

The census's files, with their lines and the errors of the measurement; "builds" is a file with no error. The issue is the one of section 7 that owns it.

| File | Lines | Errors | Issue |
| --- | ---: | ---: | --- |
| `components/script/dom/bindings/constructor.rs` | 410 | 3 | 9 |
| `components/script/dom/bindings/error.rs` | 432 | 3 | 9 |
| `components/script/dom/bindings/principals.rs` | 127 | 6 | 5 |
| `components/script/dom/bindings/structuredclone.rs` | 794 | 5 | 11 |
| `components/script/dom/bindings/trace.rs` | 273 | 10 | 3 |
| `components/script/dom/bindings/utils.rs` | 186 | 7 | 5 |
| `components/script/dom/console.rs` | 1,491 | 9 | 10 |
| `components/script/dom/debugger/debuggerglobalscope.rs` | 826 | 1 | 10 |
| `components/script/dom/event/eventtarget.rs` | 1,281 | 4 | 7 |
| `components/script/dom/globalscope/globalscope.rs` | 3,418 | 5 | 5 |
| `components/script/dom/html/form_controls/htmlinputelement.rs` | 3,276 | 2 | 10 |
| `components/script/dom/indexeddb/key.rs` | 859 | 4 | 11 |
| `components/script/dom/node/customelementregistry.rs` | 1,727 | 3 | 8 |
| `components/script/dom/promise/promise.rs` | 768 | 4 | 8 |
| `components/script/dom/stream/readablestreamdefaultcontroller.rs` | 874 | builds | |
| `components/script/dom/testing/testbinding.rs` | 1,239 | builds | |
| `components/script/dom/window/window.rs` | 4,677 | 7 | 5 |
| `components/script/dom/window/windowproxy.rs` | 2,108 | 11 | 6 |
| `components/script/dom/worklet/paintworkletglobalscope.rs` | 674 | 2 | 12 |
| `components/script/dom/worklet/worklet.rs` | 1,041 | 3 | 12 |
| `components/script/dom/xmlhttprequest/xmlhttprequest.rs` | 1,859 | 1 | 10 |
| `components/script/event_loop/script_thread.rs` | 5,029 | 4 | 5 |
| `components/script/event_loop/webdriver_handlers.rs` | 2,141 | 3 | 10 |
| `components/script/fetch/body.rs` | 1,137 | 1 | 10 |
| `components/script/runtime/job_queue.rs` | 343 | 9 | 4 |
| `components/script/runtime/script_runtime.rs` | 1,511 | 11 | 4 |
| `components/script/scripting/fetching_options.rs` | 159 | 1 | 7 |
| `components/script/scripting/module_loading.rs` | 633 | 3 | 7 |
| `components/script/scripting/script_execution.rs` | 467 | 5 | 7 |
| `components/script/scripting/script_module.rs` | 1,227 | 5 | 7 |
| `components/script/window_named_properties.rs` | 281 | 8 | 6 |
| `components/script_bindings/buffer_source.rs` | 1,000 | builds | |
| `components/script_bindings/callback.rs` | 501 | builds | |
| `components/script_bindings/constructor.rs` | 216 | builds | |
| `components/script_bindings/conversions.rs` | 870 | builds | |
| `components/script_bindings/import.rs` | 241 | builds | |
| `components/script_bindings/interface.rs` | 729 | builds | |
| `components/script_bindings/interfaces.rs` | 189 | builds | |
| `components/script_bindings/observablearray.rs` | 666 | builds | |
| `components/script_bindings/permanent_root.rs` | 56 | builds | |
| `components/script_bindings/principals.rs` | 131 | builds | |
| `components/script_bindings/proxyhandler.rs` | 1,166 | builds | |
| `components/script_bindings/record.rs` | 223 | builds | |
| `components/script_bindings/str.rs` | 312 | builds | |
| `components/script_bindings/trace.rs` | 529 | builds (with the stand-in; 1 error without, item 3 of section 3) | 2 |
| `components/script_bindings/utils.rs` | 1,017 | builds | |
| `components/script_bindings/wrap.rs` | 172 | builds | |
| `components/script_webcrypto/subtlecrypto.rs` | 7,061 | 5 | 13 |
| `components/script_webgpu/datablock.rs` | 142 | 1 | 13 |
| `components/script/dom/bindings/function.rs` (by path) | 61 | 2 | 8 |
| `components/script/dom/workers/workerglobalscope.rs` (by path) | 1,372 | 2 | 12 |
| `components/script/engine/init.rs` (by path) | 185 | 3 | 4 |
| `components/script_bindings/js.rs` (by path) | 362 | builds | |

**34 of the 53 fail and 19 build.** The 17 files of `script_bindings` that build do so because milestone 3 gave them Boa versions or gated their SpiderMonkey items; the names that some of them gate are what files of `script` lack (`principals`, `temp_cx`, `is_dom_proxy`, `serialize_jsval_to_json_utf8`, …). The 32 failing files of `script` have 40,773 lines; the largest are `script_thread.rs` (5,029, 4 errors), `window.rs` (4,677, 7) and `globalscope.rs` (3,418, 5), and the most errors are in `windowproxy.rs` and `script_runtime.rs` (11 each).

### 4.4 The 998 files that call no engine function

**38 of the 998 fail (3.8%), with 52 errors**, against the plan's wall of 30% (observation 2), and 6 generated files. By what they lack:

- **3 lack only the `Finalize`** that script's own `unsafe_no_jsmanaged_fields!` did not write (`cssrulelist.rs`, `dedicatedworkerglobalscope.rs`, `sharedworkerglobalscope.rs`; the macro's other uses gave 8 more errors in `trace.rs`, `script_thread.rs` and `window.rs`). The first slice (section 9) is that one line.
- **8 lack a name that `script_bindings` gates to SpiderMonkey**, which the issue owning that file of `script_bindings` adds: `temp_cx` (`stylesheet_loader.rs`, `servoparser/mod.rs`, `servoparser/html.rs`, `treewalker.rs`), `during_gc_collection` (`document_loader.rs`), `trace_live_domreferences` (`refcounted.rs`), `js_string_to_code_units` (`textencoderstream.rs`), `serialize_jsval_to_json_utf8` (`fetch/response.rs`).
- **3 lack a function of `script`'s own `conversions.rs`** that is gated to SpiderMonkey (`root_from_object`, `private_from_object`, `native_from_object_static`): `conversions.rs` itself, `messageport.rs`, `node.rs`.
- **6 are tracing**: hand-written `JSTraceable` impls in SpiderMonkey's form (`weakref.rs`, `range.rs`, `root.rs`, `storage.rs`), a `Traceable` that `Rc<T>` lacks (`timers.rs`), and a trait that is not `dyn`-compatible on Boa (`FormControl`, `htmlformelement.rs`).
- **11 lack a name of `js` that they use without calling the engine**: `CallArgs` (the two queuing strategies), `Rootable` and `Traceable` of `js::rust` (two stream files), `Initialize` of `js::gc` (`htmlslotelement.rs`), `js::offthread` (`htmlscriptelement.rs`, which also lacks a `Traceable`), `CompilationType` (`trustedscript.rs`), `describe_scripted_caller` (`csp.rs`), `JS_AddInterruptCallback` (`serviceworkerglobalscope.rs`), `GetScriptedCallerGlobal` (`settings_stack.rs`), and the property functions of `keyframeeffect.rs`.
- **7 are files of `script_webgpu`**: three take `HandleObject` from `js::jsapi` (`gpu.rs`, `gpuadapter.rs`, `gpudevice.rs`), two hold a type that has no Boa `Traceable` (`Range<u64>` in `gpubuffer.rs`, `Rc<PlanarTexture<D>>` in `gpuexternaltexture.rs`), `gpuqueue.rs` calls `byte_size` on `js::jsapi::Type`, and `lib.rs` imports `JSTraceable` twice. One more error of `gpu.rs` (`RequestAdapter`, a message of `constellation_traits` behind its `webgpu` feature, which `script` turns on) comes from checking the crate on its own, and is counted.

That is the floor of the plan's measure (section 3, items 9 and 10). The edits these need are small and mechanical, which is what the stand-in was designed for; the large edits are in the 32 files of section 4.3 and in the generator.

### 4.5 What the count does not say

- **What hides behind a missing name** (section 3, item 9). `script` alone has 122 errors of unresolved imports (`E0432`; 164 errors of resolution of any kind), which name most of the 125 names; every use of those names in the file is then unchecked.
- **The crates above `script`.** `layout`, `servo` and `servoshell` were not reached; they name no `js` (`grep` finds none in `components/servo` and `ports/servoshell` beyond feature names), so they should need only D1's features. Issue 14 finds out.
- **What runs.** Nothing was run. Whether a stub is on a page's path is issue 15's and 16's to find.
- **The time of a check or a build of `script` on Boa**, which is plan risk R9's figure (section 4.1). Issue 19.

## 5. Changes to Boa

**None is needed for this milestone.** Nothing that the compiler reports is about Boa's interface: every missing name is a name of `mozjs` that the stand-in or `script_bindings` does not offer yet, or a trait of ours. The rules for a change, when one is needed, are those of record 0003 and of milestones 2 and 3: one topic for each change, a pull request in `Preckster/boa`, nothing opened in `boa-dev`.

| Topic | Needed by | Why not in milestone 4 |
| --- | --- | --- |
| `function-realm` (milestone 3's check, section 8, item 6: `get_function_realm` made public) | A callback made in one realm and called from another: a same-origin frame with script | No script runs in milestone 4. **For the orchestrator, before milestone 5.** |
| `interrupt` | Stopping script (`JS_AddInterruptCallback`, three files of section 4) | Milestone 7; the three places are stubs marked `7` (issues 5, 12). |
| `foreign-buffers` | `script_webgpu/datablock.rs`, WebAssembly's memory | 6a and 8; the stand-in's one `6a` stub stays (D8). |
| `host-objects` | `WindowProxy`'s and `Location`'s cross-origin behaviour, `Window`'s named properties | 6e; issue 6 makes what a page without script needs of `WindowProxy` on a plain object, with the rest stubs marked `6e`. |
| (no topic) the size of Boa's heap for the memory reporter (`CollectServoSizes`, `script_runtime.rs`) | `about:memory` | Issue 4 reports the Rust side and says what the engine side lacks; if a figure for Boa's heap needs a change, it is proposed then, as a topic of its own. |

## 6. Side by side: waves, and who owns which files

Five developers can take **1, 2, 3, 4 and 9 at once**. Each issue owns the files listed for it below and no other issue edits them while it is open (D10). "Merges after" means that work can start at once, but the pull request waits for the other issue, because it uses a name or a step that the other adds.

| Wave | Issues | Starts when |
| --- | --- | --- |
| 1 | 1, 2, 3, 4, 9 | all five now; 2, 3 and 9 merge after 1, and 4 after 1, 3 and 9 (section 6.1). 3 is small, and its developer takes 7 or 11 next |
| 2 | 7, 11, 10, 8, 12, 13, 5 | 7, 10 and 11 now, merging after 9 (7 also after 1 and 3, 11 after 1); 8 after 4 and 9; 12 after 3 and 4, merging after 9; 13 after 2 and 10; 5 after 3, 4 and 9 |
| 3 | 6, then 14 | 6 after 5; 14 after 1 to 13 |
| 4 | 15, 16, 17, 18, then 19 | 15 to 18 after 14, side by side; 19 last |

**The critical path is 1, then 4 with 9 beside it, then 5, 6, 14, 16 and 19.** 4, 5 and 9 are the three large issues of `script` (L each). 4 and 9 are worked on at the same time, and 4 merges after 9, so whichever of the two takes longer is on the path: they are the first two issues to staff. 3, which 4 and 5 also wait for, is small; the others of wave 2 are shorter than 5 and fit beside it.

**Files each issue owns.** Paths without a crate are in `components/script/`. A `boa/` directory is the mirror of D5. The stand-in module is D4's `preck/js/src/boa/script/<area>.rs`; the list file is D2's `docs/design/boa-swap/measure/boa-not-yet/issue-NN.txt`.

| Issue | Files it owns (and edits nothing else) | Stand-in module | Names of section 4.2 it adds for others |
| --- | --- | --- | --- |
| 1 | the root `Cargo.toml` and `Cargo.lock`; the `Cargo.toml` of `script`, `script_webcrypto`, `script_webgpu`, `layout`, `servo`, `ports/servoshell` and `tests/unit/script`; `python/servo/command_base.py`; `.github/workflows/clippy.yml`; `docs/checks.md`; `measure/script_on_boa.py`, `measure/stub_count.py`, the new `measure/boa-not-yet/`; the re-export lines in `preck/js/src/boa/{mod,jsapi,rust,glue,jsval,gc}.rs` and the empty modules of `preck/js/src/boa/script/`; `components/script/boa/mod.rs` with its empty area modules, and the one line in `components/script/lib.rs` that declares it | (makes them) | none |
| 2 | `components/script_bindings/codegen/` (the Boa back end, its tests and goldens), `components/script_bindings/trace.rs`, `components/script_bindings/import.rs`; after 1: its step in `clippy.yml` and row in `docs/checks.md` | none | none |
| 3 | `dom/macros.rs`, `dom/bindings/trace.rs`, `dom/bindings/root.rs`, `dom/bindings/weakref.rs`, `dom/range/range.rs`, `dom/element/attributes/storage.rs`, `dom/css/cssrulelist.rs`, `dom/html/form_controls/htmlformelement.rs`, `event_loop/timers.rs`, `dom/workers/{dedicated,shared}workerglobalscope.rs`; `components/script_bindings/boa/weakref.rs`, `preck/js/src/boa/dom/mutable.rs`; and, before 4, 5 and 12 take those files, only the `JSTraceable` impls of `window.rs`, `worklet.rs` and `job_queue.rs` | `tracing.rs` | `Rootable`, `Traceable` (and the `Traceable` of `Rc<T>`), `Initialize` of `js::gc` |
| 4 | `engine/init.rs`, `runtime/script_runtime.rs`, `runtime/job_queue.rs`, `dom/bindings/refcounted.rs`, `event_loop/document_loader.rs`, `dom/servoparser/mod.rs`, `dom/servoparser/html.rs`, `dom/node/treewalker.rs`, `css/stylesheet_loader.rs`, `boa/runtime/`; `components/script_bindings/script_runtime.rs`, `components/script_bindings/refcounted.rs` | `runtime.rs` | `temp_cx`, `ParentRuntime`, `during_gc_collection`, `GetNonCCWObjectGlobal`, `JSGCParamKey`, `PromiseUserInputEventHandlingState` |
| 5 | `dom/globalscope/globalscope.rs`, `dom/window/window.rs`, `dom/bindings/utils.rs`, `dom/bindings/principals.rs`, `dom/bindings/settings_stack.rs`, `event_loop/script_thread.rs`, `boa/globals/`; `components/script_bindings/principals.rs`; `preck/js/src/boa/dom/{wrap,world,reflector}.rs` (D6) | `globals.rs` | `get_object_class`, `JSCLASS_IS_GLOBAL` |
| 6 | `dom/window/windowproxy.rs`, `window_named_properties.rs`, `event_loop/script_window_proxies.rs`, `boa/window_proxy/`; `components/script_bindings/proxyhandler.rs` | `window_proxy.rs` | none |
| 7 | `scripting/script_execution.rs`, `scripting/script_module.rs`, `scripting/module_loading.rs`, `scripting/fetching_options.rs`, `dom/html/scripting/htmlscriptelement.rs`, `dom/trustedtypes/trustedscript.rs`, `dom/security/csp.rs`, `dom/event/eventtarget.rs`, `boa/scripting/` | `execution.rs` | none (`Compile1`, `JS_ExecuteScript`, `transform_str_to_source_text` and `offthread` are used only on paths that are stubs, its own and issue 5's; section 6.1) |
| 8 | `dom/promise/promise.rs`, `dom/bindings/function.rs`, `dom/stream/bytelengthqueuingstrategy.rs`, `dom/stream/countqueuingstrategy.rs`, `dom/stream/readablestreamdefaultreader.rs`, `dom/stream/writablestream.rs`, `dom/node/customelementregistry.rs`, `boa/promise/` | `promises.rs` | none (issue 7's uses of its native functions and promise reactions are stubs; section 6.1) |
| 9 | `dom/bindings/error.rs`, `dom/bindings/conversions.rs`, `dom/bindings/constructor.rs`, `dom/node/node.rs`, `dom/html/htmlslotelement.rs`, `dom/animations/keyframeeffect.rs`, `boa/bindings/`; `components/script_bindings/conversions.rs`, `components/script_bindings/js.rs`; and only the calls of `as_ref_slice` in `dom/document/document_event_handler.rs`, `dom/event/pointerevent.rs`, `dom/execcommand/commands/outdent.rs`, `dom/execcommand/contenteditable/{node,selection}.rs`, `dom/gamepad/gamepad.rs` and `dom/webxr/{xrinputsourcearray,xrinputsourceschangeevent}.rs`, which no other issue owns | `values.rs` | `CallArgs`, `PrivateValue`, the handles (`Handle`, `HandleObject`, `HandleValue`, `MutableHandle`, `MutableHandleObject` and their `Raw` forms of `js::jsapi`), `IntoHandle`, `JSErrNum`, `UnwrapObjectStatic`, `GetArrayLength`, `IsConstructor`, `Construct1`, `SameValue`, `JS_ParseJSON`, the dates (`ClippedTime`, `NewDateObject`, `ObjectIsDate`, `DateGetMsecSinceEpoch`), `JS_DefineProperty`, `JS_HasOwnPropertyById`, `JS_GetPrototype`, `CompilationType`, `describe_scripted_caller`, `root_from_object`, `private_from_object`, `get_dom_class` |
| 10 | `dom/console.rs`, `dom/debugger/` (D7), `dom/xmlhttprequest/xmlhttprequest.rs`, `fetch/body.rs`, `dom/fetch/response.rs`, `dom/encoding/textencoderstream.rs`, `dom/html/form_controls/htmlinputelement.rs`, `event_loop/webdriver_handlers.rs`; `components/script_bindings/str.rs` | `web.rs` | `serialize_jsval_to_json_utf8`, `js_string_to_code_units` |
| 11 | `dom/bindings/structuredclone.rs`, `dom/globalscope/messageport.rs`, `dom/indexeddb/key.rs` | `clone.rs` | none (issue 5's use of the clone names in `principals.rs` is a stub; section 6.1) |
| 12 | `dom/workers/workerglobalscope.rs`, `dom/serviceworker/serviceworkerglobalscope.rs`, `dom/worklet/worklet.rs`, `dom/worklet/paintworkletglobalscope.rs` | `workers.rs` | none |
| 13 | `components/script_webcrypto/` (all), `components/script_webgpu/*.rs` (not `build.rs`) | `webapis.rs` | none |
| 14 | `Cargo.lock` (again), `docs/building.md`, `.github/workflows/clippy.yml` and `build-linux.yml` (the Boa steps), `docs/checks.md`, `measure/script_on_boa.py` and `.sh`, removes `measure/boa-not-yet/`; any file of `layout`, `servo` or `servoshell` that fails | none | none |
| 15 | a page and its test under `docs/design/boa-swap/pictures/`; then a step in `build-linux.yml` and a row in `docs/checks.md` | none | none |
| 16 | `docs/design/boa-swap/reftests-on-boa.md` and its result files | none | none |
| 17 | `tests/unit/script/size_of.rs`, `measure/dom_nodes.rs` | none | none |
| 18 | new files in `tests/unit/script/` for the glue of real interfaces; after 15: a step in `build-linux.yml` and a row in `docs/checks.md` | none | none |
| 19 | `docs/design/boa-swap/milestone-4-check.md`, the plan's text of milestone 4 | none | none |

**The files where issues would meet, and what keeps them apart:**

- `preck/js/src/boa/jsapi.rs`, `rust.rs`, `glue.rs`: only issue 1 edits them (D4).
- `components/script/lib.rs`, the `mod.rs` files of `script` and `components/script_bindings/lib.rs`: nobody edits them for gating (D5). An issue that must (a new module under `boa/`) adds one line in the `boa` module's own `mod.rs`, which issue 1 makes: `components/script/boa/mod.rs`, with one line for each area already in it.
- `docs/checks.md`, `clippy.yml`, `build-linux.yml`: issues 1, 2, 14, 15 and 18 each add a row and a step; 2 merges after 1, 18 after 15, and 14 comes after all of 1 to 13.
- `window.rs`, `job_queue.rs`, `worklet.rs`: issue 3 touches only their `JSTraceable` impls and is small; the owners (5, 4, 12) start on them after 3 merges, or rebase on it. (`script_thread.rs`'s one tracing error went with the first slice, section 9; `htmlscriptelement.rs` and `script_module.rs` have no `JSTraceable` impl of their own and need only 3's `Traceable` of `Rc<T>`, so 7 merges after 3.)
- The callers of `as_ref_slice` (milestone 3's [`dom-handles.md`](dom-handles.md): 13 of the 17 need a `&`, which is right on SpiderMonkey as well): issue 9 owns those lines in its own `node.rs` and in eight files that no issue owns, and edits nothing else in the eight.
- The names that files of two areas use: section 6.1.

### 6.1 The names that files of two areas lack

Every name that the compiler reports as unresolved in files of more than one issue (every name of each error of resolution, from run 4's output, by `script_on_boa.py names`, section 10), with the issue that adds it and what each other user does: **waits** (its issue merges after the one that adds the name; the "Depends on" lines of section 7 hold every edge) or **stubs** (D4: the use is on a path that a later milestone ports, so the owner gates it and writes the stub of D3, and needs nothing of the other issue). Names that only one issue's files lack, and that this issue adds itself, are not listed.

| Name | Added by | Other users, by issue (files) | So |
| --- | --- | --- | --- |
| `CallArgs` | 9 | 5 (`utils.rs`), 7 (`module_loading.rs`, `script_module.rs`), 8 (the two queuing strategies, `promise.rs`) | 5, 7 and 8 wait |
| the handles of `js::jsapi` and `js::rust` (`Handle`, `HandleObject`, `HandleValue`, `MutableHandle`, `MutableHandleObject`, and their `Raw` forms), `IntoHandle` | 9 | 4 (`script_runtime.rs`, `job_queue.rs`), 5 (`globalscope.rs`, `utils.rs`), 6, 7 (`script_module.rs`), 11 (`structuredclone.rs`), 13 (`gpu.rs`, `gpuadapter.rs`, `gpudevice.rs`) | all wait (13 through 10) |
| `PrivateValue` | 9 | 4 (`job_queue.rs`), 6 (`windowproxy.rs`), 7 (three files) | wait |
| `root_from_object`, `private_from_object` (`script`'s `conversions.rs`), `get_dom_class`, `UnwrapObjectStatic` | 9 | 4 (`script_runtime.rs`), 5 (`globalscope.rs`, `utils.rs`), 8 (`promise.rs`, `customelementregistry.rs`), 10 (`console.rs`, `webdriver_handlers.rs`), 11 (`messageport.rs`, `structuredclone.rs`) | wait |
| `JSErrNum`, `describe_scripted_caller` | 9 | 4 (`script_runtime.rs`), 6 (both files), 7 (`csp.rs`), 10 (`console.rs`) | wait |
| `JS_DefineProperty`, `JS_HasOwnPropertyById`, `SameValue`, `GetArrayLength`, `Construct1`, `IsConstructor`, `CompilationType` | 9 | 4 (`script_runtime.rs`), 5 (`window.rs`), 6 (`windowproxy.rs`), 7 (`trustedscript.rs`), 8 (`customelementregistry.rs`), 10 (`console.rs`), 11 (`key.rs`), 12 (`paintworkletglobalscope.rs`) | wait |
| the dates (`ClippedTime`, `NewDateObject`, `ObjectIsDate`, `DateGetMsecSinceEpoch`), `JS_ParseJSON` | 9 | 10 (`htmlinputelement.rs`, `body.rs`, `xmlhttprequest.rs`), 11 (`key.rs`), 13 (`subtlecrypto.rs`) | wait (13 through 10) |
| `ParentRuntime`, `GetNonCCWObjectGlobal`, `JSGCParamKey`, `PromiseUserInputEventHandlingState` | 4 | 5 (`globalscope.rs`, `script_thread.rs`), 8 (`promise.rs`), 12 (`workerglobalscope.rs`, `worklet.rs`) | wait |
| `get_object_class`, `JSCLASS_IS_GLOBAL` | 5 | 6 (`windowproxy.rs`) | wait |
| `serialize_jsval_to_json_utf8` | 10 | 13 (`subtlecrypto.rs`) | wait |
| `Rootable`, `Traceable`, the `Traceable` of `Rc<T>`, `Initialize` of `js::gc` (section 4.4) | 3 | 7 (`htmlscriptelement.rs`, `script_module.rs`), 8 (`promise.rs`, `readablestreamdefaultreader.rs`, `writablestream.rs`), 9 (`htmlslotelement.rs`) | 7 waits; 8 waits through 4; 9 does not: its file needs no edit, and 3's pull request takes it off list 9 (D2) |
| `AddPromiseReactions`, `IsPromiseObject`, the native functions (`JS_NewFunction`, `JS_GetFunctionObject`, `NewFunctionWithReserved`, `GetFunctionNativeReserved`, `SetFunctionNativeReserved`) | 8 (with `function.rs`) | 7 (`module_loading.rs`, `script_module.rs`, `eventtarget.rs`) | 7 stubs: module loading and dynamic import are `6c`, an event handler's compilation `5` |
| `Compile1`, `JS_ExecuteScript`, `transform_str_to_source_text` | 7, for its own files | 5 (`globalscope.rs`: `evaluate_js_on_global`, lines 2730 to 2744) | 5 stubs: running script is `5` |
| `JSStructuredCloneReader`, `JSStructuredCloneWriter`, `JS_ReadUint32Pair`, `JS_WriteUint32PairUnchecked` | 11, for its own files | 5 (`principals.rs`: writing and reading principals in a structured clone) | 5 stubs: cloning is `6d` |
| `JS_AddInterruptCallback` | nobody | 5 (`script_thread.rs`), 12 (`workerglobalscope.rs`, `serviceworkerglobalscope.rs`) | both stub: interrupting is `7` (section 5) |
| `JSScript` | nobody (3 does not offer it) | 3 (`trace.rs`), 7 (three files) | both gate it: compiled scripts are `5` and `6c` |

The count is a floor (section 3, item 9): a name used behind one that did not resolve is not reported, so a pull request that meets a name of another open issue that is not in this table adds it to the table in its text and either waits or stubs by D4's rule, and says which.

## 7. The issues

Nineteen, in the order they can be done. "Depends on" names issues of this list. **Size** is a judgement of the pull request's own lines, as in milestone 3: **S** under 300, **M** 300 to 900, **L** 900 to 2,000; an issue that grows past L is split by its author in the pull request's text, not silently. **Labels:** every issue has `phase-1` and `engine`. Every pull request of this repository passes the six checks and has signed-off commits, says in its text how to repeat what it ran, and:

- under SpiderMonkey, changes nothing: `./mach build`, `./mach test-unit` and the build-check page as before;
- leaves `etc/ci/check_engine_calls.py` with its lists unchanged or shorter (a Boa version calls the engine through `preck-js`, D4);
- empties or shortens its own list in `measure/boa-not-yet/` (D2), and gives the count of `script_on_boa.py report` before and after, and the stub count (D3) before and after;
- gives the lines added and removed in Servo's own files (D5);
- adds no stub with an issue of this milestone as its marker (D3).

### Issue 1: The Boa build: engine features up to servoshell, `mach --features boa`, and a ratchet in CI

**Goal.** One `--features boa` at the top builds every scripting crate on Boa, and CI follows which files do not build yet (D1, D2, D4; section 3, item 2).

**Acceptance criteria.**

- [ ] `script`, `script_webcrypto`, `script_webgpu`, `servo` and `servoshell` have the features `spidermonkey` (default) and `boa`, each handed on to `js`, `script_bindings`, `malloc_size_of` and the scripting crates below it; `layout`, `servo`, `tests/unit/script` and the root's workspace entries take the scripting crates with `default-features = false` and hand their choice on. `cargo tree -i mozjs -e features` for the Boa build of `servoshell` finds nothing. The pull request says how each crate is declared.
- [ ] `./mach build --features boa` (and `./mach check`) builds `servoshell` with `--no-default-features` and the default features without `js_jit`, like the rewrite of `--media-stack dummy`; `js_jit` and `boa` together is refused with a message. `crown` is not used with `boa`.
- [ ] `docs/design/boa-swap/measure/boa-not-yet/issue-NN.txt`, one for each issue of section 6 that owns a failing file, holding the files of section 4 that it owns; `script_on_boa.py ratchet <checkout> <cargo output>…` fails when a file with an error is in no list or a listed file has none, names the list in its message, and has a `--self-test` (not in `codegen/tests/`, which is issue 2's). The script's help and the row in `docs/checks.md` give D2's rule for other issues' lists: a pull request takes off any list the files its change makes build, and puts on the owner's list (or, for a file in no row, its own) the files its change makes fail, and says so in its text.
- [ ] A step in the Clippy-style job: `cargo check --locked -p servo-script --no-default-features --features boa,<the web features that script_bindings builds with today: webgpu, webgl, gamepad, devtools> --keep-going --message-format=json` and the ratchet; `script` depends on `script_webcrypto` and, with `webgpu`, on `script_webgpu`, so `--keep-going` checks all four crates. A row in `docs/checks.md`. (Issue 2 adds `subtlecrypto` and `webxr`.)
- [ ] D4's empty modules `preck/js/src/boa/script/{tracing,runtime,globals,window_proxy,execution,promises,values,web,clone,workers,webapis}.rs` and their glob re-exports; D5's `components/script/boa/mod.rs` with one empty module for each area.
- [ ] `stub_count.py` also reads `script`, `script_webcrypto`, `script_webgpu` and `preck/js` (milestone 3's check, section 3), behind an option of its own, so that the generator's tests that call it (`codegen/tests/test_boa.py`, issue 2's area) do not change; with the option it allows the markers of D3, and it has a `--self-test`, as the scripts of `etc/ci` have, run in issue 1's step.

**Depends on.** Nothing. **Boa.** None. **Size.** M.

### Issue 2: The generator and `script_bindings` with every web feature on Boa

**Goal.** `script_bindings`, `script_webcrypto`'s and `script_webgpu`'s generated code compile on Boa with the features of a real build (section 3, item 3).

**Acceptance criteria.**

- [ ] A dictionary member of a buffer-source type keeps its buffer alive on Boa (the 9 errors of `SubtleCryptoBinding.rs`: the member is held as `HeapArrayBuffer`, or the dictionary is traced, as the pull request decides and explains), with a test in the generator's test build under `gc-stress`.
- [ ] `Finger`'s trace in `components/script_bindings/trace.rs` is written with `mark_custom:` as `Hand`'s is.
- [ ] The Boa back end writes the concrete bindings and `ConcreteInheritTypes.rs` of `script_webgpu` and `script_webcrypto` for Boa (73 and 3 errors today: `Class`, `D`, imports defined twice), with goldens.
- [ ] The two unused imports of `import.rs` under SpiderMonkey are gone.
- [ ] `cargo check --locked -p servo-script-bindings --no-default-features --features boa,subtlecrypto,webgpu,webgl,webxr,gamepad,devtools` passes; milestone 3's step in `clippy.yml` runs with these features, and so does issue 1's ratchet; rows in `docs/checks.md`. (`script_on_boa.py stand-ins` is then not needed; issue 14 removes it, because issue 1 owns the script.)

**Depends on.** Nothing to start; merges after 1. **Boa.** None. **Size.** M.

### Issue 3: Tracing and the DOM traits of `script` on Boa

**Goal.** Every `JSTraceable` of `script` is a Boa `Trace`, and the traits that types of `script` implement fit Boa's (sections 4.2 and 4.4).

**Acceptance criteria.**

- [ ] Script's `unsafe_no_jsmanaged_fields!` writes `Finalize` (landed with this document, section 9).
- [ ] The hand-written impls in `dom/bindings/trace.rs`, `root.rs`, `weakref.rs`, `range.rs`, `attributes/storage.rs`, `window.rs` (`LayoutValue`), `worklet.rs` (`WorkletThread`) and `job_queue.rs` (`JobQueue`) are written with `js::custom_trace!` in the form that fits the type (with `mark_custom:` for a type that cannot have `Finalize`). The weak references (`MutableWeakRef`, `DOMTracker`, `WeakRangeVec`) use milestone 2's weak references (`js::dom::weak`), with a test that a dropped target is gone from the list after a collection.
- [ ] `Rc<T>` is `Traceable` on Boa (`timers.rs`, `htmlscriptelement.rs`, `script_module.rs`), in `preck/js/src/boa/script/tracing.rs`; `Rootable`, `Traceable` and `js::gc::Initialize` exist where `mozjs` has them, through issue 1's re-exports. The stream files (list 8) and `htmlslotelement.rs` (list 9) then need no edit: this pull request takes the ones that build off those lists (D2), and leaves on them, saying so, any that now fail on something else.
- [ ] `FormControl` (`htmlformelement.rs`, line 2062) is `dyn`-compatible on Boa; the pull request says which bound made it not so.
- [ ] `trace.rs`'s SpiderMonkey tracer functions (`CallScriptTracer` and the others) are gated to SpiderMonkey; `JSScript` has no Boa counterpart and is not offered.
- [ ] The two changes of the first monthly merge that the plan's section 10 names: the stand-in's `MutNullableDom` gets `is_some`, and `components/script_bindings/boa/weakref.rs` matches Servo's new `downgrade` (a weak reference that names a parent type), or the pull request says why it need not.

**Depends on.** Nothing to start; merges after 1 (its module `tracing.rs` and the re-exports of D4). **Boa.** None. **Size.** S.

### Issue 4: The engine and the script thread's runtime on Boa

**Goal.** `JSEngine::init` and `Runtime::new` make a Boa context for a script thread, with a job queue that works and a microtask checkpoint that runs (section 3, item 4). The worker runtimes compile and are milestone 7's.

**Acceptance criteria.**

- [ ] `engine/init.rs` and `runtime/script_runtime.rs` have Boa versions: one Boa `Context` and heap for each runtime, the settings that have a Boa counterpart (the stack limit, the collector's control of milestone 2), and none of SpiderMonkey's callbacks (the pull request lists each one of `Runtime::new` with what replaces it or why nothing does). `trace_roots` changes as milestone 3's `script-bindings-memory.md` says (the callers of `as_ref_slice` are issue 9's). `ParentRuntime` and `ThreadSafeJSContext` have the shape that workers need.
- [ ] `runtime/job_queue.rs` on Boa's `JobExecutor`: promise jobs are queued and run at a microtask checkpoint in order, an empty checkpoint does nothing, and `ClearKeptObjects` empties the weak references' kept list; tests in a runtime on a thread of its own, under `gc-stress`, ending with the orderly shutdown and no live DOM object.
- [ ] `temp_cx` and `during_gc_collection` (`script_bindings/script_runtime.rs`) and `trace_live_domreferences` (`refcounted.rs`) on Boa, so that the parser files, `treewalker.rs`, `stylesheet_loader.rs` and `document_loader.rs` build unchanged.
- [ ] The memory reporter (`CollectServoSizes`) reports the Rust side and says what Boa's side lacks (section 5). The content security policy's check of `eval` (`code_for_eval_gets` and `content_security_policy_allows`, `script_runtime.rs`, lines 343 and 366) is asked only when script compiles a string, so its Boa counterpart is a stub marked `5`.
- [ ] The names of section 6.1 that this issue adds for others are in `preck/js/src/boa/script/runtime.rs` with the paths of `mozjs`.
- [ ] Its files leave its list (D2).

**Depends on.** Nothing to start; merges after 1, 3 (`job_queue.rs`'s trace) and 9 (`PrivateValue` in `job_queue.rs`, line 19; `IntoHandle`, `root_from_object`, `private_from_object`, `get_dom_class`, `JSErrNum`, `CompilationType` and the handles in `script_runtime.rs`; section 6.1). **Boa.** None. **Size.** L.

### Issue 5: A realm and a global for a window, and the page world

**Goal.** `script` makes a `Window`'s realm and global on Boa with every interface object, and reflects the DOM objects of the page into it (section 3, item 4; D6).

**Acceptance criteria.**

- [ ] `globalscope.rs`, `window.rs`, `dom/bindings/utils.rs` (the `DomHelpers` of `script`, with `call_html_constructor`'s six arguments), `principals.rs` (and `script_bindings`'s), `settings_stack.rs` and `script_thread.rs` build on Boa. The realm is made with `create_global_object` of milestone 3 and calls `define_all_exposed_interfaces` once; principals are kept in the realm's host data.
- [ ] D6: every page global and worker global is `PAGE_WORLD`; `next_global_world` is replaced by a counter for isolated worlds only; `wrap` takes the prototype from the realm of the object's global. A test with two same-origin `Window`s on one thread: a node adopted from one document into the other keeps its one wrapper, and `Reflector::get_jsobject` is not null for either window's objects. [`global-interfaces.md`](global-interfaces.md)'s "Known limits" is updated.
- [ ] The places that take a pointer before `from_box` (milestone 2's `dom-wrappers.md`) in its files are fixed, and `JS_MaybeGC` and the other collector calls of `window.rs` have Boa versions.
- [ ] The paths of its files that run script or clone are stubs (D3, D4), so that it needs nothing of issues 7 and 11: `evaluate_js_on_global` (`globalscope.rs`, lines 2730 to 2744: `Compile1`, `JS_ExecuteScript`) marked `5`, the interrupt callback of `script_thread.rs` (line 891) marked `7`, and `write_jsprincipal` and `read_jsprincipal` (`principals.rs`, SpiderMonkey's hooks for principals in a structured clone) gated, with `6d` where Boa needs a counterpart.
- [ ] The names of section 6.1 that this issue adds for others are in `preck/js/src/boa/script/globals.rs`.
- [ ] A test that a `Window` for `about:blank` is made on Boa, its global has the interface objects (`Node`, `Document`, `HTMLElement` among them), and the document's nodes are wrapped with the prototypes of that realm.
- [ ] Its files leave its list.

**Depends on.** 3, 4, 9. **Boa.** None. **Size.** L.

### Issue 6: `WindowProxy` on Boa, with the cross-origin parts stubbed for 6e

**Goal.** What a page without script needs of `WindowProxy`: one for each browsing context, made when the window is (`script_window_proxies.rs`, line 144), that is the realm's global `this`; everything cross-origin is milestone 6e's.

**Acceptance criteria.**

- [ ] `windowproxy.rs` and `window_named_properties.rs` build on Boa. `WindowProxy` implements `js::dom::DomObject`, `HasPrototype` and `PrototypeInitializer` (the three errors of `DomTypeHolder.rs`). The proxy is a plain object for now, set as the realm's global `this` with Boa's host hook, and points at its `Window`; navigation replaces the `Window` it points at.
- [ ] The cross-origin paths (`cross_origin_get` and the rest, `CROSS_ORIGIN_PROPERTIES`, the named properties object of `Window`) are stubs marked `6e`; `proxyhandler.rs`'s SpiderMonkey items stay gated. No stub is reached by a page with one window and no frame, shown by issue 15.
- [ ] A test: a window's `WindowProxy` is made, its `Window` is reachable from it, and a second window gets its own.
- [ ] Its files leave its list.

**Depends on.** 5. **Boa.** None before 6e (`host-objects`). **Size.** M.

### Issue 7: Compiling and running script: Boa versions that build, with stubs for milestones 5 and 6c

**Goal.** The files that compile, evaluate and load scripts and modules build on Boa; what they do is milestones 5 and 6c, so their paths are stubs (D3).

**Acceptance criteria.**

- [ ] `script_execution.rs`, `script_module.rs`, `module_loading.rs`, `fetching_options.rs`, `htmlscriptelement.rs` (`js::offthread`), `trustedscript.rs`, `csp.rs` and `eventtarget.rs` (the compilation of an event handler attribute) build on Boa. Classic scripts and event handlers are stubs marked `5`, modules and import maps `6c`.
- [ ] It needs nothing of issue 8: its uses of the native functions and promise reactions (`AddPromiseReactions`, `IsPromiseObject`, `JS_GetFunctionObject`, `NewFunctionWithReserved` and the reserved slots, in `module_loading.rs`, `script_module.rs` and `eventtarget.rs`) are inside those stubs (D4; section 6.1). The names it needs for its own files (`Compile1`, `transform_str_to_source_text`, `offthread`) are in `execution.rs` with the paths of `mozjs`; no other issue waits for them (issue 5 stubs its one use).
- [ ] A page with no script element and no event handler attribute reaches none of the stubs (issue 15 shows it); a page with one panics with the stub's file and line, which a test asserts in the runtime of issue 4 (or, if 4 is not merged, which the pull request shows by hand).
- [ ] Its files leave its list.

**Depends on.** Nothing to start; merges after 1, 3 (the `Traceable` of `Rc<T>` that `htmlscriptelement.rs` and `script_module.rs` lack) and 9 (`CallArgs`, `PrivateValue`, the handles, `describe_scripted_caller`, `CompilationType`). **Boa.** None. **Size.** M.

### Issue 8: Promises, streams' pieces, and the custom element registry

**Goal.** Promises work on Boa (they are made at page load, section 3, item 4); the stream files and the custom element registry build.

**Acceptance criteria.**

- [ ] `promise.rs` on Boa's `JsPromise`: create, resolve, reject, `append_native_handler` with Rust callbacks (what `CallArgs` and `GetFunctionNativeReserved` do today, with Boa's closures), the unhandled-rejection state; tests in issue 4's runtime under `gc-stress`.
- [ ] `dom/bindings/function.rs` (`native_fn!` and `native_raw_obj_fn!`, which the queuing strategies use) makes a Boa native function from a Rust callback; the names of the native functions and promise reactions (section 6.1) are in `preck/js/src/boa/script/promises.rs` for its own files (issue 7 stubs its uses).
- [ ] The two queuing strategies, `readablestreamdefaultreader.rs` and `writablestream.rs` build; what streams do that needs promises in full is a stub marked `6b`.
- [ ] `customelementregistry.rs` builds, with the real registry, the check of the local name, upgrading an element that exists and `is_value` as milestone 3's `constructors.md` lists them; `Construct1` and `IsConstructor` of issue 9.
- [ ] Its files leave its list.

**Depends on.** 4, 9. **Boa.** None. **Size.** M.

### Issue 9: The shared names, errors, conversions and constructors

**Goal.** The names of `js` that several areas need (section 6), and the files of `script` that convert values, throw errors and construct objects.

**Acceptance criteria.**

- [ ] The names that section 6 gives this issue are in `preck/js/src/boa/script/values.rs` with the paths of `mozjs` (`CallArgs` as the arguments of a Boa native function, `PrivateValue`, the handles, `JSErrNum`, `UnwrapObjectStatic`, `GetArrayLength`, `IsConstructor`, `Construct1`, `SameValue`, `JS_ParseJSON`, the dates, `CompilationType`), each tested in `preck-js-check` where it exists on both engines; and `JS_DefineProperty`, `JS_HasOwnPropertyById`, `JS_GetPrototype` in `components/script_bindings/js.rs`, `is_dom_proxy` and `get_dom_class` in `script_bindings/conversions.rs`. Section 6.1 lists who waits for each: 4, 5, 6, 7, 8, 10, 11 and 12 merge after this issue, so it should be the first of the large ones to finish.
- [ ] The callers of `as_ref_slice` (milestone 3's `dom-handles.md`: 17 in nine files, 13 of which need a `&`) change in `node.rs` and in the eight files of section 6 that no issue owns, and nothing else in those eight; the change is right on SpiderMonkey as well, so it is not gated.
- [ ] `error.rs` on Boa: `throw_dom_exception` goes to `throw_error` (milestone 3's `script-bindings-errors.md`); the error report (`ErrorInfo` from an exception, `describe_scripted_caller`) has a Boa version.
- [ ] `conversions.rs` (`root_from_object`, `native_from_object_static`, `private_from_object`), `node.rs`, `htmlslotelement.rs`, `constructor.rs` (the HTML constructor) and `keyframeeffect.rs` build; `T: DomObject` bounds of generic code gain `js::dom::DomObject` and the calls of `type_id()` change (milestone 3's check, section 8, item 8). `htmlslotelement.rs` lacks only issue 3's `Initialize`, so 3's pull request takes it off list 9 (D2), whichever of the two merges first.
- [ ] Its files leave its list.

**Depends on.** Merges after 1. **Boa.** None. **Size.** L.

### Issue 10: JSON, the console, form controls, WebDriver, and the debugger left out

**Goal.** The rest of the values that pages use, and D7.

**Acceptance criteria.**

- [ ] `serialize_jsval_to_json_utf8` and `js_string_to_code_units` (`script_bindings/str.rs`) on Boa; `xmlhttprequest.rs`, `fetch/body.rs`, `dom/fetch/response.rs` and `textencoderstream.rs` build, with JSON through `JS_ParseJSON` of issue 9.
- [ ] `console.rs` builds; its stack capture (`CapturedJSStack`, the saved frames) is a stub marked `5`, and the rest formats values on Boa.
- [ ] `htmlinputelement.rs`: the `pattern` attribute's regular expression on Boa's `RegExp` with the `v` flag, and the dates (`ClippedTime`); a test of each.
- [ ] `webdriver_handlers.rs` builds; executing script is a stub marked `5`.
- [ ] D7: `dom/debugger/` is left out under `boa` and `devtools` builds without it; the pull request says what the developer tools lose.
- [ ] Its files leave its list.

**Depends on.** Merges after 9. **Boa.** None. **Size.** M.

### Issue 11: Structured cloning, message ports and IndexedDB keys, with stubs for 6d

**Goal.** The three files build; the serialiser of the plan's 4.4 is 6d's.

**Acceptance criteria.**

- [ ] `structuredclone.rs`, `messageport.rs` and `indexeddb/key.rs` build on Boa; writing and reading are stubs marked `6d`, and the conversion of IndexedDB keys that needs no serialiser (numbers, strings, dates, arrays) works, with a test.
- [ ] Its files leave its list.

**Depends on.** Merges after 1 and 9. **Boa.** None before 6d. **Size.** S.

### Issue 12: Workers and worklets build, with stubs for milestone 7

**Goal.** The worker and worklet files build; running them is milestone 7's.

**Acceptance criteria.**

- [ ] `workerglobalscope.rs`, `serviceworkerglobalscope.rs`, `worklet.rs` and `paintworkletglobalscope.rs` build on Boa; the interrupt callback, the collector parameters and the start of a worker's runtime that issue 4 does not give are stubs marked `7`.
- [ ] Its files leave its list.

**Depends on.** 3, 4; merges after 9 (`Construct1` and `IsConstructor` in `paintworkletglobalscope.rs`). **Boa.** None before 7 (`interrupt`). **Size.** S.

### Issue 13: `script_webcrypto` and `script_webgpu` by hand on Boa

**Goal.** The hand-written files of the two crates build on Boa.

**Acceptance criteria.**

- [ ] `subtlecrypto.rs` builds (JSON of issue 10, `CryptoKey` a `js::dom::DomObject`), and its other files are checked.
- [ ] `gpu.rs`, `gpuadapter.rs`, `gpudevice.rs` (`HandleObject`), `gpubuffer.rs` and `gpuexternaltexture.rs` (their `Traceable` fields), `gpuqueue.rs` (`byte_size` of a typed array's type), `lib.rs` (`JSTraceable` imported twice) and `datablock.rs` (an `Arc<GenericSharedMemory>` field) build; `datablock.rs`'s buffer over foreign memory stays the stand-in's `6a` stub (D8).
- [ ] `cargo check -p servo-script-webcrypto --no-default-features --features boa,subtlecrypto` passes, and so does the check of `servo-script-webgpu` on Boa with the features that `script` gives it (checked on its own, it lacks `constellation_traits`'s `webgpu` feature, section 4.4); issue 1's step checks them through `script`, and this issue does not edit it.
- [ ] Its files leave its list.

**Depends on.** 2, 10 (and so 9: `HandleObject` and `JS_ParseJSON`). **Boa.** None before 6a. **Size.** S.

### Issue 14: servoshell builds on Boa

**Goal.** The plan's "the build passes": `./mach build --features boa` gives a servoshell.

**Acceptance criteria.**

- [ ] `./mach build --features boa` passes; any error in `layout`, `servo` or `servoshell` is fixed here. The lists of D2 are empty and removed; the ratchet's step becomes `cargo check` of the Boa build of `servoshell`, which passes, and a Linux job builds it (the pull request says which job and what it costs). `script_on_boa.py`'s `manifests` and `stand-ins`, and `script_on_boa.sh`, are removed: the features are real now.
- [ ] `docs/building.md` says how to make the Boa build and what it does not do yet (no script).
- [ ] The figures for risk R9: the time and peak memory of the Boa build against SpiderMonkey's, and the size of the two `servoshell` binaries (debug and release), in the pull request.
- [ ] A debug build asserts that handles are cloned and dropped only on their heap's thread (the plan's 4.1 and R10), so that issues 15 and 16 run with it on.

**Depends on.** 1 to 13. **Boa.** None. **Size.** M.

### Issue 15: The build-check page without script, and a page load under the ban

**Goal.** The first two items of the plan's check that need a page.

**Acceptance criteria.**

- [ ] The build-check page of `docs/building.md` with its `<script>` element removed, kept as a page of its own under `docs/design/boa-swap/pictures/`, renders the same PNG, byte for byte, on the SpiderMonkey build and the Boa build (`servoshell --headless --exit --output`); the two files are compared in the pull request and the command is given.
- [ ] The same page loads in a content process under the ban (`servoshell --multiprocess --sandbox`, section 3, item 6) on the Boa build, and a test (in the step of `build-linux.yml` that issue 14 adds, or one beside it) fails if the content process did not start or was not under the ban.
- [ ] No stub is reached (D3): a stub that panics fails the test, and any that does is fixed in its issue's area before this one merges.

**Depends on.** 14. **Boa.** None. **Size.** M.

### Issue 16: The reference tests without script, on both builds

**Goal.** The third item of the plan's check, with D9's executor.

**Acceptance criteria.**

- [ ] `./mach test-wpt --legacy` with `baseline/script-free-reftests.txt` without its one `reftest-wait` test, on the SpiderMonkey build and on the Boa build (debug, with issue 14's assertion on), in the build container; the commands, the time and the results in `docs/design/boa-swap/reftests-on-boa.md`.
- [ ] Every test whose result differs between the builds is listed with the cause, and the causes are counted. A difference that is a stub reached or a panic is fixed in the issue that owns the file, or a follow-up issue is proposed for it.
- [ ] The figure the plan's check asks for: the share of the list that gives the same result on both builds.

**Depends on.** 14. **Boa.** None. **Size.** L (in the time it runs; the text is short).

### Issue 17: The real `Node` measured, and `size_of.rs` on Boa

**Goal.** Milestone 2's check, section 7.

**Acceptance criteria.**

- [x] `dom_nodes` with the real `Node`, `Element` and `Text` of `script` on Boa, at 100,000 and 1,000,000 nodes: the bytes per node and wrapped node, and the pause, beside milestone 2's 216 and 749 bytes and its pauses.
- [x] `tests/unit/script/size_of.rs` asserts the Boa sizes (`Dom<T>` and `Option<Dom<T>>` 8, the `Reflector`, and the structs it already lists), under `boa`.

**Depends on.** 14. **Boa.** None. **Size.** S.

### Issue 18: The generated glue of the real interfaces runs

**Goal.** Milestone 3's check, section 8, item 3: the glue that milestone 3 compiled is called.

**Acceptance criteria.**

- [ ] Tests in `tests/unit/script` on Boa that make a `Window` (issue 5), call generated getters, setters and methods of real interfaces from JavaScript evaluated in its realm by the test (`Node.appendChild`, `Element.setAttribute`, `Document.createElement`, a `DOMTokenList` read by index, an event dispatched and its `isTrusted`), and end with the orderly shutdown and no live DOM object; under `gc-stress`.
- [ ] The time and bytes of defining every interface of the real `Window`'s realm, beside milestone 3's 5.8 ms and 5.0 MB and its threshold of 20 ms.
- [ ] A step in `build-linux.yml` and a row in `docs/checks.md`.

**Depends on.** 14 (and merges after 15). **Boa.** None. **Size.** M.

### Issue 19: The milestone's check

**Goal.** Record the figures that the plan's check asks for, and the ones it does not.

**Acceptance criteria.**

- [ ] `milestone-4-check.md`, in this directory, with the table of the plan's check items and the issue and command or figure that covers each, and every item that is not met, with the reason.
- [ ] **The stub count**, by `stub_count.py` (issue 1), with its markers and files: the plan's starting figure.
- [ ] **Wall observation 2, as the plan measures it:** of the 998 files that call no engine function, how many the milestone edited (from `git diff` of `dev` before issue 1 and after 18), beside the 38 that failed at the start.
- [ ] The figures for `script` that milestone 3's check asked for: `cargo check` of `script` on Boa and on SpiderMonkey (time, memory), the build of `servoshell` (from issue 14), the size of the concrete bindings, `names_on_boa.py` again.
- [ ] Milestone 5's check gains what this milestone could not meet.

**Depends on.** 1 to 18. **Boa.** None. **Size.** M.

## 8. Coverage

**The milestone's Work, item by item.**

| Item of the Work in plan 5 | Issue |
| --- | --- |
| Whatever the files that import no function of the engine's API still need from the stand-in | 3 (tracing), 4, 9, 10 (the names of `script_bindings` and the shared names), and each area issue for its own files |
| For the files that do, a Boa version that compiles, with each unported path marked by one macro | 4 to 13 (D3, D5) |
| Creating the engine, a realm and a global for a window | 4, 5, 6 |
| (not in the plan) The features and `mach` | 1 |
| (not in the plan) `script_bindings` with the web features; the concrete bindings of the two crates | 2 |
| (not in the plan) The debugger off (plan, milestone 10) | 10 |
| (from the checks of milestones 2 and 3) The page world, the real `Node`, the real glue, the figures for `script` | 5, 17, 18, 19 |

**The milestone's Check, reachable from them.**

| Item of the Check | Issue |
| --- | --- |
| The build passes | 14 (the ratchet of 1 on the way) |
| The build-check page without its `<script>` renders the same picture, byte for byte, on both builds | 15 |
| The reference tests without script give the same results on both builds; differences listed and explained | 16 |
| The count of "not yet ported" marks is recorded as the starting figure | 1 (the count), 19 (the figure) |
| A page load passes under the no-new-machine-code ban | 15 |

**What milestone 5 gets from this.** A Boa build of servoshell that renders pages without script, a runtime with a working job queue, realms and globals for windows, and every path that runs script marked with a stub that names milestone 5; the list of reference tests that differ, with causes.

## 9. The first slice

**What landed with the document.**

- **The measurement**, as [`measure/script_on_boa.py`](measure/script_on_boa.py) (`manifests`, `stand-ins`, `report`) and [`measure/script_on_boa.sh`](measure/script_on_boa.sh), so that anyone can repeat section 4.
- **One line of `script`**, the start of issue 3: script's own `unsafe_no_jsmanaged_fields!` (`components/script/dom/macros.rs`) now also writes `::js::impl_finalize!($ty)`, as `script_bindings`'s macro of the same name does. On SpiderMonkey the macro expands to nothing, so the default build does not change. On Boa it removes the 11 `Finalize` errors that the macro's uses gave: **`script` goes from 194 errors in 64 files to 183 in 61** (`script_on_boa.sh` again on this pull request's head, run 4 of section 10), and the three files that had nothing else build (`cssrulelist.rs` and the two worker scopes). All four crates: 273 errors in 75 files. The same run's check of `script` on SpiderMonkey has the one subtracted error and nothing else.

**What did not land, and why.** Nothing of issue 1: its features change every manifest above `script` and `mach`, and the ratchet fixes how every later issue reports; it should be read before it is written. Nothing of 4 or 5: they are the critical path and the largest; their designs (one context for each runtime, D6) should be decided in this document's review first.

**The first issues to start**, in this order of value:

1. **Issue 1**, because every other issue reports through its ratchet and adds names to its modules.
2. **Issue 9**, which owns the names that most areas need and which 4 merges after, and **issue 4**, the start of the critical path, side by side.
3. **Issue 2** and **issue 3**, which need only issue 1; 3 is small and its developer then takes 7 or 11.

## 10. What was run for this document

**Since issue 14 (#443) the commands below that need `script_on_boa.sh` and `script_on_boa.py manifests` and `stand-ins` no longer exist.** The features are real now, and `./mach build --features boa` passes, so the measurement of section 4 cannot be repeated as it was made (every file that failed has been fixed). Check out `bf2cd090` (or the parent of the commit that removed them) to repeat it; `script_on_boa.py report` and `names` are still there, and read the output of `cargo check --message-format=json` of the Boa build of `servoshell`.

The measurement was run in the team's build container, in a checkout of `bf2cd090` (`dev` at `b4c066e3` and the script), on 18 December 2026, as runs 1 (13:29 to 13:31) and 2 (16:04 to 16:17); and again on this pull request's head after the first slice, as run 4 (`script_on_boa.sh`, 16:29 to 16:31, the whole script in 2 min 34 s in a warm tree: `scriptA` 39 s and 1.7 GiB, `scriptsm` 31 s and 2.8 GiB). There is no run 3: the second run's job was submitted again to the other build slot before it started, and the figures are of the one that ran. Run 5, after `origin/dev` was merged into this pull request (`ffeb6504`), gave the same counts as run 4. Cargo and rustc are those of `rust-toolchain.toml` (1.99.1).

```sh
# Everything, from the root of a checkout that has built the workspace once (it edits the checkout for the
# measurement and restores the files at the end; under 3 minutes in a tree that has checked both engines once,
# about 15 when SpiderMonkey's glue is checked for the first time):
docs/design/boa-swap/measure/script_on_boa.sh out
python3 docs/design/boa-swap/measure/script_on_boa.py report . out/sb.json out/webcrypto.json \
    out/webgpu.json out/scriptA.json --files
python3 docs/design/boa-swap/measure/script_on_boa.py report . out/scriptA.json --files    # script alone
python3 docs/design/boa-swap/measure/script_on_boa.py report . out/scriptsm.json           # the one to subtract
# Section 6.1: every unresolved name lacked by more than one file (63 in run 4), mapped to issues by section 6's table:
python3 docs/design/boa-swap/measure/script_on_boa.py names . out/sb.json out/webcrypto.json out/webgpu.json \
    out/scriptA.json

# Run 1, script_bindings without the stand-ins (the 10 errors of section 3, item 3):
cargo check --locked -p servo-script-bindings --no-default-features \
    --features boa,subtlecrypto,webgpu,webgl,webxr,gamepad,devtools

# The census of section 4.3 is etc/ci/engine_calls.txt and engine_calls_by_path.txt; `report` reads them.
```

Results (abridged; the outputs are the source of every figure above):

```console
$ python3 script_on_boa.py report . sb.json webcrypto.json webgpu.json scriptA.json --files
errors of the scripting crates: 285; files with at least one: 79
  script               880 files;   65 with an error;   195 errors
  script_bindings       88 files;    0 with an error;     0 errors
  script_webcrypto      37 files;    4 with an error;     8 errors
  script_webgpu         46 files;   10 with an error;    82 errors
…
Of the 53 files that call the engine's API directly: 34 with an error
$ python3 script_on_boa.py report . scriptsm.json
errors of the scripting crates: 1; files with at least one: 1
```

(The 285 and 79 include the one error that leaving out `script_webcrypto` causes, which is subtracted everywhere above: 284 in 78.)

**Read from the code, not measured:** the manifests and features of section 3, item 2 (`components/servo/Cargo.toml`, line 82; `ports/servoshell/Cargo.toml`, lines 40 to 66; `python/servo/command_base.py`, lines 785 to 796); the WebDriver executor's `execute_script` before each reference test (`executorwebdriver.py`, line 1444) and the legacy executor's screenshot (`executorservolegacy.py`, line 247); the places a page without script runs the engine (section 3, item 4); the ban's conditions (`preck/process/src/lockdown.rs`, line 121; `ports/servoshell/prefs.rs`, line 535).

**Not run, and said so:** a build or a check of the crates above `script` on Boa; anything that runs (no page, no test); the time of a full check of `script` on Boa (the checks stopped at errors); the borrow checker, on any file (section 3, item 9).
