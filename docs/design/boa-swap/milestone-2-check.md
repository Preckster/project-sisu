<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 2's check: sizes, pauses and bytes per node

- **Issue:** [#149](https://github.com/Preckster/project-sisu/issues/149), issue 17 of [milestone 2](milestone-2.md)
- **Code:** [`measure/dom_nodes.rs`](measure/dom_nodes.rs), built as the example `dom_nodes` of `preck-js`
- **Builds on:** [`dom-handles.md`](dom-handles.md), [`dom-wrappers.md`](dom-wrappers.md), [`teardown.md`](teardown.md), [`gc-stress.md`](gc-stress.md), [`trial-checks.md`](trial-checks.md); the probe's `gcpause` in [`probe/`](probe/src/bin/gcpause.rs)
- **Date:** 12 December 2026

The plan's check for milestone 2 asks for a tree of 100,000 and of 1,000,000 nodes to be built and collected, "and the pause and the bytes per node are recorded beside the probe's figures" ([plan](../boa-swap.md), section 5). The plan has no figure for bytes per node to put them beside (section 9, "Not measured"), so the probe's `gcpause` was run again, on the same machine, in the same hour, and it prints the growth of resident memory, which gives one. This page has the figures, what the second wrapper decision (D4) costs, whether the stand-in's boxes are a large part of the bytes (which decides issue 18, [#150](https://github.com/Preckster/project-sisu/issues/150)), and the milestone's check item by item.

## In brief

| Question | Answer |
| --- | --- |
| What does a node cost without a wrapper? | **216 to 223 bytes** resident, and one allocation of the collector (200 bytes with its header). The model's `Node` is 184 bytes; Servo's is 136 on SpiderMonkey. |
| What does a node with a wrapper cost? | **724 to 749 bytes** resident and five allocations: 3.3 to 3.5 times as much. |
| What does one collection take with 100,000 and with 1,000,000 nodes? | Without wrappers 3.1 ms and 95 ms; with a wrapper on every node (D4 as decided) **30.8 ms and 343 ms**; with wrappers made on first use (one node in ten reached) 6.3 ms and 133 ms. The probe, run again here: 3.1 ms and 77 ms (one node in ten wrapped). |
| What does D4 cost? | Making every page wrapper at reflection, against none: **+503 bytes a node at 100,000 and +533 at 1,000,000**, and 10 times (100,000) and 3.6 times (1,000,000) the pause. Against making wrappers on first use: +426 and +453 bytes a node, and 4.9 and 2.6 times the pause. |
| Are the stand-in's boxes a large part of the bytes? | **Yes: 27% to 30% of the bytes of a wrapped node** (196 bytes at 100,000, 221 at 1,000,000), against the proposed threshold of 10%. |
| Is the live-object count zero after each tree is dropped and collected? | Yes, in all 75 runs, and after the thread's shutdown. Dead wrappers do leave something behind (section 5). |
| Recommendation on #150 | **Start it.** Section 8. *Done: the figures after the change are in section 11.* |

## 1. What was measured, and how

**The model.** `Node` of `components/script/dom/node/node.rs` cannot be built on Boa before milestone 4 (milestone 2, section 3, item 2). The program has a model with its fields in the same types of `js::dom`: an event target (a `Reflector` and a `DomRefCell<Option<Box<_>>>`), five `MutNullableDom<Node>` (parent, first and last child, previous and next sibling), a `MutNullableDom<Document>`, a rare-data box, a layout-data box that is not traced, and the three counters (`u32`, `u16`, `u64`). Its size is printed: **184 bytes, against 136 for Servo's `Node`** (`tests/unit/script/size_of.rs`). The difference is mostly the `Reflector`: it is **72 bytes** here (the page world's slot, a table for the other worlds, the prototype id and the count of associated memory) against 16 on SpiderMonkey, so the event target is 88 bytes against 32. That is 56 bytes more in every node; the other fields of the model add up to 8 bytes less than Servo's, which was not traced field by field. `Dom<Node>`, `Option<Dom<Node>>`, `DomRoot<Node>` and `Option<DomRoot<Node>>` are 8 bytes, for a type aligned to 8 and for one aligned to 16, asserted when the program is built (issue 8).

**The tree.** The document and `n - 1` nodes under it, each parent with up to eight children, level by level, as `gcpause` built its tree. Every node has its parent, its first and last child and its siblings set through `MutNullableDom`, and the document as its owner, so that the tree has the links of a real one. Nodes are made through `MaybeUnreflectedDom::from_box`, as generated code will.

**The modes.** Each is a tree of the same shape, run in a process of its own for each figure (five processes for each row, so that the allocator and the resident memory start from nothing each time).

| Mode | What it builds |
| --- | --- |
| `none` | No node has a wrapper. |
| `eager` | Every node has its page wrapper, made when it is reflected (D4 as decided). One node in ten is then reached from script as `gcpause` did, with `wrapper.set("expando", ..)` through `wrap_object`. |
| `lazy` | The other reading of D4: no wrapper is made until script reaches the node. One node in ten is reached, so one in ten has a wrapper, as in the probe. |
| `objects` | `none`, then one `JsObject` with the data of a wrapper for each node, held outside the collector, with no box and no table: what a wrapper would cost if `*mut JSObject` were the object itself (the fork's topic `raw-handles`). Figures are the difference over the tree built before it. |
| `boxed` | As `objects`, and each wrapper also gets a box of the stand-in's (`object.rs`, copied into the program) and an entry in its table of weak handles. The difference between `boxed` and `objects` is what the boxes cost. |

**What is recorded.** For each run: the time of the tree; five collections that free nothing (the median is the figure of the run, and the table has the median of the five runs, with the least and the greatest of all 25 in brackets); the growth of resident memory over the nodes (`VmRSS`, before and after the build, with the handles of the program's own vectors taken off in `objects` and `boxed`, 8 bytes a node); the growth of what `malloc` has handed out (`mallinfo2`); the collector's counters (`control::bytes_allocated`, headers included, and `control::live_allocations`); then the roots are dropped and one collection frees the tree, `live_objects()` and `live_wrappers()` are read (they must be zero), and `shut_down_thread` ends the thread and reports it clean.

**The machine.** The team's build container, with the lock held: AMD Ryzen 7 5800X (8 cores, 16 threads on the host; the container has 8), 12 GB of memory, Linux 7.0.14, Debian 13 with glibc 2.41, Rust 1.99.1, the `release` profile as the workspace has it (no changes: optimisation level 3, no link-time optimisation, no debug assertions). The pinned fork of Boa (`7c4285cc62e3`), features `boa` and `dom-live-count` of `preck-js` (the count of live objects in a release build). The host is shared with other guests: the load average that the container reads was 3.6 to 6.7 during the runs, and the figures below are from the build lock being held, not from an idle machine. The least and greatest in the tables say how much that moved the figures.

```sh
cargo run --release -p preck-js --no-default-features --features boa,dom-live-count --example dom_nodes
cd docs/design/boa-swap/probe && cargo run --release --bin gcpause     # five times
```

## 2. The pause of one collection

One full collection that frees nothing, in milliseconds: the median of five runs (each the median of five collections), and in brackets the least and the greatest single collection. The probe's column is `gcpause` run five times on the same machine, built from the same files (it uses Boa 0.22.0 from crates.io; the program uses the pinned fork, which has the same collector with the fork's topics). The numbers in the plan's table, from 10 December, are beside it.

| Nodes | Plan's table | `gcpause`, run again | `none` | `lazy` | `eager` |
| ---: | --- | --- | --- | --- | --- |
| 10,000 | 0.2 to 0.3 | 0.25 [0.23 to 0.42] | 0.24 [0.24 to 0.26] | 0.34 [0.32 to 0.37] | 0.83 [0.79 to 1.00] |
| 100,000 | 2.6 to 4.0 | 3.13 [2.97 to 5.38] | 3.06 [2.82 to 3.57] | 6.25 [5.94 to 9.63] | 30.80 [29.11 to 35.64] |
| 1,000,000 | 72 to 73 | 77.06 [74.43 to 80.66] | 94.51 [91.78 to 114.99] | 132.61 [129.85 to 147.09] | 342.88 [332.97 to 378.52] |

- The model without wrappers agrees with the probe at 10,000 and at 100,000. At 1,000,000 it is 23% longer. Its nodes have more links to follow (six handles and a reflector, against two handles and a list in the probe's), and the tree is larger than the processor's cache (32 MB), as the probe's is. The re-run of the probe gives 77 ms where the plan has 72 to 73: 5% more, which I put down to the machine's other work.
- The pause is not in step with the number of nodes, as the plan says: 10 times the nodes take 12 to 31 times as long. The jump from 100,000 to 1,000,000 is the largest, and is likely to be the processor's cache.
- **A wrapper on every node makes the pause 10 times longer at 100,000 and 3.6 times at 1,000,000**, and a collection of 343 ms is a long stop for a page of a million nodes. Each wrapped node adds four allocations to what the collector visits (the wrapper's two, the box and the ephemeron of the table) and each wrapper points back at its node.
- The time to free the whole tree after its roots are dropped: 4.8, 6.9 and 32.9 ms at 100,000 for `none`, `lazy` and `eager`; 67, 118 and 396 ms at 1,000,000.
- Making the tree: 22, 34 and 116 ms at 100,000 (`none`, `lazy`, `eager`); 368, 650 and 1,767 ms at 1,000,000. The wrapper costs about 1.4 microseconds to make (`wrap`, with the table).
- **A second set**, 18 minutes after the first (`eager` and `none`, at 100,000 and 1,000,000, five runs each): pauses 28.1 and 334.9 ms for `eager`, 2.9 and 90.6 ms for `none`; bytes a node 723 and 749 for `eager`, 221 and 216 for `none`. The pauses are 2% to 9% shorter than the first set's, the bytes the same to 0.1%. The first set is the one in the tables.

## 3. Bytes per node

Resident memory, in bytes for each node, as the median of five runs (the least and greatest of the five are within 1.5% of it in every row but the 10,000-node rows, where the process's own set-up is a larger share). The probe's figures are its `resident memory grew by` over the nodes.

| Nodes | `gcpause` | `none` | `lazy` | `objects` (the wrapper alone) | `boxed` (the wrapper and its boxes alone) | `eager` |
| ---: | --- | --- | --- | --- | --- | --- |
| 10,000 | 297 | 223 | 312 | 295 | 505 | 747 |
| 100,000 | 255 | 221 | 297 | 299 | 495 | 724 |
| 1,000,000 | 249 | 216 | 296 | 304 | 525 | 749 |

The collector's own counters, which are exact and do not depend on the allocator (bytes with headers; allocations for each node):

| | `none` | `lazy` | `eager` | `objects` (alone) | `boxed` (alone) |
| --- | --- | --- | --- | --- | --- |
| Bytes in the collector | 200 | 227 | 472 | 224 | 272 |
| Allocations | 1.0 | 1.4 | 5.0 | 2.0 | 4.0 |

The same at all three sizes. `malloc`'s own count of what is in use is within 7% of the resident figures (the program prints it as a column of its own).

**Reading it.** A node is one allocation of 200 bytes (the 184 of the model and a header of 16). A wrapper is two allocations of the collector (224 bytes with headers) and about 80 bytes more outside it (held by `malloc`: the object's property storage and the like; not broken down further): 304 bytes at 1,000,000. The stand-in's box and its table add one allocation for the box (32 bytes with its header), one for the ephemeron that the table's weak handle is (16), and the table itself, a hash-map entry and a vector of one element for each wrapper: 150 to 175 bytes outside the collector. Sum, at 1,000,000: 216 + 304 + 221 = 741, and `eager` is 749, so the parts account for the whole to 1%.

## 4. What D4 costs

D4 says the page world's wrapper is made when the object is reflected, so that `get_jsobject` needs no context. Against making none, and against making one only when script reaches the node (the tree of `lazy`, in which one node in ten is reached):

| | 100,000 | 1,000,000 |
| --- | --- | --- |
| Bytes a node, `eager` | 724 | 749 |
| Bytes a node, `none` | 221 | 216 |
| Bytes a node, `lazy` | 297 | 296 |
| **Cost of D4 against none** | **+503 (3.3 times)** | **+533 (3.5 times)** |
| **Cost of D4 against first use** | **+426 (2.4 times)** | **+453 (2.5 times)** |
| Pause, `eager`, `none`, `lazy` | 30.8, 3.1, 6.3 ms | 343, 95, 133 ms |
| Time to make the tree, `eager`, `none`, `lazy` | 116, 22, 34 ms | 1,767, 368, 650 ms |

So the decision costs **about 500 bytes for each node that script never touches**, and a pause that grows with every node and not with the nodes in use. D4 chose eager creation because `get_jsobject(&self)` takes no context and has 55 callers. The milestone's text says that creation on first use through `JSContext::get_from_thread()` is possible and "would save one `JsObject` for every node that script never touches"; this is the figure of that saving, and it is larger than the whole of the stand-in's boxes: 453 bytes a node (60%) and 210 ms of 343 at 1,000,000, against 221 bytes for the boxes. Whether to change D4 is not decided here; this is what the figures say about it. A page in which script reaches more than one node in ten loses part of the saving, and a page in which it reaches every node has none.

## 5. What else the figures show

- **The reflector is the largest part of what the model adds to a node.** 72 bytes against Servo's 16: the table for the other worlds is a `GcRefCell<Vec<_>>` of about 32 bytes in every object, whether or not a second world exists, and the slot, the id and the count of associated memory are the rest. Those 56 bytes are in every node, wrapped or not. A thin `Option<Box<_>>` for the other worlds would give back about 24 of them. This is a finding, not a change made here.
- **Dead wrappers leave their table entries behind.** After the tree of `eager` is dropped and collected, no DOM object and no wrapper is alive and the count is zero, but the stand-in's table (`OBJECT_BOXES` in `object.rs`) still holds a weak handle and a vector for each wrapper that was made: **139 to 165 bytes of `malloc` for each wrapper, left in use** (the column "left behind" of the program's table; 14 to 18 bytes a node for `lazy`, which has a tenth as many). The table drops a dead entry only when a later object hashes to the same bucket, so a page that makes and drops wrappers over its life grows by about 150 bytes for each, until the thread ends (`shut_down_thread` clears it). Nothing here counts that as a DOM object, which is why the teardown count does not see it. It is a cost of the table, and so of what issue 18 removes.
- **What the plan's numbers are to be compared with.** The probe's tree has one wrapper in ten, so its column is to be read beside `lazy`, with a wrapper on one node in ten, and beside `none`; `eager` is a different design (D4 as decided).

## 6. The milestone's check, item by item

The check is the last paragraph of milestone 2 in [the plan](../boa-swap.md), section 5. Each item and what covers it. The tests were run on this branch (which is `dev` and the program) in the build container; the totals are from that run.

| Item of the Check | Issue | What covers it | Met? |
| --- | --- | --- | --- |
| The probe's 16 checks pass as unit tests | 8 ([#140](https://github.com/Preckster/project-sisu/issues/140)), 9 ([#141](https://github.com/Preckster/project-sisu/issues/141)) | `check_11` to `check_15` in `preck/js/tests/dom_handles.rs`; `check_01` to `check_10` and `check_16` in `preck/js/tests/dom_wrappers.rs` (the numbers are the probe's) | Yes |
| Checks of what the trial covered (inheritance, wrapper identity, events, collection, jobs, realms, proxies) pass as unit tests | 16 ([#148](https://github.com/Preckster/project-sisu/issues/148)) | The eight tests of `preck/dom-trial/tests/trial.rs`, one for each area ([`trial-checks.md`](trial-checks.md)). The trial itself is not in the repository, so the number 18 is not claimed | Yes, with that limit |
| …and pass again in the mode that collects at every allocation | 15 ([#147](https://github.com/Preckster/project-sisu/issues/147)) | `cargo test -p preck-js -p preck-js-check -p preck-dom-check -p preck-dom-trial --no-default-features --features boa,gc-stress`; the mode is proved on by `tests/gc_stress.rs`, and two broken versions fail tests in it ([`gc-stress.md`](gc-stress.md)) | Yes |
| `Dom<T>` and `Option<Dom<T>>` are 8 bytes, asserted | 8 (#140) | Compile-time assertions for alignments 8 and 16 in `src/boa/dom/handle.rs` and in `tests/dom_handles.rs`; the same for the model's `Node`, and for a type aligned to 16, in `measure/dom_nodes.rs`, which prints them | Yes |
| A tree of 100,000 and of 1,000,000 **real `Node` structs** is built and collected | 17 (this page) | The model of section 1, built and collected at 10,000, 100,000 and 1,000,000, five processes for each | **Not met as written.** The real `Node` is in `components/script`, which does not build on Boa before milestone 4 (milestone 2, section 3, item 2). The model has its field types and is 184 bytes against its 136. The measurement is repeated with the real struct in milestone 4 (section 7) |
| The pause and the bytes per node are recorded beside the probe's figures | 17 | Sections 2 and 3, with `gcpause` run again on the same machine | Yes, for the model |
| No DOM object is alive after teardown | 14 ([#146](https://github.com/Preckster/project-sisu/issues/146)) | `shut_down_thread` and its test mode, checked at the end of every test by `testing::on_a_thread_of_its_own`; and, here, 75 runs of 10,000 to 1,000,000 nodes that each end with zero live objects and wrappers after the collection and a clean report after the shutdown | Yes |

Not part of the milestone's Check, and listed so that the table is not read as more than it says: the weak references (#144), `Trusted` (#145), the cells (#143), the macros (#142) and the rooted containers have tests of their own, which the commands above run.

**What the tests did on this branch** (build container, `cargo test --locked`, debug build, on the pinned fork): the four packages with `--features boa` run 193 tests and pass all of them (one `#[ignore]`, the child process of `no_new_machine_code`); with `--features boa,gc-stress` they run 184 and pass all of them (the 9 tests of `preck-dom-check` that must not compile are left out under the feature, as [`gc-stress.md`](gc-stress.md) says). `etc/ci/check_checks_doc.py` passes: 14 `cargo test` commands, one row each. The program has no row in `docs/checks.md`: it is run by hand and is not a test.

## 7. Milestone 4's check

[Section 6 of the milestone document](milestone-2.md) already says that milestone 4's check gains two items, and this page gives them their starting point:

1. **The same measurement with the real `Node`.** Run `dom_nodes` with the model replaced by the real struct (`Node`, and `Element`, `Text` and the rest for a tree of a real page), and compare with the table of section 3 and with `size_of.rs`. The figures of this page that should be compared: 216 bytes for a node and 749 for a wrapped node at 1,000,000, the 343 ms and 95 ms pauses, and the left-behind bytes.
2. **`size_of.rs`'s assertions for the Boa build**, with the sizes that `Dom<T>` and the `Reflector` give there: `Dom<T>` and `Option<Dom<T>>` are 8; the `Reflector` is 72 and the model's `Node` 184 on Boa (16 and 136 on SpiderMonkey).

## 8. Issue 18 (#150): the figure, and a recommendation

**The figure.** The stand-in's boxes (the box, the ephemeron of the table's weak handle, and the table's own entry) are **196 bytes of the 724 of a wrapped node at 100,000 (27%), 221 of 749 at 1,000,000 (29%), and 210 of 747 at 10,000 (28%)**. By the counters of the collector, which do not depend on the allocator, the box and the ephemeron are 48 of the 472 bytes in the collector, and two of the five allocations. The threshold that the issue proposes is more than 10%.

**Pointer identity.** No test of the milestone needs one that the table cannot give. All of the tests of the four packages pass with it; the one test marked `#[ignore]` is the child process of the no-new-machine-code test, which runs when that test starts it. The stand-in's rows 3 and 10 (a box that is made again after it is freed; a finalizer that is called with null) are limits that no test of `js::dom` reaches, because a wrapper's box lives as long as its DOM object does (the reflector's slot holds it).

**Recommendation: start #150.** The reasons, in order of weight:

1. The boxes are 27% to 30% of the bytes of a wrapped node, nearly three times the proposed threshold, and the figure does not depend on the size of the node: the real `Node` would have to be about 1.5 kilobytes larger than the model for the share to fall to 10%, and an element is 288 to 304 bytes on SpiderMonkey.
2. The table keeps about 150 bytes for each wrapper that was ever made on the thread, until the thread ends (section 5). Removing the boxes removes the table.
3. A box and an ephemeron are two of the five allocations that the collector visits for each wrapped node, and the pause of a tree is in proportion to them (the difference between `boxed` and `objects` is 44 ms of the 250 that wrappers add to a pause of a million nodes; that is an estimate, because in those two modes the wrappers are roots and in `eager` they are not).

**Two things the orchestrator should weigh with it.**

- **D4 is the larger saving, and it costs nothing in the fork.** Making wrappers on first use saves 453 bytes a node, against 221 for the boxes. Under that choice the boxes are about 22 bytes for each node of the tree (a tenth of the nodes have a wrapper), 7% of a node's bytes. The threshold is worded for a wrapped node, so the answer stays the same. #150 is worth doing for each wrapper, and D4 decides how many wrappers there are; the two do not exclude each other.
- **The figure is for the model, and the real `Node` is milestone 4's.** The boxes do not depend on the node, so the share can only fall if the real node is much larger, which the first reason excludes. The measurement is repeated there (section 7), and #150's own pull request repeats this page's figures as its criteria say.

## 9. What is not measured

- The real `Node`, `Element` and the rest (milestone 4).
- Strings: the stand-in boxes `JsString` too (`StrBox`); no node of the model has a string.
- A page under load, a collection that frees part of the tree, and the collections that the growth rule starts during the build (9 to 11 at 100,000 nodes; the `collections=` field of the raw lines).
- The time of `Dom::from_ref`, of a clone and of a drop: [`dom-handles.md`](dom-handles.md).
- SpiderMonkey's figures. They would need a build with Servo's own `Node`.
- An idle machine. The figures were taken with the build lock held on a host that other guests share.

## 10. How to repeat it

```sh
# In the build container, as the team's notes describe, from the root of a checkout:
cargo run --release -p preck-js --no-default-features --features boa,dom-live-count --example dom_nodes -- --raw
# One size, fewer runs, some modes (about a minute):
cargo run --release -p preck-js --no-default-features --features boa,dom-live-count --example dom_nodes -- --sizes 100000 --runs 3 --modes eager,none
# The probe, five times, on the same machine:
cd docs/design/boa-swap/probe && cargo build --release --bin gcpause && for i in 1 2 3 4 5; do target/release/gcpause; done
```

`--raw` prints the line of every run (`RESULT mode=… n=… rss_kib=…`) after the table. The program ends with an assertion that no run left a DOM object or a wrapper alive.

## 11. After #150 (issue 18): the same figures with the boxes gone

[#150](https://github.com/Preckster/project-sisu/issues/150) applied the fork's topic `raw-handles` and removed the stand-in's `ObjBox`, `StrBox` and table (`preck/js/src/boa/object.rs`). `*mut JSObject` is now the address of the object itself. The program of this page was run again with the same command, on the same machine, in the same hour as a run of the stand-in before the change (`dev` at `ef100dc7`, the state of sections 1 to 10; ten minutes apart, in the container with the build lock held), five processes for each row. The model, the tree and the modes are those of section 1; `eager` and `lazy` go through the stand-in's own `wrap_object`, so they show the change. `objects` is the model of what a wrapper would cost with no box, and is unchanged; `boxed` is now a copy of the old design that the program keeps, so that the difference can still be shown.

**Bytes for each node** (resident memory, the median of five runs; in brackets the least and the greatest):

| Nodes | `eager` before | `eager` after | Difference | `lazy` before | `lazy` after |
| ---: | --- | --- | --- | --- | --- |
| 10,000 | 742.2 | 537.4 [528.0 to 540.7] | **−204.8 (−27.6%)** | 315.8 | 288.8 |
| 100,000 | 724.0 | 525.6 [525.0 to 526.3] | **−198.4 (−27.4%)** | 297.5 | 276.1 |
| 1,000,000 | 749.0 | 527.7 [527.7 to 527.8] | **−221.3 (−29.5%)** | 296.3 | 277.6 |

The saving is what section 8 predicted for the boxes: 196 bytes at 100,000 and 221 at 1,000,000, so within 1.5% of the figure that the `boxed` and `objects` modes gave. A wrapped node is now `none` plus `objects` to 1% (221.0 + 299.5 = 520.5 against 525.6 at 100,000; 216.0 + 304.0 = 520.0 against 527.7 at 1,000,000). The collector's own counters agree: a wrapped node is **3 allocations and 424 bytes** (with headers) where it was 5 allocations and 472.

**The pause of one collection** (milliseconds, the median of five runs of the median of five collections; in brackets the least and the greatest):

| Nodes | `eager` before | `eager` after | Difference | `lazy` before | `lazy` after | `none` before | `none` after |
| ---: | --- | --- | --- | --- | --- | --- | --- |
| 10,000 | 0.83 | 0.62 | −25% | 0.33 | 0.31 | 0.24 | 0.24 |
| 100,000 | 29.72 [27.77 to 60.88] | 18.51 [17.96 to 20.81] | **−11.2 ms (−38%)** | 7.08 | 4.85 | 3.33 | 3.02 |
| 1,000,000 | 336.46 [329.77 to 403.22] | 253.92 [241.75 to 349.25] | **−82.5 ms (−25%)** | 129.22 | 124.52 | 91.61 | 94.18 |

The saving in the pause is larger than section 8's estimate (44 of the 250 milliseconds that wrappers add at 1,000,000 nodes): the box and the ephemeron of the table were two of the five allocations that the collector visits for each wrapped node, and 82 of the 245 milliseconds that `eager` added over `none` are gone. `none` does not use wrappers, and its two columns are the noise of the machine: 3% to 9% between two runs ten minutes apart. A wrapper on every node (D4) still makes a collection of a million nodes **254 ms, 2.7 times** `none`'s 94, and the cost of D4 against making none is now about **+305 bytes a node** at 100,000 (525.6 − 221.0) and **+312** at 1,000,000 (527.7 − 216.0), not +503 and +533.

**Other columns, at 100,000 and at 1,000,000 nodes:**

| | Before | After |
| --- | --- | --- |
| Time to free the tree, `eager`, ms | 30.4, 382.9 | 19.4, 254.9 |
| Time to make the tree, `eager`, ms | 112, 1,742 | 74, 975 |
| Left behind after the tree is freed, `eager`, bytes for each wrapper | 139.4, 165.2 | **0.1, 0.0** |
| Left behind, `lazy`, bytes for each node | 15.2, 13.9 | 0.1, 0.0 |
| Peak resident memory, `eager`, MiB | 77, 723 | 58, 511 |
| Live DOM objects and wrappers after collection and shutdown | 0 in 75 of 75 runs | 0 in 75 of 75 runs |

The table of the stand-in kept about 150 bytes for each wrapper that was ever made until the thread ended (section 5); that is gone, and what the program still sees after a tree is freed (0.1 byte) is the process's own.

**What changed besides the boxes, and what it costs.**

- `*mut JSString` no longer has a box either. Boa's strings are counted, not collected, so the thread keeps each string that the stand-in hands out as a pointer in a list until the first such call after the next collection, which is as long as a string of SpiderMonkey is valid unrooted (`stand-in-slice-1.md`, "How it is built"). The list is not in the collector's byte count. No node of the model has a string, so these figures do not include it; it is the one place where this change can keep memory longer than the boxes did, for a thread that makes strings and no allocation of the collector.
- An object's realm was recorded in its box. It is now found as row 7 of `stand-in-slice-1.md` says: in the data of a wrapper or of an object of a class, in a weak map of the thread for globals (one entry for each realm, freed with its global), and otherwise it is the current realm. The weak map costs nothing for a wrapper and a lookup in a `WeakMap` for a global.
- A finalizer of a class is given the dying object's address (row 10).

**What was run for this section**, in the build container, on the pinned fork at `5174feed` (the topic `raw-handles`), `cargo test --locked`: `-p preck-js -p preck-js-check -p preck-dom-check --no-default-features --features boa`: 185 passed, 0 failed, 2 ignored (with the 8 of `-p preck-dom-trial --features boa`, the 193 of section 6); the same with `-p preck-dom-trial` and `--features boa,gc-stress`: 184 passed, 0 failed, 2 ignored; `-p preck-js-check -p preck-dom-check` with SpiderMonkey: 21 passed, 0 failed, 1 ignored. The suites were not changed. The fork's own tests: `cargo test -p boa_engine --lib` 1,134 passed (20 are the topic's), and Test262 `ours` is 43,759 passed, 8,038 failed, 1,781 ignored, 0 panics of 53,578, the baseline.

**Not repeated here:** the probe's `gcpause` (it uses Boa 0.22.0 from crates.io, which this change does not touch), and the real `Node` (milestone 4, section 7).

## 12. After #310 (milestone 3, issue 16): the wrapper on a shared shape

Making the wrapper with `ObjectInitializer::with_native_data_and_proto` instead of `JsObject::from_proto_and_data` gives it the shared shape of an ordinary object with its prototype and not a shape of its own. The same program, the same machine and the same hour: `eager` at 100,000 nodes falls from 525.2 to 380.8 bytes for each node, from 3 allocations to 2, and the pause of one collection from 18.77 to 11.04 ms. The figures of sections 3 and 11 are those of the wrapper that had a shape of its own; [`unforgeable-members.md`](unforgeable-members.md), section 2, has the table, and the cost of an own property on a wrapper (48.9 bytes, against 320.9 before).
