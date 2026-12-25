<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 32, round 2 (#400, slice 2: the font gate reads its own channel)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

The second review found that the font gate read through the IPC router like the generic gate, so that a gate stopped in `answer_refusal` (answers into a sender that the process never reads) or in `target.send` (a service that has fallen behind) left every later request as a descriptor of the first process in the router's queue (12 to 4,736 in 0.36 seconds). The gate is now `gate_direct` (it reads its own channel; on Windows too since #510). `tests/font_descriptors.rs` switches IPC on (`multiprocess` and `use_ipc()`), samples the peak of `/proc/self/fd` while 3,000 requests go through, for both stopping places, and then shows that the gate is answered again. A script in the build container changed one place at a time and ran `cargo test -p preck-broker --test font_descriptors`:

| Piece changed | Result |
| --- | --- |
| the font gate reads through the IPC router again (`gate`) | fails: the first process runs out of descriptors (`Too many open files`) and the program aborts |
| a refusal's way back is leaked (`mem::forget`) instead of answered | fails: `check_32_a_stopped_font_gate_keeps_at_most_a_few_descriptors_of_the_first_process` |
| a refusal is not answered at all (`drop`) | **survives** this test, which counts descriptors and does not read the refusals' answers; `tests/fonts.rs` fails it ([the page on the font service](400-font-service.md), "a refusal is not answered") |

With nothing changed all pass: the broker's tests (36 unit, 3 arms, 1 asks, 18 embedder, 1 font_descriptors, 5 fonts, 21 identifiers, 4 memory_profiler, 1 namespace_descriptors, 19 pages, 21 profilers, 26 rules); ten runs of `font_descriptors`, `fonts` and `namespace_descriptors` together pass; clippy `--deny warnings` passes. The smoke test again: default 21/21, `--sandbox` 23/23, `--single-process` 13/13.
