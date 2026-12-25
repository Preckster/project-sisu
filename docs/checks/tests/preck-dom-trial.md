<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of `preck-dom-trial`

The `cargo test` steps of this crate in the two build workflows, one row for each command, in alphabetical order of the command. The rules of these tables: [Tests of each crate](../../checks.md#tests-of-each-crate).

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test -p preck-dom-trial --features boa` | Linux | The trial's checks as unit tests (issue #148, [`design/boa-swap/trial-checks.md`](../../design/boa-swap/trial-checks.md)): a model of the DOM (an event target, a node, an element and a document) written with the real `#[dom_struct]` and `#[derive(JSTraceable)]` on `js::dom`'s own reflector, run in a Boa context with a job executor and host hooks of ours, one test for each area that the phase 0 trial covered: inheritance, wrapper identity, events, collection (also with a collection at every allocation), jobs, realms and proxies. It is Boa only and builds Boa and Wasmtime, so it is a step of its own and not a package of the row for `preck-js` with `--features boa`. `./mach test-unit` does not cover it. It runs on Linux only for now; the Windows job does not build Boa. |
