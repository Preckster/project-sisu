<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A frame that reloads or goes to another page by itself (#843)

Part of check 15 of [the first process checks what a content process asks for](../process-broker.md).

The load is asked for by the frame's process (`LoadUrl`, checked as every load: the origin it names is one whose site that process holds, check 15). The new page is still made through the `<iframe>`, which is in the parent's process, and that process does not hold the frame's site. So the constellation does not send the load there and take it back. It **keeps** it (`Constellation::asked_frame_loads`, the newest for each iframe) and asks the parent's event loop for a new page with a number (`NavigateIframe`), with a `LoadData` that says nothing: the address, the body of a form and the origin of the frame do not reach the parent's process. The answer (`ScriptLoadedURLInIFrame`) carries the number (`IFrameLoadInfo::frame_request`), and the constellation then loads **what it kept**; nothing that the answer says about the load is used. What the answer says about the `<iframe>` is used, as for every navigation of a frame (#925): its sandbox flags and referrer policy, which only the parent's page knows. That the load was asked for by the frame is thus known from the frame's own message and the constellation's memory, not from what the parent's process says. This is done whenever the frame and its parent are in different event loops, except for a `javascript:` URL, which the parent's script thread runs as before. The body of such a form therefore does not pass the parent's process, and keeps the writer that the frame's gate wrote into it (#835).

**What a taken-over process of the parent can do with it.** It can leave the question unanswered, or answer late, and it chooses the number of the new page, as for every load of its iframes. It cannot say what is loaded or for whom. The gate passes an answer with a number only for a question that the constellation asked this process, for that iframe, once (`ProcessRecord::expect_frame_load`, `asked_frame_load` in `preck/broker/src/constellation.rs`). An answer that nobody asked for, a second one, and one for another frame are refused and counted; so is one that names another site as its initiator (check 15), as for any load, and an iframe that is not its own (check 17). An answer to a question that a newer one replaced is passed by the gate and dropped by the constellation. A late answer loads only while the page that asked is still the frame's page.

The record holds one entry for each iframe, not for each question: the last number answered and the newest asked. The frame decides how often it asks, also while the parent answers nothing, and must not be able to push out the questions of another iframe, or have its parent's honest answers refused. So the gate passes a number above the last answered and not above the newest asked. A number in between that was asked about another iframe passes the gate too, and the constellation drops it.

**What a taken-over process of a frame can do.** It can ask for loads of its own frame as often as it likes, as a page's script can. A page that the frame has left may still have its process (it is kept in the history): a load that such a page asks for from another event loop than the parent's is dropped (`load_url`, as for a tab), so it cannot replace the page that the frame shows now. The same rule is applied again when the parent answers: a kept load is made only while the page that asked for it is still the frame's page. A frame that has gone Back meanwhile is not taken away from that page by a late answer. The parent's `<iframe>` waits for the number that it made, so it is then told which page the frame has (`settle_frame`). The rule is a function of its own (`route_frame_load`) with unit tests.

## Stop, and loads that are newer than the question (#1322)

A question that waits can be overtaken. The parent's `<iframe>` therefore keeps the number that it made **beside** what it loads itself (`HTMLIFrameElement::asked_pipeline_id`), with a hold of its own on the `load` event of its page. It becomes the element's load only when a page with that number shows up. A question that is not answered by a load is settled with `UpdatePipelineIdReason::NotLoaded`, which names the page that the frame has, and takes back only what the question added.

- **Stop** drops the questions of the tab's frames and settles each (`handle_stop_msg`).
- **A load of the parent's own** into the frame, a new `src` for one, drops the question too: an answer that then has no question settles the `<iframe>`, which may have been asked after it started its own load.
- **A reload** that the frame asks for while another page is on its way into it is not made (`load_url`): it would take that page's place.

## Tests

`check_15_only_a_load_that_the_constellation_asked_about_is_answered_and_once` and `check_15_a_frame_that_asks_often_costs_no_answer_of_its_parent` in `preck/broker/tests/pages.rs`; the smoke test's checks "a frame navigates itself", with `preck/headless/tests/broker/self-navigation.html`; the unit tests in `components/constellation/frame_request.rs`; in the engine `components/servo/tests/multiprocess/frame_stop_reload.rs`, which also has the parent giving the frame another address (`src`) while the frame's question waits.
