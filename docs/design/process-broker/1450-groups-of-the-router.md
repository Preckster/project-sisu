<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The groups of the router (#1450)

Part of [the checks of the first process](../process-broker.md). What the router does with an unfinished message is on [the page on unfinished messages](645-unfinished-messages.md).

**The rule.** A channel of the first process that a content process (or a worker manager that is a process) writes into, and that the router reads, is in that process's group (`ProcessRecord::router_group`). A channel without a group shares the default group with all others without one.

| Channel | Where the group is set |
| --- | --- |
| Painting | `paint::gate` (`CrossProcessPaintApi::new_checked`) |
| A request body's chunks, a WebSocket's actions | `http_loader.rs`, `websocket_loader.rs`, from the number that the gate writes into the request |
| The developer tools: one channel for each process, no longer one for all | `Constellation::process_to_devtools_callback` (`admit_callback`) |
| The handle of a cache: one for each process that opens it, in front of the one that they share | `storage::own_cache_handle`, from `cache_storage_rule` |
| A service worker manager's channels to the constellation, to painting and for namespaces | `admit_relay`, `new_checked` |

The relays of a service worker manager apply **no rules**: they set the group and nothing else. Gates for those channels are still F21. The route on the router of one process's answers (`answers.rs`) needs no group: nobody else uses that router.

**One without a group cannot be made by accident.** The `Style` check runs `etc/ci/check_router_groups.py`: every place outside `components/script` that makes a route or a set of receivers without a group needs a line in `etc/ci/router_groups_allowed.txt` with the number of places and the reason. It reads words, so the truth of a reason is for the review.

**Tests** (Linux): `preck/broker/tests/router_groups.rs`. One process leaves more messages unfinished than a group may have, in callbacks, relayed senders and a cache handle; the other process's three are still read. The check's `--self-test` plants routes without a group.

**What this does not do.** A channel that a thread reads by itself has no group; the channel to the Bluetooth thread is the first process's own sender in every content process.
