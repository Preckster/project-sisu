<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the address field's rules

This folder belongs to [../../address-field.md](../../address-field.md). It holds the small program that produced the worked examples of that document (sections 3.4 and 5.2), and its output.

It is a throwaway. It is written in JavaScript, not Rust, because Node carries an address parser that follows the URL Standard and can be run with nothing to build. It is not part of the browser and nothing depends on it. When the unit tests of section 9.5 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `rules.mjs` | Rules D3 to D13 (what the field shows) and S1 to S9 (what Enter does), each marked with its name |
| `examples.mjs` | The addresses and typed texts of the document's tables |
| `expected.txt` | What `examples.mjs` printed on 10 December 2026 |

## Running it

It needs Node 22 or later, and two data files of Unicode Technical Standard 39, which are not kept here:

```sh
cd docs/design/ux/address-field/model
curl -fsSLO https://www.unicode.org/Public/security/latest/confusables.txt
curl -fsSLO https://www.unicode.org/Public/security/latest/IdentifierStatus.txt
node examples.mjs > out.txt
diff out.txt expected.txt && echo same
```

It reads the Public Suffix List from the engine's own copy, `components/default-resources/resources/public_domains.txt`.

## What it was run with

- Node 22.23.3, on Linux.
- `confusables.txt` dated 2026-08-06 and `IdentifierStatus.txt` dated 2026-04-13, both of version 18.0.0. Their SHA-256 sums were `6ed3ee967c9dfdf6677d563c9985182fbc50a2efb7d6059cd57b2e2ce18f5b92` and `5863c7d99ca18f213c41c7318aa5528bebfb6d32ec0f1d5944e37192c119aebd`. A later version of the data may decide a name differently; that is a finding, not a fault of the reader.
- The Public Suffix List as it was in the repository on that day.

## Where it falls short of the rules

- **It knows 29 scripts.** A label in any other script is shown in its `xn--` form. The browser's check must use the full Unicode data.
- **Rule D10 is approximated.** The model looks for six right-to-left scripts; the rule is about the direction of each character.
- **Width is counted in characters.** A real field measures the drawn text.
- **Nothing here is about the list of suggestions,** the keyboard or the screen reader.
