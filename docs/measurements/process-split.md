<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# What the process split costs

Issue #942. Three modes are compared: every page in **one** process, pages in content processes
(**split**, `--multiprocess`), and the same with the **lockdown** (`--multiprocess --sandbox`). The
split and the lockdown are off by default; the figures are for deciding when that changes.

## What was decided

- **Acceptable is** at most twice the memory of one process with ten tabs of ten sites, and at most 100 ms more
  to the first page.
- **Memory:** ten target sites are inside the limit on both systems (x 1.35 on Linux, x 1.37 on Windows; with
  the lockdown x 1.41 and x 1.37). Ten very small pages are inside it on Linux (x 1.56) and just outside it on
  Windows (x 2.07), where the process of the first `about:blank` weighs most.
- **Time:** the first page is inside the limit on both systems: 12 ms more on Linux with the split and 17 ms
  with the lockdown, and not slower on Windows.
- **Different sites never share a process**, whatever the number of tabs: that would give up what the split is
  for.
- **The split becomes the default first**, when what honest pages need is done, and not before a tab stops
  keeping the process of every site that it has left (#1170).
- **The lockdown follows**, when its hardening is done. The hang of site 22 (below) is a fault of its own (#1268)
  and holds up neither default, unless its cause turns out to be the lockdown.

**Not measured yet:** the web platform tests in the three modes, which issue #942 asks for as well.

## How it was measured

A release build of `servoshell` without GStreamer, as a published build is, of `dev` at `97fa5edbe2`,
without a window (`--headless`) and with software rendering. The scripts are in
[`process-split/`](process-split/): `job.sh` builds and runs, `measure.py` measures, `tables.py` makes the
tables. `wpt.sh` is for the web platform tests and has not been run yet.

The modes take turns inside each round and a different one begins each time, so that a slow moment of the
machine does not fall on one mode only. Each figure is the median of the rounds.

| What | How | Rounds |
| --- | --- | ---: |
| Memory, small pages | 1, 5, 10 and 20 tabs, each on a site of its own, and all on one site; one page with frames of ten sites | 3 |
| Memory, history | one tab that goes through ten sites, with 20, 3 and 0 pages kept, and once without the first `about:blank` | 3 |
| Memory, target sites | 1, 5, 10 and 20 tabs on sites of [`compatibility-target-sites.csv`](compatibility-target-sites.csv) | 3 |
| Time | from the start of the program to the first page; a new tab; a link to another site and to the same site (the last three five times in each round) | 5 |
| Input | turning the wheel 40 times and typing 29 letters on three heavy sites | 3 |
| Target sites | 36 sites, one visit in each round | 2 |

**Shared memory is counted once.** On Linux it is the proportional set size: a page of memory that four
processes share counts a quarter in each. On Windows it is the working set, divided in the same way; Windows
counts at most seven sharers, so with more processes the sum there is a little too high.

## Memory

Medians in MiB; the factor compares with one process.

**Target sites, Linux** (three rounds):

| Tabs | One process | Split | | Split with lockdown | | Processes, split |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 328 | 415 | x 1.26 | 415 | x 1.26 | 3 |
| 5 | 1619 | 1960 | x 1.21 | 1824 | x 1.13 | 25 |
| 10 | 2971 | 4023 | x 1.35 | 4184 | x 1.41 | 69 |
| 20 | 5673 | 7713 | x 1.36 | 7904 | x 1.39 | 94 |

**Target sites, Windows** (three rounds):

| Tabs | One process | Split | | Split with lockdown | | Processes, split |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 170 | 186 | x 1.10 | 189 | x 1.11 | 3 |
| 5 | 1191 | 1279 | x 1.07 | 1356 | x 1.14 | 18 |
| 10 | 2501 | 3425 | x 1.37 | 3430 | x 1.37 | 61 |
| 20 | 4988 | 6766 | x 1.36 | 6747 | x 1.35 | 97 |

Most of the processes belong to frames: on Linux site 22 alone had 46 and 48 with the split.

**Small pages, Linux** (three rounds):

| | One process | Split | | Split with lockdown | | Processes, split |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 tab | 232 | 258 | x 1.11 | 258 | x 1.11 | 3 |
| 5 tabs, a site each | 284 | 386 | x 1.36 | 387 | x 1.36 | 11 |
| 10 tabs, a site each | 340 | 528 | x 1.56 | 530 | x 1.56 | 21 |
| 20 tabs, a site each | 443 | 813 | x 1.84 | 822 | x 1.86 | 41 |
| 20 tabs, all on one site | 442 | 817 | x 1.85 | 820 | x 1.86 | 41 |
| one page, frames of ten sites | 336 | 467 | x 1.39 | 471 | x 1.40 | 13 |

**Small pages, Windows** (three rounds, which differ by 3 MiB at most):

| | One process | Split | | Split with lockdown | | Processes, split |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 tab | 66 | 82 | x 1.25 | 82 | x 1.25 | 3 |
| 5 tabs, a site each | 108 | 182 | x 1.69 | 183 | x 1.69 | 11 |
| 10 tabs, a site each | 157 | 324 | x 2.07 | 325 | x 2.07 | 21 |
| 20 tabs, a site each | 254 | 607 | x 2.39 | 608 | x 2.39 | 41 |
| 20 tabs, all on one site | 254 | 607 | x 2.39 | 609 | x 2.40 | 41 |
| one page, frames of ten sites | 153 | 250 | x 1.63 | 249 | x 1.63 | 13 |

- The lockdown costs no memory of its own that shows here.
- **Tabs on the same site do not share a process.** Twenty tabs on one site take as many processes as twenty
  sites: the engine looks for a process of the same site only within one tab's group
  (`get_event_loop_for_new_pipeline`), and every tab here was a group of its own.
- Every tab has a second process, that of its first `about:blank`, of about 10 MiB on Windows.

**One tab that goes through ten sites**, by the number of left pages that the history keeps alive:

| Pages kept | Linux, one process | Linux, split | | Windows, one process | Windows, split | | Processes, split |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 (today) | 305 | 421 | x 1.38 | 130 | 218 | x 1.67 | 12 |
| 20, without the first `about:blank` | 300 | 409 | x 1.36 | 128 | 207 | x 1.62 | 11 |
| 3 | 273 | 310 | x 1.14 | 90 | 118 | x 1.32 | 5 |
| 0 | 251 | 253 | x 1.01 | 68 | 77 | x 1.13 | 2 |

## Time

Medians in ms. The clock of the Windows run went in steps of about 16 ms, so smaller differences mean nothing
there. (The script has a finer clock since.)

| | Linux, one process | Split | Split with lockdown | Windows, one process | Split | Split with lockdown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Start to first page | 113 | 125 | 130 | 125 | 62 | 47 |
| New tab | 52 | 121 | 128 | 109 | 109 | 94 |
| Link to another site | 25 | 68 | 71 | 62 | 47 | 47 |
| Link to the same site | 18 | 15 | 16 | 47 | 16 | 16 |

On Linux a page that needs a new process comes about 45 to 75 ms later, and one that stays in its process does
not. On Windows the split is not slower in any of the four. That one process is *slower* there was not expected,
and its cause is not known: its starts took either about 46 or 125 ms, nothing between. This is no promise that
the split makes pages faster.

## Scrolling and typing

Medians in ms for one turn of the wheel and for one letter, as WebDriver sees them:

| | Linux, one process | Split | Split with lockdown | Windows, one process | Split | Split with lockdown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scrolling, site 7 | 75 | 109 | 110 | 109 | 109 | 109 |
| Typing, site 7 | 121 | **226** | **227** | 203 | 219 | 218 |
| Scrolling, site 17 | 23 | 24 | 26 | 40 | 32 | 31 |
| Typing, site 17 | 53 | 52 | 53 | 63 | 63 | 63 |
| Scrolling, site 45 | 18 | 19 | 19 | 31 | 31 | 31 |
| Typing, site 45 | 158 | 158 | 158 | 31 | 31 | 31 |

**On Linux a very long page (site 7) reacts more slowly with the split**: a letter takes 105 ms more, and while
typing the time from one frame to the next grows from 30 to 52 ms. All three rounds agree. The other two sites
show no difference. On Windows the same page is about as slow in one process as it is on Linux with the split. The
cause has not been looked for, and no limit was set for it before the measurement.

## Target sites

36 sites, two visits in each mode. Visits that opened, of 72:

| | One process | Split | Split with lockdown |
| --- | ---: | ---: | ---: |
| Linux | 72 | 72 | 70 |
| Windows | 70 | 71 | 71 |

**Every visit that did not open was to site 22**: its load did not end within 60 seconds, and the page then
answered no script.

| Site 22, visits that hung | One process | Split | Split with lockdown |
| --- | ---: | ---: | ---: |
| Linux | 0 of 2 | 0 of 2 | 2 of 2 |
| Windows | 2 of 2 | 1 of 2 | 1 of 2 |

On Windows it came in one process too, so a hang there needs neither the split nor the lockdown. Whether the
hang on Linux has the same cause is not known, and two visits are too few to say whether the lockdown makes it
more frequent. As the tenth tab of the memory measurement the same site loaded in every round, in all modes and
on both systems. The cause is looked for in #1268, with `process-split/hang.py`. The script's own web server has
no part in it: target sites are loaded from the network.

With the split, a single site takes between x 1.04 and x 1.40 the memory of one process on Linux. On Windows it
is x 0.90 to x 1.40, and x 2.11 for site 12, which has about 40 frames and took 51 and 71 processes there. Its
two visits with the split differ by almost 400 MiB.

**Refused by the broker.** In 4 of the 288 visits with content processes a message was refused because the
process did not hold the origin or address that it named: one visit to site 12 and three to site 22. One honest
case follows from the code: `document.open()` gives a frame at `about:blank` the address of the page that wrote
it, the first process is not told, and it then refuses the frame's `history.replaceState()`. Whether that is what
these sites did is not known; `process-split/refusals.py` tries it, and has not run yet.

## What the figures do not say

- `servoshell` was measured and not our window, which has parts of its own.
- The small pages come from the same machine. Their times hold no network, so they show what the split adds
  and not how long a page takes.
- There is no graphics card in these machines. Memory of a graphics driver is not in the figures.
- The target sites change between two visits. A difference between modes counts only if it is larger than the
  difference between two visits in one mode.

## Why a tab keeps the process of its first `about:blank`

It is the session history, and not a leak. The first address that is typed in a tab is *added* after
`about:blank` and does not replace it (`load_url` in `components/constellation/constellation.rs`), so
`about:blank` becomes an entry of the past. `trim_history` keeps the pages of the last 20 entries alive
(`session_history_max_length`), so that Back is quick. `about:blank` has no site, so no other page shares its
process, and the process stays with it.

The same rule keeps the process of **every site that a tab has left**, up to 20 entries back. That matters
more than the blank page, and is issue #1170.
