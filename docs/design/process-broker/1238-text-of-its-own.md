<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The text of a display list is in its process's own fonts (#1238)

Check 18 of [the first process checks what a content process asks for](../process-broker.md).

A text item of a display list names a font instance, by a key. The keys of a window are one series of numbers for every process that holds a page of it, so a process could name the instance of another page's web font and have its own text drawn in it. It could not read back what was drawn, and painting draws only instances that it knows ([#968](https://github.com/preck-dev/project-sisu/issues/968)).

**What the record holds.** Every instance that the font gate has given the process: a key for a web font (`GetFontInstanceKey`) and the instance of a system font (`GetFontInstance`), which every process that asks for it shares. A deleted instance stays: a page can still draw text that it laid out before, and painting leaves that text out. A process is given at most `MOST_FONT_KEYS` of the first kind and `MOST_FONT_INSTANCES` of the second, so the set is bounded.

**What the gate does.** `Gate:paint` reads the items of every list for the embedded pages already ([#958](958-embedded-pages.md)); in the same pass it takes out each text item whose instance is not in the set, with its glyphs, and passes the rest of the list on. The process is counted one refusal for the list, however many items it lost. The key of no font, which a refused request is answered with, is let through: it draws nothing.

Tests: `check_18_a_display_list_keeps_only_the_text_of_the_instances_of_its_process` and `check_18_a_display_list_keeps_the_text_of_a_system_font_that_its_process_asked_for` (`preck/broker/tests/display_list.rs`); honest pages (a web font, a font in a worker, one site in two tabs, zoom) in `components/servo/tests/multiprocess/text_of_its_own.rs`.
