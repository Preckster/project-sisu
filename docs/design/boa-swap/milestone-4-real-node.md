<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 4: the real `Node` measured, and `size_of.rs` on Boa

- **Issue:** [#446](https://github.com/Preckster/project-sisu/issues/446), issue 17 of [milestone 4](milestone-4.md)
- **Code:** [`measure/dom_nodes_real.rs`](measure/dom_nodes_real.rs), built as the example `dom_nodes_real` of `script_tests`; `script::test::real_nodes` and `script::test::size_of` (`components/script/test.rs`); `tests/unit/script/size_of.rs`
- **Compares with:** [`milestone-2-check.md`](milestone-2-check.md), sections 3 and 11 (the model of [`measure/dom_nodes.rs`](measure/dom_nodes.rs))
- **Date:** 21 December 2026, `dev` at `dbcb091f`

Milestone 2 measured a tree of a *model* of `Node` (184 bytes) and found 216 bytes for a node and 749 for a wrapped one at 1,000,000 nodes. The model has changed since: #150 took the stand-in's boxes away (527.7 for a wrapped node), and #310 gave the wrapper a shared shape (about 394; [`milestone-2-check.md`](milestone-2-check.md) section 12 and [`unforgeable-members.md`](unforgeable-members.md) section 2). So this page runs **the model of today's `dev` in the same job** as the real structs and compares with that; milestone 2's figures stay beside them. It measures the real `Node`, `Element` and `Text` of `script` on Boa, and puts the Boa sizes into `size_of.rs`.

## In brief

| Question | Answer |
| --- | --- |
| What do the real structs weigh on Boa? | `Reflector` 80 (16 on SpiderMonkey), `EventTarget` 96, `Node` 200, `Element` 352, `Text` and `CharacterData` 232. `Dom<T>` and `Option<Dom<T>>` are 8. Every DOM struct is **64 bytes larger** than on SpiderMonkey, which is the `Reflector`'s difference. The model's `Node` was 184: the real one is 16 bytes larger. |
| What does a real node cost without a wrapper? | `Node`: **232 bytes** resident at 100,000 and at 1,000,000 nodes (the model today: 237.0 and 232.0; milestone 2: 221 and 216), one allocation of the collector (216 bytes with its header; the model's is 208). `Element` 392, `Text` 296, a tree of elements and texts in turn 344. |
| What does a real node with a wrapper cost? | `Node`: **394.2 bytes at 100,000 and 396.6 at 1,000,000**, two allocations of the collector (344 bytes with headers). **The model of today's `dev`, run in the same job, gives 394.4 and 396.6, two allocations and 336 bytes**: the real wrapped node is the model's, plus the 8 bytes by which the real `Node` is larger in the collector (200 against the model's 192). The 749 of milestone 2 was before #150 (527.7 after it) and #310 (about 394 after it). `Element` 557.1 and 556.6. |
| What does one collection take? | `Node` tree, a collection that frees nothing: without wrappers **4.7 ms and 108 ms** (100,000 and 1,000,000 nodes), with a wrapper on every node **14.9 and 198 ms**, wrappers on first use 6.7 and 123 ms. The model of today's `dev`, same job (two passes): 3.6 / 5.2 and 106 / 103 ms, 13.2 / 14.2 and 205 / 201 ms, 5.4 / 6.0 and 123 / 123 ms. **The real pauses equal the model's**, to within the spread between two passes of the model itself. |
| Is anything left behind, and is everything freed? | Nothing but the process's own: 0.0 to 0.2 bytes a node. No DOM object and no wrapper was alive after the tree was dropped and collected, and after `shut_down_thread`, in 120 of 120 runs. |
| `size_of.rs` | Asserts both columns, SpiderMonkey's (the default build) and Boa's (`--no-default-features --features boa`), and now `Dom`, `Option<Dom>` and `Reflector` too. |

## 1. What was measured, and how

**The real structs, and no document.** A real `Document` needs a `Window` and a script thread, and the real glue that runs them is issue 18's. So the program makes the real structs by their constructors without a document, in code that exists on `boa` only (`cfg(all(feature = "boa", not(feature = "spidermonkey")))`): `Node::new_without_document`, `Element::new_without_document` (the constructor is split in two, and `new_with_node` is the part that takes a node: SpiderMonkey runs the same code as before), `CharacterData::new_without_document` and `Text::new_without_document`. `Node::link_last_child` links the tree as `add_child` does (parent, first and last child, siblings, count of children) and does nothing of what `add_child` does after that. Each parent has up to eight children, level by level, as in `dom_nodes.rs`; the root is a `Node`. The `Element` is a `div` with no attributes; the `Text` has 16 bytes of data. What a document gives a page is missing from these nodes (the owner document is one handle, 8 bytes whether it is set or not, so no bytes are missing for it; but attributes, rare data and layout data are), so a page's own tree costs more than these figures.

**The program.** `measure/dom_nodes_real.rs` is `dom_nodes.rs` with the model replaced by `script::test::real_nodes`. It is an example of `script_tests` rather than of `preck-js` because `Text` is `pub(crate)` and the program has to name it. The kinds of tree are `node`, `element`, `text` and `page` (elements and texts in turn); the modes are `eager` (the page wrapper is made when the node is reflected, decision D4, and one node in ten is then reached from script), `none`, and `lazy` (no wrapper until script reaches the node, and one node in ten is reached). The wrapper is made by the real `wrap_object` with the real prototype ids. Each run is a process of its own, so the memory of one run is not in the next one's baseline; five runs for each row. The measures are milestone 2's: one full collection that frees nothing (the median of five collections, then the median of five runs), the growth of resident memory over the tree, `malloc`'s count of bytes in use, the collector's own counters, and the time to free the tree after its roots are dropped.

**The machine.** AMD Ryzen 7 5800X (12 threads), the build container, a release build, with the other build slot in use at times. The pauses of the 100,000-node trees are 5 to 30 ms and vary by tens of percent from run to run (the table gives the least and the greatest); the 1,000,000-node ones to within 10% in most rows (the model's own two passes differ by up to 3% at 1,000,000 and by up to 43% at 100,000). Read the 100,000-node pauses as an order of magnitude.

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

The `Reflector` is 80 bytes on Boa: the page world's slot, the table for the other worlds, the prototype id and the count of associated memory. Milestone 2's model had 72, so the real one was 8 bytes more; the model on today's `dev` has 80 as well, and a `Node` of 192, so the real `Node` of 200 is 8 bytes above it (16 above the 184 of milestone 2).

`HTMLVideoElement` holds a 16-byte `planar_texture` under the `webgpu` feature. `./mach test-unit` builds with it, so SpiderMonkey is 1,168 (unchanged from `dev`); without it the struct is 1,152. The Boa figure, 1,216, was measured with `--no-default-features --features boa`, which has no `webgpu`; with it Boa would be 1,232. No struct changed in size here.

## 3. The figures

Medians of five processes (the run of the job in which the model of section 4 ran too); in brackets the least and the greatest. *Pause*: one collection that frees nothing, in milliseconds. *Tree freed*: dropping the roots and collecting. *Build*: making the tree (median, ms). *B per node, resident*: growth of resident memory over the tree, divided by the nodes. *malloc*: the allocator's count. *collector*: the collector's own count with headers (exact, and the same at both sizes).

| nodes | kind | mode | pause, frees nothing, ms | tree freed, ms | build, ms | B per node, resident | B per node, malloc | B per node, collector | allocations per node | left behind after the tree is freed, B per node | peak resident, MiB |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 100000 | node | eager | 14.87 [11.97 to 23.23] | 13.54 [12.61 to 17.99] | 62 | 394.2 [393.8 to 394.4] | 397.1 [397.1 to 397.1] | 344.0 | 2.00 | 0.17 | 48 |
| 100000 | node | none | 4.65 [3.65 to 7.51] | 6.08 [5.83 to 8.33] | 25 | 232.0 [232.0 to 232.0] | 237.6 [237.6 to 237.6] | 216.0 | 1.00 | 0.14 | 33 |
| 100000 | node | lazy | 6.67 [5.22 to 9.76] | 6.39 [5.94 to 7.00] | 32 | 252.4 [252.0 to 252.6] | 257.3 [257.3 to 257.3] | 228.8 | 1.10 | 0.16 | 35 |
| 100000 | element | eager | 18.25 [16.34 to 22.84] | 19.13 [16.75 to 21.37] | 74 | 557.1 [556.9 to 557.1] | 556.9 [556.9 to 556.9] | 496.0 | 2.00 | 0.16 | 64 |
| 100000 | element | none | 10.93 [9.17 to 13.36] | 10.91 [9.86 to 11.19] | 40 | 391.9 [391.9 to 391.9] | 395.4 [395.4 to 395.4] | 368.0 | 1.00 | 0.14 | 49 |
| 100000 | element | lazy | 10.69 [9.46 to 14.72] | 8.98 [8.54 to 11.17] | 60 | 412.5 [412.0 to 412.6] | 420.5 [420.5 to 420.5] | 380.8 | 1.10 | 0.17 | 51 |
| 100000 | text | eager | 14.37 [13.42 to 17.92] | 16.90 [16.28 to 17.47] | 81 | 464.6 [464.2 to 464.8] | 468.5 [468.5 to 468.5] | 376.0 | 2.00 | 0.15 | 55 |
| 100000 | text | none | 6.33 [5.42 to 8.72] | 7.37 [7.09 to 10.24] | 31 | 295.9 [295.9 to 295.9] | 299.9 [299.9 to 299.9] | 248.0 | 1.00 | 0.15 | 39 |
| 100000 | text | lazy | 9.73 [7.22 to 12.93] | 11.38 [9.33 to 14.98] | 54 | 324.3 [323.9 to 324.5] | 324.8 [324.8 to 324.8] | 260.8 | 1.10 | 0.15 | 42 |
| 100000 | page | eager | 17.50 [15.58 to 30.72] | 18.42 [16.84 to 26.87] | 76 | 508.9 [508.5 to 509.1] | 512.2 [512.2 to 512.2] | 436.0 | 2.00 | 0.17 | 59 |
| 100000 | page | none | 7.41 [6.78 to 11.45] | 7.40 [6.97 to 8.18] | 38 | 343.9 [343.9 to 343.9] | 349.6 [349.6 to 349.6] | 308.0 | 1.00 | 0.19 | 44 |
| 100000 | page | lazy | 8.48 [7.64 to 13.72] | 9.84 [8.34 to 11.36] | 44 | 364.5 [364.0 to 364.7] | 369.6 [369.6 to 369.6] | 320.8 | 1.10 | 0.17 | 46 |
| 1000000 | node | eager | 198.44 [194.34 to 263.58] | 170.58 [169.00 to 185.14] | 925 | 396.6 [396.5 to 396.6] | 402.2 [402.2 to 402.2] | 344.0 | 2.00 | 0.02 | 389 |
| 1000000 | node | none | 107.98 [104.65 to 136.98] | 76.61 [72.14 to 92.92] | 378 | 232.0 [232.0 to 232.0] | 235.5 [235.5 to 235.5] | 216.0 | 1.00 | 0.01 | 239 |
| 1000000 | node | lazy | 122.92 [120.74 to 131.16] | 93.03 [90.97 to 96.98] | 571 | 252.0 [252.0 to 252.1] | 260.2 [260.2 to 260.2] | 228.8 | 1.10 | 0.02 | 258 |
| 1000000 | element | eager | 236.26 [230.46 to 294.50] | 212.26 [207.35 to 213.74] | 1122 | 556.6 [556.5 to 556.6] | 561.9 [561.9 to 561.9] | 496.0 | 2.00 | 0.02 | 541 |
| 1000000 | element | none | 143.22 [140.94 to 158.23] | 105.61 [103.78 to 107.58] | 623 | 392.0 [392.0 to 392.0] | 397.7 [397.7 to 397.7] | 368.0 | 1.00 | 0.02 | 391 |
| 1000000 | element | lazy | 160.96 [154.93 to 193.12] | 111.94 [111.55 to 126.65] | 713 | 412.0 [412.0 to 412.1] | 417.8 [417.8 to 417.8] | 380.8 | 1.10 | 0.02 | 411 |
| 1000000 | text | eager | 204.35 [199.86 to 238.49] | 208.08 [206.62 to 215.30] | 966 | 460.6 [460.5 to 460.6] | 463.7 [463.7 to 463.7] | 376.0 | 2.00 | 0.02 | 450 |
| 1000000 | text | none | 112.15 [107.45 to 134.30] | 94.68 [93.32 to 97.49] | 526 | 296.0 [296.0 to 296.0] | 302.3 [302.3 to 302.3] | 248.0 | 1.00 | 0.02 | 300 |
| 1000000 | text | lazy | 130.05 [126.28 to 169.46] | 132.34 [129.71 to 133.85] | 604 | 316.0 [316.0 to 316.1] | 322.1 [322.1 to 322.1] | 260.8 | 1.10 | 0.02 | 319 |
| 1000000 | page | eager | 225.69 [221.05 to 254.00] | 204.37 [194.40 to 210.32] | 944 | 506.5 [506.4 to 506.5] | 508.0 [508.0 to 508.0] | 436.0 | 2.00 | 0.02 | 495 |
| 1000000 | page | none | 135.39 [129.98 to 158.60] | 99.78 [98.30 to 104.48] | 539 | 344.0 [344.0 to 344.0] | 347.5 [347.5 to 347.5] | 308.0 | 1.00 | 0.02 | 346 |
| 1000000 | page | lazy | 149.50 [144.66 to 198.15] | 137.89 [135.61 to 139.19] | 756 | 364.0 [364.0 to 364.1] | 372.5 [372.5 to 372.5] | 320.8 | 1.10 | 0.02 | 365 |

After each tree was dropped and collected, and again after `shut_down_thread`, no DOM object and no wrapper was alive in 120 of 120 runs.

## 4. Beside the model

There are three states of the model. **Milestone 2** is the stand-in as it was when the milestone was checked (section 3 of `milestone-2-check.md`: 216 and 749 bytes). **After #150** took the boxes away (section 11: 527.7). **Today** is the same program, [`measure/dom_nodes.rs`](measure/dom_nodes.rs), on `dev` at `dbcb091f`, after #310 gave the wrapper a shared shape (section 12; [`unforgeable-members.md`](unforgeable-members.md) section 2). It was run **in the same job, in the same hour, as `dom_nodes_real`**: `cargo run --release -p preck-js --no-default-features --features boa,dom-live-count --example dom_nodes -- --modes eager,none,lazy --sizes 100000,1000000 --runs 5`, twice. The `node` rows of section 3 are the like for like; `element`, `text` and `page` have no model. The like for like with the real `Node` is the *today* column; the milestone 2 columns are there for the record, and are of a model that is no longer the one in the tree.

**Bytes for each node** (resident):

| Nodes | `none`: M2 | `none`: today | `none`: real | `lazy`: M2 | `lazy`: today | `lazy`: real | `eager`: M2 | `eager`: after #150 | `eager`: today | `eager`: real |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 221.0 | 237.0 | 232.0 | 276.1 | 257.5 | 252.4 | 724.0 | 525.6 | 394.4 | 394.2 |
| 1,000,000 | 216.0 | 232.0 | 232.0 | 277.6 | 252.1 | 252.0 | 749.0 | 527.7 | 396.6 | 396.6 |

**In the collector** (bytes with headers, the same at both sizes): `none` 208 (model today) and 216 (real), `lazy` 220.8 and 228.8, `eager` 336 and 344. Allocations for each node: 1, 1.10 and 2, in both. (Milestone 2's `eager` was 3 allocations and 424 bytes.)

**The pause of one collection** (milliseconds; for the model today, the two passes one after the other):

| Nodes | `none`: M2 | `none`: today | `none`: real | `lazy`: M2 | `lazy`: today | `lazy`: real | `eager`: M2 | `eager`: after #150 | `eager`: today | `eager`: real |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 3.02 | 3.64 / 5.20 | 4.65 | 4.85 | 5.36 / 5.96 | 6.67 | 29.72 | 18.51 | 13.23 / 14.22 | 14.87 |
| 1,000,000 | 94.18 | 106.08 / 102.70 | 107.98 | 124.52 | 123.28 / 123.39 | 122.92 | 336.46 | 253.92 | 205.39 / 201.23 | 198.44 |

(The M2 columns of `none` and `lazy` are section 11's "after" columns; `eager`: M2 and after #150 are section 11's "before" and "after". Section 3 of milestone 2 has 342.88 ms for `eager` at 1,000,000, from the first set of runs. The M2 and after #150 figures were taken on other days, on another pin and under another load, and are not to be subtracted from these.)

**Reading it.**

- **A real node without a wrapper is 232 bytes, the same as the model today** (232.0 at 1,000,000; at 100,000 it is 232.0 against 237.0 resident while `malloc`'s counts agree, 237.6 against 238.1, so that difference is in the resident figure only). In the collector it is 216 bytes against the model's 208: the 8 bytes by which the real `Node` (200) is larger than the model's (192; 184 at milestone 2). It is one allocation of the collector. The resident figure does not show the 8 bytes; I did not look into why.
- **A real wrapped node is 396.6 bytes at 1,000,000, and so is the model's today** (394.2 against 394.4 at 100,000). It is two allocations, 344 bytes in the collector against the model's 336. Nothing in this shows the real `wrap_object` making a cheaper wrapper than the model's: the fall from the 527.7 of the model after #150 to about 394 is #310's (a wrapper on a shared shape, section 12), which the real structs have as well, and the model of milestone 2 (749 bytes, 3 allocations) is no longer a baseline.
- **So D4, a wrapper on every node, costs about +165 bytes a node** with the real `Node`: 396.6 − 232.0 = 164.6 at 1,000,000 (162.2 at 100,000), +71% over a node without a wrapper. The model today gives the same (164.6 and 157.4), and so does the "about +160" of section 12. The wrapper is one allocation of 128 bytes in the collector.
- **The pauses of the real structs equal the model's today.** At 1,000,000 nodes: `none` 108.0 against 106.1 and 102.7, `lazy` 122.9 against 123.3 and 123.4, `eager` 198.4 against 205.4 and 201.2 (the real one is 1 to 3% shorter, inside the spread of five runs and of the two passes). At 100,000 nodes the real figures lie between or just beside the model's two passes (`none` 4.65 against 3.64 and 5.20; `eager` 14.9 against 13.2 and 14.2), which is the noise of collections of 5 to 30 ms; read them as an order of magnitude. The 8 more bytes in the collector do not show in the pause.
- **The pause with a wrapper on every node is 1.8 times the pause without wrappers at 1,000,000 nodes** (198.4 against 108.0; the model today 1.9 and 2.0), and about 3 times at 100,000 (14.9 against 4.65; the model 3.6 and 2.7). `lazy` is 123 ms at 1,000,000: 14% above `none` and 38% below `eager` (one node in ten is reached, so it has a tenth of `eager`'s wrappers).
- **Nothing is left behind** after the tree is freed (0.0 to 0.2 bytes a node), as in milestone 2's section 11, with the real structs and with the model.

## 5. What this does not say

- **The tree is not a page's.** There is no document, no attributes, no rare data, no layout data and no event listeners. The figures for a real page are issue 18's and issue 19's; the `page` rows are the real structs in a tree of the real shape.
- **A longer text** has its string on the heap; only the resident figure would count it.
- **One machine, one hour**, with the other build slot busy at times.

## 6. What changed in the code

[Section 6 of `milestone-4.md`](milestone-4.md) lists `tests/unit/script/size_of.rs` and `measure/dom_nodes.rs` for issue 17. This change goes beyond that list, for the reasons in section 1: the program is a new file (`measure/dom_nodes_real.rs`) because `Text` is `pub(crate)` and a real `Document` needs a `Window` and a script thread, which are issue 18's; so `node.rs`, `element.rs`, `characterdata.rs`, `text.rs`, `components/script/test.rs`, `tests/unit/script/Cargo.toml` and `Cargo.lock` change too. Issue 18, which also works in `tests/unit/script/`, should expect these files to have changed.

- `components/script/dom/node/node.rs`, `element/element.rs`, `characterdata/characterdata.rs`, `characterdata/text.rs`: the `new_without_document` constructors and `Node::link_last_child`, on `boa` only; `Element`'s constructor is split into the old one and `new_with_node`.
- `components/script/test.rs`: `size_of::{Dom, OptionDom, Reflector}` and `real_nodes` for the example.
- `tests/unit/script/size_of.rs`: a SpiderMonkey and a Boa column. `tests/unit/script/Cargo.toml`: the example, its optional dependencies (`boa_engine`, `boa_gc`, `preck-js`; `libc` for a dev build on Linux) and the feature `dom-live-count`.
- `measure/dom_nodes_real.rs`: the program.
