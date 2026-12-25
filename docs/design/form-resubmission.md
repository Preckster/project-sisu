<!-- Copyright (c) Preck.Dev -->
<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A form is not sent a second time by itself (issue #926)

A page that answered a `POST` may have done something: placed an order, made a payment. Loading it
once more sends the form once more. Nothing does that unless the person asks for it.

## What other browsers do

From their published behaviour, not measured here:

| | Chrome | Firefox | Ours |
| --- | --- | --- | --- |
| Reload of an answer | asks "Confirm Form Resubmission"; on yes, sends | asks to send again; on yes, sends | the notice |
| Back or Forward to an answer that is no longer kept | an error page (`ERR_CACHE_MISS`); Reload then asks | a "Document Expired" page; "Try Again" then asks | the notice |
| A restored or reopened tab | does not send without asking | does not send without asking | the closed tab keeps the address alone, which is asked for with `GET` |

## The notice

There is no dialog for this yet. In its place the engine shows a page of its own
(`components/default-resources/resources/resubmit-form.html`) at the address of the answer: it says
that the form has to be sent again and has one button. Nothing is fetched for it.

- The first process decides, not the page: it shows the notice when the history would load a `POST`
  again (`activate_history_entry_in_browsing_context`), and when a page that answered a `POST` is
  reloaded, by the person or by a script (`load_url`).
- Only the first process says that a page is the notice. It takes neither that nor the address
  of a kept form from a page's process (`components/constellation/resubmission.rs`).
- The button sends as any load that a page asks for: the embedder is asked about the form's
  address, and one load is on the way at a time.
- A press in the first second after the notice appears, or appears again, does nothing: the
  page before it could otherwise time it under a press that was meant for that page.
- In a frame there is no button and the form is not sent again: the page around a frame decides
  what of it is seen. The notice says to open the page in a tab of its own.
- The page is sandboxed, so its origin is its own and no script of the site reaches it. It has no
  script; the embedder's may run in it.
- The button acts only on what the person did: a click, Enter or Space on the focused button, or
  the press of a screen reader. A click or a key that a script makes up sends nothing.
- One press sends the form once, to the address that it was first sent to. The answer takes the
  notice's place in the history.
- Every way back to a page that is gone (the history trimmed it, it was discarded, its ties were
  cut, its process crashed) makes its load with one helper (`LoadData::for_loading_again`): a plain `GET` with none
  of the first load's headers, or, for the answer to a form, what the notice needs.
- A `POST` that was answered with a redirect to a `GET` (301, 302, 303) is a `GET` from then on:
  the page it led to is loaded again without a question, and the form is not sent. A 307 or 308
  keeps the `POST`.

- After a crash, the crash page gets nothing of the form. A reload from it asks for the answer
  with `GET`; if the page that crashed was the notice, the notice comes back with its form.

The history keeps the bytes of each form for as long as it keeps the entry, in memory only.

The tests are `components/servo/tests/form_resubmission.rs` and, with several processes,
`components/servo/tests/multiprocess/form_resubmission.rs`.
