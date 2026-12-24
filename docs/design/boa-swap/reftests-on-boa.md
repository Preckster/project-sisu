<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The reference tests without script, on both builds

- **Issue:** [#445](https://github.com/Preckster/project-sisu/issues/445), issue 16 of [milestone 4](milestone-4.md)
- **Builds on:** [`baseline/script-free-reftests.txt`](baseline/README.md) (the list), issue 14 (the Boa build and its thread assertion), issue 15 (the build-check page)
- **Code:** [`measure/reftest_compare.py`](measure/reftest_compare.py), [`measure/reftest_causes.py`](measure/reftest_causes.py); the list of differences is [`reftests-on-boa-differences.tsv`](reftests-on-boa-differences.tsv)
- **Date:** 21 December 2026, `dev` at `dbcb091f` (the merge of #527)
- **Since then:** [#540](https://github.com/Preckster/project-sisu/issues/540), the slot cast (cause 2), is fixed; its 58 tests were run again on both builds, on `dev` at `d7bb532e` with the fix, the same day. "In brief" has the figures with that rerun; sections 1 to 4 are the full run as it was measured.

The third item of the plan's check for milestone 4 ([plan](../boa-swap.md), section 5, and section 8 of [milestone 4](milestone-4.md)): the reference tests that contain no script give the same results on both builds, and the differences are listed and explained.

## The run of milestone 5 (24 December 2026)

- **Issue:** [#635](https://github.com/Preckster/project-sisu/issues/635), issue 14 of [milestone 5](milestone-5.md)
- **Commit:** `dev` at `9651dfb3` (the merge of #915), both builds made from it

The list of milestone 4, with its 22 tests that reached the classic-script stub, run again on both builds. **The sections after this one are the run of milestone 4**, and so is [`reftests-on-boa-differences.tsv`](reftests-on-boa-differences.tsv).

### In brief

| Question | Answer |
| --- | --- |
| What share of the list gives the same result on both builds? | **21,065 of 21,065 tests: 100 %**, the 18 renamed ones counted under their new names. |
| Is there a crash on either build? | **No.** |
| What became of the 134 that differed? | All have the same status on both builds. The 22 classic-script tests among them: `PASS` 10 and `FAIL` 12 on both. |
| What still differs? | No status. **Two screenshots**, of two tests that `FAIL` on both builds: one because Boa has no `location` yet ([#626](https://github.com/Preckster/project-sisu/issues/626)), one seen in one run and not in three more. |

### The results

The full run, under the ids of the list:

| Status | SpiderMonkey | Boa |
| --- | --- | --- |
| `PASS` | 14,457 | 14,457 |
| `FAIL` | 6,589 | 6,589 |
| `TIMEOUT` | 1 | 1 |
| `CRASH` | 0 | 0 |
| ended | 21,047 | 21,047 |

The other 18 ids of the list name files that have been renamed since the list was made (most lost `.tentative` or moved from `css/css-grid` to `css/css-align`, and the one of section 5 lost `.sub`), so no test ran under them. They were run under their new names on both builds, from the same commit, in a run of their own: all 18 are `FAIL` on both, each with the same two screenshot hashes. With them, SpiderMonkey and Boa each have `PASS` 14,457, `FAIL` 6,607, `TIMEOUT` 1 and `CRASH` 0.

Of all 21,065, 21,063 have the same message too (for a `FAIL`, the same two screenshot hashes).

### What still differs

| Test | SpiderMonkey | Boa | Again, three times on each build |
| --- | --- | --- | --- |
| `/css/css-viewport/zoom/iframe-zoom.sub.html` | `FAIL`, reference `934fde64...` | `FAIL`, reference `0fc7e0c9...`; the test's picture is the same | the same difference each time |
| `/css/css-text/overflow-wrap/overflow-wrap-min-content-size-003.html` | `FAIL`, test `a75aaf08...` | `FAIL`, test `99d6c9b2...`; the reference's picture is the same | not seen: Boa drew `a75aaf08...`, as SpiderMonkey, each time |

**`iframe-zoom`** is the Boa build's. The page in its frames, `resources/leaf.html`, reads `location.search` to scale itself, and on Boa it stops there with `location is not defined`, so the frames of the reference that ask for twice the size stay at once. `Location` is [#626](https://github.com/Preckster/project-sisu/issues/626). The test fails on both builds, so the status hides it: a test that fails on both can differ in the picture only.

**`overflow-wrap-min-content-size-003`** has no script. As with `bidi-breaking-003` (section 7), three reruns show that the difference is not constant, not what causes it. `bidi-breaking-003` itself drew the same on both builds this time.

### How it was run

On GitHub's Linux runners, in four parts. Each part took every fourth id, built both (debug, `./mach build` and `./mach build --features boa`) and ran both on the same machine, one after the other:

```sh
grep -v '^#' docs/design/boa-swap/baseline/script-free-reftests.txt \
  | grep -v '^/infrastructure/reftest/reftest_timeout.html$' > ids.txt        # 21,065 ids
./mach test-wpt --legacy --processes 4 --include-file ids.txt --log-raw LOG   # once after each build
python3 docs/design/boa-swap/measure/reftest_compare.py ids.txt sm.log boa.log --out differences.tsv
python3 docs/design/boa-swap/measure/reftest_causes.py differences.tsv boa.log --out causes.tsv
```

The ids that differed in status or message were then run three more times on each build. The tests of one part took 21 to 29 minutes on either build.

The 18 renamed tests ran apart from the four parts, on the team's build machine: the same two builds and the same `./mach test-wpt` command, with the 18 new ids as the list. A new id is the old one without `.tentative` or `.sub`, or in the directory the file moved to.

## In brief (the run of milestone 4)

| Question | Answer |
| --- | --- |
| What share of the list gives the same result on both builds? | **20,988 of 21,065 tests: 99.63 %** (20,988 of the 21,064 that ran: 99.64 %). The full run, before #540 was fixed, had 20,930: 99.36 %. |
| How many tests differ? | **76** (134 in the full run; the 58 of the slot cast now give the same result). Every one of them is **`CRASH` on Boa** and `PASS` (40) or `FAIL` (36) on SpiderMonkey. No test went from `PASS` to `FAIL` or the other way: every test that finished on both builds has the same status, and (but one, section 4) the same two screenshots. |
| How many causes? | **2 causes, 4 ways in.** The `WindowProxy` stub of milestone 6e, reached by a frame whose page is in another script thread, with no script anywhere (54 tests). The classic-script stub of milestone 5, reached through the controls of an `audio` or `video` element (11), through a script in an iframe's page (10) and through a script in the test itself (1): 22 tests. The full run had a third cause, the slot cast (58 tests), fixed since. Section 3 has all of them. |
| Is there a panic that is not a stub? | **There was one, and it was undefined behaviour, not only a panic: the slot cast** ([#540](https://github.com/Preckster/project-sisu/issues/540), section 3.2). It is fixed, and the 58 tests run as on SpiderMonkey. The thread assertion of issue 14 **never fired** in either run. |
| What is not on the list's tally? | One id of the list, `/css/filter-effects/filter-url-cross-origin-iframe-007.tentative.sub.html`, names no test of this tree (the file is `...-007.tentative.html`): neither run ended it. Five tests crash the same way on both builds (a layout panic of Servo's, not Boa's). |
| How long did it take? | SpiderMonkey: build 1 min 52 s (warm tree; 3 min 28 s the first time), tests **52 min 27 s**. Boa: build 2 min 53 s (warm; 7 min 15 s the first time), tests **87 min 5 s**. Both ran at once on a machine that other jobs shared, so the two times say little about the engines (section 1). |

## 1. What was run, and how

**The list.** [`baseline/script-free-reftests.txt`](baseline/script-free-reftests.txt) has 21,066 test ids: reference tests whose files, and the files of the references they name, have no `script` element, no event handler attribute and no `javascript:` URL. One of them, `/infrastructure/reftest/reftest_timeout.html`, is a `reftest-wait` test, which waits for script and so cannot finish; the plan says to leave it out. The 21,065 that remain are the list of this page.

```sh
grep -v '^#' docs/design/boa-swap/baseline/script-free-reftests.txt \
  | grep -v '^/infrastructure/reftest/reftest_timeout.html$' > ids.txt        # 21,065 ids
```

**The builds.** Commit `dbcb091f`, the tip of `dev` after #527. Both are **debug** builds (`./mach build` is a `dev` profile build, with debug assertions on) of servoshell, made in the team's build container, one build slot each:

| | Build command | Binary (SHA-256) |
| --- | --- | --- |
| SpiderMonkey | `./mach build` | `014ef0a16af75d2a8aeb58993eb7ac1b3817d798e13c7dc1bf8eb01413f0dc1c` |
| Boa | `./mach build --features boa` | `9770930b574e6f2be13a5a301583234dbc83811232c916c2030bc5c67ccffb39` |

Issue 14's assertion (handles are cloned and dropped only on their heap's thread, `preck/js/src/boa/dom/live.rs`) is on in every debug build: it is `cfg(debug_assertions)`, which the `dev` profile sets. No test's output holds its message (`a handle was ... on a thread that does not own the heap`) in either run.

**The runs.** The same command on both builds (the one `./mach build` before it differs):

```sh
./mach test-wpt --legacy --processes 6 --include-file ids.txt --log-raw LOG
```

`--legacy` is D9's executor: servoshell renders the test and its reference to screenshots (`--output`) and the two are compared. The runs were submitted as two jobs of the container's job queue (`ws-submit`), one in each slot, and ran at the same time.

| | Build | Tests | Tests that ended | Time of the tests |
| --- | --- | --- | --- | --- |
| SpiderMonkey | 15:07 to 15:09 (1 min 52 s: the tree was warm from the first two attempts, 3 min 28 s the first time) | 15:10:33 to 16:03:00 | 21,064 | 3,146.8 s (52 min 27 s) |
| Boa | 15:11 to 15:13 (2 min 53 s warm; 7 min 15 s the first time) | 15:15:31 to 16:42:36 | 21,064 | 5,225.4 s (87 min 5 s) |

**Read the times with care.** The machine was shared with the other tickets' builds and tests (its load average was about 40 during the Boa run), the two runs were not at the same moments, and a test that crashes costs a process start and a backtrace of 140 lines. The Boa run is slower, and 134 of its tests are crashes, but the figures do not say by how much the engine is.

**The two raw logs** are compared by [`measure/reftest_compare.py`](measure/reftest_compare.py), which takes the status of each test's `test_end`:

```sh
python3 docs/design/boa-swap/measure/reftest_compare.py ids.txt sm.log boa.log --out differences.tsv
python3 docs/design/boa-swap/measure/reftest_causes.py differences.tsv boa.log --out causes.tsv
```

"The same result" is the same **status** (`PASS`, `FAIL`, `CRASH`, `TIMEOUT`); it is not compared with `tests/wpt/meta`, which says what Servo is expected to give. A reference test that fails prints the hashes of the two screenshots in its message, so the script also says how many of the same-status tests drew the same pictures (section 4).

## 2. The results

| Status | SpiderMonkey | Boa |
| --- | --- | --- |
| `PASS` | 14,390 | 14,315 |
| `FAIL` | 6,668 | 6,609 |
| `CRASH` | 5 | 139 |
| `TIMEOUT` | 1 | 1 |
| ended | 21,064 | 21,064 |
| **same status in both** | **20,930** (`PASS` 14,315, `FAIL` 6,609, `CRASH` 5, `TIMEOUT` 1) | |

The 135 tests of the list that are not in "same status" are 134 differences and the one id that no run ended. The differences, by the pair of statuses:

| SpiderMonkey | Boa | Tests |
| --- | --- | --- |
| `PASS` | `CRASH` | 75 |
| `FAIL` | `CRASH` | 59 |

The `FAIL` of a reference test is any picture that differs, and a good part of the list fails on SpiderMonkey as well (6,668 of 21,064). What matters here is that Boa's `PASS` count is SpiderMonkey's minus exactly the 75 crashes, and Boa's `FAIL` count minus exactly the 59.

## 3. The differences and their causes

The cause of a test is the first panic that its servoshell printed; the panic hook of servoshell prints the message, the thread and the file and line before the backtrace, and the backtrace says what called it. [`reftests-on-boa-differences.tsv`](reftests-on-boa-differences.tsv) lists the 134, one line each, with the cause and the first line the process printed.

| # | Cause | Where it panics | Tests | `PASS` on SpiderMonkey | `FAIL` on SpiderMonkey |
| --- | --- | --- | --- | --- | --- |
| 1 | A frame whose page is in another script thread needs a `WindowProxy` | `js::boa_stub!` (6e), `components/script/dom/window/windowproxy.rs:488` | 54 | 30 | 24 |
| 2 | Layout reads the nodes assigned to a slot as references; they are handles (undefined behaviour on Boa) | `unreachable!` in `type_id()`, generated `ConcreteInheritTypes.rs:216` | 58 | 35 | 23 |
| 3 | A classic script is created (milestone 5's stub), in three ways: | `js::boa_stub!` (5), `components/script/scripting/script_execution.rs:464` | 22 | 10 | 12 |
| 3a | the controls of an `audio` or `video` element | | 11 | 6 | 5 |
| 3b | a page that an `iframe` loads has a `script` element | | 10 | 3 | 7 |
| 3c | the test itself has a `script` element | | 1 | 1 | 0 |
| | **Total** | | **134** | **75** | **59** |

### 3.1 A `WindowProxy` for a frame of another script thread (54 tests)

`WindowProxy::new_dissimilar_origin` is one of milestone 6e's stubs: the window of a browsing context in another script thread is a `DissimilarOriginWindow`, and its proxy has traps for what a page of another origin may read of it. Its comment says that a page with one window and no frame never asks for one. **A page with a frame does, when the frame's page is in another thread**: the tests show that a `data:` URL frame and a frame on another site are. The 54 tests are frames of that kind: 24 in `html/rendering/non-replaced-elements/the-page` (`<iframe src="data:text/html,...">`), 11 in `css/filter-effects` (`filter-url-cross-origin-iframe-*`, `src="//{{hosts[alt][]}}:..."`), 10 in `_mozilla/css/iframe` (`data:` URLs), and 9 of one each in other directories (`css/css-position`, `css/css-sizing/responsive-iframe`, `css/CSS2/normal-flow`, `html/browsers/sandboxing`, `html/semantics/embedded-content/the-iframe-element`, `html/the-xhtml-syntax/parsing-xhtml-documents`, `preload`). None of the pages has a script; the stub is reached by loading a frame.

This does not meet issue 15's criterion, "no stub is reached" on a page without script (issue 15's page has no frame). It is in the file of issue 6, and the stub is 6e's by design; the follow-up of section 5 asks for the part of it that a frame without script needs.

### 3.2 The slot cast (58 tests)

All 58 panic in `EventTarget::type_id()` (`unreachable!`: *an object of `EventTarget` has the prototype id of an interface that derives from it*), called by `ServoDangerousStyleNode::is_text_node` from the style traversal's `DOMDescendantIterator`. They are the pages that have a **slot with assigned nodes**: a `<details>` with content (17 in `html/rendering/the-details-element`, and the `details` tests of `css/css-display`, `css/css-ui`, `css/css-align`, `css/selectors/selectors-4` and `_mozilla/mozilla`), and a shadow tree with a `<slot>` that something is slotted into (24 in `css/css-shadow`, 5 in `css/selectors`, 3 in `css/css-anchor-position`, and one each in `css/css-values` and `html/semantics/permission-element`). `<details>` builds a shadow tree of two slots itself.

How it was found (a debug build of servoshell on the Boa build, with a hand-written page each, headless, with the message of `type_id()` made to print the id for the trial; that change is not in this pull request): an empty `<details>` renders; `<details><summary>x</summary>y</details>` panics; a shadow root with an empty `<slot>` renders; a shadow root with a `<slot>` and a `<span>` after its `<template>` panics. The object's prototype id was 8 (`AnimationTimeline`), which is none of a node's. The cause is `ServoDangerousStyleElement::slotted_nodes` (`components/script/layout_dom/servo_dangerous_style_element.rs`): the trait of Stylo returns `&[ConcreteNode]`, and the function makes that slice by casting the slot's `[Slottable]` (a `Dom<Node>` each) to `[ServoDangerousStyleNode]` (a `LayoutDom<Node>`, which is a `&Node`), on the comment's promise that both have "the same layout and alignment as `ptr::NonNull<T>`". On SpiderMonkey a `Dom<T>` is a pointer to the `T`; **on Boa it is a `Gc<T>`, a pointer to the collector's allocation, which starts with a header** (`preck/js/src/boa/dom/handle.rs`: `Dom<T>` is `Gc<T>`; `as_ptr()` is the address of the value, and differs from the handle's own bits). Layout then reads the header as a `Node` and gets another number than a node's prototype id.

**This is undefined behaviour, and the panic is only how it shows.** Every element of the slice is a `&Node` that points at the `GcBox` header, 16 bytes before the `Node`. Every read through it is a typed read of the wrong bytes: type confusion, where a field can hold a value its type does not allow, and where the pointer fields (the children, the parent, the `Dom`s inside the node) are read from the wrong offsets, so a later dereference can be a wild pointer. It panics today because the first read happens to be the `type_id()` check; nothing guarantees that. `preck/js/src/boa/dom/slice.rs` (its module comment) says the same of `[Dom<T>]` and `[&T]`. It is **Boa-only**: on SpiderMonkey `Dom<T>` is a `#[repr(transparent)]` `NonNull<T>` (`components/script_bindings/root.rs`), and the cast is sound. Without script, any page with a `<details>` that has content, or a slot with an assigned node, reaches it. The slice also feeds layout's flat-tree iterator (`components/script/layout_dom/iterators.rs`, line 54), not only the style traversal whose backtrace is above.

Two more places make the same promise; no test of this list shows whether they are reached: `LayoutDom::to_layout_slice` (`components/script/dom/bindings/root.rs`, used by `tree_ordered_index_map.rs`'s `get_all_for_layout`), and `ServoDangerousStyleDocument::elements_with_id`, which casts the slice that `elements_with_id()` returns to `ServoDangerousStyleElement`. The follow-up should look at all three.

**Fixed (#540).** Boa's layout no longer reads a row of handles as a row of references. The slot (`HTMLSlotElement`) and the entry of the id map (`TreeOrderedIndexMapEntry`) keep, on Boa only, a row of `LayoutDom` references of their own (`LayoutRow`, `components/script/dom/bindings/root.rs`), changed where their row of handles is changed. `LayoutDom::to_layout_slice` exists on SpiderMonkey only, so a new caller does not compile on Boa. SpiderMonkey's layout reads the rows as before.

The rerun of the 58 on the Boa build (`./mach test-wpt --legacy --processes 6`, the 58 ids of cause `type-id-unreachable` in [`reftests-on-boa-differences.tsv`](reftests-on-boa-differences.tsv)):

| 58 tests | `PASS` | `FAIL` | `CRASH` |
| --- | --- | --- | --- |
| Boa, before the fix | 0 | 0 | 58 |
| Boa, with the fix | 35 | 23 | 0 |
| SpiderMonkey, with the fix | 35 | 23 | 0 |

Each of the 58 has the same status and the same message (for a `FAIL`, the same two screenshot hashes) on both builds. The page [`pictures/build-check-slots.html`](pictures/build-check-slots.html), a `<details>` and a shadow tree with a slot, renders the same PNG on both, and the Linux job now checks that ([`docs/checks.md`](../../checks.md)).

### 3.3 The classic script (22 tests)

`create_a_classic_script` is the stub that milestone 5 writes (`script_execution.rs:464`). It is reached in three ways, none of them a `script` element in a test that the list's check could see:

- **3a, 11 tests: the controls of `audio` and `video` elements.** `HTMLMediaElement` builds a `script` element with the controls' JavaScript in the element's shadow tree (`htmlmediaelement.rs:353`); inserting it prepares it. The tests have `<video controls>` or `<audio controls>` (`video-controls-*`, `audio-controls-001`, the `aspect-ratio/replaced-element-*` tests, `css-display/display-contents-unusual-html-elements-none.html`, and others). The list's check looks at the page's source, not at what Servo adds.
- **3b, 10 tests: an iframe's page has a script.** `css/css-sizing/responsive-iframe/*` (9) and `css/css-viewport/zoom/iframe-zoom.sub.html` load a page with a `script` element in an `iframe`; the list says it does not follow `iframe`s (baseline README).
- **3c, 1 test: `css/css-shadow/part/interaction-with-placeholder.html`.** It has `<script src="support/shadow-helper.js">` in its `head`, after a comment that ends in `--!>`. HTML closes a comment at `--!>`; the list's check evidently did not, and read the `script` element as inside the comment.

These come back with milestone 5; no fix is meant here. The list's two gaps (3b and 3c, 11 of the 134) are reported so that the next script-free list can be made with them closed.

## 4. The same status, the same picture

Of the 20,930 tests with the same status, **20,929 have the same message as well**: for a `FAIL`, the same two hashes, so the Boa build draws the same two screenshots as SpiderMonkey, to the byte. The one that does not:

| Test | Both | SpiderMonkey's test hash | Boa's test hash | Reference hash (the same) |
| --- | --- | --- | --- | --- |
| `/css/CSS2/bidi-text/bidi-breaking-003.xht` | `FAIL` | `cf952d09...` | `c0a567f1...` | `20b63b50...` |

Section 7 says whether the page draws differently from run to run: in three reruns on each build, it did not.

## 5. The five that crash on both, the id that did not run, and what to file

**The five that crash on both builds** (`css/css-flexbox/flexbox-align-self-horiz-002.xhtml`, `css/css-grid/grid-lanes/grid-placement/row-explicit-placement-008.html`, `css/css-grid/grid-lanes/item-placement/row-negative-margin-003.html`, `css/css-grid/grid-lanes/tentative/item-placement/column-fill-reverse-orthogonal-container-001.html`, `css/css-writing-modes/orthogonal-cell-rowspan-004.html`) print the same panic on both, `Unexpected FlexContext query during row flex intrinsic size calculation`, from Servo's layout. They count in the share (the same result) and are not Boa's.

**The id that no run ended** is `/css/filter-effects/filter-url-cross-origin-iframe-007.tentative.sub.html`. The tree has `filter-url-cross-origin-iframe-007.tentative.html` (no `.sub`), which is not on the list: the file was called `...-007.tentative.sub.html` at `e61b8e43`, the commit the list was made at, and was renamed since. Neither run had a `test_start` for it. The share is 20,930 of 21,065 on the list as it is, and 20,930 of 21,064 on the tests that ran (both 99.36 %).

**What to file** (the orchestrator files them; none was created here):

1. **Boa: layout reads slotted nodes (and elements of one id) through a cast that is wrong for `Gc` handles: undefined behaviour.** Filed as [#540](https://github.com/Preckster/project-sisu/issues/540) and **fixed since** (section 3.2). As it was filed: 58 tests, all `CRASH`, with the analysis of section 3.2 (a `&Node` to the `GcBox` header; Boa-only; the panic is luck). The three sites are `components/script/layout_dom/servo_dangerous_style_element.rs` (`slotted_nodes`), `components/script/layout_dom/servo_dangerous_style_document.rs` (`elements_with_id`) and `components/script/dom/bindings/root.rs` (`LayoutDom::to_layout_slice`, used by `tree_ordered_index_map.rs`'s `get_all_for_layout`). `root.rs` is issue 3's file in section 6 of [milestone 4](milestone-4.md) (line 260), and #432 is closed; the two `layout_dom` files are in no row of section 6. So the follow-up route is D2's: a file that fails after its owner's issue has merged goes to a follow-up issue, and this pull request (documentation and measurement only) does not change it. `to_layout_slice` has a guard, `let _ = mem::transmute::<Dom<T>, LayoutDom<T>>;`, that is meant not to compile if the two are not the same representation, but `transmute` checks only that the sizes are equal, so it passes on Boa. **The existing Boa answer for `[Dom<T>]` to `[&T]` is `DomSlice::as_ref_slice`** (`preck/js/src/boa/dom/slice.rs`), which collects the references; these three layout casts were missed. The fix is a choice of the Boa design: either `LayoutDom` on Boa holds what a `Dom` holds (the `Gc` pointer) and derefs through it, or the slot and the id map keep a row of references of their own for layout. The test is the 58 of `reftests-on-boa-differences.tsv` (cause `type-id-unreachable`), and the pages of section 3.2. The follow-up's acceptance should be that no `[Dom<T>]` to `[LayoutDom<T>]` or `&T` reinterpretation is left in `components/script` that is wrong on Boa (three hits today of a grep for `transmute::<Dom` and for casts to `LayoutDom` or `ServoDangerousStyle(Node|Element)`).
2. **Boa: a frame in another script thread needs its `WindowProxy` before milestone 6e** (`windowproxy.rs`, issue 6's file). 54 tests, 24 of them `data:` URL frames of one directory. It asks for the part of `new_dissimilar_origin` that a frame without script needs: a proxy that points at the other thread's window and has none of the cross-origin traps' script paths, or the stub's milestone moved up. A `data:` frame is common in a page without script, and issue 15's check does not have one.
3. **For milestone 5's check: the 22 tests of 3a to 3c** should go from `CRASH` to what SpiderMonkey gives (`PASS` 10, `FAIL` 12). A next script-free list should follow `iframe` pages and close a comment at `--!>`; 3a needs no change of the list (the script is Servo's own).

## 6. What milestone 5 gets from this

A Boa build of servoshell whose layout, style and painting give the same pictures as SpiderMonkey's on 99.63 % of the script-free reference tests, with the 76 that do not each tied to one of two causes. One of the two (the frame's `WindowProxy`, 54 tests) is not about script: it is worth fixing before the script is written, because every test it crashes is a test that milestone 5 cannot use to check its own work. The other 22 come back with milestone 5. The thread assertion of issue 14 did not fire in either run.

## 7. Does `bidi-breaking-003` draw the same each time?

After the two full runs, `/css/CSS2/bidi-text/bidi-breaking-003.xht` was run three more times on each build, alone (`./mach test-wpt --legacy` with that one id, a rebuilt servoshell of each build, the same machine, 17:05 to 17:15 the same day):

| Build | Run 1 | Run 2 | Run 3 |
| --- | --- | --- | --- |
| SpiderMonkey | `FAIL`, test `cf952d09...`, reference `20b63b50...` | the same | the same |
| Boa | `FAIL`, test `cf952d09...`, reference `20b63b50...` | the same | the same |

**All six reruns draw the picture that SpiderMonkey drew in the full run, on both builds.** The `c0a567f1...` of the Boa full run did not come back in three tries. What the data says: the test is a `FAIL` on both builds either way, and on Boa its picture was seen once in a different form, in a run that shared the machine with other jobs (load average about 40) and was slower than SpiderMonkey's. Three reruns cannot show that the cause is timing and not Boa; they show that the difference is not constant. No other test of the 20,930 shows it, and a test that fails on both builds does not change the share. If it comes back in milestone 5's run, try the conditions of the full run (six processes, a loaded machine), not a single run.
