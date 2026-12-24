<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 43: what only the first process says of a request (#877)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

**What it was.** The window's own download is marked (`RequestPurpose::OwnDownload`, #787), and the content blocker is not asked about a request with that mark. The mark is a field of the request, a content process writes the whole request, and no rule looked at it. So a process that had been taken over could send any request past the blocker.

**Refused, not taken off.** The engine's code in a content process writes none of these values, so a request that has one does not come from an honest page. It is refused, counted, logged and answered with a network error.

| Field | What the first process says with it | What a process gained by writing it | Now |
| --- | --- | --- | --- |
| `purpose` | `OwnDownload`: the window asked for the file. `ReadingAhead`: set by the network on the channel `Prefetch`. `BackgroundRefresh`: set by the network when it refreshes a kept copy | The blocker is not asked (the first), or does not count what it stops (the other two) | Refused, all three, for `Fetch` on each channel and for `FetchRedirect` |
| `response_tainting` | The network works out how an answer is filtered. Every request begins as `Basic` | Nothing, by reading: `main_fetch` writes it before it uses it for an answer from the network. The gate does not rely on that | Refused if it is not `Basic` |
| `headers`: the names that a script may not write (the Fetch Standard's forbidden request-headers, `resource::HEADERS_OF_THE_NETWORK`, and every name that begins with `sec-` or `proxy-`) | The network writes them | The network does not write each of them on every request. A `GET` that is not for CORS has no `Origin`, and one to an address without cookies has no `Cookie`: what the process wrote went out. So it could name another origin to a server than the one that check 7 looked at | Refused, but for a navigation (below) |
| `method`: the Fetch Standard's forbidden methods (`CONNECT`, `TRACE` and `TRACK`, in any case) | Nothing: no part of the engine makes such a request. `Request` and `XMLHttpRequest` throw, and forms and navigations use `GET` and `POST` | A request that no script can make. The network does not look at the method | Refused, for a navigation too |
| `headers`: `X-HTTP-Method`, `X-HTTP-Method-Override` and `X-Method-Override`, if one of the methods in the value is a forbidden one (the third step of "forbidden request-header") | Nothing. A script may write them with any other method; with a forbidden one, `Headers` and `XMLHttpRequest` drop them | The same, at a server that follows these headers | Refused, for a navigation too (`resource::names_a_forbidden_method`) |

**A navigation may have the headers that only the network writes.** The window can give a load any header (`UrlRequest::headers`), the constellation hands them to the page's process, and that process sends them. The gate cannot tell them from headers that the process wrote. Ours gives none. What is left by this is F49 (a). The three headers that name a method are looked at in a navigation as well: a load to which a window gave one of them with a forbidden method would be refused.

**The other fields.** `resource::every_field_is_known` names every field. Those that other checks look at stand there with the check's number. No rule looks at the rest. Read, not run:

| Field | What a process gains by writing it |
| --- | --- |
| `client.top_level_url`, `referrer` | **Something: F49 (b).** The blocker judges a request by the page that these name, and the person's switch for a site goes by it too. The `Referer` header follows from `referrer` |
| `user_activation` | The header `Sec-Fetch-User`, on a request whose destination is a document. The constellation knows the person's acts and could say it: F49 (c) |
| `crash` | Nothing in a request: the answer is a network error with the process's own text, and nothing is sent. In a load it is F49 (a) |
| `is_internal_request`, `initiator`, `parser_metadata`, `cryptographic_nonce_metadata`, `integrity_metadata`, `policy_container`, `client.policy_container` | Its own page's security policy is not applied. The policy is there to protect the page from its own content, and a process that was taken over has the page already. Layout says `is_internal_request` honestly, for a picture that it makes of an `<svg>` element. With `initiator` as `Prefetch` the network also writes `Sec-Purpose: prefetch`, which a page gets with a `<link rel=prefetch>` as well |
| `client.insecure_requests_policy`, `client.upgrade_insecure_navigations_set`, `client.has_trustworthy_ancestor_origin` | An unencrypted request from an encrypted page, the same |
| `client.network_partition_key` | Only the cache of preflights uses it, and its entries are for an origin (check 7) as well |
| `destination` | The headers `Sec-Fetch-Dest` and `Accept`, and the kind that the blocker judges the request as. It is no tab's own document for it (check 42) |
| `method` (every other one), `unsafe_request`, `use_cors_preflight` | A request to another site that needs a preflight, without one. The answer is filtered as before (check 12): F49 (d) |
| `credentials_mode`, `use_url_credentials`, `cache_mode`, `referrer_policy`, `keep_alive`, `synchronous`, `backpressure_mode`, `service_workers_mode` | What a page's script may choose, or how the process is given its own answer |
| `reload_navigation`, `history_navigation` | Nothing: the network does not read them |

| Piece changed | Caught by (`check_43_…`) |
| --- | --- |
| The rule taken out | every test of the first three rows below, and `asks.rs` |
| No mark is looked at; only the own download is refused; one of the three marks passes (3 pieces); a navigation may be marked; only `FetchRedirect` may be marked (7 pieces) | `a_request_with_a_mark_of_the_first_process_is_refused` |
| No tainting is looked at; only one of the two is refused (2 pieces); a navigation may say it (4 pieces) | `a_request_that_says_how_its_answer_is_filtered_is_refused` |
| No header is looked at; only those of `no-cors` requests are; the list is not asked; `sec-` or `proxy-` passes (2 pieces); the list lacks one of its 22 names (22 pieces) | `a_header_that_only_the_network_writes_is_refused` |
| A name that begins with `sec` or `proxy` without the hyphen is refused (2 pieces) | `a_header_that_a_page_may_write_goes_on` |
| The headers of a navigation are looked at | `a_navigation_keeps_the_headers_that_the_window_gave_it` |
| No method is looked at; it is compared with its case; one of the three passes (3 pieces); that of a navigation is not looked at (6 pieces) | `a_method_that_no_script_may_write_is_refused` |
| The headers that name a method are not looked at; those of a navigation are not; the list lacks one of its three names (3 pieces); only the first method of a value counts; only the first line of a header counts (7 pieces) | `a_method_that_no_script_may_write_is_refused` |
| These headers are refused whatever their value; the value counts in every header (2 pieces) | `a_method_that_a_script_may_write_goes_on` |

`asks.rs` has the end-to-end case: a real content process sends a request with the mark, is answered with the broker's error, and the network does not see the request.
