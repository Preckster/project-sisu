<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the blocker's lists and their file

This folder belongs to [../../blocker-lists.md](../../blocker-lists.md). It holds the small program that printed that document's tables and its three drawings (sections 3.2, 3.4, 3.5, 3.6, 4, 5.2, 5.3, 6.2, 6.3, 7.2, 7.3, 7.4, 8.3, 8.4, 9.2, 9.3, 9.4 and 10.1), and its output.

**Changed after the legal review** of #222's questions (issue #252). New in the model: the notices of a lists file and the job's writing of them (BF2, BF4, BJ8); the checks of a file that concern them (BC5, BC6); that a release holds a list only when the things the answers ask for are built (BL5); that a rule of the makers' own list which withdraws another says where that rule comes from (BL7); the page of licences (BL8); the state of a repository, written down with a copy (BJ11); how long a file and the job's record are kept (BJ9); and the checks of a release (BT7). Sections 6.3, 8.4 and 10.1 of the output are new, and sections 3.5, 3.6, 5.3, 6.2, 7.2 and 8.3 have changed. The words of the notices and the sentences of the page are the legal counsel's; they stand in `model.mjs` as they were given.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like [the model of own requests](../../own-requests/model/README.md). It is not part of the browser and nothing depends on it. It is no blocking library: its blocker knows a few shapes of rule, enough for the examples. When tests BT1, BT6 and BT7 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `model.mjs` | The candidate lists and which of them the file holds (BL3 to BL7); the kinds of rule, and a small reader of rules and conditions (BK2 to BK5); the lists file and the checks on it (BF2 to BF5, BC1 to BC10); the notices and the page of licences (BJ8, BL8); one run of the makers' job (BJ2 to BJ8, BJ11); how long things are kept (BJ9); the checks of a release (BT7); and what the blocker is asked about the requests the engine adds (BQ2 to BQ10). Each part is marked with the rules it carries out |
| `examples.mjs` | The tables and drawings of the document, and the checks |
| `expected.txt` | What `examples.mjs` printed on 11 December 2026 |
| `faults.mjs` | Breaks the model on purpose, one fault at a time, and expects `examples.mjs` to fail each time, or at least to print something else than `expected.txt` |
| `measure.mjs` | Fetches ten of the lists from their publishers and counts what is in them; `node measure.mjs licence` fetches the licence text alone and gives its length and SHA-256. It is the one file here that needs the network, and `examples.mjs` does not run it |
| `measured.json` | What `measure.mjs` printed on 11 December 2026. `examples.mjs` reads it for section 3.4. Its last entry, `licenceText`, is what `node measure.mjs licence` printed later on the same day; the lists were not counted again |

## Running it

It needs Node 22 or later and nothing else:

```sh
cd docs/design/blocker-lists/model
node examples.mjs > out.txt
diff out.txt expected.txt && echo same
node faults.mjs
```

The output is written as the tables and drawings of the document, each under a line such as `== Section 7.2: files, worked ==`, so that each can be compared with its section line by line. The last section, `Check`, is not in the document: it counts what was worked and says whether the model's own checks passed.

`faults.mjs` writes two files into this folder while it runs, `fault-model.mjs` and `fault-examples.mjs`, and removes them again. It takes a minute or two, because two of the files of section 7.2 are large.

`node measure.mjs > measured.json` counts the lists again, and measures the licence text with them. The lists change every day, so the numbers of section 3.4 will differ, and `expected.txt` with them.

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

Since the legal review, also if any of these fails:

- today's row of section 3.5 holds a list, or the five rows do not hold 0, 4, 6, 0 and 6 lists; a list may ship although the things the answers ask for are not built;
- a rule of the makers' own list withdraws another and does not say which list of the file that one comes from, with the list's licence in brackets;
- the file is not its first line, its table of contents, the notices and the lists, in that order; the table of contents does not name the notices, or an entry of a list is not the one BF4 gives; the notices do not come out of the file as they went in;
- the notices do not hold eleven passages that are written out in `examples.mjs`, or lack a list's copyright line, the address of its licence, where it was copied from or where its files are; a line is longer than 78 characters, or an address is cut; a list that is not in the file has a paragraph; the same rows give other notices the second time; notices are written with another licence text than the expected one, for a row that lacks a value, or for a publisher that has no form of paragraph; the licence text that was measured is not the one the model expects;
- one of rows 25 to 29 of section 7.2 is stopped by another check, or for another reason, than the one written beside it; notices that run past the end of the file, or are empty, are read; a list is used although the file does not say where its files are, or gives a second licence without an address;
- one of rows 17 to 21 of section 8.3 takes or holds another copy, or publishes when it should not; notices are handed on by a run that publishes nothing; the state of the repository is not written down with today's copy of a uBlock Origin list, or is lost for a copy that is passed on again; the makers are not told about a repository;
- a row of section 8.4 is kept until another day than the one written beside it, or a file that is still offered somewhere may be thrown away;
- a package of section 10.1 passes or fails against what is written beside it, or fails for another reason; a PLACEHOLDER in the notices alone, or in the table of contents alone, passes; a package with two lists files, or without the licence text, passes;
- the page of licences lacks a list's copyright line, licence, addresses, source, day or files, lacks one of five passages that are written out in `examples.mjs`, or says which rules are used for another number of lists than two; a further kind of rule is in use, so that the sentence would no longer be true.

The counts in the last two columns of section 9.4 were worked out by the site button's model, which this model handed its stops to and which issue #278 deleted (this model imports it, and will not run until it has its own copy of `count()`, which is a follow-up of that issue): all fourteen rows agree with it by construction, and a change to how that model counts would change this output.

`faults.mjs` makes 227 broken copies of the model, each with one of those rules broken, and expects every one to be noticed. There were 75. 68 came with the changes after the legal review and break the rules listed second. The last 84 are a second reader's: that reader broke the new rules in 117 ways, and 83 of the broken copies passed every check and printed what `expected.txt` holds. Nearly all of them passed for one reason: a check tried one value, one place or one entry. The checks now try every list, every row and every entry in turn, and each thing in more than one way of lacking it; five of the 83 broke lines that were then rewritten: four stand in the list on the new lines, and the fifth is one of the older faults, mended. Two more are for things the reader saw in the unbroken model. On 11 December 2026 all 227 were noticed: 219 by a check, 0 only because the output was not that of `expected.txt`, and 8 because the broken model stopped with an error. "None unnoticed" means none of those that two readers thought of.

## What it does not do

It does not read real lists: `measure.mjs` counts their lines and decides nothing about a request. It does not make a request, sign anything or keep a profile. It reads a condition only if it is a single name. Its job does not count the days for which a list is held. Its limits of 16 MiB and 64 MiB are the document's, and its two large test files are made of zeros. It holds no copy of the licence text: the notices of its files end with a stand-in of one line, and its job and its release check are handed that stand-in with its own length and SHA-256 as the expected ones. Its package is a list of made-up files, and it finds a list inside a program by looking for its bytes. It keeps no file and no record: section 8.4 is arithmetic with dates. Its release check knows an identifier for the licences of its own three lists and for no other, and reads a licence field as terms joined by `AND`; the identifiers are the document's reading and not settled (section 10.1).
