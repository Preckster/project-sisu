<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 4's check: the Boa build, its figures, and what is left

- **Issue:** [#448](https://github.com/Preckster/project-sisu/issues/448), issue 19 of [milestone 4](milestone-4.md)
- **Builds on:** [`reftests-on-boa.md`](reftests-on-boa.md) ([#445](https://github.com/Preckster/project-sisu/issues/445)), [`milestone-4-real-node.md`](milestone-4-real-node.md) ([#446](https://github.com/Preckster/project-sisu/issues/446)), [`milestone-4-glue.md`](milestone-4-glue.md) ([#447](https://github.com/Preckster/project-sisu/issues/447)); pull requests [#520](https://github.com/Preckster/project-sisu/pull/520) (the build) and [#527](https://github.com/Preckster/project-sisu/pull/527) (the page)
- **Date:** 22 December 2026, `dev` at `0bf89fbc` (the merge of #536, the last of issues 1 to 18)

The plan's check for milestone 4 is in [the plan](../boa-swap.md), section 5. This page has the table of its items (section 1), the items that are not met (section 2), the stub count (section 3), wall observation 2 (section 4), milestone 3's figures repeated for `script` (section 5) and what milestone 5's check gains (section 6).

## In brief

| Question | Answer |
| --- | --- |
| Does the milestone pass the plan's check? | **Not in full. One item is not met:** the script-free reference tests do not give the same results on both builds (99.36 % did at the check, and 99.63 % since the fix of #540 ([`reftests-on-boa.md`](reftests-on-boa.md)); section 2). The other items are met, on Linux. |
| What is the stub count, the plan's starting figure? | **24** in the scripting crates and the stand-in (10 marked `5`, 6 `6c`, 3 `7`, 2 `6d`, 2 `6e`, 1 `6a`), and 24 (all `6e`) in the generator's output and `script_bindings`. None is marked with an issue of this milestone. |
| Wall observation 2? | **55 of the 998 files that call no engine function were edited (5.5 %)**, against the wall at 30 %. At the start, 38 failed to build (3.8 %). |
| `cargo check` of `script`? | The crate alone takes **33.9 s** on Boa and **24.9 s** on SpiderMonkey (means of three runs; 1.36 times); from nothing 120 s and 132 s. Alone, the largest process is 2.73 to 2.83 GiB on Boa and 2.48 to 2.57 GiB on SpiderMonkey. |

## 1. The plan's check, item by item

| Item of the check | Issue | Command or figure that covers it | Met? |
| --- | --- | --- | --- |
| The build passes | 14 ([#443](https://github.com/Preckster/project-sisu/issues/443)) | `./mach build --features boa`, the step "Build servoshell on Boa" of `build-linux.yml`, and `cargo check` of `servoshell` on Boa in `clippy.yml` | **Yes, on Linux.** No Boa build on Windows is made or checked |
| The build-check page without its `<script>` renders the same picture, byte for byte, on both builds | 15 ([#444](https://github.com/Preckster/project-sisu/issues/444)) | [`pictures/check-page.sh`](pictures/check-page.sh) `plain` and `same`, in `build-linux.yml`; 23,177 bytes with the same SHA-256 (`3279e780…`) on both | **Yes, on Linux** |
| The script-free reference tests give the same results on both builds; differences listed and explained | 16 ([#445](https://github.com/Preckster/project-sisu/issues/445)) | `./mach test-wpt --legacy` on both builds: **20,930 of 21,065 the same, 99.36 %**; 134 differ, every one a crash on Boa, three causes. 99.63 % since the fix of #540 ([`reftests-on-boa.md`](reftests-on-boa.md)): 20,988 the same | **No** for "the same results"; yes for the list and the explanation. Section 2 |
| The count of "not yet ported" marks is recorded as the starting figure | 1 ([#430](https://github.com/Preckster/project-sisu/issues/430)), 19 | [`measure/stub_count.py`](measure/stub_count.py) `--scripting`; section 3 | **Yes** |
| A page load passes under the no-new-machine-code ban, in a content process | 15 | `check-page.sh ban` (`--multiprocess --sandbox`), in `build-linux.yml` | **Yes, on Linux**, for the build-check page |
| The real `Node` is measured and `size_of.rs` asserts the Boa sizes | 17 ([#446](https://github.com/Preckster/project-sisu/issues/446)) | [`milestone-4-real-node.md`](milestone-4-real-node.md): 232 bytes a node without a wrapper and 396.6 with one, at 1,000,000 nodes; the pauses equal the model's (108.0 and 198.4 ms); `tests/unit/script/size_of.rs` | **Yes** |
| The generated glue of the real interfaces runs in tests | 18 ([#447](https://github.com/Preckster/project-sisu/issues/447)) | [`milestone-4-glue.md`](milestone-4-glue.md): 9 tests, with and without `gc-stress`; defining every interface of a `Window`'s realm takes 5.2 ms and 3.13 MB, inside the threshold of 20 ms | **Yes** |
| The figures of milestone 3's check are repeated for `script` | 19 ([#448](https://github.com/Preckster/project-sisu/issues/448)) | Section 5 | **Yes** |

## 2. What is not met

1. **The reference tests do not give the same results on both builds.** 134 of 21,065 crash on Boa and not on SpiderMonkey. By cause:
   - **58: layout read a slot's assigned nodes through a cast that is undefined behaviour on Boa** ([#540](https://github.com/Preckster/project-sisu/issues/540)). It was open when this page was written; its fix is pull request [#557](https://github.com/Preckster/project-sisu/pull/557), which reports the 58 as the same on both builds. It was merged later: with those 58 run again, 20,988 of 21,065 are the same, **99.63 %**, and 76 differ ([`reftests-on-boa.md`](reftests-on-boa.md)); the full list was not run again.
   - **54: a frame whose page is in another script thread reaches the `6e` stub of `WindowProxy::new_dissimilar_origin`**, with no script anywhere. No issue is filed for it; section 6 gives it to milestone 5's check.
   - **22: a classic script is created** (milestone 5's stub): by the controls of `audio` and `video` (11), by a script in an `iframe`'s page (10) and by a script that the list's own check missed (1). Scripts are milestone 5's.
2. **A page without script can still reach a stub.** Decision D3 of the milestone says none may be on its path. The build-check page reaches none, but the 54 and the 22 tests above show pages that do: a frame of another thread (`6e`), and `<video controls>` or `<audio controls>`, for which Servo itself adds a script (`5`).
3. **Windows.** The plan's check names no platform. Every Boa step of CI and every figure here is Linux's.
4. **Parts of the engine side are stubs or left out by design:** the marks of section 3; the JavaScript debugger of the developer tools (D7); the memory reporter does not report Boa's heap; `window`, `self`, `location` and `top` are not yet defined on a window's global (`6e`, [`milestone-4-glue.md`](milestone-4-glue.md), section 6).

## 3. The stub count

`python3 docs/design/boa-swap/measure/stub_count.py --scripting` on `0bf89fbc`: **24** stubs in `components/script`, `script_webcrypto`, `script_webgpu` and `preck/js/src`. No file of `script_webcrypto` or `script_webgpu` has one.

| Marker | Milestone's work | Stubs | Files (paths below `components/script/` unless given) |
| --- | --- | ---: | --- |
| `5` | scripts run | 10 | `boa/runtime/script_runtime.rs` (2), `scripting/script_execution.rs` (2), `scripting/fetching_options.rs`, `dom/console.rs`, `dom/event/eventtarget.rs`, `dom/globalscope/globalscope.rs`, `dom/html/scripting/htmlscriptelement.rs`, `event_loop/webdriver_handlers.rs` |
| `6a` | typed arrays and buffers | 1 | `preck/js/src/boa/buffers.rs` |
| `6c` | modules | 6 | `scripting/script_module.rs` (4), `scripting/module_loading.rs`, `scripting/script_execution.rs` |
| `6d` | structured cloning | 2 | `dom/bindings/structuredclone.rs` (2) |
| `6e` | `WindowProxy` across origins | 2 | `dom/window/windowproxy.rs`, `window_named_properties.rs` |
| `7` | workers and stopping script | 3 | `dom/workers/workerglobalscope.rs`, `dom/serviceworker/serviceworkerglobalscope.rs`, `event_loop/script_thread.rs` |

**The generator's output and `script_bindings`**, which milestone 3's check counted (27 then), from `stub_count.py <output of run.py --engine boa>`:

**24, all marked `6e`**, from 1,822 `.rs` files:

| What | Stubs | Files |
| --- | ---: | --- |
| Stubs (`js::boa_stub!`) in the generated output | 4 | `Bindings/MessageEventBinding.rs` (2), `GenericUnionTypes.rs` (2) |
| Notes of glue not yet written (`// boa: not yet written`) | 10 | `Bindings/LocationBinding.rs` (3), `Bindings/WindowBinding.rs` (2), `Bindings/MessageEventBinding.rs` (2), `Bindings/DissimilarOriginWindowBinding.rs`, `Bindings/DocumentBinding.rs`, `Bindings/HTMLIFrameElementBinding.rs` |
| Library markers (`// not yet ported`) in `script_bindings` | 10 | `utils.rs` (6), `conversions.rs` (2), `interfaces.rs` (2) |
| Library stubs in the crate's own files | 0 | |
| **Total** | **24** | |

A stub is one place in the text, not one missing behaviour: the count can fall only as places are ported.

## 4. Wall observation 2

The [plan](../boa-swap.md), section 8: at milestone 4, more than 30 % of the files that import no function of the engine's API had to be edited to build on Boa. The four scripting crates had 1,051 Rust files before the milestone (`b4c066e3`), 53 of which call the engine directly, so the rest is **998**.

| | Files of the 998 | Share |
| --- | ---: | ---: |
| Failed to build on Boa at the start ([section 4.4](milestone-4.md) of the milestone's document) | 38 | 3.8 % |
| **Edited by the milestone** | **55** | **5.5 %** |
| of which failed at the start | 16 | |
| of which built at the start | 39 | |
| Failed at the start and were not edited (a name added elsewhere was enough) | 22 | |

By crate, the 55 are 41 files of `script`, 12 of `script_bindings` (6 of them its generator tests) and 1 each of `script_webgpu` and `script_webcrypto`. **The wall is not reached.** The 55 is an upper bound on "had to be edited to build": it includes edits made to run or measure something (the constructors of `Element`, `Text` and `CharacterData` for [#446](https://github.com/Preckster/project-sisu/issues/446), the test module of `script`).

**How it was counted.** The files are those of `git ls-tree` at `b4c066e3`, less the 53 of section 4.3 of the milestone's document. "Edited" is every one of them that a commit of the milestone changed: the commits of `b4c066e3..0bf89fbc` whose subject names "Boa milestone 4" (`git diff-tree --no-commit-id -r --name-status <commit> -- components/script components/script_bindings components/script_webcrypto components/script_webgpu`). A plain `git diff b4c066e3 0bf89fbc` gives 56: one more file, changed by other work on `dev` in the same days. Of the 53 that call the engine, 35 were edited. The crates have 15 new `.rs` files, which are not among the 998.

## 5. Milestone 3's figures, repeated for `script`

### 5.1 `cargo check` of `script`

**The machine.** The team's second build machine (32 virtual CPUs, 128 GB), in one build slot limited to 29 GB and 10 jobs, with Rust 1.99.1. Both engines ran in one job, in turn, on the same checkout (`0bf89fbc`). Other jobs ran beside it: the 1-minute load average was between 7 and 28.

**The conditions.** `CARGO_INCREMENTAL=0`, no compiler cache, and a target directory for each engine that did not exist before its first check. "Alone" is `components/script/lib.rs` touched and the same command again. The features are those that the build of `servoshell` gives each engine's `servo-script` (`cargo tree`), with four that `servo` itself hands to the crates below it. Without them the check does not compile on either engine: `script`'s `bluetooth` feature does not turn on `script_traits`' own.

```sh
F=bluetooth,brotli-compression-stream,devtools,gamepad,servo-bluetooth-traits,subtlecrypto,testbinding,webgl,webgpu,webxr,webxr-api,script_traits/bluetooth,servo-constellation-traits/bluetooth,servo-constellation-traits/webgpu,servo-constellation-traits/subtlecrypto
cargo check --locked -p servo-script --no-default-features --features $F,boa
cargo check --locked -p servo-script --no-default-features --features $F,spidermonkey,js_jit
```

| | Boa | SpiderMonkey |
| --- | --- | --- |
| From nothing, one run | 120.3 s, 645 crates | 132.0 s, 597 crates |
| From nothing: largest process; all processes, summed | 2.94 GiB; 4.23 GiB | 3.26 GiB; 3.74 GiB |
| `script` alone, three runs | 30.9, 35.7, 35.2 s (mean **33.9 s**) | 23.6, 28.3, 22.8 s (mean **24.9 s**) |
| `script` alone: largest process | 2.73 to 2.83 GiB | 2.48 to 2.57 GiB |
| `script` alone: all processes, summed | 2.85 to 2.93 GiB | 2.63 to 2.70 GiB |
| Warnings in `servo-script` | 75 | 0 |

The time and the largest process are from `/usr/bin/time -v`; the sum is a sample of the resident memory of the command's processes every 0.3 s, which counts shared pages more than once.

**What it says.** A check of `script` alone on Boa takes about a third longer than on SpiderMonkey, and its largest process is about a tenth larger. This is the other way round from `script_bindings` in milestone 3's check, where Boa took half the time. The cause was not measured. The two checks from nothing started under different loads (28 and 10), so their difference of 9 % says nothing.

### 5.2 The build of `servoshell`

From [#520](https://github.com/Preckster/project-sisu/pull/520) (issue 14), at `68d0e95c`, **in the team's build container** (one slot of 9 GB, 4 jobs), each from nothing:

| Build | Time | Largest process | All processes, summed | Binary | Binary, stripped |
| --- | --- | --- | --- | --- | --- |
| Debug, Boa | 7 min 41 s | 7.7 GiB | 8.4 GiB | 2,480 MiB | 376 MiB |
| Debug, SpiderMonkey | 6 min 37 s | 8.2 GiB | 8.7 GiB | 2,195 MiB | 356 MiB |
| Release, Boa | 12 min 38 s | 6.2 GiB | 7.3 GiB | 209 MiB | 145 MiB |
| Release, SpiderMonkey | 9 min 48 s | 5.2 GiB | 6.8 GiB | 208 MiB | 154 MiB |

These are the figures for the plan's risk R9: the Boa build takes 16 % longer in debug and 29 % longer in release, and the stripped release binary is 6 % smaller. They are one run each on a shared machine.

### 5.3 The size of the concrete bindings

The files that each engine's check above wrote into `servo-script-bindings`' output directory, 572 files in each of the three directories:

| Directory (crate that compiles it) | Boa: lines; bytes | SpiderMonkey: lines; bytes |
| --- | --- | --- |
| `ConcreteBindings/` (`script`) | 21,526; 728,879 | 35,064; 1,163,988 |
| `WebGPUConcreteBindings/` (`script_webgpu`) | 3,379; 144,135 | 4,272; 174,142 |
| `WebCryptoConcreteBindings/` (`script_webcrypto`) | 3,039; 136,031 | 3,114; 138,484 |
| **Total** | **27,944; 1,009,045** | **42,450; 1,476,614** |

Boa's concrete bindings are **66 % of SpiderMonkey's lines** and 68 % of its bytes. With every optional feature on, `generator_output.py` gives the whole output as 458,983 lines on Boa and 834,833 on SpiderMonkey (55 %, as in milestone 3).

### 5.4 `names_on_boa.py`

Run again on `0bf89fbc` (the probe compiled by `cargo check -p preck-js --no-default-features --features boa --example names_probe`, then `report`):

| | Milestone 3 (`b7fd2592`) | Now |
| --- | ---: | ---: |
| Names the scripting crates and the templates take from `js` | 705 | **721** |
| Resolve on Boa | 292 | **405** |
| **Missing on Boa** | **413 (59 %)** | **316 (44 %)** |
| Missing, by module: `rust::wrappers2` | 162 of 214 | 117 of 214 |
| `jsapi` | 165 of 206 | 129 of 203 |
| `glue` | 45 of 46 | 44 of 46 |
| `rust` | 25 of 49 | 14 of 53 |
| Names of the templates of `codegen.py`, missing | 2 of 12 | 2 of 12 |
| Names of `import.rs`, missing | 59 of 112 | 45 of 112 (33 are SpiderMonkey's tables and hooks, 12 are not) |
| Names in the files of `script_bindings`, missing | 185 of 457 | 153 of 469 |
| Files of the four crates that name only what exists | 789 of 1,051 | **823 of 1,066** |
| Files that name nothing from `js` | 195 | 200 |
| Files that miss 1 to 5 names; more than 5 | 42; 25 | 26; 17 |

The Boa build passes with these names missing because the script reads the text of the files, including the SpiderMonkey versions that the Boa build does not compile.

The other output, `names` (the list that the Boa back end of the generator stubs on, `codegen/boa_missing_names.txt`), is **no longer the same as the file in the tree** (at milestone 3 it was): the new run lists 112 names and the file has 97; 33 are only in the new run and 18 only in the file. This page does not change the file, because it changes what the generator writes.

## 6. What milestone 5's check gains

Milestone 5's check is in [the plan](../boa-swap.md), section 5, which now names these:

- **The script-free reference tests give the same results on both builds**, on milestone 4's list: the 134 that differ, less those fixed by then.
- **The 54 of a frame in another script thread** (`WindowProxy::new_dissimilar_origin`, marked `6e`) are among them, although milestone 6 has the rest of `WindowProxy`.
- **`window`, `self`, `location` and `top` are defined on a window's global** (marked `6e` today; no script can do without them).
- The 22 that create a classic script, and the pages whose `<video controls>` or `<audio controls>` bring Servo's own script, are covered by the work of milestone 5 itself.

## 7. How to repeat it

```sh
# From the root of a checkout
python3 docs/design/boa-swap/measure/stub_count.py --scripting
python3 components/script_bindings/codegen/run.py --engine boa css-properties.json OUTDIR
python3 docs/design/boa-swap/measure/stub_count.py OUTDIR --files
python3 docs/design/boa-swap/measure/generator_output.py components/script_bindings css-properties.json --engine boa --files
python3 docs/design/boa-swap/measure/names_on_boa.py probe . preck/js/examples/names_probe.rs
cargo check -p preck-js --no-default-features --features boa --example names_probe --message-format=short 2> names.txt
python3 docs/design/boa-swap/measure/names_on_boa.py report . names.txt
python3 docs/design/boa-swap/measure/names_on_boa.py names . names.txt
# Then delete the probe. The check of `script`: section 5.1 has the commands and the conditions
```

`css-properties.json` is the file that Stylo's build script writes into its output directory below `target/`.
