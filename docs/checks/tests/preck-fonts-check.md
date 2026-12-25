<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of `preck-fonts-check`

The `cargo test` steps of this crate in the two build workflows, one row for each command, in alphabetical order of the command. The rules of these tables: [Tests of each crate](../../checks.md#tests-of-each-crate).

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test -p preck-fonts-check` | Linux | Holds the font backend of `servo-fonts` to the recorded figures of the FreeType backend. More [below](#cargo-test--p-preck-fonts-check). |

## `cargo test -p preck-fonts-check`

Holds the font backend of `servo-fonts` (Skrifa) to what the FreeType backend returned for the repository's test fonts, which was recorded before FreeType was removed (`preck/fonts-check/tests/freetype-figures.tsv`, read by `freetype_figures.rs`): glyph numbers, advances (FreeType's whole-pixel advance is the backend's exact advance rounded, with and without synthetic bold), ink boxes and font-wide measurements of five DejaVu faces, of a variable font at nine settings, and of the bitmap test fonts of `components/fonts/tests/support/bitmap-strikes` (colour emoji: which strike is picked, how the measurements are scaled), within the limits the test records (`docs/design/fonts-skrifa.md`, sections 3 and 4).
The tests of the figures exist on Linux only, where they were taken;
the other tests (the comparison of screenshots) run everywhere, but the Windows job does not run them.
