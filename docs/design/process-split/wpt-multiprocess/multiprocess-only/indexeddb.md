<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `IndexedDB`: the cursor in several processes

- **Issue:** [#355](https://github.com/Preckster/project-sisu/issues/355), area 2 (follow-up 4 of [the whole-suite report](../README.md#follow-ups))
- **Date:** 18 December 2026
- **Servo files changed:** `components/script/dom/indexeddb/idbcursor.rs`, `components/script/dom/indexeddb/idbindex.rs`, `components/script/dom/indexeddb/idbobjectstore.rs`, `components/shared/storage/indexeddb.rs`, `components/storage/indexeddb/engines/sqlite.rs` (all five carry the fix; the unit test is in the last one)

## In short

- **Cause: not a hang, a cost that grew with every step.** Each step of an object store cursor (`openCursor`, `continue`, `advance`) made the storage thread read **every record of the cursor's key range** and send them all to the page, and the page then looked for the next one. A cursor over 1,000 records moved about half a million records. In one process the records are handed over in memory; in several processes the storage thread is in another process, so each of them is serialised and sent through a socket.
- **What the tests saw:** `idbcursor_iterating.any.sharedworker.html` (and its three siblings) needed 9 s instead of 1.7 s in several processes, with a limit of 10 s, so it timed out in some runs: the "hang" of the report was this slowness. The eight `interleaved-cursors-*` tests open 100 or 250 cursors at once and ran the whole 60 s.
- **Fix:** the page asks the storage thread for the part of the range that lies beyond the cursor's position (and from the key that `continue(key)` gave), and for as many records as the step can use: the first ones when the cursor moves up, the last ones when it moves down. The storage thread reads them with `ORDER BY key LIMIT n`. A cursor over an **index** keeps the whole range, as before, because an index can have many records for one key.
- **Result:** the nine tests of the report pass in several processes, and the same tests are about five times faster in one process too (see the table).

## Measured

Build container, debug builds, `./mach test-wpt [--multiprocess] IndexedDB`, 4 processes at a time. "Before" is `dev` with the cookie store change (the Servo merge of 16 December was not in it, so it ran 820 tests); "after" is `dev` with that merge and this change (827 tests).

| Test | one process, before | several, before | one process, after | several, after |
| --- | --- | --- | --- | --- |
| `idbcursor_iterating.any.html` (and `.worker`, `.sharedworker`, `.serviceworker`) | 1.7 to 1.8 s | 9.1 to 9.4 s | 0.65 to 0.8 s | 0.9 to 1.1 s |
| `interleaved-cursors-small.any.*` (4 tests) | 5.2 to 5.7 s | `TIMEOUT` at 60 s (2 of 3 subtests) | 1.9 to 2.1 s | 3.7 to 4.0 s |
| `interleaved-cursors-large.any.*` (4 tests) | 25 to 26 s | `TIMEOUT` at 60 s | 4.1 to 4.4 s | 8.4 to 8.9 s |

| Directory | one process | several processes |
| --- | --- | --- |
| before | 274 not passing completely (8 timeouts) | 283 (19 timeouts) |
| after | 274 (8 timeouts) | 276 (11 timeouts) in run 1, 275 (10 timeouts) in run 2 |

The nine tests of the report passed in both runs in several processes (the second run's times: `interleaved-cursors-large` 8.2 to 9.1 s, `-small` 3.7 to 4.4 s).

The tests that still differ between the modes after the change, in the same run:

| Test | one process | several processes |
| --- | --- | --- |
| `idb-partitioned-coverage.sub.html` | `OK`, 10 subtests pass, 23 fail | `TIMEOUT` |
| `idb-partitioned-persistence.sub.html` | `OK` | `TIMEOUT` |
| `idbfactory-origin-isolation.html` | `OK` | `TIMEOUT` |

The first two also differed before the change and in both runs after it. The third is a flaky test: it timed out in several processes in run 1 and passed there in run 2, where it timed out in one process instead. All three open a page on another site (a frame or a window). They are not cursors. They are probably the same fault as `cookieStore_set_domain_parsing.tentative.sub.https.html` ([`cookiestore.md`](cookiestore.md)): in several processes a page on another site does not load, or its opener never receives its message (the process-split checks' ticket has the two cross-site findings). It is not changed here. A fourth test that differed before, `idbobjectstore-rename-store.any.sharedworker.html`, no longer differs between the modes (it was probably a slow run).

## The tests

- `components/storage/indexeddb/engines/sqlite.rs`, `test_iterate_limit_takes_the_records_the_cursor_needs`: ten keys put in a mixed order; the first and last `n` records, a lower and an upper bound that narrows the range (open and closed), a bound that is looser than the range's own (changes nothing), and a range that stays whole when one of its bounds is narrowed. `./mach test-unit -p servo-storage`: 34 of 34 pass; with the last records not put back in ascending order, the test fails (33 of 34), broken on purpose and confirmed.
- The page's side (`object_store_iteration_window` in `idbcursor.rs`) is exercised by the WPT cursor tests above (`idbcursor_*`, `interleaved-cursors-*`, `idbcursor-direction*`): they passed before and pass after, in one process and in several.

## Not done here

- A cursor over an index still asks for the whole range at each step. An index can have many records for one key, so the number of records a step can use is not known from the position alone. The same cost remains there; it needs a record count by key on the storage side.
- A step could ask for a few records ahead and keep them in the page (as Gecko and Blink do). That changes when a step sees a write made by an earlier request in the same transaction, so it needs its own care.
