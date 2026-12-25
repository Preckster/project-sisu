<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of `preck-headless`

The `cargo test` steps of this crate in the two build workflows, one row for each command, in alphabetical order of the command. The rules of these tables: [Tests of each crate](../../checks.md#tests-of-each-crate).

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test -p preck-headless` | Linux | The unit tests of the headless program, and tests that run it: the licences, and that it still learns how servoshell ended when it was started with `SIGCHLD` ignored (issue #1269). |
| `cargo test -p preck-headless --features engine-makes-no-machine-code` | Linux | The same, built to expect what `smoke --sandbox` expects of an engine that writes no machine code (Boa). |
