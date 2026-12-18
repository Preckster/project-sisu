<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# `cookiestore`: the name-less cookie in several processes

- **Issue:** [#355](https://github.com/Preckster/project-sisu/issues/355), area 1 (follow-up 3 of [the whole-suite report](../README.md#follow-ups))
- **Date:** 17 December 2026
- **Servo files changed:** `components/hyper_serde/lib.rs` (the only one) and a new test, `components/hyper_serde/tests/nameless_cookie.rs`

## In short

- **Cause: a cookie with no name cannot be read back from the text it was sent as.** In several processes the content process and the resource thread are in different processes, so every message crosses a channel and is serialised. `servo-hyper-serde` writes a cookie as its header text (`name=value; Path=/; …`) and reads it with `Cookie::parse`. `Cookie::parse` refuses an empty name (`ParseError::EmptyName`). `cookieStore.set("", value)` makes a name-less cookie, which is written as `=value; Path=/; …`, so the receiver could not read it. In one process the message is not serialised and the cookie arrived as it was.
- **What the page saw:** the resource thread could not read the request, so it never answered, and the promise of `cookieStore.set()` was never settled: the test hung at its first name-less cookie (10 s limit, the later subtests `NOTRUN`). The change events (`change_eventhandler_for_no_name_*`) went the other way, from the resource thread to the page, and were lost in the same way.
- **Fix:** `components/hyper_serde/lib.rs` reads a text that starts with `=` by parsing it under a placeholder name and taking the name away again. Any other text that cannot be parsed is still an error, as before.
- **Result:** the 9 tests of the report pass in several processes, in two runs. Without the fix, 2 of the 4 new unit tests fail with `EmptyName`.

## Measured

On the team's build container, debug builds of `dev` (`69aa4045e57`) without and with the fix, `./mach test-wpt --multiprocess cookiestore` (76 tests, 4 processes at a time):

| Build | Mode | Tests not passing completely | `TIMEOUT` |
| --- | --- | --- | --- |
| without the fix | one process | 9 | 3 |
| without the fix | several processes | 19 | 13 |
| with the fix | one process | 9 | 3 |
| with the fix | several processes, run 1 | 10 | 4 |
| with the fix | several processes, run 2 | 10 | 4 |

The 9 tests that the fix repairs: `change_eventhandler_for_no_name_and_no_value.https.window.html`, `…_no_name_equals_in_value…`, `…_no_name_multiple_values…`, `cookieStore_delete_arguments.https.any.html` and `.any.serviceworker.html`, `cookieStore_set_limit.https.any.html` and `.any.serviceworker.html`, `cookieStore_special_names.https.any.html` and `.any.serviceworker.html`. The 9 tests of one process that are not passing completely are the same in both modes (they have expected results in `tests/wpt/meta/cookiestore`).

**One more test differs, and it is not the name-less cookie:** `cookieStore_set_domain_parsing.tentative.sub.https.html` passes in one process and times out in several, before and after the fix. The page opens a window on `https://127.0.0.1:8444`, another site, and waits for the child's results with `fetch_tests_from_window`. A test page that opens windows on three addresses and waits for a `postMessage` from each showed it is not cookies at all: in one process all three answer (35, 129 and 82 ms); in several processes the same-origin and same-site windows answer (36 and 83 ms) and the cross-site one gives no message in 4 s. This is a fault of a window opened on another site (the cross-site work of the process split), which is not in this ticket's scope. It was passed on, as a comment, to the ticket of the broker and the cross-site checks. The test is `tentative`, which is probably why the report of the whole suite did not list it.

## The test

`components/hyper_serde/tests/nameless_cookie.rs` writes a cookie as `servo-hyper-serde` does for a channel and reads it back:

- a name-less cookie keeps its empty name, its value and its attributes (`a_nameless_cookie_survives_a_round_trip`);
- so does the longest one the cookie store allows, a 4,096-byte value;
- a cookie with a name is unchanged;
- text that is not a cookie (`""`, `"value"`, `"; Path=/"`) is still refused.

Run: `./mach test-unit -p servo-hyper-serde`. With the fix taken out, `a_nameless_cookie_survives_a_round_trip` and `a_nameless_cookie_with_the_longest_value_survives_a_round_trip` fail with `Error("EmptyName", line: 1, column: 24)` and `…column: 4107`.

## Not done here

The way a cookie crosses the channel is unchanged (it is still text). A form that does not depend on the parser, sending the name, the value and the attributes as fields, would remove this kind of fault for good, but it changes the type that every cookie message carries and is more than this fault needs.
