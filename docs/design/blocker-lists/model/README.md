<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the blocker's lists and their file

This folder belongs to [../../blocker-lists.md](../../blocker-lists.md). It holds the small program that printed that document's tables and its two drawings (sections 3.2, 3.4, 3.5, 3.6, 4, 5.2, 5.3, 6.2, 7.2, 7.3, 7.4, 8.3, 9.2, 9.3 and 9.4), and its output.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like [the model of own requests](../../own-requests/model/README.md). It is not part of the browser and nothing depends on it. It is no blocking library: its blocker knows a few shapes of rule, enough for the examples. When tests BT1 and BT6 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `model.mjs` | The candidate lists and which of them the file holds (BL3 to BL7); the kinds of rule, and a small reader of rules and conditions (BK2 to BK5); the lists file and the checks on it (BF2 to BF5, BC1 to BC10); one run of the makers' job (BJ2 to BJ8); and what the blocker is asked about the requests the engine adds (BQ2 to BQ10). Each part is marked with the rules it carries out |
| `examples.mjs` | The tables and drawings of the document, and the checks |
| `expected.txt` | What `examples.mjs` printed on 11 December 2026 |
| `faults.mjs` | Breaks the model on purpose, one fault at a time, and expects `examples.mjs` to fail each time |
| `measure.mjs` | Fetches ten of the lists from their publishers and counts what is in them. It is the one file here that needs the network, and `examples.mjs` does not run it |
| `measured.json` | What `measure.mjs` printed on 11 December 2026. `examples.mjs` reads it for section 3.4 |

## Running it

It needs Node 22 or later and nothing else:

```sh
cd docs/design/blocker-lists/model
node examples.mjs > out.txt
diff out.txt expected.txt && echo same
node faults.mjs
```

The output is written as the tables and drawings of the document, each under a line such as `== Section 7.2: files, worked ==`, so that each can be compared with its section line by line. The last section, `Check`, is not in the document: it counts what was worked and says whether the model's own checks passed.

`faults.mjs` writes two files into this folder while it runs, `fault-model.mjs` and `fault-examples.mjs`, and removes them again. It takes a few minutes, because two of the files of section 7.2 are large.

`node measure.mjs > measured.json` counts the lists again. They change every day, so the numbers of section 3.4 will differ, and `expected.txt` with them.

## What it was run with

Node 22.23.3, on Linux.

## What the checks are

`examples.mjs` ends with a non-zero exit code if any of these fails:

- a list is in the first file although its publisher's licence does not clearly let others pass it on, or although it was not taken; the lists that were measured as the first file are not the lists of BL4; a list may be shipped with a question open, or with its questions not worked out, or although BL3 leaves it out;
- the sizes that the document names in round figures are no longer those that were measured: about 6.0 MB and about 1.9 MB packed, limits of about nine and about eleven times those, nearly half of Peter Lowe's hosts; or one of the ten lists has a rule for a call's server, or one of the six asks for another file;
- the two protection modes read different lists;
- a question of section 5.3 gets another answer than the one written beside it; the example list is not skipped through as that section says; the makers' own list of the example stops a real host, lacks an issue or withdraws a rule that lets go, or a list that does one of these is not found out;
- a list does not come out of the lists file byte for byte as it went in;
- a file of section 7.2 is stopped by another check than the one written beside it, or, for eighteen of the rows, for another reason; a start of section 7.3 reads another file; a file of section 7.4 is fetched, or not, against what is written beside it;
- a run of section 8.3 takes or holds another copy of a list than the one written beside it, or publishes when it should not; two copies that are wrong only together are published; the file for test builds is not said to be one; a held list becomes a person's decision on another day than the fourteenth;
- the rows of section 9.2 are not the rows of section 3.5 of `own-requests.md`, one for one; a request of that section goes out unasked; anything but the preflight goes by another request's answer;
- a row of section 9.4 gives other numbers than those written beside it; a stopped request sends anything.

The counts in the last two columns of section 9.4 are worked out by [the site button's model](../../ux/site-button/model/README.md), which this model hands its stops to: all fourteen rows agree with it by construction, and a change to how that model counts would change this output.

`faults.mjs` makes 75 broken copies of the model, each with one of those rules broken, and expects every one to be noticed.

## What it does not do

It does not read real lists: `measure.mjs` counts their lines and decides nothing about a request. It does not make a request, sign anything or keep a profile. It reads a condition only if it is a single name. Its job does not count the days for which a list is held. Its limits of 16 MiB and 64 MiB are the document's, and its two large test files are made of zeros.
