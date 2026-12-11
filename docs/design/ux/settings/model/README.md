<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the rules for settings

This folder belongs to [../../settings.md](../../settings.md). It holds the small program that produced the drawings and the tables of that document (sections 3.1, 3.3, 4.3, 5, 6.3 to 6.6, 7.2 to 7.4, 8.2, 9.2, 10.2, 10.3, 11.2 and 12), and its output.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like the models of the other specifications. It is not part of the browser and nothing depends on it. When the unit tests of section 14 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `model.mjs` | Every word of the page that is this document's own (EX1); the tree of the seven categories, with for each thing its name, its sentence, its values, its usual value in each mode, what leaves the computer because of it and who asks for it (EL3, EL4, EE2 to EE4); a profile with what a person changed, the three lists, the keys and what the file fixes; the search (EF2 to EF10); giving a command a key (EK2 to EK6); switching the mode and changing one setting (EP2, EP4); putting everything back (ER3 to ER8); reading the file (EA1 to EA5, EA9); a profile that is older than the checks (EU2 to EU7); and the page as a machine that takes one key at a time (EO2 to EO6). Each part is marked with the rules it carries out |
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

The output is written as the drawings and tables of the document, so each can be compared with its section line by line. The last section, `Check`, is not in the document: it counts what was worked and says whether the model's own checks passed. `faults.mjs` ends with "91 of 91 faults caught" and takes a few minutes; while it runs it writes two files into this folder and removes them again.

## What it was run with

Node 22.23.3, on Linux.

## It leans on three other models, and reads four documents

- **The first-run screen's.** The names of the two modes, their paragraphs, the names and values of the three settings under the mode, their usual value in each mode and what leaves the computer because of them are `STRINGS`, `MODE_NAME` and `SETTINGS` of [that model](../../../first-run/model/README.md). Whether a switch of the mode asks first, and which settings it names, is asked of its `switchMode`.
- **Own requests'.** The fourteen strings of the two switches, "Check now" and the lines under About are `text()` of [that model](../../../own-requests/model/README.md); the usual values of the two switches in a profile made today are its `defaults()`, which are off for both until a written answer exists (its rule UO2); a profile holds the defaults it was made with, so that the rows for a release with a check on by default can be worked beside them; and what one check asks for, in each row of the table of section 8.2, is its `requestsOfOneCheck()`.
- **Permission prompts'.** The names of the five kinds, the words "always allowed", "blocked" and "Remove", and the usual values of its settings are `STRINGS` and `DEFAULTS` of [that model](../../permission-prompts/model/README.md).
- **The address field's document,** whose model holds no strings: the label, the sentence and the lines of the switch for suggestions, with both paragraphs behind "What is sent", are looked up in `address-field.md`, word for word. The same is done with the words that the first-run screen's document proposed for the question before a switch of the mode, with the names of the three buttons of the site button's panel, and with one sentence and the order of the seven categories in the UX direction.

If one of those folders is deleted first, this one no longer runs.

## What the checks are

`examples.mjs` ends with a non-zero exit code if any of these fails:

- the categories are not the seven of section 5.9 of the UX direction, in its order;
- a thing of the tree names no specification that asks for it, or does not say what leaves the computer;
- a sentence of this document is more than one sentence; a sentence of a thing because of which the browser sends something names no sending or no receiver; the label of a switch names a state;
- a usual value is not one of the setting's values, differs between the modes for a setting that the mode does not set, differs from the value that own requests or permission prompts give, or differs from a second list of usual values that `examples.mjs` holds;
- a word of a name, of a sentence or of the other words, searched for by itself, does not find its setting (1,196 words); a worked search finds another number of settings than its row says, or its line counts another number; the results are not in the order of the page; a thing that no build shows is found; "Check now" or the switch for updates is found in a copy that does not show it; the button "Put all settings back" comes for other words than its own; "donate" finds anything; a phrase of section 6.5 does not bring its sentence;
- a string has no place, or a place no string; a string or the words of a value mention donations, hold a name, praise, or have quotation marks of two kinds;
- words taken from another document are not in it as they stand here;
- putting back, in any of 51,840 profiles of five kinds (made today, made by a release with both checks on by default, with one or with the other, and older than the checks), changes the mode, a list or a fixed setting, leaves a setting or a key that was to go back, moves one that was to be left alone, leaves out a warning or shows one for nothing, does not say what is not touched, turns on a check that is off by default or turns off one that its person turned on, says the sentence about the checks for nothing or of the wrong check, asks though no setting carries the mark or does not ask though one does, or cannot be undone exactly;
- "Undo" is offered after "Cancel", or is still offered after another setting was changed;
- two commands share a key after any of 462 changes, a refused change changes something, or a fixed command loses its key;
- the file fixes another setting than a row says or reports other entries as not used, the person's own value wins over the file, a request is made though both are fixed to off, or the file turns a check on where it is off by default, or an entry "on" that is not in force shows under a switch, under About or in the search;
- a check that its person turned on where it is off by default carries no mark, or the switch for updates carries one in a copy that does not show it; in a profile made with a check on, turning it off is forgotten; the line for "off" stands under a check that is on, or the line of the switch for updates under the lists' switch; a new profile is shown the view of section 9; the sentence of EU6 speaks of two checks in a copy that has one, or of a check that the file fixes;
- a check is on in an older profile that its person did not turn on, or the view of section 9 is shown, or not shown, otherwise than its row says;
- a run of keys ends anywhere but where its row says, or one of the three buttons of the site button's panel opens another place;
- a fixed switch is drawn without its line, "Remove all" is drawn under an empty list, or the line under the sites to keep is drawn while they are in use.

`faults.mjs` has 91 faults. Until 11 December 2026 it had 70; five were reworded and twenty-one added when the specification of own requests put both checks off in a new profile (issue #233): for a profile that forgets the defaults it was made with, for putting back where a check is off by default, for a file that turns such a check on, and for the line for "off" under a check. Thirteen of the twenty-one came after a second reader of that change broke eleven copies of the model that the examples let pass: the sweep had no set in which the lists were turned on and no file that said "on" for them, no copy that someone else updates, and nothing looked at the page, at About or at the search for an entry that is not in force. Twenty-nine of them are faults that a second reader of the document tried and that the examples at first let pass; each has its check now. What a check does not cover is covered only by reading: a rule whose only evidence is a printed row or a drawing changes `expected.txt` when it is broken, and a person has to notice.

## Where it falls short of the rules

- **It draws nothing but text.** Sizes, colours, the focus ring, wrapping at large text and the narrow form of the page (EL2, EL10) are not in it.
- **A list that opens is not open or closed.** In a run, an arrow on a list of values moves through them and Space or Enter chooses the one it is on; that the list first has to be opened is in section 10.1 of the document and not in the model. Space on a list whose value is not moved changes nothing, which is how the runs open one.
- **A list of sites, of answers or of commands is one stop, and nothing more.** The buttons inside it ("Remove", "Add a site", "Remove all", "Change", "Add a key"), the arrows that move between them (EO3) and the button "Put back" beside a changed setting (EO2) are not stops of the model.
- **A list is found whole.** The search of the model finds the list of sites, the list of answers or the commands when one row matches; the document's rule EF5 shows only the rows that match.
- **A site is a word.** "Add a site", the reading of an address into a site name, and the line that is said when a site is taken off "Sites to keep" (EP5) are not modelled; the address field's model does the reading.
- **The engine's name is Qwant in every drawing.** Only the question of section 7.2 names the engine that is set. That the switch for suggestions cannot be turned on with an engine that offers none is not modelled.
- **What a build can do is words.** The conditions in the last column of the tables of section 5 are text. The model leaves out of the search and of the stops only what a copy never shows: "Check now" and the switch for updates (EA5, and rule UO8 of own requests), and the two things that are in no build yet.
- **Time does not pass.** The 14 days of EP7, the day a check was last made and the first start of a new version are given to an example, not worked out.
- **Removing a key (EK2), the row of an answer that is not used (EP9), the marking of matched words and the button of EF11** are described in the document and not modelled or drawn.
- **The date on which a person turned a check on, and the defaults written down when a profile is made (EN4),** are in the model only as far as a profile holds the defaults it was made with. No date is kept in it.
- **Section 13** of the document, what a screen reader is given, is not modelled at all.
