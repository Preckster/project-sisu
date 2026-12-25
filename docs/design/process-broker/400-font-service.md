<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 32 (#400, slice 2: the font service)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

A script in the build container changed one place of `preck/broker/src/fonts.rs`, `src/record.rs` or `components/fonts/system_font_service.rs` at a time, ran `cargo test -p preck-broker --test fonts` (or, for the service, `cargo test -p servo-fonts --test system_font_service`), and put the file back: 16 pieces, and each fails a test of its own check. `fonts` is `preck/broker/tests/fonts.rs`; `service` is `components/fonts/tests/system_font_service.rs`, which starts the real `SystemFontService` with a stand-in for `Paint`.

| Piece taken out | Tests that fail |
| --- | --- |
| 32: `Exit` is passed | `fonts`: `…what_only_the_first_process_sends_…`, `…through_the_gate_only_what_is_allowed_…` |
| 32: `CollectMemoryReport` is passed | the same two |
| 32: the window of a key is not looked at (`painter_held`) | `fonts`: `…keys_and_instances_are_those_of_a_window_…`, `…through_the_gate_…` |
| 32: an instance of a font that is not a system font is passed | `fonts`: `…a_font_that_is_not_a_system_font_has_no_instance_…` |
| 32: the number of variations is not limited | the same |
| 32: a refusal is not answered | `fonts`: `…a_process_is_given_a_bounded_number_of_keys_…`, `…through_the_gate_…` |
| 32: a refusal is not kept or counted | the same two |
| 32: font keys are not limited | `fonts`: `…a_process_is_given_a_bounded_number_of_keys_…` |
| 32: font instance keys are not limited | the same |
| 32: different instances are not limited | the same |
| 32: an instance that was asked for is counted again | the same |
| 32: an instance is not told apart by its size | the same |
| 32, the service: the bytes of a font that it never named are read | `service`: `a_font_that_the_service_never_named_is_not_read_and_not_loaded` |
| 32, the service: a font that it never named is loaded | the same |
| 32, the service: an instance of a web font panics the service's thread again | `service`: `a_font_that_is_not_a_system_font_has_no_instance_and_does_not_end_the_service` |
| 32, the service: the fonts that it names are not remembered | `service`: `a_font_that_the_service_named_is_read_and_loaded` |

With nothing taken out all pass: 5 tests in `fonts`, 3 in `service`, and the rest of the broker's and the fonts crate's tests as before (36 unit, 3 arms, 1 asks, 18 embedder, 5 fonts, 21 identifiers, 4 memory_profiler, 1 namespace_descriptors, 19 pages, 21 profilers, 26 rules). Ten runs of `fonts`, `namespace_descriptors` and `profilers` together and five of `service` pass.

**What no test shows.** That the constellation calls `admit_font_service` for each content process (`EventLoop::spawn`) is one line of glue, as for the other gates, and no test fails if it is left out. What was shown is that the gate is in the engine's path: with the check of the window made to refuse everything (`holds_painter(painter) && false`, built into `servoshell`), the default smoke run fails and the log of the first process has the line `refused fonts::GetFontInstance` many times. The page `preck/headless/tests/pages/fonts.html` lays text out in a dozen families, five sizes and two weights each, then changes a font's size sixty times, and the smoke test fails if the first process logs a refusal, in several processes, in one and with `--sandbox`.

**The smoke test:** the default, `--sandbox` (every content process locked down, no refusal logged) and `--single-process` runs all pass (21, 23 and 13 checks: the page is one more in each).
