<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The first process checks what a content process asks for

- **Status:** proposed; it becomes the design when its pull request is merged
- **Date:** 12 December 2026; checks 8 and 12 and section 3 changed on 17 December 2026 by [#395](https://github.com/Preckster/project-sisu/issues/395) (F14 and F15 of section 6); checks 13 to 18 and sections 5.7 and 5.7a changed the same day by [#396](https://github.com/Preckster/project-sisu/issues/396) (F4 and F10)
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
| The constellation and painting (#396) | `src/constellation.rs`, `src/paint.rs`; `components/constellation/process_pages.rs`; `components/shared/paint/lib.rs` | A content process's channel to the constellation is a gate of its own (`admit_script_to_constellation`), and its way to painting is a callback of its own (`CrossProcessPaintApi::new_checked`, as for the embedder). The record holds the **pipelines** that the constellation put into the process (`Pipeline::spawn`, before the pipeline is sent; dropped with `Drop for Pipeline`, and remembered for a while after, because the process has not heard that the page is closed). `constellation::check` and `paint::check` have no wildcard arm. What a message names of the pages of *other* processes is `constellation::named`, which the constellation checks against its own state (`Constellation::named_pages_are_the_senders`). |
| The glue | `components/constellation/event_loop.rs`, `constellation.rs`, `constellation_webview.rs` | `EventLoop::spawn` makes the record and the channels when the engine runs in several processes (`opts::multiprocess`); `hold_url` records the site of every page that the constellation puts into a process; `note_user_action` records that the user has done something to it; `shared_worker_threads` and `service_worker_resource_threads` admit the processes of worker managers (section 5.9). In one process there is no gate: nothing crosses a process boundary. |

**Which sites a process holds, and which addresses it may navigate to.** The constellation adds the registrable domain of a page's address (`ServoUrl::registered_domain_name`, the one that decides which pages share a process) before it sends the pipeline to the process (a page in an iframe is a pipeline too, so it is held the same way). It also **names** that address (`ProcessRecord::hold_url`): the process may navigate to it, and to no other address (check 8). The gate for the network watches the answer to a navigation that it passes on (`resource::note_answer`), the address of the response (`final_url`) and the one that a redirect leads to (`location_url`), and from then on the process holds the site of each, and may follow a redirect to the second (`ProcessRecord::hold_answer`). The process does not choose an address of its own for a navigation, so what it is led to is the network's answer to an address that the constellation chose, and not the process's say-so. Section 3 says what that closes and what it does not.

**Workers.** A shared worker's manager and a service worker's manager are processes of their own, which run page script. They are admitted as well (`admit_worker`, `admit_storage_threads`): each gets channels of its own and a record that holds the site of the origin that the first process started it for, and no other. Section 5.9 says what that covers.

**The user's last action.** When the constellation forwards an input event of the user to a pipeline (`EditingAction`, `Ime`, `Keyboard`, `MouseButton`, `Touch`; not mouse moves, wheel or gamepads, which a page can be sent without the user doing anything deliberate) it notes the time on the process's record. `USER_ACTION_WINDOW` is 5 seconds.

**A refusal** is a line on standard error of the first process, `preck-broker: content process <id>: refused <channel>::<message>: <why>`, and a count (`ProcessRecord::refused`). At most `MOST_REFUSALS_LOGGED` (100) lines are written for a process, so that a page cannot fill the log; the count goes on. A request that waits for an answer gets one: a network error that begins `refused by the broker`, an empty cookie string, an empty storage, an error for the clipboard. A message that nothing waits for is dropped.

## 3. The checks

| # | Check | The rule | Test, in `preck/broker/tests/rules.rs`; the end-to-end case is in `asks.rs` |
| --- | --- | --- | --- |
| 1 | **Cookies.** A process may ask for, set and listen to the cookies of an address only if it holds the address's site, **and only as a script does**: a cookie message whose source is `HTTP` is refused even for a site that the process holds, because that source is the only one that reads and sets `HttpOnly` cookies. `DeleteCookie` is not here but in check 6: it has no source, and the network deletes a cookie of that name whatever it is, an `HttpOnly` one too, so a process that could send it for its own site could delete the site's session cookie and set one of its own in its place (session fixation). | `resource::cookies_of`, `resource::cookie_source` | `check_1_cookies_of_a_site_that_the_process_does_not_hold_are_refused`, `check_1_a_content_process_cannot_read_or_set_an_httponly_cookie_of_a_site_it_holds` |
| 2 | **Storage.** A process may ask for the web storage, IndexedDB, client storage and cache storage of an origin only if it holds the origin's site. | `storage::storage_of` | `check_2_storage_of_an_origin_that_the_process_does_not_hold_is_refused` |
| 3 | **Bottles.** The client-storage thread names what it stores by a number. A process may name a bottle only if the first process gave it that one, in the answer to a request for an origin that it holds. The answer's sender is replaced by the process's own gate, so that the bottle cannot be used on the shared channel. | `storage::bottle_of`, `storage::interpose` | `check_3_a_bottle_that_the_first_process_did_not_give_is_refused` |
| 4 | **`file:`.** A request for a `file:` address is passed on only for a process that holds a `file:` page. Every address of the request counts, `url` and each one of its `url_list` (see check 8). | `resource::file_request` | `check_4_a_file_request_from_a_page_that_is_not_a_file_page_is_refused` |
| 5 | **The clipboard.** A read of the clipboard is passed on only within 5 seconds of an input event that the constellation forwarded to the process. **That is all that is checked of a read that says the reader is `ClipboardReader::Person`**: the process names the reader itself, and for the person the window does not ask (`preck/shell/src/engine.rs`), so a process that has been taken over says `Person` and gets the text, in any 5 seconds that follow an input event. The first process believes it (F3, F12). A read for a page is also check 11. | `embedder::clipboard_read` | `check_5_the_clipboard_is_read_only_after_a_user_action` |
| 6 | **What is the first process's own.** A message that only the first process sends (reading all cookies, clearing the cache, `Exit`, memory reports, the cookies of the embedder, and `DeleteCookie`, which only WebDriver sends: F16) is refused from a content process. | `first_process_only` in each rule | `check_6_what_only_the_first_process_sends_is_refused_from_a_content_process`, `check_6_a_content_process_cannot_delete_a_cookie_even_of_a_site_it_holds` |
| 7 | **On whose behalf.** A request is made *for* an origin: the `Origin` header, the checks of CORS (an answer that a server allows to one origin is readable by a process that says it is that origin) and whether the request is same-site follow from it. It does **not** choose the cookies (see "What is open", below). A request names the origin of its client too. A process may make a request only for an origin whose site it holds (an IP address is a site of its own), a request whose origin is its client's must name a client, and the origin of a client must be an origin, never "the client's" (whatever the request's own origin says): the network panics on either. An opaque origin names no site. | `resource::made_for_a_held_origin` | `check_7_a_request_made_for_an_origin_that_the_process_does_not_hold_is_refused` |
| 8 | **Navigation.** A request that loads a page into the process (mode `Navigate`) is passed on only for an address that the constellation **named** (when it put a page at that address into the process) or that the network's answer to such a navigation named (the address of a response, and the one a redirect leads to). Not a page of a site that the process holds, as before #395: a process that holds one site named no address of its own, and a server of its own that redirects anywhere is not a way to another site. A redirect that the process follows itself (`FetchRedirect`; script follows redirects of a navigation, `RedirectMode::Manual`) is passed on only for a navigation, to an address that an answer of the network led to. Every address of the request counts, `url` and each one of its `url_list` (the network fetches the **last** of the list, and `url` only if the list is empty; a rule that looked at `url` alone was passed by a request whose `url` was named and whose list was not). An answer that leads to a `file:` address, or to any address that is not `http` or `https`, gives the process no `file:` page and no address to follow. | `resource::navigation_to_a_named_address`, `resource::redirect_that_the_network_answered`, `ProcessRecord::hold_answer` | `check_8_a_navigation_to_a_page_that_the_first_process_did_not_put_there_is_refused`, `check_8_a_redirect_is_followed_only_if_the_network_answered_a_navigation_with_it`, `check_8_a_redirect_that_the_process_chose_leaves_it_without_the_other_sites_cookies_and_storage`, `check_8_a_redirect_to_a_file_address_gives_no_file_page` |
| 9 | **The mediator.** A service worker's manager tells the network which origin's requests it answers (`NetworkMediator`). A process may name only an origin whose site it holds. | `resource::mediator_for_a_held_origin` | `check_9_a_mediator_for_an_origin_that_the_process_does_not_hold_is_refused` |
| 10 | **The origin of a shared worker.** A process asks the constellation for the shared workers of an origin that it names itself (`ConnectSharedWorker`), and the manager that the constellation starts holds that origin's site. A process may ask only for an origin whose site it holds. A refused request starts no manager and is answered with an error. The pipeline that the message says it is sent for is check 13's since #396, so this holds as far as that does. | `worker_origin` and `may_start_worker` in `src/admit.rs`; `EventLoop::may_start_worker_of` | `check_10_a_shared_worker_of_an_origin_that_the_requester_does_not_hold_is_not_started` |
| 11 | **The document that asks.** Since #334 a content process names the document that asks for the clipboard (`ClipboardReader::Page(source)`) and the document that asks for a permission (`RequestPermission`, with a `PermissionSource`) by its origin, as text, and the window looks the person's stored answer up by that text ("Always allow" for a site). A process may name only an origin whose site it holds, written as the web writes it (scheme, host and port, with no path, no capitals and no default port); an opaque origin, `null`, names no site and passes. Text that is not an origin (an address with a path, `a@b`) is refused: the window might read it as another origin than the check did. A refused read is answered with an error, and a refused request with `NotNow`, so that the document remembers nothing. A request for a permission has no window of time: only a read has check 5's. | `embedder::document_that_asks`, `ProcessRecord::holds_site_of_serialised_origin` | `check_11_a_document_of_another_site_cannot_ask_for_the_clipboard_or_a_permission`, `an_origin_as_text_is_held_through_its_site_and_only_in_its_own_form` (unit test of `src/record.rs`) |
| 12 | **Opaque response blocking (ORB).** A `no-cors` request to another site carries that site's cookies, and its answer is opaque: no page's script can read it, and the network sent the whole of it to the process anyway. Now the answer to a `no-cors` request goes through a filter of the first process (`orb::OpaqueResponseBlocking`) that follows ORB, the specification that replaces Chromium's CORB (<https://github.com/annevk/orb>, being upstreamed as whatwg/fetch#1442): an opaque answer is let through if its type is JavaScript, CSS or SVG, or if its first 1024 bytes sniff as an image, audio or video; it is blocked if its type is HTML, JSON or XML (with `nosniff`, or by its bytes), a type that is never sniffed (PDF, archives, `text/event-stream`, and others), or if it has an error status; and **it is replaced by a network error** that has no body, no headers and no length. **Where this follows the specification and where not is in section 3.** The `Set-Cookie` and `Set-Cookie2` headers are taken out of an answer that is let through. Answers that the network does not call opaque (same-origin, CORS-allowed, navigations) are not touched. | `orb::judge`, `orb::OpaqueResponseBlocking`, `resource::watch` | `check_12_a_cookie_bearing_cross_site_answer_that_is_opaque_reaches_the_process_as_nothing` and the unit tests of `src/orb.rs`; the end-to-end case is in `asks.rs`, the engine's in the smoke test |
| 13 | **The page that a message is for (#396, F4).** A message of a content process to the constellation names the web view and the pipeline that it speaks for. The constellation used to believe it. Now the pair must be one that the constellation put into this process (`Pipeline::spawn` records it before it sends the pipeline), or a number that the process made for an iframe of a page that it holds (the process's own **namespace**: the constellation gives each process one, and no other process has it), in a web view that it holds; or a page that the constellation closed lately (the process has not heard). Nothing else: not another process's page, not a number in a namespace that is not its own, not its own page in another web view. The logger's `LogEntry` names no page and is not looked at. One message is made an exception that is not one: a page asks `GetBrowsingContextInfo` about its **parent**, which for an iframe of another site is in another process, and sends it for the parent's own pipeline (naming it and speaking for it in one). The gate sends it on for a page of the same web view that the process does hold (`about_a_page_of_another_process`), so that check 17 looks for the parent in the group of what the process really holds; for a web view that it holds no page of, it stays refused. | `constellation::check` (the first `if`), `ProcessRecord::holds_pipeline_of`, `made_by_process`, `release_pipeline` | `check_13_a_message_for_a_page_that_the_first_process_did_not_put_in_the_process_is_refused`, in `tests/pages.rs` |
| 14 | **The page that a message gives as the sender's own (#396, F4).** The page that a message names as *its own* is the sender's: the page that posts a message (`PostMessage::source`, whose origin the receiver reads as `event.origin`), a title, a media session, a service worker's page, the creator of a load (`LoadData::creator_pipeline_id`), the opener of a new window, the page of a forwarded message, the parent of a new iframe, and the web views that these are in (`TraverseHistory`, `CreateAuxiliaryWebView`). A new iframe's page and browsing context are numbers of the process's own namespace, and a new iframe is an `about:blank` one (the script then navigates it, and the constellation names the address of the navigation): the address of a page that it made is not for it to choose. | `constellation::own_pipeline`, `own_webview`, `load_data`, `iframe`; `ProcessRecord::made_pipeline`, `made_browsing_context` | `check_14_a_page_that_a_message_gives_as_the_senders_own_is_the_senders`, `check_14_an_iframe_is_made_by_its_parent_with_numbers_of_the_processs_own` |
| 15 | **An address or an origin that a message names (#396, F4).** What a page says when it changes its fragment or its history state, tells the pages of its origin that its storage changed, posts a message from, or names for a broadcast channel or a forwarded message, is of a site that the process holds. The address bar shows what a page says. The constellation already compared some origins with the address that it put the page at (`check_origin_against_pipeline`); this holds for the others, and for the address. | `constellation::address_of_a_held_site`, `origin_of_a_held_site` | `check_15_an_address_or_an_origin_that_a_message_names_is_of_a_site_the_process_holds` |
| 16 | **The final address of a page (#396, F10).** `SetFinalUrl` was believed for the address of a page (`Pipeline::url`), which the constellation uses for origins, for the sites that a process holds and for what it shows. Now it is passed on only if it is the address that the constellation put the page at, or one that the **network's answer to that page's navigation** named (the address of the response, and the one that a redirect leads to; noted by the gate of the network, `resource::note_answer`, for the pipeline named in the request). A fragment is not part of it. A process that says a page was redirected to an address that the network did not answer with is refused, and the page keeps the address that the constellation put it at. | `constellation::check` (the arm of `SetFinalUrl`), `ProcessRecord::may_be_final_url_of`, `hold_answer_for_pipeline`, `resource::note_answer` | `check_16_the_final_address_of_a_page_is_not_the_processs_to_say`, `check_16_the_networks_answer_to_a_navigation_is_where_a_page_was_redirected`, `check_16_an_answer_to_a_navigation_of_another_page_is_not_this_pages` |
| 17 | **The pages of other processes that a message names (#396, F4).** A page may reach another process's page by the web platform's rules and no other way: a parent, a child, an opener, a window that it opened, all in the same **browsing context group**. A message that names a pipeline (`GetBrowsingContextInfo`, `GetDocumentOrigin`, `GetDocumentOriginDetails`, `IsCurrentlyFullyActive`, `ForwardKeyboardScroll`, the old page of an iframe that is loaded into) or a browsing context (`GetTopForBrowsingContext`, `GetChildBrowsingContext*`, `FocusRemoteBrowsingContext`, `FocusAncestorBrowsingContexts…`, the target of `PostMessage`) must name one in the group of the web view that it is sent for. An iframe that a message removes or sizes (`RemoveIFrame`, `IFrameSizes`, and the iframe that is loaded into) is one that a page *of the sender's process* embeds. A message that closes the web view (`DiscardTopLevelBrowsingContext`) is the top-level page's: a child's process cannot close the tab. What the constellation does not know (it has closed) is not a refusal: the message then has no effect, as before. The constellation does this, not the gate, because only it knows the pages of other processes (`Pages`, implemented in `components/constellation/process_pages.rs`). | `constellation::named` (a table with no wildcard arm) and `check_named`; `Constellation::named_pages_are_the_senders` | `check_17_a_page_that_a_message_names_of_another_process_is_one_of_the_browsing_context_group`, `a_refused_query_is_answered_and_not_waited_for` |
| 18 | **What a content process says to painting (#396, F4).** A message to painting names a web view, a pipeline, a painter (the window's) or all of them. Each must be one of the process (its pages' web views and painters; a pipeline of its pages, or one that it made). A pipeline that painting is given as WebRender's two numbers is compared, not converted (the conversion panics for an index of 0, and a process can send one). Six of the 23 messages are the first process's own (`ChangeRunningAnimationsState`, `SetFrameTreeForWebView`, `SetThrottled`, `NewWebRenderFrameReady`, `CollectMemoryReport`, `ScreenshotReadinessReponse`) and are refused from a content process. | `paint::check` (no wildcard arm), `ProcessRecord::holds_numbered_pipeline_of`, `holds_painter`, `holds_webview` | `check_18_a_painting_message_names_only_the_pages_of_the_process` |

Checks 13 to 18 are tested in `tests/pages.rs`, one check to a test; the end-to-end case is in `asks.rs` (a real content process says, over the transport of the engine, what it holds and what it does not; the stand-ins for the constellation and for painting write down what reached them).

Checks 7 and 8 are not in the issue's list (check 8 was changed by #395, see above). They are here because checks 1 and 4 alone leave a door open: a request made for another site's origin, and a navigation to another site's address (a way to make a page of one site read another's). Check 9 is here because the manager of a service worker, which is a process of its own, sends a message with an origin in it. Check 10 is here because the origin of a shared worker is the requesting process's to say, and the manager's record would hold whatever it said. Check 12 is here because checks 1 and 7 refuse asking for another site's data by name and by claimed origin, and do not stop a request that names the other site's *address* and is made for the process's own origin. Check 11 is here because #334 moved the question "who reads?" and "who asks?" into the content process: it writes the document's origin into the message, and the window answers from what the person stored for that origin.

`asks.rs` is the one that matches the issue's sentences. It starts a real content process (`preck-process`, with the test program `preck-broker-test-child`) with the channels that the engine gives one, and has it ask for what it holds and for what it does not, over the same transport as the engine uses. It requires the answers that the child received, the messages that reached the stand-ins for the network and the storage threads (only the allowed ones), and the refusals that the record kept, with the line that each would log. That the line is written to standard error is shown by the smoke test below, not by `asks.rs`.

`rules.rs` also has a test that a worker's manager process is refused another site's cookies and storage (`a_worker_process_is_refused_the_cookies_and_storage_of_another_site`), through the channels that `admit_worker` makes.

The smoke test of `preck-headless` (`docs/headless.md`) does the same with the whole engine: a page served over HTTP asks for a `file:` address (it is refused, the line is in the log and the page goes on), a shared worker of an http origin asks for one (it is refused under the name of the worker's manager process, and the worker goes on), a page that a redirect leads to another site has its cookies and its storage, another site's image, script and style sheet load, and its JSON page asked for with `fetch` in mode `no-cors` is answered with a network error (check 12), and no page of the other checks is refused anything.

### What check 8 does, and does not do (F14, #395)

Before #395 check 8 refused a navigation to a site that the process did not hold, and `observe_navigation` made the process hold the site that a navigation's answer led to. The process chose the address of its navigation, so a process that held one site that it controlled could send a `Navigate` fetch to a server of its own that redirected to any site, and hold that site, its cookies, its web storage and its origin (checks 1, 2 and 7) from then on. The same was true of the redirect itself: the process follows a redirect by sending the answer back (`FetchRedirect`, with `ResponseInit::location_url`), which is the process's to write, and the network fetched whatever address it named, with that site's cookies. A request's address list (`url_list`) was another way round every rule that looked at `url`.

**Now:** the constellation names the address of every page that it puts into a process (it already knew it), and the gate passes on a navigation only to an address that was named, or that the network's answer to such a navigation led to. A process that starts a navigation to an address of its own is refused and answered with a network error; a redirect that the process made up is refused; the process is not given the site, and so is refused that site's cookies and storage, as it was before it asked. Tests: the first three of check 8 in the table above, and the end-to-end case in `asks.rs` (a content process that asks for a navigation to a page of its own site that nobody named, and for a redirect that no answer led to).

**What this does not close.** A page that the constellation sent to a process, by a link or by `location.href`, may still redirect: the address of a navigation that the *page's script* starts (`LoadUrl`) is named by the constellation as well, because the constellation cannot tell a page that was sent there by a person from one that was taken over (checks 13 and 14 of #396 make it the page's own pipeline that says so, and not any, but a page that is its own is still the process's to navigate). A taken-over process that holds one site, and has a server of its own, can still send `LoadUrl` for that server's address, and the redirect is then followed to any site, which the process then holds. The real fix is what Chromium does: the constellation, not the process, decides which process runs the page that a redirect led to, and a cross-site redirect starts the page in another process. That is a change of the constellation's choice of a process at the time of the redirect, and it is follow-up F17. Until then, a redirect of a page that the constellation sent to a process still gives that process the site that it leads to, which the web needs.

### Check 12 and what other browsers do (F15, #395)

A content process could read another site's pages, with that site's cookies, without any redirect: cookies are chosen by the *URL* of a request (the network's `cookies_for_url`), not by the origin that the request is made for. A `Fetch` of `http://other-site/…` made for the process's own origin, in mode `no-cors` with credentials `include`, passed checks 4, 7 and 8, carried the other site's cookies (`HttpOnly` ones too), and the answer's whole body and its unfiltered headers (`unsafe_` metadata) were sent to the process. In a page, script cannot read such an answer ("opaque"); the network has no opaque-response blocking, and a process that has been taken over reads it.

**What the other browsers do, and which one this follows.**

| | What it does | Where |
| --- | --- | --- |
| Chromium | CORB, replaced by ORB (Chrome Platform Status: "Opaque Response Blocking (ORB, aka CORB++)"; the error is `ERR_BLOCKED_BY_ORB`). The blocked answer is emptied in the network process, before it reaches a renderer, so that a renderer that has been taken over does not get it. | the network service, under site isolation |
| Firefox | ORB, in the **parent process** (`browser.opaqueResponseBlocking`, on by default on desktop): "opaque response is only allowed to enter the content process if it's a response for media (audio, image, video), CSS, or JavaScript". It also checks that a script is JavaScript (`browser.opaqueResponseBlocking.javascriptValidator`), and a second pref (`filterFetchResponse`) makes the parent empty the opaque answers of `fetch()` so that "data that would be filtered in a content process never actually reaches that content process". | the parent process, under Fission |
| This project | **ORB**, as specified in <https://github.com/annevk/orb>, in the first process, in the gate of the process that asked. It is the specification and not CORB, because ORB is what Chromium replaced CORB with and what Firefox runs, and because CORB fails open (it blocks only what its heuristics recognise) where ORB blocks by default. | the first process (`preck/broker/src/orb.rs`) |

The sources are the Chrome Platform Status entry for ORB and the comments of Firefox's `modules/libpref/init/StaticPrefList.yaml` (the preferences named above); the release numbers were not looked up. The answer is blocked **in the first process, not in the network crate**, so that the engine in one process (where nothing crosses a boundary) is as it was, and so that the change to Servo's files is no file of the network.

**Where it differs from the specification (the cost of each is the page that it breaks).**

- The last step, "if the body parses as JavaScript and does not parse as JSON, allow", is not run: there is no JavaScript parser in the first process. **An answer that reaches that step is blocked.** The specification allows a script that is served as `text/plain`, `application/octet-stream` or the like and that does not sniff as an image or as media; here it does not run in a content process. The specification parses the body, and Firefox's parent process runs a JavaScript validator; both load it. Follow-up F18.
- The request's "no-cors media request state" is not kept (the script of Servo does not set it), so every answer that sniffs as audio or video is taken to answer an initial request and is allowed. The specification blocks one that a later range request gets, which Servo never sends differently.
- The blocked answer is a network error. A page's `fetch(url, { mode: "no-cors" })` of such a page is rejected in several processes (the promise is resolved with an opaque response in one), which is what Chromium does with ORB (`ERR_BLOCKED_BY_ORB`); the smoke test shows it.
- The answer to a service worker's `fetch(url, { mode: "no-cors" })` that the worker hands on to a page as an opaque response is the same answer, so a service worker of a content process cannot proxy a cross-site HTML or JSON answer to a page. Service workers are off by default.
- `Set-Cookie` and `Set-Cookie2` are taken out of the headers of an answer that is allowed. A page's script never sees them, the network has stored the cookies already, and a process that has been taken over must not read the `HttpOnly` cookie that a site set in an answer to an image.

**What check 12 does not close.** The answers that ORB allows are the ones that other browsers' site isolation also gives to a renderer that has been taken over: an image, a script and a style sheet of another site, and an answer with no type that is not `nosniff` and has an ok status. A site that keeps secrets in these (a script with a token in it) must protect them with `Cross-Origin-Resource-Policy`, as the specification says. A WebSocket handshake with another site's cookies, and a `CorsMode` request for an origin that the process holds, are the page's own abilities (check 7). The request's `mode` is the process's to say: a request made as a navigation is check 8's, a request made `cors` is checked by the network against the server's answer, and a request made `no-cors` is check 12's; a request that the network answers as opaque is filtered whatever mode the process says, because the filter reads the network's word.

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
| Check 11, the permission only (the `RequestPermission` arm of `check` is `Ok(())`) | `check_11_…` | fails (the child's request in another site's name is answered `Allow`) |
| Check 11, the clipboard only (the `Page` arm of `GetClipboardText` is `Ok(())`) | `check_11_…` | fails (the child's read in another site's name gets the text) |
| Check 11, the form of the text: `holds_site_of_serialised_origin` does not compare the text with the serialisation | `check_11_…`, `an_origin_as_text_is_held_through_its_site_and_only_in_its_own_form` | passes: the child sends origins as the web writes them |
| Check 6, the network's `first_process_only` always allows | `check_6_what_only_the_first_process_sends_…`, `check_6_every_arm_that_only_the_first_process_sends_…` | fails |
| Check 6, the storage's `first_process_only` always allows | the same two | passes: the child sends none of them |
| Check 7, the origin of the request: `made_for_a_held_origin` does not refuse an origin it does not hold | `check_7_a_request_made_for_an_origin_…` | passes: the child makes no request for another origin |
| Check 7, the origin of the client: the client's origin is not looked at | `check_7_…` | passes (as above) |
| Check 7, `Origin::Client` without a client: not refused | `check_7_…` | passes (the child gives its requests an origin) |
| Check 7, a client whose own origin is `Origin::Client`: not refused (either shape: the request's origin is the client's, or its own) | `check_7_…` | passes (the child's requests have no such client) |
| Check 6, the `DeleteCookie` arm of `check` made `cookies_of` again (a site that is held is allowed) | `check_6_a_content_process_cannot_delete_a_cookie_even_of_a_site_it_holds`, `check_6_every_arm_that_only_the_first_process_sends_…`, `check_6_what_only_…` | passes: the child deletes no cookie of its own site |
| An IP-address origin has no site (`site_of_origin`) | `check_7_…`, `an_origin_with_an_ip_host_is_held_by_the_host` (unit test of `src/record.rs`) | passes |
| Check 8: `navigation_to_a_named_address` always allows (#395) | `check_8_a_navigation_to_a_page_…`, `check_8_a_redirect_is_followed_only_if_…`, `check_8_a_redirect_that_the_process_chose_…` | fails: the navigation to a page of its own site that it was not given gets through |
| Check 8, the redirect: `redirect_that_the_network_answered` always allows (#395) | `check_8_a_redirect_is_followed_only_if_…`, `check_8_a_redirect_that_the_process_chose_…`, `check_8_a_redirect_to_a_file_address_…` | fails: the redirect that the network did not answer with gets through |
| Check 8, the redirect: the request need not be a navigation (#395) | `check_8_a_redirect_is_followed_only_if_…` | passes: the child sends no redirect for another kind of request |
| Check 8 and check 4: `addresses` reads `url` and not the request's address list (#395) | `check_4_a_file_request_…`, `check_8_a_navigation_to_a_page_…` | passes: the child makes no request with a list |
| Check 4: `file_request` reads `url` only (#395) | `check_4_a_file_request_…` | passes (as above) |
| Check 8: the fragment is part of the address that is named (#395) | `check_8_a_navigation_to_a_page_…`, `a_navigation_is_for_a_named_address_…` (unit test of `src/record.rs`) | passes |
| The answers to a navigation are not watched (`note_answer` does nothing) | `check_8_a_redirect_that_the_process_chose_…` (the process is not given the site that the answer led to) | fails: the navigation to the site that the redirect led to is refused |
| The answers to a redirect that the process follows are not watched | `check_8_a_redirect_that_the_process_chose_…` (the further redirect) | passes |
| Check 8: `hold_answer` gives a `file:` page for a `file:` address (#395) | `check_8_a_redirect_to_a_file_address_gives_no_file_page`, `an_answer_that_is_not_http_gives_no_file_page_and_no_address` (unit test) | passes |
| Check 12: `orb::judge` always allows (#395) | `check_12_a_cookie_bearing_cross_site_answer_…`, 9 unit tests of `src/orb.rs` | fails: the JSON page of another site reaches the child |
| Check 12: `orb::judge` always blocks (#395) | `check_12_…`, 9 unit tests of `src/orb.rs` | fails: the image of another site does not |
| Check 12: the cookies that the other site set are not taken out of an allowed answer | `check_12_…`, `an_allowed_answer_is_passed_on_in_order_without_the_cookies_it_set` | fails: the child sees `Set-Cookie` in the headers of the image |
| Check 12: the bytes are not waited for (an answer is judged by its headers alone) | `check_12_…`, `the_bytes_are_waited_for_only_when_the_name_does_not_say`, 2 more unit tests | fails |
| Check 12: a safelisted type (JavaScript, CSS, SVG) is not allowed by its name | `script_style_and_svg_are_allowed_whatever_they_hold` and 2 more unit tests | passes: the child asks for no script |
| Check 12: `nosniff` is not read | `nosniff_turns_a_wrong_name_into_a_block`, `the_bytes_are_waited_for_…` | passes |
| Check 12: a type that is never sniffed is not blocked | `a_type_that_is_never_sniffed_is_blocked_…`, `the_bytes_are_waited_for_…` | passes |
| Check 12: an image is not recognised by its bytes | `check_12_…`, 4 unit tests | fails |
| Check 12: the end of the answer does not end the wait for 1024 bytes | `check_12_…`, `a_blocked_answer_is_a_network_error_…` | fails |
| Check 12: a `no-cors` request is not watched (`watch`) | `check_12_…` | fails |
| Check 9: `mediator_for_a_held_origin` always allows | `check_9_a_mediator_for_an_origin_…` | passes: the child sends no `NetworkMediator` |
| Check 10: `worker_origin` always allows | `check_10_a_shared_worker_of_an_origin_…` | passes: it is not a message of the channels that the child has |
| A worker's record holds nothing (`ProcessRecord::for_origin` does not hold the origin) | `a_worker_process_is_refused_the_cookies_…`, `check_1_a_content_process_cannot_read_…` (through its channel), `a_worker_manager_holds_the_site_of_its_origin_…` (unit test) | passes: it does not use `admit_worker` |

With nothing removed all pass: 24 unit tests (11 in `src/record.rs`, 13 in `src/orb.rs`), 3 in `arms.rs`, 1 in `asks.rs`, 19 in `rules.rs`. (Before #395: 8, 3, 1, 15.)

### 4.1a Checks 13 to 18 (#396)

Each piece was taken out alone (a script in the build container changes one place in the source, runs `cargo test -p preck-broker --no-fail-fast`, and puts the file back; the first run of it is listed with the one that was repeated). Every piece fails a test of its own check. `pages` is `tests/pages.rs`; `asks` is `tests/asks.rs` (a real content process).

| Piece taken out | Tests that fail |
| --- | --- |
| 13: the page that a message is for is not looked at | `check_13_…`, `a_refused_query_is_answered_…`, `asks` |
| 13: the web view of the page is not compared (`holds_pipeline_of`) | `check_13_…`, `check_18_…` |
| 13: a page that was closed is not remembered | `check_13_…` |
| 13: every number is the process's own (`made_by_process`) | `check_13_…`, both `check_14_…`, `check_18_…`, `asks` |
| 13: the placeholder web view of a worker's global is not accepted for its page | `check_13_…` |
| 13: the placeholder web view is accepted for any pipeline | `check_13_…` |
| 13: a page's question about its parent in another process is not made the process's own (`about_a_page_of_another_process`) | `check_13_a_page_asks_about_its_parent_…` (found by the smoke test: without it, a frame of another site crashes, see 4.3) |
| 14: `own_pipeline` always allows | both `check_14_…` |
| 14: `own_webview` always allows | `check_14_a_page_that_a_message_gives_…` |
| 14: the creator of a load is not looked at | `check_14_a_page_that_a_message_gives_…` |
| 14: the web view of an iframe, the number of a new page, the number of a new iframe, the address of a new iframe: each | `check_14_an_iframe_is_made_…` |
| 14: the page that posts a message is not looked at | `check_14_a_page_that_a_message_gives_…` |
| 14: the page of a forwarded message is not looked at | `check_14_a_page_that_a_message_gives_…` (a test was added for this arm after the first run, in which this piece survived) |
| 15: `address_of_a_held_site` always allows | `check_15_…` |
| 15: `origin_of_a_held_site` always allows | `check_15_…`, `check_14_a_page_that_…` |
| 15: the origin that a page posts from is not looked at | `check_14_a_page_that_…` |
| 16: `SetFinalUrl` is believed | `check_16_…` (three tests), `asks` |
| 16: the network's answers do not make an address final | the three `check_16_…` |
| 16: the answers are not noted for the page, in the record or by the gate (`note_answer`) | the `check_16_…` that need an answer |
| 16: an answer is noted for any page of the process, not the one that the request names | `check_16_an_answer_to_a_navigation_of_another_page_…` |
| 17: `check_named` never refuses | `check_17_…` |
| 17: a pipeline named by a message, the target of a `PostMessage`, the iframe that is removed, the closing of a web view, the old page of an iframe: each | `check_17_…` |
| 17: a refused query is not answered (its reply is dropped) | `a_refused_query_is_answered_and_not_waited_for`, `asks` (the first run of this piece held the reply and the test waited for ever; it drops it) |
| 18: a pipeline, a numbered pipeline, a web view, a painter: each looked at | `check_18_…` (`asks` for a pipeline and a painter) |
| 18: what only the first process sends to painting is passed on | `check_18_…` |
| 18: a numbered pipeline is made into one (index 0 panics) | `check_18_…` |

With nothing taken out: 24 unit tests, 3 in `arms.rs`, 1 in `asks.rs`, 19 in `rules.rs`, 11 in `pages.rs`.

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
| The answers to a navigation are not watched (`note_answer` does nothing) | 13 passed, 1 failed: *broker: a page that a redirect leads to another site has its cookies and storage*; the first process refuses the redirect (#395: the refusal is of `FetchRedirect`, which no answer led to) |
| Check 12 out (a `no-cors` request is not watched) (#395) | 13 passed, 1 failed: *broker: another site's image, script and style load; its opaque JSON does not reach the process* (the page says `json: opaque`, where it says `json: rejected` with the check) |
| Check 8 out (`navigation_to_a_named_address` always allows) (#395) | 14 passed, 0 failed: **no engine test shows it**. A page does not navigate to an address that nobody named; only a content process that has been taken over does, and that is what `check_8_…` and `asks.rs` do. The page's navigation, with its redirect, works with the check on and off |
| Check 4 (`file_request` always allows) | 11 passed, 1 failed: *broker: a file: request from an http page is refused, logged and answered* |
| Check 13: no number is the process's own (`made_by_process`) (#396) | 14 passed, 1 failed: *broker: a page with frames of its own site and of another says what it holds* (the load times out: `ScriptNewIFrame` was refused, `it made the new page (3,3), which is not a number of its own`) |
| Check 16: the network's answers are noted for no page (#396) | 13 passed, 2 failed: *a page that a redirect leads to another site…* (`SetFinalUrl` refused) and the frames page |
| Check 17: every iframe is refused (#396) | 14 passed, 1 failed: the frames page (`IFrameSizes` refused: `whose parent page is not in its process`) |
| Check 17: the closing of every web view is refused, the top-level page's too (#396) | 11 passed, 3 failed: the two `file:` checks and the redirect page (`DiscardTopLevelBrowsingContext` refused) |
| Check 14: a new iframe may not be made (#396) | 14 passed, 1 failed: the frames page |
| Check 18: a message to painting is refused, every one (#396) | every check that loads a page fails (`fetch.html`, `hello.html`, `layout.html`, …): nothing is painted. This shows that painting passes through the gate; what its rules refuse is shown by `check_18_…` |
| Check 13 refuses every message (#396) | the smoke test is killed: no page loads |
| Check 16 refuses every `SetFinalUrl` (#396) | 3 failed: the two `file:` checks and the redirect page |
| Check 17 refuses every message that names a page (#396) | 3 failed: the same three |
| The shared worker manager is given the ungated channels (`Constellation::shared_worker_threads` returns the shared ones) | 12 passed, 1 failed: *broker: a file: request from a shared worker is refused under its manager's name* |

With nothing removed: default 15 passed, `--single-process` 7 passed, `--sandbox` 17 passed (#396; before #395: 13, 7 and 15), and `./mach clippy --locked -- -- --deny warnings` on the whole workspace is clean. In the runs with several processes the refusal of the `file:` request is in servoshell's log as `preck-broker: content process ScriptEventLoopId(2): refused resource::Fetch: it asked for file:///preck-smoke-no-such-file, and it holds no file: page`, and that of the shared worker as `preck-broker: content process SharedWorkerManager(http://127.0.0.1:<port>): refused resource::Fetch: …`.

**What no run shows.** Check 10 is called by `connect_shared_worker` (`EventLoop::may_start_worker_of`), and the service worker manager's channels are made by `service_worker_resource_threads`. A page cannot be made to name another origin in the smoke test, and service workers are off by default, so neither call is run by an engine test: they were read and compiled. The rule that the first one calls is shown by `check_10_…`.

## 5. Every message that crosses the boundary

What a content process can send to the first process is what it holds the sending ends of (`InitialScriptState` in `components/shared/script/lib.rs`). **Checked** means that a rule above looks at the message and refuses it in some case; **by address** or **by origin** says what it looks at. **No** means that the message is passed on as it was before, which is the gap that is left.

### 5.1 The network: `CoreResourceMsg` (35 messages), through the gate of `resource`

| Message | Checked | By |
| --- | --- | --- |
| `Fetch`, `FetchRedirect` | **Yes** | `file:` address in the request's `url` or its list (4), the origin of the request and of its client (7), the address of a navigation, in `url` and the list, named by the constellation or by the network's answer (8), and for `FetchRedirect` the address that it follows, which the network's answer led to (8). The answer to a `no-cors` request (`Fetch`) is filtered (12) |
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

### 5.7 The constellation: `ScriptToConstellationMessage` (67) — **all of them go through the process's gate (checks 13 to 17)**

A content process's channel to the constellation is a gate of its own since #396 (`admit_script_to_constellation`). Every message passes `constellation::check` on the gate's thread (check 13, for the page that it is sent for, then the arm of the message) and `constellation::named` on the constellation's (check 17, for the pages of other processes that it names). Neither `match` has a wildcard arm: a new message does not compile until it is in this table. What a message names and which check looks at it:

| Message | What it names | Check |
| --- | --- | --- |
| `ConnectSharedWorker` | an origin | 10, by the constellation (`may_start_worker_of`) |
| `ServiceWorkerStateUpdateDone`, `MediaSessionEvent`, `TitleChanged` | a page, the sender's own | 14 |
| `LoadUrl` | the creator of the load, the sender's own | 14 |
| `ScriptNewIFrame` | the parent, the web view, a new page and a new browsing context of the process's own namespace, `about:blank` | 14 |
| `ScriptLoadedURLInIFrame` | the parent, the web view, a new page of the process's own namespace; the iframe (embedded by a page of the process), the old page (in the browsing context group) | 14, 17 |
| `CreateAuxiliaryWebView` | the opener page and web view, the creator of the load | 14 |
| `PostMessage` | the page that posts and its origin, the target browsing context | 14, 15, 17 |
| `TraverseHistory` | a web view, the sender's own | 14 |
| `ForwardDOMMessage` | the page, the origin and the scope of the message | 14, 15 |
| `NavigatedToFragment`, `PushHistoryState`, `ReplaceHistoryState`, `BroadcastStorageEvent` | an address | 15 |
| `NewBroadcastChannelRouter`, `RemoveBroadcastChannelRouter`, `NewBroadcastChannelNameInRouter`, `RemoveBroadcastChannelNameInRouter`, `ScheduleBroadcast` | an origin (the constellation compares it with the address that it put the page at, as it did before) | 15 |
| `SetFinalUrl` | the final address of the page | 16 |
| `GetBrowsingContextInfo`, `GetDocumentOrigin`, `GetDocumentOriginDetails`, `IsCurrentlyFullyActive`, `ForwardKeyboardScroll` | a page | 17 |
| `GetTopForBrowsingContext`, `GetChildBrowsingContextCount`, `GetChildBrowsingContextId`, `FocusRemoteBrowsingContext`, `FocusAncestorBrowsingContextsForFocusingSteps` | a browsing context | 17 |
| `RemoveIFrame`, `IFrameSizes` | an iframe, embedded by a page of the sender's process | 17 |
| `DiscardTopLevelBrowsingContext` | the web view, which only its top-level page closes | 17 |
| `ActivateDocument`, `DiscardDocument`, `PipelineExited`, `LoadFinished`, `AbortLoadUrl`, `JointSessionHistoryLength`, `RegisterInterest`, `UnregisterInterest`, `ChangeRunningAnimationsState`, `AddTupleToUpgradeInsecureNavigationsSet`, `RespondToScreenshotReadinessRequest`, `TriggerGarbageCollection`, `AcquireWakeLock`, `ReleaseWakeLock`, `ReportMemory`, `CreateCanvasPaintThread`, `RequestAdapter`, `GetWebGPUChan` | only the page that it is sent for | 13 |
| `LogEntry` | nothing (sent for placeholders by the logger) | none |
| `ServiceWorkerAlgorithm` | the storage key (an origin), which the constellation compares with the address that it put the page at (`check_origin_against_pipeline`), and which therefore counts for something now that the page is check 13's | 13 and the constellation's own |
| `FinishJavaScriptEvaluation` (an evaluation id), `CompleteMessagePortTransfer`, `MessagePortTransferResult`, `NewMessagePort`, `NewMessagePortRouter`, `RemoveMessagePortRouter`, `RerouteMessagePort`, `MessagePortShipped`, `EntanglePorts`, `DisentanglePorts`, `RegisterWorkerAnimationFrameProvider`, `UnregisterWorkerAnimationFrameProvider`, `ChangeWorkerAnimationFrameProviderState` | an identifier that is not a page: an evaluation, a message port or its router, a worker. The sender's page is check 13's; **the identifier is not looked at** | 13 only; follow-up F20 |

A refused message is dropped and counted; a query that waits for an answer gets the answer that the constellation gives for a page it does not know (`None`, `0`, `false`), so that the script does not wait for ever.

### 5.7a Painting: `PaintMessage` (23), through `CrossProcessPaintApi::new_checked` — **checked (check 18)**

| Message | What it names | Check 18 |
| --- | --- | --- |
| `PipelineExited`, `UpdateEpoch`, `GenerateImageKeysForPipeline`, `DelayNewFrameForCanvas` | a web view and a pipeline | both are the process's |
| `SendInitialTransaction`, `ScrollNodeByDelta` | a web view and a pipeline as WebRender's two numbers | both are the process's (compared as numbers) |
| `ScrollViewportByDelta`, `GenerateImageKey`, `Viewport`, `SendDisplayList` | a web view | the process holds a page of it. **The pipeline of a display list is in the display list's information, which arrives on a channel after the message: follow-up F19** |
| `GenerateFrame`, `UpdateImages`, `GenerateFontKeys`, `AddFont`, `AddSystemFont`, `AddFontInstance`, `RemoveFonts` | a painter (the window's) | the process holds a page of that window |
| `ChangeRunningAnimationsState`, `SetFrameTreeForWebView`, `SetThrottled`, `NewWebRenderFrameReady`, `CollectMemoryReport`, `ScreenshotReadinessReponse` | the first process's own | refused |

The image keys and font keys that a process names are numbers of the painter's namespace, and the painter's check is the window's, not the key's: **a process can still use a key of another process of the same window** (F19).

### 5.8 What else a content process holds the sending end of — **none checked**

| Channel | Messages | Notes |
| --- | --- | --- |
| Fonts, `SystemFontServiceMessage` (9) | `GetFontTemplates`, `GetFontInstance`, `GetFontData`, `PrefetchFontKeys`, `GetFontKey`, `GetFontInstanceKey`, `CollectMemoryReport`, `Exit`, `Ping` | Fonts are asked for by name and by key. Data of the system's fonts is public to a page by design, but the keys are a counter of the first process. Follow-up F5 |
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
- `script_to_constellation_chan` of a **shared worker's manager** is the constellation's own sender (`connect_shared_worker` puts `self.script_sender` into the worker's `init`), so the messages of a shared worker are not checked by checks 13 to 17 (F11b). A **dedicated worker** and the worker globals of a page use the page's sender, which is the process's gate since #396, and name the page's pipeline.
- An **opaque origin** has no site: the manager holds nothing, so it is refused the cookies of every address that has a site. A **`file:` page** has an opaque origin, and a shared worker needs a same-origin page; a worker manager never holds a `file:` page, so its requests for `file:` addresses are refused.
- **What was run.** The smoke test starts a real shared worker manager process and shows that a request for a `file:` address from the worker is refused under the manager's name (`SharedWorkerManager(<origin>)`), and that the worker goes on (default and `--sandbox` runs). `rules.rs` has a test that a worker record refuses the cookies and the storage of another site, through the channels that `admit_worker` makes, and a test for check 9. **Service workers are off by default** (`dom_serviceworker_enabled`), so no engine test starts a service worker manager; its wiring in `constellation.rs` is a call that was read and compiled, and has no test of its own. This is part of follow-up F11.

## 6. What is left

These are the follow-ups. The ticket asks that the unchecked messages are filed as follow-ups. Issues and tickets are not made from this work, so they are listed here and in the pull request, for the orchestrator to file.

| | What | Why it matters |
| --- | --- | --- |
| F1 | Check the identifiers: `Cancel`, `SetResponseBackpressure`, `RemoveCookieListener`, `*HistoryState`, `Clone` of web storage. The record would hold the requests, the listeners and the web views that the process was given. | A process can cancel the loads of another, or read and change what it saved in the history. |
| F2 | The file manager: what a process may do with a file token and a blob, and the file picker's answer. | Tokens are the only thing that stops a page reading a file that it did not choose. Related: `process-other-files.md`. |
| F3 | The embedder: the 29 messages that are passed on, one by one. Writing to the clipboard, dialogs, notifications and the geolocation first; and **what a process may say about itself in the two that are checked**: `ClipboardReader::Person` (the process says that the person reads, and the window then does not ask, so check 5's 5 seconds are all that bound it), and in `RequestPermission` the feature, `is_frame` and the web view. The first process cannot tell a read that the person caused from one that a page did. | The embedder is the user's window. |
| F4 | **Done by #396, with what is left in F19 and F20.** The constellation and painting: a message may speak only for a page that the constellation put into the process, and name only the pages that the process may name (checks 13 to 18, section 5.7 and 5.7a). | |
| F5 | The font service. | Smaller: the keys are a counter. |
| F6 | WebGL, WebGPU, canvas and media: the contexts that a process may name. | A process can use another's GPU resources. |
| F7 | Bluetooth and developer tools, if they are ever built in. | Not in the builds of this project. |
| F8 | Profilers, the hang monitor and the namespace request: `Exit` and the number of requests. The gate of the client-storage channel starts one thread for each `ObtainBottleMap` that a process asks for, with no limit: a process can start as many threads of the first process as it likes. | A process can stop a profiler of the first process, exhaust the namespaces or the threads of the first process. |
| F9 | Senders that arrive inside messages (ports, workers, callbacks). | A channel that the first process made and gave to the process is as good as the first process's own. |
| F10 | **Done by #396 (check 16).** `SetFinalUrl` is passed on only for an address that the constellation put the page at or that the network's answer to its navigation named. What is left: an answer is noted for the pipeline that the *request* names, which the process writes, so a process can have the network's answer to one of its own navigations noted for another page of its own process. The address is one that the network really answered with, for a process that already held it. | |
| F11 | Workers, what is left after section 5.9: (a) the service worker manager's wiring has no engine test, because service workers are off by default; (b) a worker's embedder channel is the page's, and a shared worker's `script_to_constellation_chan` is the constellation's own sender (F21), not the worker manager's own; (c) the worker globals of a service worker use the registering page's channels, not their manager's; (d) a dedicated worker shares the record of its page, as it should, and is not checked apart. | A worker is as trusted as the page that started it, no more. |
| F12 | The clipboard window is 5 seconds from any forwarded input event, not from the event that causes the read. A page that reads the clipboard in a timer 4 seconds after a click is allowed. A closer match is the HTML standard's transient activation, which is per document and consumed by use. | The check is a floor, not the standard's. |
| F13 | `docs/design/process-split.md` section 8, the audit: this design is an input to it. | |
| F14 | **Done by #395, with what is left in F17.** A process could hold any site by a redirect. The constellation now names the address of each page that it puts into a process, and the gate passes on only a navigation to an address that it named, or that the network's answer to such a navigation led to; and only a redirect that an answer led to (section 3, "What check 8 does, and does not do"). | |
| F15 | **Done by #395, with what is left in F18.** Credentialed cross-site reads were open. The first process now applies ORB to the answer to a `no-cors` request (section 3, check 12). | |
| F16 | **WebDriver's cookie commands, in several processes.** Check 1 refuses the `HTTP` source from a content process, check 6 refuses `DeleteCookie`, and WebDriver's cookie handlers (`webdriver_handlers.rs`) send both. With content processes, WebDriver's get, add and delete of cookies therefore do not see or set `HttpOnly` ones, and its delete of a cookie by name does nothing at all (the refusal is logged). They should go to the first process, as `site_data_manager.rs` does for the embedder. | WebDriver in several processes is less than WebDriver in one. |
| F17 | **A cross-site redirect should start the page in another process.** A page that the constellation sent to a process still gives that process the site that a redirect leads to, because the constellation chose the process by the address *before* the redirect. A process that holds one site and a server of its own can send `LoadUrl` for an address of that server, which the constellation names, and which redirects to any site (section 3). Chromium decides the process of the page again when the answer is known. Here that is a change of the constellation (a pending page whose answer leads to another site is dropped and started again in the process of the other site), with the cases that go with it: the method and body of a `307` and `308`, history, `window.open`, iframes, and a page that is already half loaded. | The one way left by which a taken-over content process gets another site's cookies and storage without the user having gone there. |
| F18 | **ORB's last step.** The body of an answer that is not said to be allowed or blocked by its type or its bytes is parsed as JavaScript by ORB, and allowed if it is that and not JSON. The first process has no parser and blocks it (section 3, check 12), so a script that is served as `text/plain` or `application/octet-stream` does not run in a content process. Needs a parser that the first process may run (or the check in the network crate, where the engine's own JavaScript engine is not either),. The no-cors media request state (a later range request of a media element) is the other difference. | A page that breaks, which is the cost of the check, not a hole. |
| F19 | **Painting: what a message carries and a key stands for.** (a) `SendDisplayList` names the pipeline of the display list in the information that follows on a channel that the message carries (`PaintDisplayListInfo::pipeline_id`, with the pipelines of its iframes), and painting takes it from there; the first process checks the web view, not the pipeline. A process can put a display list at any pipeline of a web view that it holds a page of, an iframe of another site's included. The fix is in painting: take the pipeline from the message, as `UpdateEpoch` does, or read the information in the gate. (b) Image keys and font keys are numbers of the painter's namespace (the window's), not of a process: a process can name a key of another process of the same window in `UpdateImages`, `AddFont…` and `RemoveFonts`. | A page of one site can draw into an iframe of another, in the same window. |
| F20 | **Identifiers that are not pages, in the messages to the constellation:** message ports and their routers (`RerouteMessagePort`, `EntanglePorts`, `NewMessagePortRouter`…), workers (`RegisterWorkerAnimationFrameProvider`…), the evaluation of a script (`FinishJavaScriptEvaluation`), and the jobs and clients of service workers (`ServiceWorkerAlgorithm`, other than the storage key). Check 13 makes the sender a page of the process, and nothing makes the identifier one of its own. Part of F9. | A process can finish another's evaluation of a script, or take a message port that another process holds. |
| F21 | **The shared worker manager's channel to the constellation** is the constellation's own sender (F11b), and the paint and constellation channels of a worker manager are not gated: a worker manager is as trusted as the page that started it. | |
| F22 | **A frame of another site does not load in several processes (found by #396's smoke test, and in dev before it).** The document request of an iframe of another site is made by the new process, and carries the parent page's origin; check 2 of #95 refuses it (`it made a request for <parent origin>, an origin whose site it does not hold`). The frame stays empty. The parent page's origin must be named by the first process for that navigation (as check 8 names addresses), not believed from the process. Not done: it changes what a navigation carries, and is a ticket of its own. |

## 7. Not done and why

- **Cross-process confinement is separate.** A process that can open files, start programs or make sockets does not need to ask the first process. That is the lockdown of #92 and #272.
- **Thread mode.** In one process nothing crosses a boundary and nothing is checked; nothing changes.
- **Which gate thread.** Each content process has five threads in the first process (`Gate:resource`, `Gate:web-storage`, `Gate:indexed-db`, `Gate:client-storage`, `Gate:cache-storage`) and one more for each bottle that it asks for, without a limit (F8). A shared worker manager has the same five, and a service worker manager has `Gate:resource`. They end with the process (the record's `close`, and every sender of the gate dropped). Every message of a content process to the network or to storage now takes one more hop, through its gate.
