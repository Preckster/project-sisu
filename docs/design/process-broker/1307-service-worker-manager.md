<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A service worker manager names its own origin only (#1307)

Part of [The first process checks what a content process asks for](../process-broker.md).

A service worker manager is a process for one origin. It says two things to the constellation (`ServiceWorkerManagerMsg`), and each carries an origin that the constellation used as it came:

| Message | What the constellation does with the origin |
| --- | --- |
| `UpdateWorkerState` | tells every page of that origin the new state of a worker, and the manager of that origin to finish the install |
| `UpdateFound` | tells every page, shared worker manager and service worker manager of that origin of a registration |

A manager that had been taken over named any origin of its kind of session.

**Now**, when the manager is a process, its sender ends in a gate of its own (`admit_service_worker_manager`), and `service_workers::rule` passes a message only if it names the origin that the manager was started for. Any other is refused, counted and logged under the manager's name. Tests: `a_manager_names_no_origin_but_its_own` (`preck/broker/tests/service_workers.rs`).

Check 37 in the table still says that `ServiceWorkerManagerMsg` has no rules written and that nothing was changed for this manager. That was so before #1307; for this one channel, this page counts.

**Not done.** The manager's paint, font and namespace senders are still copies of the first process's own (F21). The identifiers in the two messages are the manager's word. So the constellation keeps the state updates that wait for pages by the manager's origin and kind as well as the worker's id, only while there is a page to wait for, for at most 64 workers of one manager, and drops them when the manager ends. A page's answer counts for the manager it was told under, also when a redirect has given it another origin since (`components/constellation/serviceworker_updates.rs`, with its own unit tests). Beyond the 64, a manager is told to finish at once. No engine test shows the gate in a real manager process; service workers are off by default (`dom_serviceworker_enabled`).
