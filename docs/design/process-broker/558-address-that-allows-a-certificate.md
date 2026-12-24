<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 40 (#558: the address that allows a certificate)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

**What it was.** A fetch of `chrome:allowcert` made the network wait, with no limit and on a thread that runs fetches, for the request's body to be **written**, and it waited before it looked at anything in it. Any content process could ask.

**Who may ask.** The only page that does is the engine's certificate warning (`badcert.html`). No content process needs to: in several processes its button cannot succeed, because the page is written by the content process with that process's own `PRIVILEGED_SECRET`, a random number, and the first process compares it with its own. (By reading, the button's request, in mode `cors`, is also answered "unsupported scheme" before the handler, in one process too. The window of this browser does not show that button.) So the gate refuses a content process every `chrome:` address, whatever else it holds. It looks at every address of the request, and the network never sees it.

**The limit.** The handler still runs for a page of the first process's own process (one process, no gate) and waits at most `ALLOWCERT_BODY_WAIT` (5 seconds) for the body, on a thread for blocking work; a closed channel ends it at once. It waits for **one body at a time**: a request that arrives meanwhile gets the blank reply at once and its body is not asked for. A page can send as many such requests as it likes, and if each held a thread for blocking work they could take all of them, which the name lookups of every tab need too.

| Piece changed | Caught by |
| --- | --- |
| `request_rules`: `no_address_of_the_browser` taken out | `check_40_a_content_process_cannot_ask_for_the_address_that_allows_a_certificate` |
| `no_address_of_the_browser` looks at `url` only, not the address list | the same test |
| `handle_allowcert_request`: `recv()` in place of `try_recv_timeout` | `test_allowcert_does_not_wait_for_ever_for_a_body_that_is_never_written` (`components/net/tests/fetch.rs`) |
| `handle_allowcert_request`: no bound on the number of bodies waited for | `test_allowcert_waits_for_one_body_at_a_time` (the same file) |
