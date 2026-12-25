<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of `preck-uia-check`

The `cargo test` steps of this crate in the two build workflows, one row for each command, in alphabetical order of the command. The rules of these tables: [Tests of each crate](../../checks.md#tests-of-each-crate).

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test -p preck-uia-check` | Windows | The comparison that the UI Automation step of the Windows job makes ([The Windows tree of the browser window](../../checks.md#the-windows-tree-of-the-browser-window), issue #120): the file of expected controls is read, a mistake in it names its line, and a control that lost its name or its type, one that is missing, one that is new and one that moved are each named, and so is a value that the file expects and the field does not hold (issue #118, `value="…"` in the file). It needs no window and no Windows, and runs on Windows only because the step it belongs to does; `cargo test -p preck-uia-check` passes on Linux too. |
