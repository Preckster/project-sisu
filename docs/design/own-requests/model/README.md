<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A model of the requests the browser makes on its own

This folder belongs to [../../own-requests.md](../../own-requests.md). It holds the small program that printed the list of own requests, their bytes, and the worked tables and drawings of that document (sections 3.2, 5.1, 5.3, 6.1, 6.3, 7.2, 9.2, 10.1, 10.2, 10.3, 11.1, 12.2 and 12.3), and its output.

It is a throwaway. It is written in JavaScript, not Rust, so that it can be run with nothing to build, like [the model of the first-run screen](../../first-run/model/README.md). It is not part of the browser and nothing depends on it. The browser has no code yet that makes a request of its own; when the unit tests UT1, UT4 and UT6 of the document exist, this folder should be deleted.

| File | What it is |
| --- | --- |
| `model.mjs` | The three own requests and the door that makes them (UR1 to UR3, UC1, UC2); what is never in a request, and the checker that finds it (UC3, UC4); when an index and a file are used (UV2 to UV5, UC6); the two switches and what one check asks for (UO2, UO4, UO8, UW1); when the next check is, and the count of tries (UW2 to UW6, UR5); the words in Settings (UO3). Each part is marked with the rules it carries out |
| `examples.mjs` | The tables, the requests, the index and the drawings of the document, and the checks |
| `expected.txt` | What `examples.mjs` printed on 11 December 2026 |
| `faults.mjs` | Breaks the model on purpose, one fault at a time, and expects `examples.mjs` to fail each time |

## Running it

It needs Node 22 or later and nothing else:

```sh
cd docs/design/own-requests/model
node examples.mjs > out.txt
diff out.txt expected.txt && echo same
node faults.mjs
```

The output is written as the tables and drawings of the document, each under a line such as `== Section 7.2: worked days ==`, so that each can be compared with its section line by line. The last section, `Check`, is not in the document: it counts what was worked and says whether the model's own checks passed.

## What it was run with

Node 22.23.3, on Linux.

## What the checks are

`examples.mjs` ends with a non-zero exit code if any of these fails:

- the list holds more or fewer than three requests, or a request has more or fewer than four header fields;
- the request for the index differs from the bytes that `examples.mjs` holds a second time, written out, as test UT1 will;
- one of the door's own requests has a mark that the checker finds;
- the checker misses one of the nineteen things that are never in a request, when it is put into a request on purpose;
- the checker passes the same request dressed as the engine's loading of pages would dress it, or such requests do not differ between the four copies;
- an answer or a file of section 6.3 is used when its row says it is refused, or the other way round;
- a worked day of section 7.2 ends at another time than its row says;
- for any of ten starts with eleven draws each, from nothing to one: a check at the moment of the start; a check within 10 minutes of a start that is not long overdue; an unasked check within 24 hours of one that worked; a next check that is not 24 to 30 hours after one that worked;
- a fifth try within 24 hours, when the browser is started twelve times in a day on which the host cannot be reached;
- an unasked check with both switches off; a check before the first-run screen is finished; "Check now" that does nothing with both switches off;
- the two protection modes differ, in a default or in what any check asks for (56 combinations);
- "Check now" fetches lists that are switched off, or a copy that someone else updates fetches a package;
- a string holds a name, mentions donations or is a placeholder; a note under a switch does not say how often, to whom, or that the address is seen; the note about updates does not say what a download shows; the label of a switch names a state;
- a fact of section 11.1 names a rule or a test that does not exist.

`faults.mjs` shows that the checks can fail. It makes 25 copies of `model.mjs`, each with one rule broken (a fifth header field, a check at the start, an index used without a signature, a mode that changes a check, and so on), runs `examples.mjs` against each, and ends with a non-zero exit code if any copy passes. On 11 December 2026 all 25 were caught. The first run, with 23 faults, caught 22: nothing checked that a copy which someone else updates never fetches a package. That check was added. A second reader of the document then found that starting the browser again began the count of tries anew; the rule, a worked day, a check and a fault were added for that.

## What it does not show

- **It is not the browser.** The door in `model.mjs` cannot send anything; it builds text. That its requests are constants is true of the model by construction. Whether it is true of the browser is what tests UT1 to UT3 of the document are for.
- **The last column of section 12.2 is an illustration.** The header fields in it are those found in the engine's code (section 13 of the document); the values are made up, and no request of the engine's was recorded.
- **The table of section 12.3 is a list of what a test must look at.** The model has no host and no connections; it checks only that the door, which is given nothing and keeps nothing, produces the same request a second time.
- **The host, the addresses, the index and every time and date are made up.**
