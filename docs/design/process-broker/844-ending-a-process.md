<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 44: a content process that ignores its end, or keeps breaking the rules, is ended (#844)

The other half of [#771](https://github.com/preck-dev/project-sisu/issues/771), which ends a process whose lifeline closes or is misused. All of it happens on the threads of the lifeline (`preck/broker/src/lifeline.rs`): the constellation waits for nothing and hears of the process only when it is collected.

## Ignoring its end

**Told to end** is either of:

* the constellation has asked the process to close **every page it holds** (`ExitPipeline`), or
* it has let go of the event loop (`ExitScriptThread`, the record is closed).

The first is needed: a process that never answers `ExitPipeline` keeps its event loop, and would never be sent `ExitScriptThread`. A new page in the process takes the first back.

**A process that still runs 30 seconds after it was told to end is ended** (`LifelineTimes::end_grace`). It is looked at about every 5 seconds, so it is gone after 30 to 35 seconds. When the record is closed the 30 seconds begin again: an honest process has them for `unload` (between the two steps) and again for leaving.

Why 30 seconds: the `unload` of an honest page runs in this time, and a slow machine that is swapping must not lose a page's last storage writes. A process that does not end costs memory and a core, not data of another page, so there is no reason to be quick.

A process that holds another page that was not asked to close is **not** ended, however long one page takes: it is still needed.

A tab does not show the crash page for a process that held only pages that were being closed (the tab may show another page, of another process, by then). Those pages are only forgotten.

## Refusals

**A process with 1,000 refusals within 60 seconds is ended** (`MOST_REFUSALS_IN_WINDOW`, `REFUSAL_WINDOW`). Every kind of refusal counts. (A refusal about the lifeline ends the process at once, as before.)

Why not fewer, or only some kinds: an honest process can be refused. A page can ask for what it may not (a `fetch` of a `file:` address reaches the first process), a limit of the first process can be reached by a heavy page (bottles, memory reporters, WebGL contexts), and a late message can be counted. These are a few, or some tens. A rule that chose kinds would have to be right about each of the many messages, and a wrong one closes a person's tab. A process that asks in a loop reaches 1,000 in seconds. One that stays below the rate (16 a second for ever) is not ended: every one of its requests is still refused, and the log stops after 100 lines, so it costs little.

The number of refusals is looked at by the same thread, so the process is gone within about 5 seconds of the thousandth.

The tab of a process that was ended shows the page for a crashed tab and can be loaded again, as after any lost process (#88). A shared worker's and a service worker's manager are watched the same way and are ended for refusals too. Their records are not closed while they run, so they are not told to end; they end by themselves.

## What is given back

The process is collected, so its memory and its descriptors or handles go. The first process's gate threads of the process end when their channels close, which they do when the process is gone.

## What shows it

| What | Test |
| --- | --- |
| A real process that keeps its lifeline and runs on is ended after the time, not before; a second process goes on | `a_process_that_ignores_its_end_is_ended` (`preck/broker/tests/lifeline.rs`, Linux and Windows) |
| One that is about to end is left to | `a_process_that_is_told_to_end_has_the_time_to_do_it` |
| One that asks for ever for what it may not is ended; 999 refusals do not end one | `a_process_that_keeps_asking_for_what_it_may_not_is_ended`, `a_process_that_is_refused_less_often_is_left_to_go_on` |
| Threads, descriptors and handles of the first process do not grow with ended processes | `what_an_ended_process_held_is_given_back` |
| The count and its window; which pages make a process told to end | the unit tests `check_44_…` of `preck/broker/src/record.rs` |
| In the engine: a closed tab whose script never returns; a closed tab with 10 seconds of `unload`; a page that is refused in a loop, its crash and its reload | `test_a_content_process_…` (`components/servo/tests/multiprocess.rs`, Linux and Windows) |

## What is left

* A process with one page that ignores its closing and another that stays open is not ended. It is still needed by the open page.
* A shared worker's manager that ignores the constellation's `Exit` or `RemoveOwner` lives until the first process ends, unless it breaks a rule.
