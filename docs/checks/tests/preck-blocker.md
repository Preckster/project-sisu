<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of `preck-blocker`

The `cargo test` steps of this crate in the two build workflows, one row for each command, in alphabetical order of the command. The rules of these tables: [Tests of each crate](../../checks.md#tests-of-each-crate).

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test -p preck-blocker` | Linux and Windows | The content blocker (issue #248, [`design/blocker-lists.md`](../../design/blocker-lists.md), [decision record 0005](../../decisions/0005-blocker-library.md)). It builds the matching library, which the build of the browser does not, and runs, with the model's made-up lists and no real one: tests BT1 (the questions of section 5.3, the 29 files of section 7.2 (with the notices part of pull request #256), the seven starts of section 7.3, the files of section 7.4 and the 14 rows of section 9.4), BT4 (a file that fails changes nothing, and one that arrived as named and failed a later check is not asked for twice), BT5 (requests that come in while the lists are being read, made slow, wait, and nothing goes out towards a stopped host) and BT8 (a lists file of the first version, kept in the repository, is read by every later version; a file of a later year with entries, options and rules that this version does not know is read too); the reading of conditions (`!#if`, `!#else`, `!#endif`, which the library takes for comments); and that no source of the crate reaches for the network. BT2 and BT3 are not in this row: BT2 needs the real lists, which may not be shipped yet, and the page test of BT3 has a row of its own, `cargo test -p preck-shell --test blocker_page`. |
