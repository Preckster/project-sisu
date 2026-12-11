<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the rules for settings

This folder belongs to [../../settings.md](../../settings.md). It holds the small program that produced the drawings and the tables of that document (sections 3.1, 3.3, 4.3, 5, 6.3 to 6.6, 7.2 to 7.4, 8.2, 9.2, 10.2, 10.3, 11.2 and 12), and its output.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like the models of the other specifications. It is not part of the browser and nothing depends on it. When the unit tests of section 14 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `model.mjs` | Every word of the page that is this document's own (EX1); the tree of the seven categories, with for each thing its name, its sentence, its values, its usual value in each mode, what leaves the computer because of it and who asks for it (EL3, EL4, EE2 to EE4); a profile with what a person changed, the three lists, the keys and what the file fixes; the search (EF2 to EF10); giving a command a key (EK2 to EK6); switching the mode and changing one setting (EP2, EP4); putting everything back (ER3 to ER8); reading the file (EA1 to EA5); a profile that is older than the checks (EU2 to EU7); and the page as a machine that takes one key at a time (EO2 to EO6). Each part is marked with the rules it carries out |
| `examples.mjs` | The profiles, searches, keys and files of the document's tables, the drawings, and the checks |
| `faults.mjs` | Breaks a copy of the model, one rule at a time, and expects `examples.mjs` to fail each time |
| `expected.txt` | What `examples.mjs` printed on 11 December 2026 |

## Running it

It needs Node 22 or later and nothing else:

```sh
cd docs/design/ux/settings/model
node examples.mjs > out.txt
diff out.txt expected.txt && echo same
node faults.mjs
```

The output is written as the drawings and tables of the document, so each can be compared with its section line by line. The last section, `Check`, is not in the document: it counts what was worked and says whether the model's own checks passed. `faults.mjs` ends with "41 of 41 faults caught"; while it runs it writes two files into this folder and removes them again.

## What it was run with

Node 22.23.3, on Linux.

## It leans on three other models, and reads four documents

- **The first-run screen's.** The names of the two modes, their paragraphs, the names and values of the three settings under the mode, their usual value in each mode and what leaves the computer because of them are `STRINGS`, `MODE_NAME` and `SETTINGS` of [that model](../../../first-run/model/README.md). Whether a switch of the mode asks first, and which settings it puts back, is asked of its `switchMode`.
- **Own requests'.** The fourteen strings of the two switches, "Check now" and the lines under About are `text()` of [that model](../../../own-requests/model/README.md); the usual values of the two switches are its `defaults()`; and what one check asks for, in each row of the table of section 8.2, is its `requestsOfOneCheck()`.
- **Permission prompts'.** The names of the five kinds, the words "always allowed", "blocked" and "Remove", and the usual values of its settings are `STRINGS` and `DEFAULTS` of [that model](../../permission-prompts/model/README.md).
- **The address field's document,** whose model holds no strings: the label, the sentence and the lines of the switch for suggestions are looked up in `address-field.md`, word for word. The same is done with the words that the first-run screen's document proposed for the question before a switch of the mode, with the names of the three buttons of the site button's panel, and with one sentence and the order of the seven categories in the UX direction.

If one of those folders is deleted first, this one no longer runs.

## What the checks are

`examples.mjs` ends with a non-zero exit code if any of these fails:

- the categories are not the seven of section 5.9 of the UX direction, in its order;
- a thing of the tree names no specification that asks for it, or does not say what leaves the computer;
- a sentence of this document is more than one sentence; a sentence of a thing that sends names no sending; the label of a switch names a state;
- a usual value is not one of the setting's values, differs between the modes for a setting that the mode does not set, or differs from the value that own requests or permission prompts give;
- a word of a name, of a sentence or of the other words, searched for by itself, does not find its setting (1,195 words); a worked search finds another number of settings than its row says; the results are not in the order of the page; a setting that no build shows is found; "donate" finds anything; a phrase of section 6.5 does not bring its sentence;
- a string has no place, or a place no string; a string mentions donations, holds a name, praises, or has quotation marks of two kinds;
- words taken from another document are not in it as they stand here;
- putting back, in any of 13,872 profiles, changes the mode, a list or a fixed setting, leaves a setting that was to go back, moves one that was to be left alone, leaves out a warning or shows one for nothing, turns a check on in a profile that is older than the checks, or cannot be undone exactly;
- two commands share a key after any of 462 changes, a refused change changes something, or a fixed command loses its key;
- the file fixes a setting other than the two, the person's own value wins over the file, or a request is made though both are fixed to off;
- a check is on in an older profile that nobody turned on;
- a run of keys ends anywhere but where its row says.

## Where it falls short of the rules

- **It draws nothing but text.** Sizes, colours, the focus ring, wrapping at large text and the narrow form of the page (EL2, EL10) are not in it.
- **A list that opens is not open or closed.** In a run, an arrow on a list moves through its values and Space or Enter chooses the one it is on; that the list first has to be opened is in section 10.1 of the document and not in the model. Space on a list whose value is not moved changes nothing, which is how the runs open one.
- **A list is found whole.** The search of the model finds the list of sites, the list of answers or the commands when one row matches; the document's rule EF5 shows only the rows that match.
- **A site is a word.** "Add a site" and the reading of an address into a site name are not modelled; the address field's model does that.
- **Time does not pass.** The 14 days of EP7, the day a check was last made and the first start of a new version are given to an example, not worked out.
- **The words of marked matches, "What is sent" folded open, and the button of EF11** are described in the document and not drawn.
- **Section 13** of the document, what a screen reader is given, is not modelled at all.
