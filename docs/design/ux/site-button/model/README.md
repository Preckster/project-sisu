<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the site button's rules

This folder belongs to [../../site-button.md](../../site-button.md). It holds the small program that produced the worked examples of that document (sections 3.4, 4.2, 5.4, 6.3, 7.3 and 8.2), and its output.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like [the model of the address field](../../address-field/model/README.md). It is not part of the browser and nothing depends on it. When the unit tests of section 11.1 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `model.mjs` | The rules for the button (SB2 to SB5), the kinds of connection and their words (SC2, SC3), the count (SN1 to SN8), the list (SL2 to SL6) and the switch (SW1 to SW7), each marked with its name |
| `examples.mjs` | The pages, events and tabs of the document's tables |
| `expected.txt` | What `examples.mjs` printed on 10 December 2026 |

## Running it

It needs Node 22 or later and nothing else:

```sh
cd docs/design/ux/site-button/model
node examples.mjs > out.txt
diff out.txt expected.txt && echo same
```

The output is written as the tables of the document, so each table can be compared with its section line by line.

## What it was run with

Node 22.23.3, on Linux.

## Compared with the model of the address field

The site button and the address field must say the same about one page. On 10 December 2026, 21 addresses were given to both models: every address of the table in section 3.4 of the document, and examples 22 and 23 of the address field's specification (`http://3232235777/` and `http://0x7f.1/`). For each, the site name that the address field's model works out was the one the examples here are given, and the words "Not secure" were shown by both or by neither. The program that did the comparison is not kept: it needed the two Unicode data files that the other model fetches.

## Where it falls short of the rules

- **It does not work out a site name.** Every example states the site name, or the whole host where there is none. The browser takes it from the Public Suffix List, as the address field does.
- **It knows a page's connection only by what the example says** (`secure`, `weak`, or `override` for a certificate that was accepted in spite of an error). In the browser that comes from the engine (rule SC1).
- **The blocker is not there.** Each request in an example carries the answer a blocker would have given.
- **Numbers are printed without grouping** (1204, where the interface in English shows 1,204).
- **Nothing here is about the panel's layout, the keyboard or the screen reader.**
