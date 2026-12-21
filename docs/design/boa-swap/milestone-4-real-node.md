<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 4: the real `Node` measured, and `size_of.rs` on Boa

- **Issue:** [#446](https://github.com/Preckster/project-sisu/issues/446), issue 17 of [milestone 4](milestone-4.md)
- **Code:** [`measure/dom_nodes_real.rs`](measure/dom_nodes_real.rs), built as the example `dom_nodes_real` of `script_tests`; `script::test::real_nodes` and `script::test::size_of` (`components/script/test.rs`); `tests/unit/script/size_of.rs`
- **Compares with:** [`milestone-2-check.md`](milestone-2-check.md), sections 3 and 11 (the model of [`measure/dom_nodes.rs`](measure/dom_nodes.rs))
- **Date:** 21 December 2026, `dev` at `b3f1c691`

Milestone 2 measured a tree of a *model* of `Node` (184 bytes) and found 216 bytes for a node and 749 for a wrapped one at 1,000,000 nodes (527.7 for a wrapped one after #150 took the stand-in's boxes away). This page measures the same thing with the real `Node`, `Element` and `Text` of `script` on Boa, and puts the Boa sizes into `size_of.rs`.

## In brief

| Question | Answer |
| --- | --- |
| What do the real structs weigh on Boa? | `Reflector` 80 (16 on SpiderMonkey), `EventTarget` 96, `Node` 200, `Element` 352, `Text` and `CharacterData` 232. `Dom<T>` and `Option<Dom<T>>` are 8. Every DOM struct is **64 bytes larger** than on SpiderMonkey, which is the `Reflector`'s difference. The model's `Node` was 184: the real one is 16 bytes larger. |
| What does a real node cost without a wrapper? | `Node`: **232 bytes** resident at 100,000 and at 1,000,000 nodes (the model: 221 and 216), one allocation of the collector (216 bytes with its header). `Element` 392, `Text` 296, a tree of elements and texts in turn 344. |
| What does a real node with a wrapper cost? | `Node`: **393.9 bytes at 100,000 and 396.5 at 1,000,000** (the model after #150: 525.6 and 527.7; before it 724 and 749), two allocations of the collector (344 bytes with headers; the model's were three and 424). `Element` 556.6 and 556.5. |
| What does one collection take? | `Node` tree, a collection that frees nothing: without wrappers **8.3 ms and 116 ms** (100,000 and 1,000,000 nodes), with a wrapper on every node **15.4 and 216 ms**, wrappers on first use 6.8 and 129 ms. The model after #150: 3.1 and 94 ms, 18.5 and 254 ms, 4.9 and 125 ms. |
| Is anything left behind, and is everything freed? | Nothing but the process's own: 0.0 to 0.2 bytes a node. No DOM object and no wrapper was alive after the tree was dropped and collected, and after `shut_down_thread`, in 120 of 120 runs. |
| `size_of.rs` | Asserts both columns, SpiderMonkey's (the default build) and Boa's (`--no-default-features --features boa`), and now `Dom`, `Option<Dom>` and `Reflector` too. |

## 1. What was measured, and how

**The real structs, and no document.** A real `Document` needs a `Window` and a script thread, and the real glue that runs them is issue 18's. So the program makes the real structs by their constructors without a document, in code that exists on `boa` only (`cfg(all(feature = "boa", not(feature = "spidermonkey")))`): `Node::new_without_document`, `Element::new_without_document` (the constructor is split in two, and `new_with_node` is the part that takes a node: SpiderMonkey runs the same code as before), `CharacterData::new_without_document` and `Text::new_without_document`. `Node::link_last_child` links the tree as `add_child` does (parent, first and last child, siblings, count of children) and does nothing of what `add_child` does after that. Each parent has up to eight children, level by level, as in `dom_nodes.rs`; the root is a `Node`. The `Element` is a `div` with no attributes; the `Text` has 16 bytes of data. What a document gives a page is missing from these nodes (the owner document is one handle, 8 bytes whether it is set or not, so no bytes are missing for it; but attributes, rare data and layout data are), so a page's own tree costs more than these figures.

**The program.** `measure/dom_nodes_real.rs` is `dom_nodes.rs` with the model replaced by `script::test::real_nodes`. It is an example of `script_tests` rather than of `preck-js` because `Text` is `pub(crate)` and the program has to name it. The kinds of tree are `node`, `element`, `text` and `page` (elements and texts in turn); the modes are `eager` (the page wrapper is made when the node is reflected, decision D4, and one node in ten is then reached from script), `none`, and `lazy` (no wrapper until script reaches the node, and one node in ten is reached). The wrapper is made by the real `wrap_object` with the real prototype ids. Each run is a process of its own, so the memory of one run is not in the next one's baseline; five runs for each row. The measures are milestone 2's: one full collection that frees nothing (the median of five collections, then the median of five runs), the growth of resident memory over the tree, `malloc`'s count of bytes in use, the collector's own counters, and the time to free the tree after its roots are dropped.

**The machine.** AMD Ryzen 7 5800X (12 threads), the build container, a release build, with the other build slot in use at times. The pauses of the 100,000-node trees are 5 to 30 ms and vary by tens of percent from run to run (the table gives the least and the greatest); the 1,000,000-node ones to within 10% in most rows. Read the 100,000-node pauses as an order of magnitude.

```sh
# In the build container, from the root of a checkout:
cargo run --release -p script_tests --no-default-features --features boa,dom-live-count --example dom_nodes_real
# One size, one kind, fewer runs, and every run's own line:
cargo run --release -p script_tests --no-default-features --features boa,dom-live-count --example dom_nodes_real -- --sizes 100000 --kinds node --runs 3 --raw
```

## 2. Sizes

From `size_of.rs`, which asserts them (a larger or smaller struct fails the test, so that a change has to say so):

| Struct | SpiderMonkey | Boa |
| --- | ---: | ---: |
| `Dom<T>`, `Option<Dom<T>>` | 8 | 8 |
| `Reflector` | 16 | 80 |
| `EventTarget` | 32 | 96 |
| `Node` | 136 | 200 |
| `Element` | 288 | 352 |
| `HTMLElement`, `HTMLDivElement`, `HTMLSpanElement` | 304 | 368 |
| `HTMLScriptElement` | 456 | 520 |
| `HTMLImageElement` | 552 | 616 |
| `HTMLVideoElement` | 1,168 | 1,216 |
| `Text`, `CharacterData` | 168 | 232 |
| `ContentAttributeData` | 72 | 72 |

The `Reflector` is 80 bytes on Boa: the page world's slot, the table for the other worlds, the prototype id and the count of associated memory. Milestone 2's model had 72, so the real one is 8 bytes more, and the real `Node` of 200 is 16 bytes above the model's 184.

`HTMLVideoElement` holds a 16-byte `planar_texture` under the `webgpu` feature. `./mach test-unit` builds with it, so SpiderMonkey is 1,168 (unchanged from `dev`); without it the struct is 1,152. The Boa figure, 1,216, was measured with `--no-default-features --features boa`, which has no `webgpu`; with it Boa would be 1,232. No struct changed in size here.

## 3. The figures

Medians of five processes; in brackets the least and the greatest. *Pause*: one collection that frees nothing, in milliseconds. *Tree freed*: dropping the roots and collecting. *Build*: making the tree (median, ms). *B per node, resident*: growth of resident memory over the tree, divided by the nodes. *malloc*: the allocator's count. *collector*: the collector's own count with headers (exact, and the same at both sizes).

| nodes | kind | mode | pause, frees nothing, ms | tree freed, ms | build, ms | B per node, resident | B per node, malloc | B per node, collector | allocations per node | left behind after the tree is freed, B per node | peak resident, MiB |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 100000 | node | eager | 15.38 [11.46 to 32.95] | 13.79 [12.46 to 24.67] | 78 | 393.9 [393.8 to 394.0] | 397.1 [397.1 to 397.1] | 344.0 | 2.00 | 0.17 | 48 |
| 100000 | node | none | 8.29 [4.93 to 12.43] | 7.08 [6.84 to 9.95] | 32 | 232.0 [232.0 to 232.0] | 237.6 [237.6 to 237.6] | 216.0 | 1.00 | 0.14 | 33 |
| 100000 | node | lazy | 6.75 [4.27 to 11.51] | 6.15 [5.73 to 8.78] | 33 | 252.2 [252.0 to 252.3] | 257.3 [257.3 to 257.3] | 228.8 | 1.10 | 0.16 | 35 |
| 100000 | element | eager | 18.69 [15.51 to 26.70] | 18.03 [16.32 to 22.53] | 78 | 556.6 [556.5 to 556.9] | 556.9 [556.9 to 556.9] | 496.0 | 2.00 | 0.16 | 64 |
| 100000 | element | none | 9.86 [8.80 to 12.18] | 10.03 [9.20 to 10.18] | 39 | 391.9 [391.9 to 391.9] | 395.4 [395.4 to 395.4] | 368.0 | 1.00 | 0.14 | 49 |
| 100000 | element | lazy | 9.75 [8.97 to 14.20] | 9.41 [8.29 to 10.44] | 60 | 412.2 [412.0 to 412.4] | 420.5 [420.5 to 420.5] | 380.8 | 1.10 | 0.17 | 50 |
| 100000 | text | eager | 15.85 [13.07 to 22.78] | 17.25 [16.06 to 17.98] | 78 | 464.4 [464.2 to 464.5] | 468.5 [468.5 to 468.5] | 376.0 | 2.00 | 0.15 | 55 |
| 100000 | text | none | 5.95 [4.66 to 9.53] | 7.06 [6.87 to 7.76] | 32 | 295.9 [295.9 to 295.9] | 299.9 [299.9 to 299.9] | 248.0 | 1.00 | 0.15 | 39 |
| 100000 | text | lazy | 7.52 [6.35 to 13.76] | 9.40 [9.03 to 11.87] | 50 | 323.9 [323.9 to 324.2] | 324.8 [324.8 to 324.8] | 260.8 | 1.10 | 0.15 | 41 |
| 100000 | page | eager | 16.24 [14.67 to 28.02] | 16.89 [16.61 to 18.27] | 81 | 508.7 [508.5 to 508.8] | 512.2 [512.2 to 512.2] | 436.0 | 2.00 | 0.17 | 59 |
| 100000 | page | none | 7.50 [6.70 to 10.88] | 7.30 [6.89 to 7.50] | 38 | 343.9 [343.9 to 343.9] | 349.6 [349.6 to 349.6] | 308.0 | 1.00 | 0.19 | 44 |
| 100000 | page | lazy | 8.93 [7.77 to 12.03] | 9.32 [8.92 to 10.17] | 45 | 364.0 [364.0 to 364.4] | 369.6 [369.6 to 369.6] | 320.8 | 1.10 | 0.17 | 46 |
| 1000000 | node | eager | 215.83 [206.35 to 258.03] | 183.21 [176.06 to 195.73] | 990 | 396.5 [396.5 to 396.5] | 402.2 [402.2 to 402.2] | 344.0 | 2.00 | 0.02 | 389 |
| 1000000 | node | none | 116.05 [108.35 to 131.44] | 80.73 [77.20 to 88.26] | 420 | 232.0 [232.0 to 232.0] | 235.5 [235.5 to 235.5] | 216.0 | 1.00 | 0.01 | 239 |
| 1000000 | node | lazy | 128.88 [122.98 to 152.43] | 94.50 [93.15 to 95.25] | 592 | 252.0 [252.0 to 252.0] | 260.2 [260.2 to 260.2] | 228.8 | 1.10 | 0.02 | 258 |
| 1000000 | element | eager | 253.39 [243.91 to 284.29] | 221.47 [217.03 to 241.20] | 1205 | 556.5 [556.5 to 556.5] | 561.9 [561.9 to 561.9] | 496.0 | 2.00 | 0.02 | 541 |
| 1000000 | element | none | 149.89 [141.97 to 261.05] | 111.82 [108.17 to 117.56] | 634 | 392.0 [392.0 to 392.0] | 397.7 [397.7 to 397.7] | 368.0 | 1.00 | 0.02 | 391 |
| 1000000 | element | lazy | 169.42 [163.14 to 275.38] | 128.18 [117.75 to 130.21] | 756 | 412.0 [412.0 to 412.0] | 417.8 [417.8 to 417.8] | 380.8 | 1.10 | 0.02 | 410 |
| 1000000 | text | eager | 221.31 [213.38 to 262.51] | 218.30 [210.07 to 223.13] | 1000 | 460.5 [460.5 to 460.5] | 463.7 [463.7 to 463.7] | 376.0 | 2.00 | 0.02 | 450 |
| 1000000 | text | none | 116.46 [114.42 to 141.95] | 97.48 [95.40 to 100.78] | 553 | 296.0 [296.0 to 296.0] | 302.3 [302.3 to 302.3] | 248.0 | 1.00 | 0.02 | 300 |
| 1000000 | text | lazy | 136.00 [133.42 to 170.51] | 137.57 [131.76 to 140.26] | 643 | 316.0 [316.0 to 316.0] | 322.1 [322.1 to 322.1] | 260.8 | 1.10 | 0.02 | 319 |
| 1000000 | page | eager | 246.47 [232.47 to 311.93] | 254.82 [201.52 to 276.63] | 957 | 506.4 [506.4 to 506.4] | 508.0 [508.0 to 508.0] | 436.0 | 2.00 | 0.02 | 495 |
| 1000000 | page | none | 159.70 [153.99 to 172.91] | 117.08 [114.06 to 122.71] | 627 | 344.0 [344.0 to 344.0] | 347.5 [347.5 to 347.5] | 308.0 | 1.00 | 0.02 | 346 |
| 1000000 | page | lazy | 176.83 [167.48 to 218.87] | 158.63 [155.53 to 167.98] | 882 | 364.0 [364.0 to 364.0] | 372.5 [372.5 to 372.5] | 320.8 | 1.10 | 0.02 | 365 |

After each tree was dropped and collected, and again after `shut_down_thread`, no DOM object and no wrapper was alive in 120 of 120 runs.

## 4. Beside milestone 2

Milestone 2's figures are in two states: the stand-in as it was when the milestone was checked (section 3 of `milestone-2-check.md`), and as it is since #150 took the boxes away (section 11). The `node` rows above are the like for like; `element`, `text` and `page` have no model.

**Bytes for each node** (resident):

| Nodes | `none`: model | `none`: real | `lazy`: model | `lazy`: real | `eager`: model, before #150 | `eager`: model, after #150 | `eager`: real |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 221.0 | 232.0 | 276.1 | 252.2 | 724.0 | 525.6 | 393.9 |
| 1,000,000 | 216.0 | 232.0 | 277.6 | 252.0 | 749.0 | 527.7 | 396.5 |

**The pause of one collection** (milliseconds):

| Nodes | `none`: model | `none`: real | `lazy`: model | `lazy`: real | `eager`: model, before #150 | `eager`: model, after #150 | `eager`: real |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 3.02 | 8.29 | 4.85 | 6.75 | 29.72 | 18.51 | 15.38 |
| 1,000,000 | 94.18 | 116.05 | 124.52 | 128.88 | 336.46 | 253.92 | 215.83 |

(`none` and `lazy` of the model are section 11's "after" columns; the `eager` "before" column is section 11's too. Section 3 of milestone 2 has 342.88 ms for `eager` at 1,000,000, from the first set of runs.)

**Reading it.**

- **A real node without a wrapper is 232 bytes**, 16 more than the model's 216 at 1,000,000, which is the 16 bytes by which the real `Node` is larger. It is one allocation of the collector, 216 bytes with the header.
- **A real wrapped node is 396.5 bytes, not the model's 527.7 and far from 749.** The real wrapper costs 164 bytes resident, one allocation of 128 bytes in the collector; the model's cost 312 resident, in two allocations of the collector (224 bytes). So what milestone 2 gave as the cost of D4 after #150, about +310 bytes a node, is **+164 bytes (+70%)** with the real `Node` and the real `wrap_object`. I did not trace why the model's wrapper was larger.
- **The pause with a wrapper on every node is 216 ms at 1,000,000 nodes, 1.9 times the 116 ms of no wrappers**; the model's was 254 against 94, 2.7 times. At 100,000 nodes it is 15.4 against 8.3 ms, also 1.9 times.
- **The pause without wrappers is longer than the model's**: 116 against 94 ms at 1,000,000, and 8.3 against 3.0 ms at 100,000. The real node is 16 bytes larger and has its own links; I did not look for more. The 100,000-node pauses vary a lot (4.9 to 12.4 ms for `none`, 4.3 to 11.5 for `lazy`, so `lazy` is not really faster than `none` there), so the factor of 2.7 at 100,000 should not be leaned on.
- **`lazy` costs 252 bytes a node, 20 more than none, and its pause at 1,000,000 nodes is 129 ms**: 11% longer than `none`'s 116 and 40% shorter than `eager`'s 216 (one node in ten is reached, so it has a tenth of `eager`'s wrappers).
- **Nothing is left behind** after the tree is freed (0.0 to 0.2 bytes a node), as in milestone 2's section 11, with the real structs.

## 5. What this does not say

- **The tree is not a page's.** There is no document, no attributes, no rare data, no layout data and no event listeners. The figures for a real page are issue 18's and issue 19's; the `page` rows are the real structs in a tree of the real shape.
- **A longer text** has its string on the heap; only the resident figure would count it.
- **One machine, one hour**, with the other build slot busy at times.

## 6. What changed in the code

- `components/script/dom/node/node.rs`, `element/element.rs`, `characterdata/characterdata.rs`, `characterdata/text.rs`: the `new_without_document` constructors and `Node::link_last_child`, on `boa` only; `Element`'s constructor is split into the old one and `new_with_node`.
- `components/script/test.rs`: `size_of::{Dom, OptionDom, Reflector}` and `real_nodes` for the example.
- `tests/unit/script/size_of.rs`: a SpiderMonkey and a Boa column. `tests/unit/script/Cargo.toml`: the example, its optional dependencies (`boa_engine`, `boa_gc`, `preck-js`; `libc` for a dev build on Linux) and the feature `dom-live-count`.
- `measure/dom_nodes_real.rs`: the program.
