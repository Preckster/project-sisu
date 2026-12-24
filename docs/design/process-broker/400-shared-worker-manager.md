<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 37 and the source rectangle of `DrawImageInOther` (#400, slice 5: a shared worker's manager)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

Each rule was taken out alone, or each arm of `worker_may_send` was turned the other way, and the tests of its crate run (`mutate14.py`, 29 changes). All 29 are caught. Two of them survived the first run, because no test sent that message, and now have one.

| Piece changed | Caught by |
| --- | --- |
| 37: `worker_rule` passes every message to the page rule; a refusal is not answered; the manager's channel is a gate of the page rule and not of `worker_rule` (3 pieces) | `check_37_a_worker_manager_sends_what_a_worker_sends_and_no_page_message` and `check_37_the_channel_of_a_worker_manager_is_a_gate_that_applies_the_rule` (`preck/broker/tests/workers.rs`) |
| 37: a worker may send one of `LoadUrl`, `TitleChanged`, `GetBrowsingContextInfo`, `RegisterInterest`, `PostMessage`, `DiscardTopLevelBrowsingContext`, `ActivateDocument` (7 pieces) | `check_37_a_worker_manager_sends_what_a_worker_sends_and_no_page_message`. `PostMessage` survived the first run (the list of page messages had no `PostMessage`) and is in it now |
| 37: a worker may not send one of the 18 messages that it sent in the first run (`NewMessagePort`, `EntanglePorts`, `DisentanglePorts`, `MessagePortShipped`, `NewMessagePortRouter`, `RemoveMessagePortRouter`, `RerouteMessagePort`, `CompleteMessagePortTransfer`, `MessagePortTransferResult`, the 5 broadcast channel messages, the 3 animation frame messages, `LogEntry`) (18 pieces; `CreateCanvasPaintThread`, the 19th, is in round 1 below) | the same test; `EntanglePorts`, `DisentanglePorts` and `NewMessagePort` also by the gate test, and `EntanglePorts` and `LogEntry` by `check_37_a_worker_manager_speaks_only_for_the_pages_that_connected_to_it`. `RemoveBroadcastChannelNameInRouter` survived the first run (the list of worker messages lacked it) and is in it now |
| 36: `DrawImageInOther` casts its source rectangle with `to_u32` again (a negative, not-a-number or too large rectangle panics euclid's `unwrap`) | `check_36_a_source_rectangle_that_is_not_in_pixels_does_not_end_the_thread` (`components/canvas/canvas_paint_thread.rs`) |

The glue in `components/constellation/constellation.rs` has no unit test, so three changes of it were run through the smoke test (`mutate_engine5.py`; the shared worker manager is started for real): two are **caught**, the worker's messages all refused (`worker_may_send` is false) and the page that connects not put in the manager's record: with either, the smoke test's check that the worker's `file:` request is refused under the manager's name fails (22 pass and 1 fails). **The third change, that the worker is given the constellation's own sender again, was not caught** by the smoke test in this run: nothing the page does makes the first process's gate refuse a message that its own sender would pass, so the smoke test could not tell the gate from no gate. Round 1 of the review (below) closed that: the first process now says which channels of the manager passed a message, and the smoke test requires it. That wiring (`shared_worker_script_sender`, one `return` of a clone) is also shown by reading, and by the broker tests that run the gate (`check_37_the_channel_of_a_worker_manager_is_a_gate_that_applies_the_rule`) on the channel that `admit_worker_script_to_constellation` makes.

With nothing changed, `cargo fmt`, the licence and engine-call checks, the tests of `preck-broker` and `servo-canvas`, ten runs of the workers tests, clippy `--deny warnings` for `preck-broker`, the build and the smoke test in all three modes pass. Clippy on `servo-constellation` stops in `servo-background-hang-monitor` (`sampler.rs`, dead code: not a file of this change; CI's Clippy passes).

## Round 1 of the review (the Senior's two items and the reviewer's two)

- **A closed page is released from the managers' records** (`Constellation::release_pipeline_from_shared_worker_managers`, called by `handle_pipeline_exited`): `check_37_a_page_that_has_gone_is_not_spoken_for_by_the_manager_any_more` connects a page, shows that `ScrollViewportByDelta`, `RemoveFonts` and `EntanglePorts` pass, releases it past `RELEASED_GRACE` and shows that the paint gate and the constellation gate refuse all three; `check_37_a_manager_keeps_the_page_for_the_grace_after_it_left` shows the grace on both sides. Taking out the grace (`recently_released` returns every released page) and not remembering a released page are both caught (`mutate15.py`).
- **`CreateCanvasPaintThread` is a worker's message** (an `OffscreenCanvas` is exposed to workers, `CanvasState::new` sends it from any global). `check_37_a_worker_asks_for_the_canvas_of_an_offscreen_canvas`: it passes `worker_rule`, the answer comes back interposed (the canvas is the manager's: `canvases_held` is 1), and a canvas that no process may have is refused and answered. Putting it back in the refused arm is caught. Checked by hand in the container with a page, a shared worker and `servoshell --headless --pref dom_offscreen_canvas_enabled`: one process and `--multiprocess` both give the 2D context and a pixel of 255 (before: `null` and the refusal in the log in several processes).
- **The wiring is shown by the smoke test.** The first process now says, once for each channel of a worker's manager, that a message passed (`ProcessRecord::note_passed`, on the gates, on `paint::rule` and on the namespace gate; `preck-broker: content process SharedWorkerManager(...): first message passed on <channel>`). The smoke test (`check_shared_worker_is_refused`) requires the lines for `script-to-constellation` and `namespace`. The glue in `components/constellation/constellation.rs` was run through the smoke test again (`mutate_engine6.py`, 7 changes; the shared worker manager is started for real):

| Change | Smoke test |
| --- | --- |
| the worker is given the constellation's own sender again (`return self.script_sender.clone()`) | **fails** (22 pass, 1 fails); was not caught in the first run |
| `admit_shared_worker_manager` does nothing (the reviewer's change: the paint, font and namespace senders are the first process's own) | **fails** |
| only the namespace swap is taken out | **fails** |
| the manager's gates do not say what passed (`announce_passes` taken out) | **fails** |
| only the paint swap is taken out | passes: the smoke test's manager sends nothing on the paint channel |
| only the font swap is taken out | passes: the same, for the font channel |
| the closed page is not released from the managers' records | passed in round 1 (nothing in the smoke test closed the page of a live manager); **fails since round 2** (see below) |

With nothing changed, `cargo fmt`, the licence and engine-call checks, the checks-doc check, the tests of `preck-broker` (all of them), `preck-headless` and `servo-canvas`, ten runs of the workers tests, clippy `--deny warnings` for `preck-broker`, the build and the smoke test in all three modes pass.

## Round 2 of the review (the release of a closed page, in the engine)

Round 2 of the review found that taking `self.release_pipeline_from_shared_worker_managers(pipeline_id);` out of `handle_pipeline_exited` failed no test (the smoke test passed 23 of 23 and the broker tests 6 of 6: they release a record by hand). The first process now says, under the manager's name, when a page leaves a worker manager's record (`preck-broker: content process SharedWorkerManager(...): released page <pipeline>`, written by `ProcessRecord::release_pipeline_at` for a record that announces, as the passes are), and the smoke test has a second check, `check_shared_worker_forgets_a_closed_page`: a page with a frame of its own site (`shared-worker-frame.html`), the frame connects to a shared worker (`shared-worker-quiet.js`, which asks for nothing) and tells the page, the page removes the frame and waits two seconds, and the log must say that the manager let go of exactly one page, with no refusal. Result of the mutants (a throwaway script that edits the source, builds, runs the smoke test and puts the file back; it is not kept in the repository, as none of the scripts of these sections is): 

| Change | Smoke test |
| --- | --- |
| `self.release_pipeline_from_shared_worker_managers(pipeline_id);` taken out of `handle_pipeline_exited` | **fails** (23 pass, 1 fails: *a shared worker's manager lets go of a page that connected and was closed*) |
| the call stays and its body is empty (`channels.admitted.record.release_pipeline(pipeline_id)` taken out) | **fails** (the same) |

With nothing changed: fmt, the licence, engine-call and checks-doc checks, all tests of `preck-broker` and the unit tests of `preck-headless`, clippy `--deny warnings` of `preck-broker`, the build, and the smoke test in all three modes (24 pass of 24) pass. Clippy of `preck-headless` stops at `collapsible_if` in `shell.rs`, which is older than this change.
