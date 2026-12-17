<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The first process checks what a content process asks for

- **Status:** proposed; it becomes the design when its pull request is merged
- **Date:** 12 December 2026
- **Issue:** [#95](https://github.com/Preckster/project-sisu/issues/95)
- **Builds on:** [the process split](process-split.md) (#54), section 4 (gap G7) and section 6 (step 11); [starting processes behind one crate](process-launch.md) (#90)

Issue #95, step 11 of [`process-split.md`](process-split.md) (gap G7 of its section 4). Security-critical: a second review is asked for.

Nothing here is called a security boundary. The audit of section 8 of [`process-lockdown-windows.md`](process-lockdown-windows.md) has not been done. This note says what is checked, what is not, and how each check was shown to work.

## 1. The gap

In several processes, the first process keeps the constellation, the network, storage, fonts and painting. A content process got **copies of the same sending ends** as every other: the one to the network (`ResourceThreads`), the four to storage (`StorageThreads`), the callback to the embedder (`ScriptToEmbedderChan`). The thread that received a message could not tell which process had sent it, so it believed it. A content process that had been taken over (and the lockdown of #92 and #272 only stops it opening anything itself) could still ask the first process for:

- the cookies of any address, and set them;
- the local storage, IndexedDB, bottles and caches of any origin;
- any `file:` address, whatever page it ran;
- the text on the clipboard, at any time.

## 2. What was built

A new crate, `preck/broker` (`preck-broker`), and a few lines in three files of the constellation.

| Piece | Where | What it does |
| --- | --- | --- |
| A channel of its own | `preck/broker/src/gate.rs`, `admit.rs` | Each content process is given its own `ResourceThreads` and `StorageThreads`. The sending end it holds ends in a **gate**: a thread of the first process that reads each message, asks a rule whether this process may send it, and passes it on to the channel that the network or storage reads, or answers a refusal. What reads on the far side is unchanged. |
| The record | `preck/broker/src/record.rs` | What the first process knows of one process: the **sites** it holds, whether it holds a **`file:` page**, when its **user last acted**, the **storage bottles** it was given, and a count of what it was refused. |
| The rules | `src/resource.rs`, `storage.rs`, `embedder.rs` | One `check` function for each channel. The ones for the network and storage have **no wildcard arm**: a new variant of a message does not compile until someone has said whether it is checked. The table in section 5 is those matches. |
| The embedder | `components/shared/embedder/lib.rs` | `ScriptToEmbedderChan::new_checked`. The channel to the embedder is a callback and not a sender, so there is no thread to put a gate on. The rule runs in the callback, on the first process's router thread. |
| The glue | `components/constellation/event_loop.rs`, `constellation.rs`, `constellation_webview.rs` | `EventLoop::spawn` makes the record and the channels when the engine runs in several processes (`opts::multiprocess`); `hold_url` records the site of every page that the constellation puts into a process; `note_user_action` records that the user has done something to it; `shared_worker_threads` and `service_worker_resource_threads` admit the processes of worker managers (section 5.9). In one process there is no gate: nothing crosses a process boundary. |

**Which sites a process holds.** The constellation adds the registrable domain of a page's address (`ServoUrl::registered_domain_name`, the one that decides which pages share a process) before it sends the pipeline to the process (a page in an iframe is a pipeline too, so it is held the same way). It also adds the site that a *navigation* led to: a page can be fetched, and redirected to another site, by the process that is to run it. The gate for the network watches the response of a navigation that it passes on (`resource::observe_navigation`), and the site in `final_url` and `location_url` is held from then on. The address that a redirect leads to is the network's answer, not the process's say-so; but see "What check 8 does not do" in section 3, because the first address of that navigation is the process's to name.

**Workers.** A shared worker's manager and a service worker's manager are processes of their own, which run page script. They are admitted as well (`admit_worker`, `admit_storage_threads`): each gets channels of its own and a record that holds the site of the origin that the first process started it for, and no other. Section 5.9 says what that covers.

**The user's last action.** When the constellation forwards an input event of the user to a pipeline (`EditingAction`, `Ime`, `Keyboard`, `MouseButton`, `Touch`; not mouse moves, wheel or gamepads, which a page can be sent without the user doing anything deliberate) it notes the time on the process's record. `USER_ACTION_WINDOW` is 5 seconds.

**A refusal** is a line on standard error of the first process, `preck-broker: content process <id>: refused <channel>::<message>: <why>`, and a count (`ProcessRecord::refused`). At most `MOST_REFUSALS_LOGGED` (100) lines are written for a process, so that a page cannot fill the log; the count goes on. A request that waits for an answer gets one: a network error that begins `refused by the broker`, an empty cookie string, an empty storage, an error for the clipboard. A message that nothing waits for is dropped.

## 3. The checks

| # | Check | The rule | Test, in `preck/broker/tests/rules.rs`; the end-to-end case is in `asks.rs` |
| --- | --- | --- | --- |
| 1 | **Cookies.** A process may ask for, set and listen to the cookies of an address only if it holds the address's site, **and only as a script does**: a cookie message whose source is `HTTP` is refused even for a site that the process holds, because that source is the only one that reads and sets `HttpOnly` cookies. `DeleteCookie` is not here but in check 6: it has no source, and the network deletes a cookie of that name whatever it is, an `HttpOnly` one too, so a process that could send it for its own site could delete the site's session cookie and set one of its own in its place (session fixation). | `resource::cookies_of`, `resource::cookie_source` | `check_1_cookies_of_a_site_that_the_process_does_not_hold_are_refused`, `check_1_a_content_process_cannot_read_or_set_an_httponly_cookie_of_a_site_it_holds` |
| 2 | **Storage.** A process may ask for the web storage, IndexedDB, client storage and cache storage of an origin only if it holds the origin's site. | `storage::storage_of` | `check_2_storage_of_an_origin_that_the_process_does_not_hold_is_refused` |
| 3 | **Bottles.** The client-storage thread names what it stores by a number. A process may name a bottle only if the first process gave it that one, in the answer to a request for an origin that it holds. The answer's sender is replaced by the process's own gate, so that the bottle cannot be used on the shared channel. | `storage::bottle_of`, `storage::interpose` | `check_3_a_bottle_that_the_first_process_did_not_give_is_refused` |
| 4 | **`file:`.** A request for a `file:` address is passed on only for a process that holds a `file:` page. | `resource::file_request` | `check_4_a_file_request_from_a_page_that_is_not_a_file_page_is_refused` |
| 5 | **The clipboard.** A read of the clipboard is passed on only within 5 seconds of an input event that the constellation forwarded to the process. **That is all that is checked of a read that says the reader is `ClipboardReader::Person`**: the process names the reader itself, and for the person the window does not ask (`preck/shell/src/engine.rs`), so a process that has been taken over says `Person` and gets the text, in any 5 seconds that follow an input event. The first process believes it (F3, F12). A read for a page is also check 11. | `embedder::clipboard_read` | `check_5_the_clipboard_is_read_only_after_a_user_action` |
| 6 | **What is the first process's own.** A message that only the first process sends (reading all cookies, clearing the cache, `Exit`, memory reports, the cookies of the embedder, and `DeleteCookie`, which only WebDriver sends: F16) is refused from a content process. | `first_process_only` in each rule | `check_6_what_only_the_first_process_sends_is_refused_from_a_content_process`, `check_6_a_content_process_cannot_delete_a_cookie_even_of_a_site_it_holds` |
| 7 | **On whose behalf.** A request is made *for* an origin: the `Origin` header, the checks of CORS (an answer that a server allows to one origin is readable by a process that says it is that origin) and whether the request is same-site follow from it. It does **not** choose the cookies (see "What is open", below). A request names the origin of its client too. A process may make a request only for an origin whose site it holds (an IP address is a site of its own), a request whose origin is its client's must name a client, and the origin of a client must be an origin, never "the client's" (whatever the request's own origin says): the network panics on either. An opaque origin names no site. | `resource::made_for_a_held_origin` | `check_7_a_request_made_for_an_origin_that_the_process_does_not_hold_is_refused` |
| 8 | **Navigation.** A request that loads a page into the process (mode `Navigate`) is passed on only for a site that the process holds. | `resource::navigation_to_a_held_site` | `check_8_a_navigation_to_a_page_that_the_first_process_did_not_put_there_is_refused` |
| 9 | **The mediator.** A service worker's manager tells the network which origin's requests it answers (`NetworkMediator`). A process may name only an origin whose site it holds. | `resource::mediator_for_a_held_origin` | `check_9_a_mediator_for_an_origin_that_the_process_does_not_hold_is_refused` |
| 10 | **The origin of a shared worker.** A process asks the constellation for the shared workers of an origin that it names itself (`ConnectSharedWorker`), and the manager that the constellation starts holds that origin's site. A process may ask only for an origin whose site it holds. A refused request starts no manager and is answered with an error. The constellation believes the pipeline that the message says it is sent for (F4), so this holds as far as that does. | `worker_origin` and `may_start_worker` in `src/admit.rs`; `EventLoop::may_start_worker_of` | `check_10_a_shared_worker_of_an_origin_that_the_requester_does_not_hold_is_not_started` |
| 11 | **The document that asks.** Since #334 a content process names the document that asks for the clipboard (`ClipboardReader::Page(source)`) and the document that asks for a permission (`RequestPermission`, with a `PermissionSource`) by its origin, as text, and the window looks the person's stored answer up by that text ("Always allow" for a site). A process may name only an origin whose site it holds, written as the web writes it (scheme, host and port, with no path, no capitals and no default port); an opaque origin, `null`, names no site and passes. Text that is not an origin (an address with a path, `a@b`) is refused: the window might read it as another origin than the check did. A refused read is answered with an error, and a refused request with `NotNow`, so that the document remembers nothing. A request for a permission has no window of time: only a read has check 5's. | `embedder::document_that_asks`, `ProcessRecord::holds_site_of_serialised_origin` | `check_11_a_document_of_another_site_cannot_ask_for_the_clipboard_or_a_permission`, `an_origin_as_text_is_held_through_its_site_and_only_in_its_own_form` (unit test of `src/record.rs`) |

Checks 7 and 8 are not in the issue's list. They are here because checks 1 and 4 alone leave a door open: a request made for another site's origin, and a navigation to another site's address (a way to make a page of one site read another's). Check 9 is here because the manager of a service worker, which is a process of its own, sends a message with an origin in it. Check 10 is here because the origin of a shared worker is the requesting process's to say, and the manager's record would hold whatever it said. Check 11 is here because #334 moved the question "who reads?" and "who asks?" into the content process: it writes the document's origin into the message, and the window answers from what the person stored for that origin.

`asks.rs` is the one that matches the issue's sentences. It starts a real content process (`preck-process`, with the test program `preck-broker-test-child`) with the channels that the engine gives one, and has it ask for what it holds and for what it does not, over the same transport as the engine uses. It requires the answers that the child received, the messages that reached the stand-ins for the network and the storage threads (only the allowed ones), and the refusals that the record kept, with the line that each would log. That the line is written to standard error is shown by the smoke test below, not by `asks.rs`.

`rules.rs` also has a test that a worker's manager process is refused another site's cookies and storage (`a_worker_process_is_refused_the_cookies_and_storage_of_another_site`), through the channels that `admit_worker` makes.

The smoke test of `preck-headless` (`docs/headless.md`) does the same with the whole engine: a page served over HTTP asks for a `file:` address (it is refused, the line is in the log and the page goes on), a shared worker of an http origin asks for one (it is refused under the name of the worker's manager process, and the worker goes on), a page that a redirect leads to another site has its cookies and its storage, and no page of the other checks is refused anything.

### What check 8 does not do

Check 8 refuses a navigation to a site that the process does not hold. **It does not stop a process from holding any site it likes.** A process that holds one site that it controls (any page of an attacker, or a compromised process that holds an ordinary site) can send a `Navigate` fetch for an address of a site that it holds, which check 8 passes, to a server that redirects. The network's answer says that the page led to the other site (`final_url`, `location_url`), and `observe_navigation` then makes the process hold that site, and its cookies, its web storage and its origin (checks 1, 2 and 7) are the process's from then on. The redirect is real: the process only needs a server of its own that answers with a redirect to any site. So after a first step through its own site, a compromised content process is not held back by sites at all.

What the check does give: a page that was not taken over, and a process that asks for something of another site *without* going through a redirect, are refused. That is what the checks and their tests show, and no more. Closing the escalation needs the constellation to say which address a navigation is for (as it does for the page it puts into a process), and not the process: follow-up F14. No fix is attempted here.

### What is open: credentialed cross-site reads

**A content process can still read another site's pages, with that site's cookies, without any redirect.** Cookies are chosen by the *URL* of a request (the network's `cookies_for_url`), not by the origin that the request is made for. A `Fetch` of `http://other-site/…` made for the process's own origin, in mode `no-cors` with credentials `include`, passes checks 4, 7 and 8, carries the other site's cookies (`HttpOnly` ones too), and the answer's whole body and its unfiltered headers (`unsafe_` metadata) are sent to the process. In a page, script cannot read such an answer ("opaque"); the network does not block it before it leaves for the process, because the network has no opaque-response blocking (ORB/CORB). A process that has been taken over reads it. The second review reproduced it end to end against the engine's real network. Checks 1 and 7 therefore do **not** close the leak of another site's data through the network: they refuse asking for it by name and by claimed origin. Closing it needs the network to withhold the body and the unfiltered metadata of an opaque answer from a content process (or to apply ORB): follow-up **F15**.

## 4. How each check was shown to work

Each check must fail its own test when it alone is taken out. One piece was taken out at a time (`sed` on the source in the build container, undone after each run), and `cargo test -p preck-broker --no-fail-fast` was run. The tables name the tests that failed. A test that is named for a check that was not taken out is there because it also asks for what that check refuses: the worker test and the test of check 7 ask for another site's cookies, so removing check 1 fails them too.

### 4.1 The checks

| Piece taken out | `tests/rules.rs`, `tests/arms.rs`, the unit tests | `tests/asks.rs` (a real content process) |
| --- | --- | --- |
| Check 1, the site: `cookies_of` always allows | `check_1_cookies_of_a_site_…`, `a_worker_process_is_refused_the_cookies_…`, `check_7_…` (its part about an IP address asks for cookies) | fails |
| Check 1, the source: `cookie_source` always allows | `check_1_a_content_process_cannot_read_or_set_an_httponly_cookie_of_a_site_it_holds` | passes: the child sends no `HTTP` source |
| Check 2: `storage_of` always allows | `check_2_storage_of_an_origin_…`, `check_2_every_arm_that_carries_an_origin_…`, `a_worker_process_is_refused_the_cookies_and_storage_…` | fails |
| Check 3: `bottle_of` always allows | `check_3_a_bottle_that_the_first_process_did_not_give_…`, `check_3_every_arm_that_names_a_bottle_…` | fails |
| Check 4: `file_request` always allows | `check_4_a_file_request_from_a_page_…` | fails |
| Check 5: `clipboard_read` always allows | `check_5_the_clipboard_is_read_only_after_a_user_action`, `check_11_…` (its last part asks for a page's read with no user action) | fails |
| Check 11: `document_that_asks` always allows | `check_11_a_document_of_another_site_cannot_ask_for_the_clipboard_or_a_permission` | fails: the child's read and request in another site's name get through |
| Check 11, only the read of the clipboard (the `RequestPermission` arm of `check` is `Ok(())`) | `check_11_…` | fails (the child's request in another site's name is answered `Allow`) |
| Check 11, only the permission (the `Page` arm of `GetClipboardText` is `Ok(())`) | `check_11_…` | fails (the child's read in another site's name gets the text) |
| Check 11, the form of the text: `holds_site_of_serialised_origin` does not compare the text with the serialisation | `check_11_…`, `an_origin_as_text_is_held_through_its_site_and_only_in_its_own_form` | passes: the child sends origins as the web writes them |
| Check 6, the network's `first_process_only` always allows | `check_6_what_only_the_first_process_sends_…`, `check_6_every_arm_that_only_the_first_process_sends_…` | fails |
| Check 6, the storage's `first_process_only` always allows | the same two | passes: the child sends none of them |
| Check 7, the origin of the request: `made_for_a_held_origin` does not refuse an origin it does not hold | `check_7_a_request_made_for_an_origin_…` | passes: the child makes no request for another origin |
| Check 7, the origin of the client: the client's origin is not looked at | `check_7_…` | passes (as above) |
| Check 7, `Origin::Client` without a client: not refused | `check_7_…` | passes (the child gives its requests an origin) |
| Check 7, a client whose own origin is `Origin::Client`: not refused (either shape: the request's origin is the client's, or its own) | `check_7_…` | passes (the child's requests have no such client) |
| Check 6, the `DeleteCookie` arm of `check` made `cookies_of` again (a site that is held is allowed) | `check_6_a_content_process_cannot_delete_a_cookie_even_of_a_site_it_holds`, `check_6_every_arm_that_only_the_first_process_sends_…`, `check_6_what_only_…` | passes: the child deletes no cookie of its own site |
| An IP-address origin has no site (`site_of_origin`) | `check_7_…`, `an_origin_with_an_ip_host_is_held_by_the_host` (unit test of `src/record.rs`) | passes |
| Check 8: `navigation_to_a_held_site` always allows | `check_8_a_navigation_to_a_page_…` | fails |
| Check 9: `mediator_for_a_held_origin` always allows | `check_9_a_mediator_for_an_origin_…` | passes: the child sends no `NetworkMediator` |
| Check 10: `worker_origin` always allows | `check_10_a_shared_worker_of_an_origin_…` | passes: it is not a message of the channels that the child has |
| The answer to a navigation is not watched (`observe_navigation`) | passes: the rules do not see it | fails: the process's navigation to the site that the redirect led to is refused |
| A worker's record holds nothing (`ProcessRecord::for_origin` does not hold the origin) | `a_worker_process_is_refused_the_cookies_…`, `check_1_a_content_process_cannot_read_…` (through its channel), `a_worker_manager_holds_the_site_of_its_origin_…` (unit test) | passes: it does not use `admit_worker` |

With nothing removed all pass: 7 unit tests, 3 in `arms.rs`, 1 in `asks.rs`, 14 in `rules.rs`.

### 4.2 One arm at a time

A rule is a `match` with an arm for each message, and an arm that is made `Ok(())` is not seen by a test of another arm. `tests/arms.rs` builds every arm that a check covers (35 that carry an origin, 8 that name a bottle, 8 + 14 that only the first process sends) and checks each one by name. Each of these was made to pass everything, alone:

| Arm made `Ok(())` | The test that fails |
| --- | --- |
| IndexedDB `Async`; the origin of `OpenDatabase`; the origin of `DeleteDatabase`; web storage `Clear`; cache `Keys`; client `Estimate` | `check_2_every_arm_that_carries_an_origin_…` (and `check_2_storage_of_…` for web storage `Clear`) |
| the bottle of IndexedDB `OpenDatabase`; the bottle of `AbortPendingUpgrades`; the bottle of client `DeleteDatabase` | `check_3_every_arm_that_names_a_bottle_…` (and `check_3_a_bottle_…` for `OpenDatabase`) |
| IndexedDB `CollectMemoryReport`; IndexedDB `SyncOperation::Exit`; web storage `CollectMemoryReport`; cache `Exit`; client `Exit`; the network's `Exit`; the network's `EmbedderSetCookieForUrl` | `check_6_every_arm_that_only_the_first_process_sends_…` (and `check_6_what_only_…` for client `Exit`) |

Eight of these are the arms that the second review found no test for (a mutation of each survived the first round of tests) (`Async`, the origin of `OpenDatabase`, `CollectMemoryReport` of IndexedDB, cache `Keys`, client `Estimate`, the bottle of client `DeleteDatabase`, `EmbedderSetCookieForUrl`, the network's `Exit`).

### 4.3 The engine

The same was done to the engine, with the whole of servoshell rebuilt and `preck-headless smoke` run (default, several processes):

| Piece taken out | The smoke test |
| --- | --- |
| The answer to a navigation is not watched | 11 passed, 1 failed: *broker: a page that a redirect leads to another site has its cookies and storage* |
| Check 4 (`file_request` always allows) | 11 passed, 1 failed: *broker: a file: request from an http page is refused, logged and answered* |
| The shared worker manager is given the ungated channels (`Constellation::shared_worker_threads` returns the shared ones) | 12 passed, 1 failed: *broker: a file: request from a shared worker is refused under its manager's name* |

With nothing removed: default 13 passed, `--single-process` 7 passed, `--sandbox` 15 passed, and `./mach clippy --locked -- -- --deny warnings` on the whole workspace is clean. In the runs with several processes the refusal of the `file:` request is in servoshell's log as `preck-broker: content process ScriptEventLoopId(2): refused resource::Fetch: it asked for file:///preck-smoke-no-such-file, and it holds no file: page`, and that of the shared worker as `preck-broker: content process SharedWorkerManager(http://127.0.0.1:<port>): refused resource::Fetch: …`.

**What no run shows.** Check 10 is called by `connect_shared_worker` (`EventLoop::may_start_worker_of`), and the service worker manager's channels are made by `service_worker_resource_threads`. A page cannot be made to name another origin in the smoke test, and service workers are off by default, so neither call is run by an engine test: they were read and compiled. The rule that the first one calls is shown by `check_10_…`.

## 5. Every message that crosses the boundary

What a content process can send to the first process is what it holds the sending ends of (`InitialScriptState` in `components/shared/script/lib.rs`). **Checked** means that a rule above looks at the message and refuses it in some case; **by address** or **by origin** says what it looks at. **No** means that the message is passed on as it was before, which is the gap that is left.

### 5.1 The network: `CoreResourceMsg` (35 messages), through the gate of `resource`

| Message | Checked | By |
| --- | --- | --- |
| `Fetch`, `FetchRedirect` | **Yes** | `file:` address (4), the origin of the request and of its client (7), the site of a navigation (8) |
| `SetCookieForUrl`, `SetCookiesForUrl`, `SetCookieForUrlAsync`, `GetCookieStringForUrl`, `GetCookiesForUrl`, `GetCookieDataForUrlAsync`, `GetAllCookieDataForUrlAsync`, `NewCookieListener` | **Yes** | the site of the address (1) |
| `DeleteCookie`, `EmbedderGetCookiesForUrl`, `EmbedderSetCookieForUrl`, `EmbedderClearCookies`, `EmbedderClearSessionCookies`, `DeleteCookiesForSites`, `DeleteCookies`, `DeleteSessionCookies`, `ListCookies`, `GetCacheEntries`, `ClearCache`, `StoreCacheToDisk`, `CollectMemoryReport`, `Exit` | **Yes** | refused from a content process (6) |
| `NetworkMediator` | **Yes** | the origin that it names (9) |
| `Cancel`, `SetResponseBackpressure`, `RemoveCookieListener` | No | name a request or a listener by an identifier that the process was given. A process that guesses another's can cancel it: follow-up F1 |
| `GetHistoryState`, `SetHistoryState`, `RemoveHistoryStates` | No | name a history state by an identifier: follow-up F1 |
| `ToFileManager` | No | files and blobs are named by tokens. What a process may do with a token is the file manager's to say: follow-up F2 |
| `TotalSizeOfInFlightKeepAliveRecords`, `RevokeTokenForFile`, `RefreshTokenForFile` | No | read the size of keep-alive records; revoke or refresh a file token: follow-up F2 |

### 5.2 Web storage: `WebStorageThreadMsg` (12), through the gate of `web-storage`

| Message | Checked | By |
| --- | --- | --- |
| `Length`, `Key`, `Keys`, `GetItem`, `SetItem`, `RemoveItem`, `Clear` | **Yes** | the origin (2) |
| `ListOrigins`, `ClearDataForSites`, `Exit`, `CollectMemoryReport` | **Yes** | refused from a content process (6) |
| `Clone` | No | names two web views, not an origin: copies the session storage of one into the other. Follow-up F1 |

### 5.3 IndexedDB: `IndexedDBThreadMsg` (5) and `SyncOperation` (17), through the gate of `indexed-db`

| Message | Checked | By |
| --- | --- | --- |
| `Sync` with `GetDatabases`, `UpgradeVersion`, `GetObjectStore`, `Commit`, `Abort`, `UpgradeTransactionFinished`, `RequestHandled`, `CreateTransaction`, `TxnMaybeCommit`, `TransactionFinished`, `CloseDatabase`, `Version`, `NotifyEndOfVersionChange` | **Yes** | the origin (2) |
| `Sync` with `OpenDatabase`, `DeleteDatabase`, `AbortPendingUpgrades` | **Yes** | the origin (2) and the bottle (3) |
| `Async`, `AsyncSchemaOperation`, `EngineTxnBatchComplete` | **Yes** | the origin (2) |
| `Sync` with `Exit`, and `CollectMemoryReport` | **Yes** | refused from a content process (6) |

### 5.4 Client storage: `ClientStorageThreadMessage` (7), through the gate of `client-storage`

| Message | Checked | By |
| --- | --- | --- |
| `ObtainBottleMap`, `Persisted`, `Persist`, `Estimate` | **Yes** | the origin (2); the answer to `ObtainBottleMap` is what grants a bottle (3) |
| `CreateDatabase`, `DeleteDatabase` | **Yes** | the bottle (3) |
| `Exit` | **Yes** | refused from a content process (6) |

### 5.5 The Cache API: `CacheStorageThreadMessage` (6), through the gate of `cache-storage`

| Message | Checked | By |
| --- | --- | --- |
| `HasCache`, `OpenCache`, `DeleteCache` | **Yes** | the origin (2) and the bottle (3) |
| `Keys`, `CacheNames` | **Yes** | the origin (2) |
| `Exit` | **Yes** | refused from a content process (6) |

### 5.6 The embedder: `EmbedderMsg` (31), through `ScriptToEmbedderChan::new_checked`

| Message | Checked | By |
| --- | --- | --- |
| `GetClipboardText` | **Yes** | a user action in the last 5 seconds (5); for `ClipboardReader::Page(source)`, a document of a site that the process holds (11). **`ClipboardReader::Person` is believed** (see check 5 and F3) |
| `RequestPermission` | **Yes** | the document that asks (`PermissionSource`) is of a site that the process holds (11). The feature, the `is_frame` flag and the web view are the process's to say |
| `Status`, `ChangePageTitle`, `MoveTo`, `ResizeTo`, `ShowSimpleDialog`, `AllowProtocolHandlerRequest`, `AllowUnload`, `ClearClipboard`, `SetClipboardText`, `SetCursor`, `SetFavicon`, `GetWindowRect`, `GetScreenMetrics`, `NotifyFullscreenStateChanged`, `NotifyLoadStatusChanged`, `GetSelectedBluetoothDevice`, `RequestGeolocationPosition`, `StartGeolocationWatch`, `StopGeolocationWatch`, `OnDevtoolsStarted`, `RequestDevtoolsConnection`, `PlayGamepadHapticEffect`, `StopGamepadHapticEffect`, `ShowNotification`, `ShowConsoleApiMessage`, `ShowEmbedderControl`, `HideEmbedderControl`, `InputEventsHandled`, `AccessibilityTreeUpdate` (29) | No | passed on as before. This rule has a wildcard arm. The ones that a page's script can cause and that do something that the user did not ask for are the first of follow-up F3: `SetClipboardText`, `ClearClipboard` (since #334 the page's script checks for a user action before it writes, but in the content process, so a process that has been taken over writes to the clipboard when it likes), `ShowSimpleDialog`, `ShowNotification`, `RequestGeolocationPosition`, `StartGeolocationWatch`, `MoveTo`, `ResizeTo`, `AllowProtocolHandlerRequest` |

### 5.7 The constellation: `ScriptToConstellationMessage` (67) — **one checked (`ConnectSharedWorker`, by the origin it names: check 10), the rest not**

`ConnectSharedWorker`, `ServiceWorkerStateUpdateDone`, `ServiceWorkerAlgorithm`, `CompleteMessagePortTransfer`, `MessagePortTransferResult`, `NewMessagePort`, `NewMessagePortRouter`, `RemoveMessagePortRouter`, `RerouteMessagePort`, `MessagePortShipped`, `EntanglePorts`, `DisentanglePorts`, `NewBroadcastChannelRouter`, `RemoveBroadcastChannelRouter`, `NewBroadcastChannelNameInRouter`, `RemoveBroadcastChannelNameInRouter`, `ScheduleBroadcast`, `RegisterInterest`, `UnregisterInterest`, `BroadcastStorageEvent`, `ChangeRunningAnimationsState`, `RegisterWorkerAnimationFrameProvider`, `UnregisterWorkerAnimationFrameProvider`, `ChangeWorkerAnimationFrameProviderState`, `CreateCanvasPaintThread`, `FocusAncestorBrowsingContextsForFocusingSteps`, `FocusRemoteBrowsingContext`, `GetTopForBrowsingContext`, `GetBrowsingContextInfo`, `GetChildBrowsingContextCount`, `GetChildBrowsingContextId`, `GetDocumentOrigin`, `IsCurrentlyFullyActive`, `GetDocumentOriginDetails`, `LoadFinished`, `LoadUrl`, `AbortLoadUrl`, `PostMessage`, `NavigatedToFragment`, `TraverseHistory`, `PushHistoryState`, `ReplaceHistoryState`, `JointSessionHistoryLength`, `RemoveIFrame`, `ScriptLoadedURLInIFrame`, `ScriptNewIFrame`, `CreateAuxiliaryWebView`, `ActivateDocument`, `SetFinalUrl`, `LogEntry`, `DiscardDocument`, `DiscardTopLevelBrowsingContext`, `PipelineExited`, `ForwardDOMMessage`, `MediaSessionEvent`, `RequestAdapter`, `GetWebGPUChan`, `TitleChanged`, `IFrameSizes`, `ReportMemory`, `FinishJavaScriptEvaluation`, `ForwardKeyboardScroll`, `RespondToScreenshotReadinessRequest`, `TriggerGarbageCollection`, `AcquireWakeLock`, `ReleaseWakeLock`, `AddTupleToUpgradeInsecureNavigationsSet`

A content process sends these on one channel that every process shares the sending end of, with the pipeline that it says it is. The constellation believes the pipeline. A process can say that it is another pipeline, ask for the origin of a browsing context that is not its own (`GetDocumentOrigin`, `GetDocumentOriginDetails`, `GetBrowsingContextInfo`, `GetTopForBrowsingContext`), post a message to one (`PostMessage`), load an address in one (`LoadUrl`), or create web views (`CreateAuxiliaryWebView`). This is the largest gap that is left: follow-up F4.

### 5.8 What else a content process holds the sending end of — **none checked**

| Channel | Messages | Notes |
| --- | --- | --- |
| Fonts, `SystemFontServiceMessage` (9) | `GetFontTemplates`, `GetFontInstance`, `GetFontData`, `PrefetchFontKeys`, `GetFontKey`, `GetFontInstanceKey`, `CollectMemoryReport`, `Exit`, `Ping` | Fonts are asked for by name and by key. Data of the system's fonts is public to a page by design, but the keys are a counter of the first process. Follow-up F5 |
| Painting, `PaintMessage` through `CrossProcessPaintApi` (23) | `ChangeRunningAnimationsState`, `SetFrameTreeForWebView`, `SetThrottled`, `NewWebRenderFrameReady`, `PipelineExited`, `SendInitialTransaction`, `ScrollNodeByDelta`, `ScrollViewportByDelta`, `UpdateEpoch`, `SendDisplayList`, `GenerateFrame`, `GenerateImageKey`, `GenerateImageKeysForPipeline`, `UpdateImages`, `DelayNewFrameForCanvas`, `GenerateFontKeys`, `AddFont`, `AddSystemFont`, `AddFontInstance`, `RemoveFonts`, `CollectMemoryReport`, `Viewport`, `ScreenshotReadinessReponse` | **The one to put first.** `SendDisplayList`, `UpdateImages` and the others name a pipeline, a web view and an image key by number. A process can draw into another page's display list. Follow-up F4 |
| WebGL, `WebGLMsg` (10), and `WebGLCommand` (227 commands, all of them in `WebGLMsg::WebGLCommand`) | `CreateContext`, `SetImageKey`, `ResizeContext`, `RemoveContext`, `WebGLCommand`, `WebXRCommand`, `SwapBuffers`, `FinishedRenderingToContext`, `ClearPainterResources`, `Exit` | Context identifiers. A process can use another's context. Follow-up F6 |
| WebGPU, `WebGPURequest` (67) | `SetImageKey`, `BufferMapAsync`, `CommandEncoderCommand`, `CopyExternalImageToTexture`, `CreateBindGroup`, `CreateBindGroupLayout`, `CreateBuffer`, `CreateCommandEncoder`, `CreateComputePipeline`, `CreatePipelineLayout`, `CreateRenderPipeline`, `CreateSampler`, `CreateShaderModule`, `CreateContext`, `Present`, `GetImage`, `ValidateTextureDescriptor`, `DestroyContext`, `CreateTexture`, `CreateTextureView`, `DestroyBuffer`, `DestroyDevice`, `DestroyTexture`, `DropTexture`, `DropAdapter`, `DropDevice`, `DropBuffer`, `DropPipelineLayout`, `DropComputePipeline`, `DropRenderPipeline`, `DropBindGroup`, `DropBindGroupLayout`, `DropCommandEncoder`, `DropCommandBuffer`, `DropTextureView`, `DropSampler`, `DropShaderModule`, `DropRenderBundle`, `DropQuerySet`, `DropComputePass`, `DropRenderPass`, `Exit`, `RequestAdapter`, `RequestDevice`, `ComputePassCommand`, `RenderPassCommand`, `Submit`, `UnmapBuffer`, `WriteBuffer`, `WriteTexture`, `QueueOnSubmittedWorkDone`, `PushErrorScope`, `DispatchError`, `PopErrorScope`, `ComputeGetBindGroupLayout`, `RenderGetBindGroupLayout`, `CreateQuerySet`, `CreatePlanarTexture`, `UpdatePlanarTexture`, `DropPlanarTexture`, `ImportExternalTexture`, `DestroyExternalTexture`, `DropExternalTexture`, `DestroyQuerySet`, `CreateRenderBundleEncoder`, `RenderBundleEncoderCommand`, `DropRenderBundleEncoder` | The same. Follow-up F6 |
| Canvas, `ConstellationCanvasMsg` (3) | `Create`, `CollectMemoryReport`, `Exit` | Follow-up F6 |
| Media players' GL context, `GLPlayerMsg` (5) | `RegisterPlayer`, `UnregisterPlayer`, `Lock`, `Unlock`, `Exit` | Follow-up F6 |
| Bluetooth, `BluetoothRequest` (14), only when built with `bluetooth` | `RequestDevice`, `GATTServerConnect`, `GATTServerDisconnect`, `GetGATTChildren`, `ReadValue`, `WriteValue`, `EnableNotification`, `WatchAdvertisements`, `SetRepresentedToNull`, `IsRepresentedDeviceNull`, `GetAvailability`, `MatchesFilter`, `Test`, `Exit` | Not in the builds of this project. Follow-up F7 |
| Developer tools, `ScriptToDevtoolsControlMsg` (15), only with `devtools` and a started server | `NewGlobal`, `Navigate`, `ConsoleAPI`, `ClearConsole`, `FramerateTick`, `ReportCSSError`, `ReportPageError`, `TitleChanged`, `CreateSourceActor`, `UpdateSourceContent`, `DomMutation`, `DebuggerPause`, `CreateFrameActor`, `CreateObjectActor`, `CreateEnvironmentActor` | Not in the builds of this project. Follow-up F7 |
| Profilers, `ProfilerMsg` of `mem` (4) and `time` (5); the hang monitor, `HangAlert` (2) | `RegisterReporter`, `UnregisterReporter`, `Exit`, `Report`; `Time`, `Get`, `Print`, `BlockedLayoutQuery`, `Exit`; `Transient`, `Permanent` | `Exit` of a profiler is a message that a content process should not be able to send. Follow-up F8 |
| New pipeline namespaces, `PipelineNamespaceRequest` (1) | the request for a number | A process asks for as many as it likes. Follow-up F8 |
| Messages inside messages | ports, broadcast channels, workers | A message that carries a sender (a message port, a worker's channel, a callback for a response) gives the process a channel to whatever the first process put at the other end of it. Those are made by the first process for the process that asks. Not examined: follow-up F9 |

### 5.9 Worker processes

When the engine runs in several processes, the manager of the shared workers of an origin and the manager of the service workers of an origin are processes of their own (`SharedWorkerUnprivilegedContent`, `ServiceWorkerUnprivilegedContent`). They run script that a page's origin supplied. They were first given the same ungated `ResourceThreads` (and, for shared workers, `StorageThreads`) as every process shared, so that a shared worker could ask for another site's cookies and storage as a page once could. Now:

| Process | What it is given | What its record holds | What is checked |
| --- | --- | --- | --- |
| Shared worker manager, one for each origin and private-browsing state (`Constellation::shared_worker_threads`) | The network and the four storage channels, through gates (`admit_worker`, `admit_storage_threads`). The same ones go into the `init` of every worker that connects to that manager. | The site of the workers' origin, and no other. No `file:` page. | Checks 1 to 4 and 6 to 9, by the rules of a page's process; the request for the manager was checked by 10 (the requester holds the origin's site) |
| Service worker manager, one for each origin (`Constellation::service_worker_resource_threads`) | The network, through a gate. | The site of the manager's origin. No `file:` page. | The same rules; check 9 is the one that is its own: the manager's `NetworkMediator` names the origin it was started for |

Things this does not cover, and what is true of them:

- A **dedicated worker** runs in the process of the page that made it, with that page's channels and record.
- The **worker globals of a service worker** are made with the `ResourceThreads` and `StorageThreads` of the page that registers the worker (`WorkerGlobalScopeInit`, filled in the page's process). They are that page's gated channels, so the page's record applies to them, and a worker of one site registered by a page of that site holds the same site. They are not the manager's own.
- A worker's **embedder channel** is the one of the page's process that made it, so the clipboard rule (check 5) applies with *that* process's last user action. A worker manager has no channel to the embedder of its own.
- `script_to_constellation_chan` is the shared sender for every process (gap F4), for a worker as for a page.
- An **opaque origin** has no site: the manager holds nothing, so it is refused the cookies of every address that has a site. A **`file:` page** has an opaque origin, and a shared worker needs a same-origin page; a worker manager never holds a `file:` page, so its requests for `file:` addresses are refused.
- **What was run.** The smoke test starts a real shared worker manager process and shows that a request for a `file:` address from the worker is refused under the manager's name (`SharedWorkerManager(<origin>)`), and that the worker goes on (default and `--sandbox` runs). `rules.rs` has a test that a worker record refuses the cookies and the storage of another site, through the channels that `admit_worker` makes, and a test for check 9. **Service workers are off by default** (`dom_serviceworker_enabled`), so no engine test starts a service worker manager; its wiring in `constellation.rs` is a call that was read and compiled, and has no test of its own. This is part of follow-up F11.

## 6. What is left

These are the follow-ups. The ticket asks that the unchecked messages are filed as follow-ups. Issues and tickets are not made from this work, so they are listed here and in the pull request, for the orchestrator to file.

| | What | Why it matters |
| --- | --- | --- |
| F1 | Check the identifiers: `Cancel`, `SetResponseBackpressure`, `RemoveCookieListener`, `*HistoryState`, `Clone` of web storage. The record would hold the requests, the listeners and the web views that the process was given. | A process can cancel the loads of another, or read and change what it saved in the history. |
| F2 | The file manager: what a process may do with a file token and a blob, and the file picker's answer. | Tokens are the only thing that stops a page reading a file that it did not choose. Related: `process-other-files.md`. |
| F3 | The embedder: the 29 messages that are passed on, one by one. Writing to the clipboard, dialogs, notifications and the geolocation first; and **what a process may say about itself in the two that are checked**: `ClipboardReader::Person` (the process says that the person reads, and the window then does not ask, so check 5's 5 seconds are all that bound it), and in `RequestPermission` the feature, `is_frame` and the web view. The first process cannot tell a read that the person caused from one that a page did. | The embedder is the user's window. |
| F4 | The constellation and painting: the pipeline that a message names must be one that the process holds. The record would hold the pipelines. | The largest gap: a process can speak for another's page. |
| F5 | The font service. | Smaller: the keys are a counter. |
| F6 | WebGL, WebGPU, canvas and media: the contexts that a process may name. | A process can use another's GPU resources. |
| F7 | Bluetooth and developer tools, if they are ever built in. | Not in the builds of this project. |
| F8 | Profilers, the hang monitor and the namespace request: `Exit` and the number of requests. The gate of the client-storage channel starts one thread for each `ObtainBottleMap` that a process asks for, with no limit: a process can start as many threads of the first process as it likes. | A process can stop a profiler of the first process, exhaust the namespaces or the threads of the first process. |
| F9 | Senders that arrive inside messages (ports, workers, callbacks). | A channel that the first process made and gave to the process is as good as the first process's own. |
| F10 | `ScriptToConstellationMessage::SetFinalUrl` (a process says that its page was redirected) is believed by the constellation for the page's address. The sites that a process holds are not taken from it: only from the network's answer. | The address that the constellation shows for a page is the process's to say. |
| F11 | Workers, what is left after section 5.9: (a) the service worker manager's wiring has no engine test, because service workers are off by default; (b) a worker's embedder channel and `script_to_constellation_chan` are the page's and the shared sender (F4), not the worker manager's own; (c) the worker globals of a service worker use the registering page's channels, not their manager's; (d) a dedicated worker shares the record of its page, as it should, and is not checked apart. | A worker is as trusted as the page that started it, no more. |
| F12 | The clipboard window is 5 seconds from any forwarded input event, not from the event that causes the read. A page that reads the clipboard in a timer 4 seconds after a click is allowed. A closer match is the HTML standard's transient activation, which is per document and consumed by use. | The check is a floor, not the standard's. |
| F13 | `docs/design/process-split.md` section 8, the audit: this design is an input to it. | |
| F14 | **A process can hold any site by a redirect** (section 3, "What check 8 does not do"). `observe_navigation` believes the answer of the network to a navigation that the process started, and the process chose the address. The constellation should name the address of each navigation (it already knows the address of every page that it puts into a process), and the gate should pass on only a navigation to an address that the constellation named, or to one that a redirect from such an address led to. | Without it checks 1, 2, 7 and 8 stop a page that asks for another site's data without a redirect, and nothing else. |
| F15 | **Credentialed cross-site reads are open** (section 3, "What is open"). A `no-cors` request with credentials `include` to any site carries that site's cookies, `HttpOnly` ones too, and the body and the unfiltered headers come back to the process. The network should withhold the body and the `unsafe_` metadata of an opaque answer from a content process (or apply ORB). | A taken-over process reads any site that the user is logged in to, with no redirect and no check refusing it. The largest hole that the checks leave in the network. |
| F16 | **WebDriver's cookie commands, in several processes.** Check 1 refuses the `HTTP` source from a content process, check 6 refuses `DeleteCookie`, and WebDriver's cookie handlers (`webdriver_handlers.rs`) send both. With content processes, WebDriver's get, add and delete of cookies therefore do not see or set `HttpOnly` ones, and its delete of a cookie by name does nothing at all (the refusal is logged). They should go to the first process, as `site_data_manager.rs` does for the embedder. | WebDriver in several processes is less than WebDriver in one. |

## 7. Not done and why

- **Cross-process confinement is separate.** A process that can open files, start programs or make sockets does not need to ask the first process. That is the lockdown of #92 and #272.
- **Thread mode.** In one process nothing crosses a boundary and nothing is checked; nothing changes.
- **Which gate thread.** Each content process has five threads in the first process (`Gate:resource`, `Gate:web-storage`, `Gate:indexed-db`, `Gate:client-storage`, `Gate:cache-storage`) and one more for each bottle that it asks for, without a limit (F8). A shared worker manager has the same five, and a service worker manager has `Gate:resource`. They end with the process (the record's `close`, and every sender of the gate dropped). Every message of a content process to the network or to storage now takes one more hop, through its gate.
