<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the rules for permission prompts

This folder belongs to [../../permission-prompts.md](../../permission-prompts.md). It holds the small program that produced the drawings and the worked tables of that document (sections 3.1, 3.3, 3.4, 4.3, 5.2, 6.2, 7.3, 9.1, 11.3, 12 and 13), and its output.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like the model of the site button, which issue #278 replaced with unit tests. It is not part of the browser and nothing depends on it. When the unit tests of section 14.1 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `model.mjs` | Every word of the question, the mark and the rows (PX1); the kinds and what the engine's other kinds are answered (PQ3, PQ12); a small world of tabs, answers and clocks in which a request is decided (PQ7, PQ8, PA2 to PA9, PG1 to PG9); taking back (PU1 to PU5); the rows of the panel (PL1 to PL5); what stands beside the site button (PI2, PI8); the defaults in the two protection modes (PM1); and the question as a machine that takes one key or click at a time (PK1 to PK9, PQ10). Each part is marked with the rules it carries out |
| `examples.mjs` | The tabs, clicks, answers, dates and key presses of the document's tables, the drawings, and the checks |
| `expected.txt` | What `examples.mjs` printed on 10 December 2026 |

## Running it

It needs Node 22 or later and nothing else:

```sh
cd docs/design/ux/permission-prompts/model
node examples.mjs > out.txt
diff out.txt expected.txt && echo same
```

The output is written as the drawings and tables of the document, so each can be compared with its section line by line. The last section, `Check`, is not in the document: it counts what was worked and says whether the model's own checks passed.

## What it was run with

Node 22.23.3, on Linux.

## It leans on two other models

- **The site button's.** What the site button itself shows for a page (its shape, its number, the words "Not secure", and the first sentences of its description) is not worked out here: `beside()` asked `button()` of the site button's model, which issue #278 deleted (its tables are now the unit tests of `preck/shell/src/site_button.rs`; this model imports it, and will not run until it has its own copy of `button()` and `connectionKind`, which is a follow-up of that issue) and adds the mark and the labels to it. All 13 rows of the table in section 7.3 go through it, so the two documents cannot say different things about one page. The kind of a page's connection (`connectionKind`), which decides whether a page may ask at all (PQ7), is that model's too.
- **The first-run screen's.** The names of the two protection modes in the table of section 9.1 are `MODE_NAME` of [the first-run screen's model](../../../first-run/model/README.md), and the model fails if they are not "User-friendly" and "Privacy first".

If either of those folders is deleted first, this one no longer runs; they are all three to go.

## What the checks are

`examples.mjs` ends with a non-zero exit code if any of these fails:

- a worked step, request or run of keys ends otherwise than its row says it should;
- a run of keys remembers an answer without a press on an answer; Tab does not visit the three answers in the order in which they stand, or does not come round;
- an "Always allow" is taken back a day early or a day late; a visit counts as a use of the camera; an open page does not count as a use of notifications; a "Block" is taken back;
- the question that waited behind another is not shown when the first is answered;
- a default has two values in the two protection modes;
- a use is shown beside the site button without its "Stop";
- the engine's list does not have thirteen kinds, or a kind that has a question is not marked as asked in the table of section 3.4;
- a string has no place in the table of section 13; a string mentions donations, or calls something safe or trusted;
- the three answers, the question for the location, or the words of a row are not those of the UX direction and of the site button's specification;
- a first line is longer than 12 words, or a label is not a question.

## Where it falls short of the rules

- **It draws nothing.** The question is a list of lines and three names. Sizes, colours, the focus ring, wrapping at large text, and where the question stands on the screen are not in it.
- **A host is a word.** The model does not parse an address into a host, a scheme and a port; each example gives the host, and "another host" is another word. Frames are not modelled: the request of row 11 in section 5.2 is the page's request, as PQ7 makes it.
- **"The address field is narrow" is a value** (`wide`, `narrow`, `narrowest`), not a measurement.
- **Nothing is captured, located or copied.** A use is a mark in memory. That the mark is drawn before anything reaches the page (PI4) is not in the model, and the three seconds for which it stays (PI5) are a number in it (`MIN_MARK_MS`) that nothing uses.
- **The half second is the only time in the keyboard machine.** A click or key press counting for five seconds is in the world of tabs, not in the machine of section 11.3, where the question is taken as already open.
- **Tab in the toolbar is not modelled** beyond the one step between the address field and the site button.
- **No screen reader.** The table of section 12 is the strings put together, not anything that was heard.
