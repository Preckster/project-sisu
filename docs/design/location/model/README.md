<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of where a position comes from

This folder belongs to [../../location.md](../../location.md). It holds the small program that printed that document's tables (sections 4.4, 5.3, 5.4, 5.5 and 6.2) and its four drawings (sections 6.1 and 6.3), and its output.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like [the model of the browser's own requests](../../own-requests/model/README.md). It is not part of the browser and nothing depends on it. When test LT1 of the document exists, this folder should be deleted. It is larger than a throwaway should be: the model is some 280 lines, and the examples and the faults grew each time a reader broke the model without the checks noticing.

| File | What it is |
| --- | --- |
| `model.mjs` | The kinds of source, and which is the usual one (LO1, LO2, LS1, LN1); how coordinates are read, kept and shown, and how accurate a place is (LP2, LP4); what a site is told and what leaves the computer to find it (LP3, LP5, LO3, LO4, LS3, LS4); which answers hold under which source (LO5); a page that watches (LP3, LO5); every word, the lines of the question, the label, what the panel says of a refusal, and the drawings (LQ1 to LQ3, LS2, LS4). Each part is marked with the rules it carries out |
| `examples.mjs` | The tables and the drawings of the document, and the checks |
| `expected.txt` | What `examples.mjs` printed on 16 December 2026, without its last line |
| `faults.mjs` | Breaks the model on purpose, one fault at a time, and expects `examples.mjs` to fail each time |

## Running it

It needs Node 22 or later and nothing else:

```sh
cd docs/design/location/model
node examples.mjs
node faults.mjs
```

`node examples.mjs` takes a few seconds and ends with `all checks passed`, or with `FAILED` and the reasons. `node faults.mjs` runs it once for each fault, eight at a time, which took two minutes on the computer this was written on; it ends with a line that counts the faults and fails if one was not noticed.

## What the checks are

There are two kinds, and they are not worth the same.

**Checks that say what is wrong.** What they expect is written in `examples.mjs` a second time and is not taken from the model. `examples.mjs` fails, and says why, if:

- the kinds of source are not the four of the document, the usual one is not the place alone, what is offered is not the place and the system's service, or what needs the owner's approval is not the two that the browser would ask itself;
- in any of 432,696 cases (54,087 places: none, six towns, 54,080 typed ones; on Windows and on Linux; with the system's service on and off; with and without a Microsoft account): a chosen place sends anything; a site is told anything but the point and the accuracy that the check works out for itself, where -0 is not 0 and a part that should be absent is not there; a place is shown under another name than the one expected; with the system's service the site is told anything but what the system answers, or the place stands in; who sends what to whom, in whole sentences, is not as the document says; one of seven names of a source that is not offered gives a position, a label or a refusal; the question, whole, is not the one expected; the label "No place chosen" is shown or missing in the wrong state; or what the panel says of a refusal is wrong;
- a typed entry is not kept as its figures say when they are rounded in whole numbers, a 5 in the fourth place going away from nought; one of 43 entries of the table is kept otherwise than the expectation written beside it (18 are read, 25 refused), or refused for another reason; one of 288 entries that must be refused is read, or refused for another reason; or one of 36 ways of placing spaces is not read;
- the accuracy of what is typed is not 78716, 7872, 788 or 100 m for none, one, two or three and more decimals, or a town is not accurate to 10 km;
- in one of eight runs of a page that watches, on any of the eight states of a system, a step tells the page something else than the check works out from what the page was told last; a watch goes on after the source was changed; or an answer is carried out, or not, against LO5 (256 combinations of an answer, the source it was given under, the source now, and a place or none);
- a drawing has a row too many or too few, a row outside its frame or pushed in, the three answers not on one row in their order, words that are not the two lines of the question in their order, or a last line that is not the last thing in it; a line of many rows loses a word or is broken before a row is full;
- a line of the usual value speaks of sending or names somebody else; the line for Windows does not give what is sent as what Microsoft says, names a thing that the words in Settings do not, leaves out the location itself, or does not end with the recipient; the words in Settings for Windows lack one of eleven phrases; a line for Linux names Wi-Fi networks, masts or another system, speaks of what is sent, or does not say that services on the internet may be asked;
- there are not 22 strings, of which six for the system's service; a string is listed twice, calls something safe, trusted, best or recommended, or (with the usual value) names a company or a product; an example under the field cannot be typed as it stands; or asking for a string that does not exist gives another;
- the label and the first line of the question differ from the window's text module (`preck/shell/src/strings/permission.rs`).

**The comparison with `expected.txt`.** Everything that `examples.mjs` prints is compared with that file, and a difference fails. This holds what no check above reads: most of the words of section 6.2, the cells of the table of section 4.4, where the rows of a drawing are broken, and the counts. It knows that something changed, and not whether the change is right. When it fails, read the difference; if the change is meant, run `node examples.mjs --write` and read `expected.txt` again before it is committed.

## Who tried to break it

`faults.mjs` holds 179 faults, written by the model's author. On 16 December 2026 all 179 were caught by a check that says what is wrong.

A check written by the person who wrote the model shares that person's blind spots, so the model was given twice to a reader who had not written it, with the task of breaking it in ways that the checks do not notice.

| Round | Faults tried | Not noticed | What was done |
| --- | --- | --- | --- |
| First | 46 | 38 | The checks tried one value, one quarter of the world and the first of two numbers, and took what they expected from the model. They were written again |
| Second | 74 | 66, of which 46 printed what `expected.txt` holds | The checks still tried one value of a kind and one state of a system for each function, compared through a form that takes -0 for 0, and read strings for phrases and not whole. The model itself was wrong in one place: a 5 in the fourth decimal went up in one number and down in another, because it was rounded as a binary fraction |
| Second, run again after the changes | 74 | 0 | 44 are caught by a check that says what is wrong, and 13 only by the comparison with `expected.txt`; all 13 change words that no check reads. 17 can no longer be made as they were written, because the text they replace is gone from the model; most of those were written again into `faults.mjs` |

So the last row is not a third reading: it is the second reader's faults against checks that were written with those faults in hand. Nobody has tried to break the model as it is now, and going by the first two rounds a third reader would find more.

## What it does not do

It does not find a position, talk to a system's location service, or hold a list of towns: the towns in the examples and their figures are made up for the example. It has no tabs and no windows: "the page is on screen" is a call that the examples make, so nothing in it could tell a page something while its tab is behind. Under the system's service it knows one answer, "what the system answers", so it says nothing of a position that moves. It does not model Settings, the row in the site button's panel, the list of answers, keys, or what a screen reader is told; those are part of the pieces of work that build them.
