<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Specification: the blocker's lists: which lists, under which licences, in what file

- **Status:** a proposal, until the pull request that adds it is merged
- **Date:** 11 December 2026
- **Issue:** [#222](https://github.com/Preckster/project-sisu/issues/222)
- **Builds on:** [the specification of own requests](own-requests.md), request O2, rules UV5 to UV7 and UR3, sections 3.5 and 15 and its follow-up 7; decision 4 of [the orchestrator's comment on #176](https://github.com/Preckster/project-sisu/issues/176#issuecomment-7610684598); [the specification of the site button](ux/site-button.md), sections 6 and 12; [the specification of the first-run screen](first-run.md), rule FP2 and section 7.4; [the roadmap](../../ROADMAP.md#built-in-ad-blocking), "Built-in ad blocking"
- **Touches:** #179 (licences and notices), #221 (the updater), #79 (settings), #77 (the broken-site flow), #173 (the licence review), and the blocker and the makers' job, which have no issue yet

The browser blocks advertising and tracking with lists that other people write. [The specification of own requests](own-requests.md) says how a newer lists file reaches the browser: one file, from the makers' host, the same for everybody. It leaves open what is in that file. This document settles it: which lists, what each one's publisher says about passing it on, what form the file has, how the browser checks a file before it uses it, the job on the makers' side that builds it, and what the blocker does about the requests that the engine adds to a page by itself. Each rule has a short name (BL3, BC2, BQ4 and so on) so that code, tests and review comments can point at it. The names begin with B so that they cannot be confused with the rules of the other specifications.

**It contains no legal text and no reasons of law.** For each list it says what the publisher says, in the publisher's words, with the place where they stand. Whether that is enough, and what it asks of the makers, is put as nine questions to the team's legal counsel in [section 12](#12-for-the-owner-and-for-the-legal-counsel). They are questions. This document does not answer them.

It is a specification for a browser that has no blocker, no lists and no host yet. Nothing in it has been built. The roadmap names a library for the blocker; this document does not choose one. Where it needed one to reason about the file, it assumed that library, and [section 5](#5-what-the-blocker-uses-of-a-list) says so and why. Where a number, a choice or a wording is a judgement and not a finding, the text says so, and [section 15](#15-assumptions-and-limits) collects those places.

## In brief

| Question | Answer |
| --- | --- |
| Which lists were looked at? | Fourteen: EasyList and EasyPrivacy, five lists of the uBlock Origin project, Peter Lowe's list, the lists of Disconnect that Firefox uses, DuckDuckGo's, AdGuard's base list, Brave's own, the EasyList Cookie List and a list of dangerous addresses ([section 3.2](#32-the-candidates)). |
| What do their publishers say about passing them on? | Ten state a licence that lets others pass the list on, on conditions the licence names. Two state a licence that forbids commercial use. For one, no licence was found. For one, the list's header names one licence and its publisher's licence page names two others ([section 3.3](#33-what-each-publisher-says)). |
| Which are in the file? | Six, and a short list of the makers' own: EasyList, EasyPrivacy, and four of the uBlock Origin project's lists. A list whose publisher does not clearly let others pass it on is left out ([BL3, BL4](#31-the-rules)). Peter Lowe's list is one of those, until its writer or the legal counsel says otherwise. |
| May those six be shipped today? | Not yet. Their licences name conditions, and what the makers must do to meet them is for the legal counsel ([section 12](#12-for-the-owner-and-for-the-legal-counsel)). A release goes out only with lists whose questions have been answered in writing ([BL5](#31-the-rules)). |
| Do the two protection modes use different lists? | No. Both read the same lists and use the same rules ([section 4](#4-the-two-modes)). |
| What is the lists file? | One file packed with gzip. Unpacked it is a line that names its form, a table of contents on one line, and then every list exactly as its publisher put it out, licence notice and all ([section 6](#6-the-lists-file)). Today the six lists together are about 6.0 MB, and about 1.9 MB packed ([section 3.4](#34-the-lists-counted)). |
| How does the browser check a file? | Its length and its SHA-256 are those that the signed index names. Then it is unpacked within a limit and its table of contents is read. Every list has to be text with its licence named, the file may not be older than the lists in use, and a few example requests that the file carries have to come out as the file says ([section 7](#7-what-the-browser-checks-before-it-uses-a-file)). A file that fails is not used, and the blocker goes on with the lists it had. |
| What does the blocker do with a list? | In the first version it stops requests and lets requests go, and nothing else. Rules that would hide parts of a page, run a script in it or change an address stay in the file and are not used ([section 5](#5-what-the-blocker-uses-of-a-list)). |
| Who builds the file? | A job on the makers' machines, once a day. It fetches each list from its publisher, checks it, holds back a list that looks wrong, and hands the file's length and SHA-256 to whoever signs the index ([section 8](#8-the-makers-job)). The browser never asks a publisher. |
| Is the blocker asked about the requests the engine adds by itself? | About each of the eight kinds that section 3.5 of own requests lists ([section 9](#9-what-the-blocker-is-asked)). By the engine's code as read, six of them are already covered at the place where the window can stop a request; two belong to features that are switched off today. |
| What is for the owner? | Four notes in [section 12](#12-for-the-owner-and-for-the-legal-counsel). The largest: no list can be shipped until the legal counsel has answered, so the questions are put now, long before the blocker is built. |

## 1. What issue #222 asks for, and where it is

| Issue #222 and its ticket ask for | Where |
| --- | --- |
| For each candidate list: its licence and whether it may be redistributed | [Section 3.2](#32-the-candidates) for the table; [section 3.3](#33-what-each-publisher-says) for each publisher's own words and their source; what is unclear is marked there and put to the legal counsel in [section 12](#12-for-the-owner-and-for-the-legal-counsel) |
| A list that may not be passed on is left out (decision 4 on #176) | [BL3](#31-the-rules); [section 3.5](#35-what-a-release-may-hold) |
| Which lists each protection mode uses | [Section 4](#4-the-two-modes): the same |
| The file's format | [Section 6](#6-the-lists-file) |
| How the browser checks it before use: signature, size, parse | [Section 7](#7-what-the-browser-checks-before-it-uses-a-file): BC1 to BC11, with twenty-four worked files, and what is decided before a file is fetched |
| The makers' job that builds it | [Section 8](#8-the-makers-job) |
| That the blocker is asked about every request of section 3.5 of own requests, the engine's additions included | [Section 9](#9-what-the-blocker-is-asked); what the engine does today is in [section 11](#11-what-this-needs-from-the-engine-and-the-window) |
| Which library was assumed, and why | [Section 5](#5-what-the-blocker-uses-of-a-list), its first paragraph |
| No legal reasoning in the repository | Section 12 holds questions only |

Two documents handed something to this one. The specification of settings has "A choice of blocking lists, or of a level of blocking" among the things it leaves out, to be looked at again "With #222": [BL6](#31-the-rules) keeps it left out. The specification of the site button leaves open, in its section 12, whether the window is asked about a request before a kept copy is used: [section 11](#11-what-this-needs-from-the-engine-and-the-window) says what the code shows.

## 2. Words used here

| Word | Meaning |
| --- | --- |
| A list | A text file of rules, written and published by people outside this project, that says which requests a blocker should stop. |
| A publisher | Whoever writes a list and puts it out. |
| A rule | One line of a list. |
| The lists file | One file that holds all the lists the blocker reads, as in [own requests](own-requests.md#2-words-used-here). |
| The table of contents | The one line near the start of a lists file that says which lists follow ([BF4](#61-the-rules)). |
| The makers, the host, the index, a check | As in [own requests](own-requests.md#2-words-used-here). There, "a check" is the fetching of the index and what follows it. The checks that the browser makes on a file are called "the checks of section 7" here, or by their names. |
| The makers' job, the job | The program on the makers' machines that builds the lists file ([section 8](#8-the-makers-job)). |
| The makers' own list | A short list that the makers write themselves and keep in the repository ([BL7](#31-the-rules)). |
| To pass a list on | To give copies of it to other people: here, to every copy of the browser, inside the browser's package and from the makers' host. |
| To stop, to let go | The first two answers of [the site button's rule SE2](ux/site-button.md#62-what-the-interface-needs-from-the-blocker): the request is not sent, or it is sent. |
| The legal counsel | The team's legal counsel, whose memos are kept privately and are not in this repository. |

## 3. The lists

### 3.1 The rules

**BL1. A list is in this document before it is in the file.** Every list that the lists file may hold has a row in [section 3.2](#32-the-candidates), with its licence as its publisher states it, and a paragraph in [section 3.3](#33-what-each-publisher-says) with the publisher's words and where they stand. A new list is added here first, in the pull request that adds it to the job's table ([BJ2](#81-the-rules)). A reviewer who finds a list in the file that is not in section 3.2 has found a bug.

**BL2. The licence of a list is what its publisher says, where its publisher says it.** This document records two places for each list: the publisher's own licence page or licence file, and the licence line in the list's header, if it has one. It records the day both were read. It records the publisher's words and no reading of them. The job compares both with the record every day, and holds a list for which either has changed ([BJ4](#81-the-rules)).

**BL3. A list that its publisher does not clearly let others pass on is left out.** That is decision 4 on #176. Three cases count as "not clearly": no licence is stated for the list; the stated licence forbids commercial use; or the publisher's statements name different licences. Such a list is not in the lists file and not in the browser. It is never fetched by the browser from its publisher's host instead: the browser asks one host, the makers' ([rule UR3 of own requests](own-requests.md#4-the-rules-about-the-list)). It comes in only when its publisher or the legal counsel has made the matter clear, by a change to this document.

**BL4. The first lists file holds six lists, and the makers' own.** They are EasyList, EasyPrivacy, and four lists of the uBlock Origin project: its filters for advertising, for privacy, for mending sites, and its quick fixes. That is a judgement. The reasons:

- **They are what the two blockers that people know are built on.** uBlock Origin's own table of lists has nine that are not marked `off`: its own five, EasyList, EasyPrivacy, the Online Malicious URL Blocklist and Peter Lowe's list (counted for this document from the table).[6] Brave writes that it "heavily uses the community-maintained EasyList, EasyPrivacy and uBlock Origin filter lists by default to block ads and trackers".[14]
- **The second four mend what the first two break.** The uBlock Origin project writes: "The EasyList-compatible fixes for high-traffic websites are added to uBO filters until they become added to EasyList."[5] A browser that some sites do not yet work in can least afford sites that its own blocker breaks.
- **Two publishers are few enough to keep watch on.** Each list is a file from outside that decides what the browser stops; [section 8](#8-the-makers-job) says what the job checks every day.

Four lists that may be passed on are not taken, and the table of section 3.2 says why for each. Two of them are lists of dangerous sites, which is another promise than blocking advertising and tracking; the roadmap has not placed it in a phase.

**BL5. A release goes out only with lists whose questions have been answered in writing.** Each list of the first file names, in section 3.2, the questions of [section 12](#12-for-the-owner-and-for-the-legal-counsel) that concern it. For the four lists that may be passed on and are not taken, the questions were not worked out, and none of the four could be shipped until they are. A lists file that goes into a release, or onto the host, holds a list only when each of its questions has a written answer from the legal counsel, or from a qualified lawyer where the counsel says that one is needed, and when what the answer asks for has been done. The row of the job's table says so ([BJ2](#81-the-rules)), and a release check reads it ([BT7](#10-tests)). No question has been answered today, so today no list may be shipped: [section 3.5](#35-what-a-release-may-hold) works that through. Test builds are not releases. The job builds a second file for them, from every row of its table, cleared or not ([BJ2](#81-the-rules)); that file goes to no host and into no release, and BT7 is the check that keeps it out.

**BL6. Both protection modes use the same lists.** [Rule FP2 of the first-run screen](first-run.md#73-the-rules) says that a mode does not "change what the blocker blocks", and its section 7.4 gives the two reasons. This document keeps to it: User-friendly and Privacy first read the same lists file, use the same kinds of rule and ask the blocker about the same requests ([section 4](#4-the-two-modes)). There is no choice of lists and no level of blocking in Settings. If people can one day choose among lists, the choice is made on the computer from the one file, as [rule UV6 of own requests](own-requests.md#62-the-rules) already says, and it is a change to this document first.

**BL7. The makers' own list mends, and does nothing else.** The makers keep one short list of their own in the repository, under the project's licence. It holds three things only: rules that let a request go, so that a site which another list breaks can be mended on the day it is found; rules that withdraw a rule of another list that stops; and the rule for the made-up name on which the file's own examples are tried ([BF5](#61-the-rules)). It never stops a request to a real host, and it never withdraws a rule that lets a request go. So nothing in it can make the browser stop a request to a real host that the other lists let go, and the makers cannot use it against anyone. It never lets a request go in anybody's favour: each rule names, in a comment, the issue of the site it mends, and is changed by pull request like any file. [Principle 7 of the UX direction](ux-direction.md#51-principles) forbids choices made in the project's favour, and a paid exception would be one. What is mended here is also reported to the writers of the list that broke the site, so that the rule can be taken out of this list again. The uBlock Origin project says of its own lists: "It is preferred to fix filter issues in EasyList."[5]

**BL8. The browser says whose lists it uses.** For every list in the file that is in use, the page of licences and notices (#179) shows its name, its publisher, its licence and where that licence is stated, where the list was fetched from, and on which day ([section 3.6](#36-what-the-browser-shows)). The browser reads these from the file's table of contents, so the page is true of the lists that are blocking at that moment, and stays true when newer lists arrive. The name is also what the list behind "Show" may give after a blocked address ([rule SL8 of the site button](ux/site-button.md#81-the-rules)).

### 3.2 The candidates

The table was printed by a small model of the rules, which is in [blocker-lists/model](blocker-lists/model/README.md) with its output; so were the other tables that say so below. "May others pass it on?" is what the publisher's own statement says, as section 3.3 quotes it. It is not a finding of law.

| List | What it is for | Licence, as its publisher states it | May others pass it on? | In the first lists file? | Questions of section 12 |
| --- | --- | --- | --- | --- | --- |
| EasyList | advertising | GNU General Public License version 3 or later, or Creative Commons Attribution-ShareAlike 3.0 Unported or later, at the user's choice | Yes, on the licence's conditions | **yes** | 1, 2, 3, 4, 9 |
| EasyPrivacy | tracking | The same two licences as EasyList | Yes, on the licence's conditions | **yes** | 1, 2, 3, 4, 9 |
| uBlock filters | advertising | GNU General Public License version 3 | Yes, on the licence's conditions | **yes** | 2, 3, 4, 9 |
| uBlock filters – Privacy | tracking | GNU General Public License version 3 | Yes, on the licence's conditions | **yes** | 2, 3, 4, 9 |
| uBlock filters – Unbreak | mending sites that the other lists break | GNU General Public License version 3 | Yes, on the licence's conditions | **yes** | 2, 3, 4, 9 |
| uBlock filters – Quick fixes | mending, at short notice | GNU General Public License version 3 | Yes, on the licence's conditions | **yes** | 2, 3, 4, 9 |
| uBlock filters – Badware risks | dangerous sites | GNU General Public License version 3 | Yes, on the licence's conditions | no: it is a list of dangerous sites, and works by stopping the tab's own document, which this blocker never does (BQ5). Protection from dangerous sites has no place in the roadmap yet | not worked out: the list is not taken |
| Peter Lowe's Ad and tracking server list | advertising and tracking, by host | None found for the list | Not stated | no: not stated (BL3) | 5 |
| Disconnect's tracker protection lists, which Firefox uses | tracking, by host and by company | Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International | Only for uses that are not commercial | no: only for uses that are not commercial (BL3). The licence apart: it is written in a form of its own, by company and category, for a blocker that works as Firefox's does; the six lists already cover its purpose | 6 |
| DuckDuckGo's tracker blocklists | tracking, by host and by company | Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International | Only for uses that are not commercial | no: only for uses that are not commercial (BL3). The licence apart: as for Disconnect's lists: a form of its own, for another kind of blocker | 6 |
| AdGuard Base filter | advertising | GNU General Public License version 3 | Yes, on the licence's conditions | no: it would be a third publisher to keep watch on, for the purpose that EasyList already serves, and the copy that was counted is larger than EasyList and EasyPrivacy together | not worked out: the list is not taken |
| Brave's own lists | advertising and tracking, and mending | Mozilla Public License 2.0 | Yes, on the licence's conditions | no: they are written for Brave's browser and lean on replacement files and scripts that this blocker does not use at first (BK3). To be looked at again when the library is in the tree | not worked out: the list is not taken |
| EasyList Cookie List | consent banners | Its header names Creative Commons Attribution 3.0; its publisher's licence page names two other licences for its repository, and says that some lists may be under other conditions | Not clear: two statements | no: not clear: two statements (BL3). The licence apart: nearly all of it hides parts of pages, which this blocker does not do at first (BK3); and hiding consent banners is a promise of its own that no document makes | 7 |
| Online Malicious URL Blocklist | dangerous sites | Creative Commons Zero 1.0 and the MIT License, by its project's page | Yes, on the licence's conditions | no: as for Badware risks: dangerous sites are another promise, not yet placed in the roadmap | not worked out: the list is not taken |

Ten rows say "Yes, on the licence's conditions". What those conditions ask of the makers is not worked out in this document. For the six lists that are taken it is the subject of questions 1 to 4 and 9 of section 12; for the four that are not, nobody has asked yet. Three things the design does whatever the answers are: every list is in the file unchanged, with the notices its publisher put on it ([BF3](#61-the-rules)); the browser names each list's publisher and licence (BL8); and the job keeps every file it has published ([BJ9](#81-the-rules)). Whether that is enough is part of those questions.

### 3.3 What each publisher says

Each was read on 11 December 2026. The headers of the lists were read by the script `measure.mjs` in the model's folder, and the licence line of each header is in the table of section 3.4.

- **EasyList and EasyPrivacy.** Their publisher's licence page says: "Unless otherwise noted, the contents of the EasyList repository (https://github.com/easylist) is dual licensed under the GNU General Public License version 3 of the License, or (at your option) any later version, and Creative Commons Attribution-ShareAlike 3.0 Unported, or (at your option) any later version." It goes on: "You may use and/or modify the files as permitted by either licence; if required, "The EasyList authors (https://easylist.to/)" should be attributed as the source of the material."[1] The header of each list points to that page. Of passing on, the first licence says that one "may convey verbatim copies of the Program's source code as you receive it, in any medium", provided that one publishes a copyright notice on each copy, keeps "intact all notices stating that this License and any non-permissive terms added in accord with section 7 apply to the code", keeps "intact all notices of the absence of any warranty", and gives "all recipients a copy of this License along with the Program".[2] The summary of the second says that one is free to "copy and redistribute the material in any medium or format for any purpose, even commercially", that one "must give appropriate credit, provide a link to the license, and indicate if changes were made", and, under the word ShareAlike: "If you remix, transform, or build upon the material, you must distribute your contributions under the same license as the original."[3] These are parts of the two texts, and each text has more. Which of the two the makers take the lists under, and what follows, is question 1.
- **The lists of the uBlock Origin project.** The header of each names the licence file of the project's repository, and that file is the GNU General Public License, version 3,[4] the first of the two licences quoted above.[2]
- **Peter Lowe's list.** No licence was found for it. The header of the list names a homepage and a policy and no licence. The homepage says: "Feel free to combine this list with yours or lists from other sites and put it up on the web, though!"[7] The same site has a page headed "The McRae General Public License", which says that it "applies to any work containing a notice placed by the copyright holder (that would be ME) saying it is uses the McRae General Public License", and that "it is strictly forbidden to redistribute or use the work in any manner that could possibly be construed as making anybody any money".[8] No such notice was found in the list or on its pages. Whether the sentence on the homepage is enough, and whether the other page bears on the list, is question 5. Until it is answered the list is left out (BL3). What is lost is counted in section 3.4.
- **Disconnect's lists, which Firefox uses.** Mozilla writes that "Firefox's Enhanced Tracking Protection features rely on lists of trackers maintained by Disconnect", and adds: "Mozilla does not maintain these lists."[10] Disconnect says: "The Tracker Protection lists are licensed under the Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International License."[9] The summary of that licence says: "You may not use the material for commercial purposes."[11] Whether this project's use would be commercial in that licence's sense is question 6. The list is left out (BL3). Section 3.2 gives a second reason, the licence apart, which is a judgement.
- **DuckDuckGo's tracker blocklists.** "DuckDuckGo Tracker Blocklists are licensed under the Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International License."[12] The same as for Disconnect's lists.
- **AdGuard's base list.** Its header names the licence file of AdGuard's repository of lists, which is the GNU General Public License, version 3.[13]
- **Brave's own lists.** The licence file of their repository is the Mozilla Public License, version 2.0,[15] the licence of this project's own files.
- **The EasyList Cookie List.** Its header names the licence Creative Commons Attribution 3.0 (section 3.4). Its publisher's licence page, quoted above, names two other licences for the contents of the publisher's repository, and adds: "Please be aware that files hosted externally and referenced in the repository, including but not limited to subscriptions other than EasyList, EasyPrivacy, EasyList Germany and EasyList Italy, may be available under other conditions; permission must be granted by the respective copyright holders to authorise the use of their material."[1] Which of these holds for this list is question 7, and until it is answered the list is left out (BL3).
- **The Online Malicious URL Blocklist.** Its project's page names its licences as "Creative Commons Zero v1.0 Universal and MIT License".[16] The same page names four sets of data that the list is made with, each on terms of its own. They were not looked into, since the list is not taken.

### 3.4 The lists, counted

Ten of the lists were fetched from their publishers on 11 December 2026 and counted by `measure.mjs`. Of AdGuard's base list, the copy was counted that AdGuard puts out for uBlock Origin, without the rules of EasyList. It counts lines with regular expressions; it is no blocking library, and a library will count somewhat differently. The numbers are there to give sizes: how large the file is, how much of each list the first version uses, and what leaving a list out costs.

| List | Bytes | Lines | Rules that stop a request | Rules that let one go | Rules that stop and name a copy | Rules of kinds that are not used | Lines of conditions | Licence line in its header |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| EasyList | 2,172,106 | 83,142 | 57,196 | 751 | 8 | 24,909 | 0 | `https://easylist.to/pages/licence.html` |
| EasyPrivacy | 1,529,137 | 57,817 | 56,091 | 862 | 30 | 54 | 0 | `https://easylist.to/pages/licence.html` |
| uBlock filters | 1,940,755 | 26,308 | 3,701 | 1,825 | 657 | 17,865 | 725 | `https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE` |
| uBlock filters – Privacy | 141,017 | 2,230 | 1,051 | 3 | 36 | 793 | 54 | `https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE` |
| uBlock filters – Unbreak | 179,000 | 2,887 | 368 | 1,234 | 242 | 730 | 51 | `https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE` |
| uBlock filters – Quick fixes | 72,275 | 451 | 64 | 22 | 14 | 266 | 32 | `https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE` |
| uBlock filters – Badware risks (not in the first file) | 160,343 | 4,966 | 4,604 | 2 | 1 | 142 | 32 | `https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE` |
| Peter Lowe's list (not in the first file) | 70,823 | 3,593 | 3,575 | 0 | 0 | 0 | 0 | none |
| EasyList Cookie List (not in the first file) | 910,182 | 26,238 | 1,692 | 431 | 0 | 23,320 | 2 | `http://creativecommons.org/licenses/by/3.0/` |
| AdGuard Base filter, in the copy without EasyList (not in the first file) | 4,459,788 | 73,405 | 20,765 | 3,541 | 696 | 32,321 | 0 | `https://github.com/AdguardTeam/AdguardFilters/blob/master/LICENSE` |

The six lists of the first file together: 6,034,290 bytes, and 1,860,252 bytes packed with gzip, which is 3.2 times less. Of their 172,835 lines, 124,155 are rules of the kinds the first version uses. The lines of conditions in uBlock filters: 301 that begin `!#if`, 123 `!#else` and 301 `!#endif`. Lines that ask for another file to be put in their place (`!#include`): 0 in the six lists, 1 in all ten. Rules with the option `webrtc`, in all ten lists: 0. Hosts in Peter Lowe's list: 3,575, of which 1,735 (49 in 100) are already stopped, for every kind of request, by a rule of the six lists that names the host or a host above it.

Three things follow from the table. The file is small: under 2 MB packed, where a limit of 16 MiB is set ([BC1](#71-the-rules)). The first version uses most of EasyList and EasyPrivacy, which are mostly rules that stop a request, and little of uBlock filters, which is mostly rules of kinds that are not used at first ([section 5.2](#52-the-kinds-of-rule)); its rules that let a request go are what it is taken for. And nearly half of the hosts in Peter Lowe's list are already stopped by the six lists, so leaving it out costs less than its size suggests; the count is a low one, since it looks only for rules that name a host and nothing more.

### 3.5 What a release may hold

| Answered in writing | Lists the file may hold | Lists it may not hold yet | May a release with a blocker go out? |
| --- | --- | --- | --- |
| None | none | EasyList; EasyPrivacy; uBlock filters; uBlock filters – Privacy; uBlock filters – Unbreak; uBlock filters – Quick fixes | no: there is no list to block with (BL5) |
| Questions 2, 3, 4 and 9 | uBlock filters; uBlock filters – Privacy; uBlock filters – Unbreak; uBlock filters – Quick fixes | EasyList; EasyPrivacy | yes, with those lists alone |
| Questions 1, 2, 3, 4 and 9 | EasyList; EasyPrivacy; uBlock filters; uBlock filters – Privacy; uBlock filters – Unbreak; uBlock filters – Quick fixes | none | yes |
| All nine | EasyList; EasyPrivacy; uBlock filters; uBlock filters – Privacy; uBlock filters – Unbreak; uBlock filters – Quick fixes | none | yes |

The first row is today. Questions 1 to 4 and 9 concern the six lists; questions 5 to 7 concern lists that are left out, and question 8 the replacement files of [section 5.2](#52-the-kinds-of-rule). A list that BL3 leaves out does not come in because every question has been answered: it comes in when an answer makes its row in section 3.2 say that it may be passed on, and that is a change to this document.

### 3.6 What the browser shows

The page of licences and notices belongs to #179, and its place in Settings to [the specification of settings](ux/settings.md#57-about). This is what it has to hold for the lists, read from the table of contents of the file in use. The example was printed by the model from its made-up lists file; the words around the values are proposals for #179.

```text
EasyList
  By The EasyList authors (https://easylist.to/).
  Licence: GNU General Public License version 3 or later, or Creative Commons Attribution-ShareAlike 3.0 Unported or later (https://easylist.to/pages/licence.html)
  From https://easylist.to/easylist/easylist.txt, as it was on 2027-03-02. In this browser unchanged.
uBlock filters
  By The uBlock Origin project (https://github.com/uBlockOrigin/uAssets).
  Licence: GNU General Public License version 3 (https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE)
  From https://ublockorigin.github.io/uAssets/filters/filters.min.txt, as it was on 2027-02-27. In this browser unchanged.
The makers' own list
  By The makers of this browser.
  Licence: Mozilla Public License 2.0 (https://mozilla.org/MPL/2.0/)
  From the browser's repository, as it was on 2027-03-02. In this browser unchanged.
```

The texts of the licences themselves are shipped with the browser, as #179 asks for every part. Which texts the lists need is part of question 1.

### 3.7 Beside the others

No browser was run for this document. What others do is taken from their own files and pages, read on 11 December 2026.

| Question | What others do | Ours |
| --- | --- | --- |
| Which lists are used from the start? | uBlock Origin's table of lists has nine that are not marked `off`, among them EasyList, EasyPrivacy and Peter Lowe's list.[6] Brave "heavily uses the community-maintained EasyList, EasyPrivacy and uBlock Origin filter lists by default".[14] Firefox's protection relies "on lists of trackers maintained by Disconnect".[10] | EasyList, EasyPrivacy, four lists of the uBlock Origin project, and the makers' own (BL4) |
| Who writes the lists? | Mozilla says of the lists Firefox uses: "Mozilla does not maintain these lists."[10] Brave keeps lists of its own beside the community's.[14] | Others write them; the makers' own list only mends (BL7) |
| Does the maker's blocker run scripts that a list names? | The library the roadmap names "uses uBlock Origin-compatible resources for scriptlet injection and redirect rules",[20] and has a way to "limit the risk of third-party lists having access to powerful scriptlets".[19] | Not in the first version ([BK3](#51-the-rules)) |

## 4. The two modes

| Protection mode | Lists the blocker reads | Kinds of rule it uses | Requests it is asked about |
| --- | --- | --- | --- |
| User-friendly | EasyList; EasyPrivacy; uBlock filters; uBlock filters – Privacy; uBlock filters – Unbreak; uBlock filters – Quick fixes; the makers' own list | those of section 5.2 | those of section 9 |
| Privacy first | EasyList; EasyPrivacy; uBlock filters; uBlock filters – Privacy; uBlock filters – Unbreak; uBlock filters – Quick fixes; the makers' own list | those of section 5.2 | those of section 9 |

The two rows are the same on purpose (BL6), and the model fails if they differ. What a mode does change is in [section 7.1 of the first-run screen](first-run.md#71-what-each-mode-sets): four settings, none of them the blocker's. The switch `blocking.enabled` and the list of sites where blocking is off are the same in both modes too ([section 13 of the site button](ux/site-button.md#13-settings-this-specification-needs)).

## 5. What the blocker uses of a list

**The library that was assumed.** This document does not choose the library that matches requests against rules. To reason about what a lists file must hold, it assumed the one the roadmap names: `adblock`, Brave's library, in version 0.13.7, which was the newest on 11 December 2026. The reasons are that the roadmap names it, that [the site button's specification](ux/site-button.md#62-what-the-interface-needs-from-the-blocker) already shows how its answers fit the interface, and that it reads the syntax in which all six lists are written: its own page lists "uBlock Origin syntax extensions" among what it offers.[20] Its documentation and four files of its published source were read, and the whole of that source was searched for four words (BK4). It was not built or run. Nothing in sections 6 to 9 needs this library: another one that reads the same syntax would be handed the same file.

**Chosen since (issue #248).** The blocker was built with this library, behind the crate `preck-blocker`, after it had been compared with a small matcher of our own; the choice, the alternatives and what was measured are in [decision record 0005](../decisions/0005-blocker-library.md). The reading of conditions (BK4) was tried there: the library does take `!#if`, `!#else` and `!#endif` for comments, as read below, and the crate works the conditions out before the library sees a list.

### 5.1 The rules

**BK1. In the first version the blocker stops requests and lets requests go.** Those are the first two answers of [the site button's rule SE2](ux/site-button.md#62-what-the-interface-needs-from-the-blocker), which says that a blocker giving only those two "is enough". The kinds of rule that lead to them are used; [section 5.2](#52-the-kinds-of-rule) lists every kind.

**BK2. A rule that this version cannot read is skipped.** It is not guessed at, and it does not make the list unusable. The lists are written for several blockers and gain new kinds of rule over the years; a file that today's browser reads has to be readable by last year's too ([BF1](#61-the-rules)). The assumed library works this way: "Filters that cannot be parsed successfully are ignored."[18]

**BK3. A kind of rule that is not used is skipped on the computer, and stays in the file.** The lists are in the file unchanged ([BF3](#61-the-rules)), so they hold rules that hide parts of pages, run scripts in pages, change addresses and add security policies. The first version uses none of them. A rule that stops a request and names a harmless copy to give the page in its place is used as a rule that stops: the request is not sent, and no copy is given. The assumed library does the same when it has no copies to give; its code says: "It's acceptable to pass no redirection if no matching resource is loaded."[22] Each further kind comes in by a change to this document first, with a test of its own, because each one lets a file from outside do more to a page.

**BK4. A rule under a condition is used only if the condition holds for this browser.** The lists of the uBlock Origin project put some rules between a line such as `!#if env_mobile` and a line `!#endif`, sometimes with a line `!#else` between the two; section 3.4 counts these lines. A rule after `!#if` is used only if the condition is true of this browser, and a rule after `!#else` only if it is not. Which names are true is a short table for whoever builds the blocker to set, and to add to this document. Where a condition cannot be read, neither side is used. The assumed library does not do this by itself: a search of every file of its published source for `#if`, `#else`, `#endif` and `#include` found nothing, so by reading it takes such a line for a comment and the rules on both sides for ordinary rules. The browser therefore works the conditions out before it hands a list to the library. That was read, not tried ([BT2](#10-tests)).

**BK5. A list gives the browser nothing to run and nothing to fetch.** In the first version no rule makes the browser run code, load a file or contact an address. A line that asks for another file to be put in its place (`!#include`) is not followed; none of the six lists has one (section 3.4). The worst that a bad list can do is stop too much, which breaks sites, or stop too little. The checks of sections 7 and 8 are there for the first, and the switch in the site button's panel is the person's own remedy for it.

### 5.2 The kinds of rule

| A rule that says | For example | Used in the first version? | What the blocker answers | Why |
| --- | --- | --- | --- | --- |
| Stop a request | `||ads.example^` | yes | Stop it | This is what the blocker is for |
| Let a request go that another rule would stop | `@@||ads.example/player.js` | yes | Let it go | Without these, the rules that stop break sites |
| Narrow either of those: by what the request is for, by whose page asks, or to another site only | `$script,third-party,domain=news.example` | yes | as the rule it narrows | A rule without its limits would stop more than its writer meant |
| Withdraw another rule, or put a rule beyond exceptions | `$badfilter`, `$important` | yes | as the rule it changes | They are how a list's writers correct a rule |
| Stop a request and hand the page a harmless copy | `$redirect=noop.js` | the stop, not the copy | Stop it; no copy is given | The copies are files of another project's program (question 8 of section 12). The request is stopped all the same (BK3) |
| Name a harmless copy for a request that another rule stops | `$redirect-rule=noop.js` | no | none | It stops nothing by itself, and no copy is given |
| Send a request with part of its address removed | `$removeparam=utm_source` | no | Let it go, unchanged | The site button's rule SE2 allows it; each further answer gets its own change to this document, and its own tests |
| Add a security policy to a page | `$csp=script-src 'self'` | no | none | It changes what a page may do, and is no answer of SE2 |
| Hide a part of a page | `##.ad-banner` | no | none | The site button's rule SE5 allows it later. It needs a way into the page that was not looked for |
| Run a script of the blocker's inside a page | `##+js(set-constant, ads, false)` | no | none | The scripts are another project's program (question 8), and each can change what a page does |
| Change a page's text or an answer before it is read | `##^script:has-text(ads)`, `$replace=...` | no | none | As for scripts |
| Anything this version of the browser cannot read |  | no | none | A rule that is not understood is skipped, and never guessed at (BK2) |

The examples are in the syntax of the lists. The names `ads.example` and `news.example` are made up.

### 5.3 Rules at work

Twenty questions put to the model's blocker, which was built from three made-up lists: one that stands for EasyList, one for uBlock filters, and the makers' own. The model reads a condition only if it is one name, with or without `!` before it; the last two rows belong to [BQ9](#91-the-rules).

| The page asks for | As | The page is | The blocker answers | Why |
| --- | --- | --- | --- | --- |
| `https://ads.example/a.js` | script | `https://news.example/` | stop | A rule that stops: `||ads.example^` |
| `https://ads.example/player.js` | script | `https://news.example/` | let go | A rule that lets go: `@@||ads.example/player.js` |
| `https://ads.example/needed.js` | script | `https://shop.example/` | let go | A rule of the makers' own list lets it go (BL7) |
| `https://ads.example/forced.js` | script | `https://news.example/` | stop | A rule lets it go, and a rule with `$important` puts the stop beyond that |
| `https://banners.example/b.png` | image | `https://news.example/` | stop | `||banners.example^$third-party`, asked for by another site |
| `https://banners.example/b.png` | image | `https://banners.example/` | let go | The same rule; the page is of the same site |
| `https://widgets.example/w.js` | script | `https://news.example/` | stop | `||widgets.example^$script,domain=news.example`, on a page of that site |
| `https://widgets.example/w.js` | script | `https://shop.example/` | let go | The same rule; the page is of another site than the rule names |
| `https://tracker.example/t.js` | script | `https://news.example/` | stop | A rule that stops and names a copy: the stop is used, and no copy is given (BK3) |
| `https://tracker.example/pixel.gif` | image | `https://news.example/` | let go | A rule with `redirect-rule` only names a copy for a request that another rule stops, and none does; the rule above is for scripts |
| `https://metrics.example/m?id=7` | xhr | `https://news.example/` | let go | A rule that would change the address is not used (BK3); the request goes out unchanged |
| `https://mobile-only.example/x.js` | script | `https://news.example/` | let go | The rule stands under a condition that does not hold (BK4) |
| `https://not-mobile.example/x.js` | script | `https://news.example/` | stop | The rule stands after the `!#else` of that condition, and so is used (BK4) |
| `https://two-names.example/x.js` | script | `https://news.example/` | let go | The rule stands under a condition that this model cannot read (BK4) |
| `https://other-names.example/x.js` | script | `https://news.example/` | let go | The rule stands after the `!#else` of that condition: neither side of a condition that cannot be read is used (BK4) |
| `https://old.example/x.js` | script | `https://news.example/` | let go | The rule was withdrawn by `$badfilter` |
| `https://later.example/x.js` | script | `https://news.example/` | let go | The rule has an option this version cannot read, and is skipped (BK2) |
| `https://example.org/app.js` | script | `https://example.org/` | let go | No rule names it |
| `stun:stun.ads.example:3478` | other | `https://news.example/` | let go | A call's server, by its own address: the model's blocker, like the assumed library, answers only for addresses that begin with `http` or `ws` |
| `https://stun.ads.example/` | other | `https://news.example/` | stop | The same server, asked about by its host (BQ9): `||ads.example^` |

## 6. The lists file

### 6.1 The rules

**BF1. One form, for every version of the browser.** The index names one lists file for everybody ([rules UV1 and UV6 of own requests](own-requests.md#62-the-rules)), and the request for it is the same from every copy ([its rule UC1](own-requests.md#52-the-rules)). So the file that is published today has to be readable by every version of the browser that is still in use. The form of this section is therefore meant to stay. What is new comes inside it: a new kind of rule in a list, which older versions skip (BK2), or a new entry in the table of contents, which older versions do not look at. A second form would need a second file in the index. That would be a change to own requests under [its rule UR4](own-requests.md#4-the-rules-about-the-list), and the request would then show which generation of the browser a copy is.

**BF2. A packed file with three parts.** The file is packed with gzip. Unpacked, it is:

1. one line, `blocker-lists 1`, which names the form;
2. one line that is the table of contents, written as JSON;
3. the lists, one after another, with nothing between them.

Each of the first two lines ends with a line feed. gzip is used because the engine's tree already holds a library that unpacks it (`flate2` in `Cargo.lock`), and because the request asks for the file as it is ([`Accept-Encoding: identity`, rule UC2 of own requests](own-requests.md#52-the-rules)), so a file that is not packed would cost three times the traffic (section 3.4).

**BF3. Every list is in the file as its publisher put it out.** Byte for byte, from its first line to its last: nothing is taken out, nothing is added, and nothing is put in another order. The header of a list, with its title, its version and its licence line, is part of it and stays. Which rules are used is decided on the computer (BK1 to BK4), and not by cutting the list. Three things are gained: the notices that the publishers put on their lists reach every copy; anyone can take a list out of the file and compare it with the publisher's own; and a later version of the browser that uses a further kind of rule finds the rules already there.

**BF4. The table of contents says what is in the file.** It holds the number of the form; the date of the file, which is the date the index gives for it; and for each list, in the order in which the lists follow: a short name for programs, its name, its publisher, its licence, the address where that licence is stated, where the list came from, when this copy of it was first fetched, its length in bytes and its SHA-256. It also holds the examples of BF5. The job writes nothing else into it, and nothing about any copy or any person: the file is the same for everybody ([rule UL3 of own requests](own-requests.md#82-the-rules)). An entry that a version of the browser does not know is not looked at (BF1).

**BF5. The file carries its own examples.** The table of contents holds up to 32 example requests, each with the answer the blocker must give: stop, or let go. There is at least one of each. They use two made-up names that end in `.invalid`, one of which the makers' own list stops (BL7), and `example.org`. The browser tries them after it has read the lists ([BC8](#71-the-rules)). A file whose lists can be read, and which all the same stops everything or nothing, is caught by its own examples on the computer, by the version of the blocker that is about to use it.

**BF6. The file is not the library's own compiled form.** The assumed library can write out what it has built from the lists and read it back faster. Its documentation says of that form: "There is no guarantee that later versions of the format will be deserializable across minor versions of adblock-rust; the format is provided only as a caching optimization."[17] A form that changes with the library cannot be the one file for every version (BF1). A browser may keep such a compiled copy in the profile, made on the computer from a lists file that passed every check, and never fetched. If the compiled copy does not load, it is made again. Whether the first version needs one depends on how long building takes at a start, which was not measured.

**BF7. The file has no signature of its own.** It is used only if its length and its SHA-256 are those in the index, and the index is signed ([rules UV2 and UV5 of own requests](own-requests.md#62-the-rules)). One signature and one key are enough, and how they are made and kept is the updater's design (#221).

### 6.2 The start of a lists file

```text
blocker-lists 1
{
  "format": 1,
  "date": "2027-03-02",
  "lists": [
    {
      "id": "easylist",
      "name": "EasyList",
      "publisher": "The EasyList authors (https://easylist.to/)",
      "licence": "GNU General Public License version 3 or later, or Creative Commons Attribution-ShareAlike 3.0 Unported or later",
      "licence_at": "https://easylist.to/pages/licence.html",
      "source": "https://easylist.to/easylist/easylist.txt",
      "fetched": "2027-03-02T04:00:12Z",
      "length": 172,
      "sha256": "970a75ba9e9a650a621172053adfaf2afcdca8dbe634c9a0261aa4799c92cd64"
    },
    {
      "id": "ublock-filters",
      "name": "uBlock filters",
      "publisher": "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)",
      "licence": "GNU General Public License version 3",
      "licence_at": "https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE",
      "source": "https://ublockorigin.github.io/uAssets/filters/filters.min.txt",
      "fetched": "2027-02-27T04:00:15Z",
      "length": 650,
      "sha256": "42e33b4ff6defa705b8024bc119385a505655daf99b105cb21742c999ad31c7f"
    },
    {
      "id": "own",
      "name": "The makers' own list",
      "publisher": "The makers of this browser",
      "licence": "Mozilla Public License 2.0",
      "licence_at": "https://mozilla.org/MPL/2.0/",
      "source": "the browser's repository",
      "fetched": "2027-03-02T04:00:00Z",
      "length": 289,
      "sha256": "516c19dc35094682c660b081bb105530b26a35c8114dae741dfd30e3cbab741b"
    }
  ],
  "examples": [
    {
      "address": "https://stopped.lists-check.invalid/a.js",
      "for": "script",
      "page": "https://example.org/",
      "answer": "stop"
    },
    {
      "address": "https://let-go.lists-check.invalid/a.js",
      "for": "script",
      "page": "https://example.org/",
      "answer": "let go"
    },
    {
      "address": "https://example.org/style.css",
      "for": "stylesheet",
      "page": "https://example.org/",
      "answer": "let go"
    }
  ]
}
[Adblock Plus 2.0]
! Title: EasyList
! Licence: https://easylist.to/pages/licence.html
||ads.example^
... the rest of EasyList, then the other lists, each as it was fetched ...
```

This is the unpacked file. Every value is made up, and the three lists are a few lines each. The table of contents is one line in the file; it is drawn over several here so that it can be read.

## 7. What the browser checks before it uses a file

### 7.1 The rules

The checks are made in this order, each on the whole file before the next, and the first one that fails ends them. They are made on every lists file before the blocker reads it: one that was just fetched, the one kept in the profile, and the one inside the browser.

**BC1. Its length.** The file is as long as the index says, and no longer than 16 MiB. The door stops reading at the length that the index names ([rule UC6 of own requests](own-requests.md#52-the-rules)). The 16 MiB are a judgement: about nine times today's file. A file that the index names as longer is not fetched at all ([section 7.4](#74-before-a-file-is-fetched)).

**BC2. Its SHA-256.** It is the one the index names ([rule UV5 of own requests](own-requests.md#62-the-rules)). This is the check that ties the file to the makers' signature (BF7). For the file inside the browser, the length, the SHA-256 and the date are written into the browser when it is built. For the file kept in the profile, they are the ones it was accepted with, kept beside it. Checking the kept file again at each start finds a file that a failing disk or a broken write has damaged. It does not protect against someone who can write into the profile, who can change the file and what is kept beside it; the assumed library says of its own stored form: "A local rewrite of the stored file is outside this crate’s threat model."[17]

**BC3. It unpacks, within a limit.** It is a gzip file, and unpacked it is no longer than 64 MiB. A small file can be made that unpacks to a very large one, so the limit is kept while unpacking, not afterwards. The 64 MiB are a judgement: about eleven times today's lists.

**BC4. Its first line.** It is `blocker-lists 1`. A file that begins `blocker-lists` with another number is in a form this version does not know, and is not used; BF1 is there so that this does not happen.

**BC5. Its table of contents.** It can be read, and so can every entry of it that this version uses. It names at least one list and at most 32, and at most 32 examples. Its date is the one the index names. The lengths it gives fit the file exactly, and each list has the SHA-256 it gives. An entry that this version does not know is not looked at (BF1).

**BC6. Every list can be shown and is text.** Each list has a name, a publisher, a licence, the address where that licence is stated, and a line that says where the list came from: the browser shows them (BL8), and a list that cannot be credited is not used. Each list is text in UTF-8.

**BC7. Never backwards.** A file with an earlier date than the lists in use does not replace them ([rule UV3 of own requests](own-requests.md#62-the-rules)).

**BC8. The blocker can be built from it, and its examples come out right.** At least one rule can be read. Every example of the table of contents gets the answer the file says, and there is at least one example of each answer (BF5).

**BC9. At a start, the newer of the two files that pass.** The browser holds two lists files: the one inside it ([rule UV6 of own requests](own-requests.md#62-the-rules)) and, once newer lists have been fetched, one in the profile. At a start each is checked, and the blocker reads the newer of those that pass. After an update of the browser that can be the one inside it. If neither passes, the blocker cannot start, and [the site button's rule SE6](ux/site-button.md#62-what-the-interface-needs-from-the-blocker) says what the person sees.

**BC10. A file that fails is not used, and nothing is sent because of it.** The blocker goes on with the lists it had, and a fetched file that fails is deleted. Nothing is sent to anyone because of the failure ([rule UC8 of own requests](own-requests.md#52-the-rules)), and the person is told only when no lists can be loaded at all (BC9). A file that fails BC1 or BC2 did not arrive as the index names it: that is a failed check in the sense of own requests, and it is tried again by its rule UW5. A file that passes both and fails a later check is the file the makers published, and fetching it again would bring the same bytes. For the timing of own requests that check has worked, since the host answered as the index says. The browser keeps the file's SHA-256 and does not fetch that file a second time; it fetches the next one that the index names. Own requests says that the lists file is fetched "if the index names a lists file other than the one the browser holds"; [section 7.4](#74-before-a-file-is-fetched) adds three cases to that, and [follow-up 13](#14-proposed-follow-ups) hands them over.

**BC11. Newer lists are put to use whole.** The blocker is built anew from the new file, beside the one that is answering, and takes its place when it is ready; the assumed library is made for that: "Making changes to the rules loaded is accomplished by creating a new engine to replace it."[17] Open pages are not reloaded, and their counts stay. Nothing is said; [section 10 of own requests](own-requests.md#10-what-the-person-sees) has it: "New lists are put to use without a word."

### 7.2 Files, worked

| # | The browser is handed | Used | Why |
| --- | --- | --- | --- |
| 1 | The lists file of the example, as the index names it | yes | Every check passed |
| 2 | The same, with an entry in its table of contents that this version does not know | yes | Every check passed |
| 3 | The file of the example, cut short by one byte | no | Its length is not the one the index names (BC1, UV5) |
| 4 | The same length, with one byte changed | no | Its SHA-256 is not the one the index names (BC2, UV5) |
| 5 | A file of 16 MiB and one byte | no | It is larger than a lists file may be (BC1) |
| 6 | The lists and the table of contents, not packed | no | It cannot be unpacked (BC3) |
| 7 | A small file that unpacks to more than 64 MiB | no | Unpacked, it is larger than lists may be (BC3) |
| 8 | A file that begins `blocker-lists 2` | no | It is in a form that this version does not know (BC4) |
| 9 | A packed file of some other kind | no | It does not begin as a lists file does (BC4) |
| 10 | A table of contents that is cut off in the middle | no | Its table of contents cannot be read (BC5) |
| 11 | A table of contents with 33 lists | no | Its table of contents names too few or too many things (BC5) |
| 12 | An example that names no page | no | Its table of contents cannot be read (BC5) |
| 13 | A table of contents that says 3 March where the index says 2 March | no | Its date is not the one the index names (BC5) |
| 14 | A table of contents whose lengths are one byte out | no | The lengths in its table of contents do not fit the file (BC5) |
| 15 | A list that is not the one its table of contents names | no | The list ublock-filters is not the one its table of contents names (BC5) |
| 16 | Something after the last list | no | The lengths in its table of contents do not fit the file (BC5) |
| 17 | A list with no licence in the table of contents | no | The list ublock-filters lacks something that has to be shown: its name, its publisher, its licence, where that licence is stated or where the list came from (BC6) |
| 18 | A list that is not text | no | The list ublock-filters is not text (BC6) |
| 19 | The first list is not text, and the second is not the one the table of contents names | no | The list ublock-filters is not the one its table of contents names (BC5) |
| 20 | A good file of 2 March, while the blocker has lists of 9 March | no | It is older than the lists in use (BC7, UV3) |
| 21 | A file whose own example says that `https://example.org/style.css` is stopped | no | One of its own examples comes out wrong: https://example.org/style.css should be "stop" and is "let go" (BC8) |
| 22 | A file in which a new rule stops `https://example.org/style.css` | no | One of its own examples comes out wrong: https://example.org/style.css should be "let go" and is "stop" (BC8) |
| 23 | A file whose lists hold comments only | no | No rule in it could be read (BC8) |
| 24 | A file with no examples | no | It has no example of each answer (BC8) |

The index of the example names a lists file of 2 March 2027; the values are made up. Row 2 is a file from a later year, which this version uses all the same (BF1). Rows 3 and 4 are files that did not arrive as the index names them. Row 20 is a good file that comes too late. Row 19 shows the order: the whole table of contents is checked (BC5) before any list is looked at (BC6). Every other row from 5 on is a file that the index does name, so a file that the makers' job built wrongly: the job's own checks ([section 8](#8-the-makers-job)) are there to stop these before they are published, and these checks are there for the day they do not. The model builds each file and puts it through the checks; it fails if a row stops at another check than the one the table names.

### 7.3 At a start

| The state | The file in the profile | The file inside the browser | The blocker reads | Blocking |
| --- | --- | --- | --- | --- |
| A new profile | none | of 2027-03-02; passes | the file inside the browser, of 2027-03-02 | on |
| Lists of 9 March were fetched | of 2027-03-09; passes | of 2027-03-02; passes | the file in the profile, of 2027-03-09 | on |
| The browser was updated; the new version holds lists of 20 March | of 2027-03-09; passes | of 2027-03-20; passes | the file inside the browser, of 2027-03-20 | on |
| The file in the profile is damaged | of 2027-03-09; fails a check | of 2027-03-02; passes | the file inside the browser, of 2027-03-02 | on |
| The file inside the browser is damaged | of 2027-03-09; passes | of 2027-03-02; fails a check | the file in the profile, of 2027-03-09 | on |
| Both are damaged | of 2027-03-09; fails a check | of 2027-03-02; fails a check | none | not working: its lists could not be loaded (SE6) |
| A new profile, and the file inside the browser is damaged | none | of 2027-03-02; fails a check | none | not working: its lists could not be loaded (SE6) |

### 7.4 Before a file is fetched

| The index names | Fetched? | Why |
| --- | --- | --- |
| The file the browser holds | no | It is the file the browser holds |
| Another file, of 9 March | yes | It is another file than the one the browser holds, and not older |
| Another file of the same day | yes | It is another file than the one the browser holds, and not older |
| A file of 20 MiB | no | The index names it as larger than a lists file may be (BC1) |
| A file of 1 March | no | The index names it as older than the lists in use (BC7) |
| A file that arrived once as the index names it, and failed a later check | no | It arrived once as the index names it, and this version could not use it (BC10) |

The browser holds lists of 2 March 2027. Nothing here changes a request: each row decides only whether request O2 is made, from what the signed index says and from what the browser keeps ([section 13](#13-settings-this-specification-needs)).

## 8. The makers' job

### 8.1 The rules

**BJ1. One job, on the makers' machines, once a day.** It is the only thing that asks the lists' publishers for anything ([rule UV7 of own requests](own-requests.md#62-the-rules)). It is no part of the browser. Once a day is a judgement: the headers of EasyList and EasyPrivacy name four days as the time after which a copy is out of date, those of the uBlock Origin project's lists five or seven days, and that of its quick fixes twelve hours (read by `measure.mjs`, and kept in `measured.json`).

**BJ2. The job's table is a file in the repository.** It has one row for each list: its short name, its name, its publisher, the address it is fetched from, its licence, where that licence is stated, the licence line expected in its header, what stood at that address when it was read, as a SHA-256, the day those were last read, and whether the row is cleared, which means that BL5 is met for it. For the file that is published, the job fetches the rows that are cleared and no others. For test builds it builds a second file, from every row; that file is never put on the host or into a release (BL5). The table is changed by pull request, together with section 3.2 of this document (BL1).

**BJ3. Each list is fetched from its publisher's own address, over an encrypted connection.** At most once a day. The job says honestly what it is, with a name and an address of the project where its purpose can be read, as the roadmap asks of the browser. A list that cannot be fetched stays at its last good copy.

**BJ4. The header and the licence have to be the expected ones.** The list's title is the row's name, and its licence line is the row's. The job also fetches what stands at the address where the licence is stated, and compares it with what stood there when it was read (BL2); for all six lists the line in the header is only a link to that place (section 3.4). If any of the three differs, the list is held: it stays at its last good copy, and a person looks. A change there may mean a changed licence, and BL2 and BL3 then have to be gone through again before a newer copy is passed on.

**BJ5. A list that changed size out of all proportion is held.** One that lost more than half of its length since its last good copy, or more than doubled, is held. Both bounds are judgements.

**BJ6. The job tries its own requests before it publishes.** It builds a blocker from the lists, as the browser would, and puts a fixed set of requests to it. Some must be let go: for each of the sites in `compatibility-target-sites.csv`, requests to the site's own name from its own pages. Some must be stopped: the made-up name of BF5. It does this three times. First with the last good copy of every list: if those answers are wrong, the set or the blocker has changed, nothing is published, and a person looks. Then with today's copy of one list at a time, among the last good copies of the others: a list whose new copy makes an answer wrong is held. Last with everything that is left: if an answer is wrong only now, two new copies do not go together, nothing is published, and a person looks. The set is a file in the repository and is changed by pull request. It is tried with the blocker of the newest release and with that of the oldest version that is still supported (BF1).

**BJ7. A held list is somebody's task.** The job tells the makers each day which lists are held and why. After 14 days a held list is a person's decision: mend the row, or take the list out of the table by pull request. The 14 days are a judgement.

**BJ8. The file is built as section 6 says, and published only when it has changed.** The lists go in in the order of the table, unchanged (BF3). The same lists and the same rows give the same file, byte for byte: the time given for a list is the time at which that copy of it was first fetched, and the packing writes no time and no file name into its header. A new file is published when a list has changed, or what the table of contents shows of a list, or the examples; it gets the day's date. The job hands the file, its length, its SHA-256 and its date to whoever signs the index. The job holds no key that signs anything (#221).

**BJ9. Every published file is kept.** The makers keep each lists file they have published, so that the lists can be had exactly as they were passed on. For how long is part of question 9.

**BJ10. Every build contains the newest published file.** [Rule UV6 of own requests](own-requests.md#62-the-rules) puts a lists file into every build. It is the newest that the job has published when the build is made, and its SHA-256 is written down with the build, in the component list that the roadmap asks for. This matters more since the updating of the lists may be off in a new profile ([rule UO2 of own requests](own-requests.md#91-the-rules)): for a person who never turns it on, the lists inside the browser are the lists.

### 8.2 The job's table

One row, as an example. The values are those of 11 December 2026.

| Field | Value |
| --- | --- |
| Short name | `easylist` |
| Name | EasyList |
| Publisher | The EasyList authors (https://easylist.to/) |
| Fetched from | `https://easylist.to/easylist/easylist.txt` |
| Licence | as section 3.2 has it |
| Stated at | `https://easylist.to/pages/licence.html` |
| Licence line expected in the header | `https://easylist.to/pages/licence.html` |
| What stood at that address | the SHA-256 of the page as it was read on that day |
| Last read | 11 December 2026 |
| Cleared | no: questions 1, 2, 3, 4 and 9 are open |

### 8.3 The job, worked

| # | The run | EasyList | EasyPrivacy | uBlock filters | A new lists file? |
| --- | --- | --- | --- | --- | --- |
| 1 | Every list came, and two have changed | today's | today's | today's | yes: a new lists file, for the index (BJ8) |
| 2 | Every list came, and none has changed | today's | today's | today's | no: nothing changed (BJ8) |
| 3 | EasyPrivacy could not be fetched; EasyList has changed | today's | the last good copy: it could not be fetched (BJ3) | today's | yes: a new lists file, for the index (BJ8) |
| 4 | A changed uBlock filters came from an address that begins `http:` | today's | today's | the last good copy: it did not come over an encrypted connection (BJ3) | no: nothing changed (BJ8) |
| 5 | The header of a changed uBlock filters names another licence | today's | today's | the last good copy: the licence line in its header has changed (BJ4) | no: nothing changed (BJ8) |
| 6 | The licence file of the uBlock Origin project is no longer the one that was read | today's | today's | the last good copy: what stands at the address where its licence is stated has changed (BJ4) | no: nothing changed (BJ8) |
| 7 | The header of a changed EasyPrivacy says "Title: EasyList" | today's | the last good copy: its header names another list (BJ4) | today's | no: nothing changed (BJ8) |
| 8 | EasyList came with 40 rules where its last good copy has 100 | the last good copy: it has lost more than half of its length since its last good copy (BJ5) | today's | today's | no: nothing changed (BJ8) |
| 9 | EasyList came three times as long as its last good copy | the last good copy: it has more than doubled since its last good copy (BJ5) | today's | today's | no: nothing changed (BJ8) |
| 10 | A new rule of EasyList stops `https://example.org/style.css`, which the job expects to be let go; EasyPrivacy has changed | the last good copy: with it, the job's own requests come out wrong (BJ6) | today's | today's | yes: a new lists file, for the index (BJ8) |
| 11 | EasyList and EasyPrivacy each came with such a rule; uBlock filters has changed | the last good copy: with it, the job's own requests come out wrong (BJ6) | the last good copy: with it, the job's own requests come out wrong (BJ6) | today's | yes: a new lists file, for the index (BJ8) |
| 12 | The job's requests have gained `https://example.org/style.css`, which the last good copy of EasyList stops as well; EasyPrivacy has changed | today's | today's | today's | no: the last good copies themselves give wrong answers: the job's requests or the blocker have changed, and a person looks (BJ6) |
| 13 | The row of EasyPrivacy is not cleared | today's | not fetched: its row is not cleared (BJ2) | today's | yes: a new lists file, for the index (BJ8) |
| 14 | No list has changed; the name of EasyList's licence in its row was corrected by pull request | today's | today's | today's | yes: a new lists file, for the index (BJ8) |
| 15 | No row is cleared | not fetched: its row is not cleared (BJ2) | not fetched: its row is not cleared (BJ2) | not fetched: its row is not cleared (BJ2) | no: there is no list to put in a file |
| 16 | The run for test builds, with no row cleared | today's | today's | today's | yes: a file for test builds, which goes to no host and into no release (BJ2) |

A list in its thirteenth day of being held is "held for 13 days: the makers are told (BJ7)"; on the fourteenth it is "held for 14 days: a person decides whether to mend the row or to take the list out (BJ7)".

The last file that was published holds a good copy of each of three lists; the lists are made up, and the job is shown with three so that the table can be read. In rows 4 to 9 the one list that changed is held, so the file would be the same as the last one and none is published. In rows 10 and 11 another list has changed as well, so a new file goes out with the last good copies of the held lists in it. In row 12 no copy of EasyList gives the right answers, so nothing is published. Row 14 is a file that differs from the last one only in its table of contents. Row 15 is today (BL5), and row 16 is the second file of BJ2.

## 9. What the blocker is asked

### 9.1 The rules

**BQ1. While blocking is on for the site, every request that a page causes is asked about before it goes out, the tab's own document apart.** That is [the site button's rule SE1](ux/site-button.md#62-what-the-interface-needs-from-the-blocker), with the two limits that its specification already sets: where blocking is off, for the site or for every site, the blocker is not asked (its rule SE4), and the tab's own document is never stopped (BQ5). It holds from the first moment: a request that a page causes while the lists are still being read at a start waits until the blocker can answer, or until it is known that it cannot start (BC9). A tab that is restored at a start is not a way round the blocker.

**BQ2. The engine's additions are asked about too.** A page causes requests that neither the person nor a script of the page asked for at that moment; [section 3.5 of own requests](own-requests.md#35-requests-the-engine-adds-while-it-loads-a-page) lists eight kinds. Within BQ1, none of them goes out unasked. One that has an address of its own gets a question of its own. One that only prepares another request, the preflight, goes by the answer to that request. [Section 9.2](#92-the-requests-the-engine-adds) has a row for each.

**BQ3. A request made by reading ahead is stopped, and is counted when the page asks for itself.** The engine reads ahead in a page and fetches what the page will need. If the blocker stops such a request, nothing is fetched, and the stop adds to no number: when the page comes to the place, it asks for the file itself, the blocker is asked again, and that stop is the one the site button counts. Counting both would show two blocked requests for every blocked script that stands in a page's text, although the page names the address once. Where a page itself names an address twice, as with a file that it marks `preload` and then uses, both attempts are the page's, and both count (row 6 of section 9.4).

**BQ4. A preflight goes by the answer to its request.** Before some requests of a script to another site, the engine first asks that site whether the request is allowed. The blocker is asked about the script's request before anything is sent. If the answer is "stop", there is no preflight. If it is "let go", the preflight and then the request go out.

**BQ5. The tab's own document is never stopped.** The address that the person typed or clicked is loaded, and so is one that a page sends its tab to; the site button's specification assumes that the tab's own document is not blocked, and this document keeps to it. That is why a list of dangerous sites is not taken (BL4): it works by stopping the document. What the browser does about a dangerous site is for #77 and for the day the roadmap places that protection.

**BQ6. A background refresh is asked about, and a stop of it is not counted.** When the engine uses a kept copy of a file and fetches a fresh one in the background, the fresh one is a request like the first, and the blocker is asked about it. A stop there can happen when newer lists have been put to use since the page asked. It adds to no number: the page asked once, and was answered.

**BQ7. A stop is never reported to a site.** The reports that a page may ask for are requests, and the blocker is asked about each (section 9.2). And a stop by the blocker is not itself something to report: no report goes to any address because the blocker stopped a request.

**BQ8. For a stopped request, nothing goes out.** No connection, no lookup of the host's name, no preflight and no part of the request. That is what [the site button's rule SN1](ux/site-button.md#61-the-rules) means by "before anything was sent to the network", and [BT3](#10-tests) watches for it from outside.

**BQ9. A call's server is asked about by its host.** A page that sets up a call between two browsers names servers that the engine then contacts. Their addresses do not begin with `http`. The assumed library answers only for addresses that begin with `http`, `https`, `ws` or `wss` (`is_supported` in its `request.rs`),[21] and the ten lists that were counted hold no rule for such connections (section 3.4). So the blocker is asked about `https://` followed by the server's host, as a request for "something else": a host that the lists stop outright is then not contacted for a call either. That is a judgement, and it is looked at again when calls are built, in phase 5 of the roadmap; the feature is off in the engine today.

**BQ10. A service worker's requests between visits are asked about with the worker's own site as the page.** The switch that turns blocking off for a site ([the site button's rule SE4](ux/site-button.md#62-what-the-interface-needs-from-the-blocker)) holds for that site's worker as well. A stop is counted in no tab and in the total, as the site button's rules SN4 and SN7 already say. The feature is off in the engine today.

**BQ11. Two more words for what a request is for.** The site button's rule SE1 lists what a request can be for: a script, an image, a frame, a style sheet, a font, media, a message sent in the background, a connection kept open. The table of section 9.2 needs two more: "a report", and "something else". They are proposed to that specification ([follow-up 2](#14-proposed-follow-ups)).

**BQ12. A request that the engine has already refused is not the blocker's.** The engine refuses some requests by itself: those that break the page's own security policy, and unencrypted parts of an encrypted page. [The site button's rule SN2](ux/site-button.md#61-the-rules) says that these are not counted. The blocker is not asked about them, or its answer is not counted; [section 11](#11-what-this-needs-from-the-engine-and-the-window) says what the engine does today.

### 9.2 The requests the engine adds

The rows are those of section 3.5 of own requests, in its order; the model reads that section and fails if the two tables do not have the same rows. "The engine today" is what the code shows, read and not run ([section 11](#11-what-this-needs-from-the-engine-and-the-window)).

| What the engine asks for | Is the blocker asked? | As | With which page | If the answer is "stop" | Does a stop count on the site button? | The engine today |
| --- | --- | --- | --- | --- | --- | --- |
| `/favicon.ico`, when a page names no icon of its own | yes, a question of its own | an image | the page the icon is for | No icon is fetched; the tab shows the icon of a page without one | yes, on the page | Asked: `maybe_fetch_fallback_favicon` makes an ordinary request for an image |
| A file that a page will need, found by reading ahead in the page | yes, a question of its own | what the file is for: a script, an image, a style sheet | the page that is being read | Nothing is fetched ahead. When the page comes to ask for the file itself, the blocker is asked again | no; the page's own request for the file is | Asked, but the window cannot tell such a request from the page's own: the mark is the channel `FetchChannels::Prefetch`, which `WebResourceRequest` does not carry |
| What a page marks as `prefetch`, `preload` or `modulepreload` | yes, a question of its own | what the mark says the file is for; for `prefetch`, "something else" | the page that marks it | Nothing is fetched. If the page later uses the file, that is a request of its own, and is asked about again | yes, on the page | Asked: each is an ordinary request |
| A question to another site before a script's request to it (a "preflight") | with the request it belongs to: one question for both | the script's request, about which the blocker is asked first | the page whose script asks | If the script's request is stopped, no preflight is made. A preflight is never stopped alone | no | So by reading: `main_fetch` asks the window before `http_fetch` makes the preflight, and `cors_preflight_fetch` does not ask again |
| A report that a page broke the security policy it set for itself, or another report a page has asked for | yes, a question of its own | a report | the page whose policy names the address | The report is not sent, and nobody is told. A stop by the blocker is itself never reported (BQ7) | yes, on the page | Asked: both are ordinary requests, marked `Destination::Report` |
| A fresh copy of a file the browser has kept, fetched in the background | yes, a question of its own | what the kept file was asked for as | the page that used the kept copy | No fresh copy is fetched; the kept one is used until it runs out | no | Asked again, through `fetch`, by `spawn_stale_while_revalidate`; the window cannot tell it from the page's own request |
| The computer's public address, for a call between two browsers | yes, a question of its own | "something else", about the server's host | the page that sets up the call | The server is not contacted. Whether the call still works is the page's matter | yes, on the page | Not asked: the feature is off (`dom_webrtc_enabled`), and such a connection is not made through `main_fetch` |
| What a service worker of a site fetches between visits | yes, a question of its own | what the worker asks for it as | the worker's own site | Nothing is sent; the worker is told the request failed | in no tab; in the total of all tabs (SN4, SN7) | Not made today: `dom_serviceworker_enabled` is off. `ServoDelegate::load_web_resource` is the place for requests that belong to no page |

### 9.3 Other requests

Not new rules: each is settled by the document named, and stands here so that the list is whole.

| Request | Is the blocker asked? | Settled in |
| --- | --- | --- |
| The tab's own document | no | The site button, the assumptions under its rule SE6: the tab's own document is not blocked (BQ5) |
| A redirect of a request that was let go | yes | The site button, rule SN6. By reading, the window is asked again and is handed the first address, not the one the redirect points to (section 11) |
| A connection kept open (WebSocket) | yes | The site button, rule SE1. By reading, such a connection goes through `main_fetch` with its address turned into one that begins `http`, and the window is not told that it is one |
| The three requests of the browser's own | no | Own requests, rule UR2: they do not use the engine's loading of pages |
| A search, and suggestions while typing | no | They are the tab's own document, or the window's request; the address field, sections 5.5 and 6 |
| The lookup of a host's name, and the system's checking of a certificate | no | Own requests, section 3.6. Neither is made for a request that the blocker stopped (BQ8) |

### 9.4 Worked

| # | What happens | Times the blocker is asked | Requests that go out | Blocked on this page | Added to the total of all tabs |
| --- | --- | --- | --- | --- | --- |
| 1 | A script in the page's text, which the lists stop: read ahead, then asked for by the page | 2 | 0 | 1 | 1 |
| 2 | The same script, which the lists let go | 2 | 1 | 0 | 0 |
| 3 | A script's request to another site that needs a preflight, let go | 1 | 2 | 0 | 0 |
| 4 | The same request, stopped | 1 | 0 | 1 | 1 |
| 5 | `/favicon.ico` of a site whose icon the lists stop | 1 | 0 | 1 | 1 |
| 6 | A file marked `preload` and then used by the page; the lists stop it | 2 | 0 | 2 | 2 |
| 7 | A report to an address that the lists stop | 1 | 0 | 1 | 1 |
| 8 | A kept copy is used and refreshed in the background; the lists let it go | 2 | 1 | 0 | 0 |
| 9 | The same, and newer lists that stop the address were put to use in between | 2 | 0 | 0 | 0 |
| 10 | A request that was let go is redirected to an address the lists stop | 2 | 1 | 1 | 1 |
| 11 | A service worker asks for a stopped address between visits | 1 | 0 | 0 | 1 |
| 12 | A call's server on a host that the lists stop outright | 1 | 0 | 1 | 1 |
| 13 | A page sends its tab to an address on a host that the lists stop outright | 0 | 1 | 0 | 0 |
| 14 | Blocking is off for the site: a file read ahead, a report, and a script's request with its preflight | 0 | 4 | 0 | 0 |

The last two columns are worked out by the site button's own model, from the stops that this model hands it; so the two documents count in one way. In row 1 the blocker is asked twice and one request is counted (BQ3). In row 3 one question lets two requests go, the preflight and the script's own (BQ4). In row 6 the page names the file twice, once in the mark and once where it uses it, and [the site button's rule SN5](ux/site-button.md#61-the-rules) counts every attempt. In row 9 the refresh is stopped and nothing is counted (BQ6). In rows 2 and 8 the page's own request is asked about and sends nothing, because it is answered from what the engine already holds. Row 10 is what the site button's rule SN6 asks for; the engine cannot do it yet (section 11). In row 13 the blocker is not asked about the tab's own document, which is loaded (BQ5). In row 14 blocking is off for the site, so the blocker is not asked at all, and four requests go out: the file that was read ahead, the report, the preflight and its request.

## 10. Tests

None of these can be run today: there is no blocker. Until there is, the model stands in for the first. A second script in the model's folder breaks the model on purpose, once for each of 75 faults, and the model's checks fail each time.

**BT1. The tables of this document as unit tests.** The questions of section 5.3, the files of section 7.2, the starts of section 7.3 and the rows of section 9.4, each against the code that does the thing.

**BT2. The real lists.** A test build reads the lists file that the job built that day. Every example of the file comes out right. The test writes down how many rules were read, how many were skipped as not used and how many as not readable, for each list, so that a jump from one day to the next is seen. A list with a rule under a condition that does not hold is read, and the rule is shown not to be in use (BK4).

**BT3. Watched from outside.** With the watcher that tests UT2 and UT7 of own requests use: a local test page causes each of the eight kinds of request of section 9.2 that the engine can make, once towards a host that the lists stop and once towards one that they let go. Towards the first there is no connection and no lookup of its name (BQ8). Towards the second the request arrives. The number on the site button is the one that section 9.4 gives.

**BT4. A file that fails.** The stand-in host of own requests serves each file of section 7.2 in turn. The blocker goes on with the lists it had; the host receives nothing because of the failure; and a file that passed BC2 and failed later is not asked for a second time (BC10).

**BT5. The first moment.** A test build in which reading the lists is made slow: a page that is restored at the start sends nothing towards a stopped host, however long the lists take (BQ1).

**BT6. The job.** The rows of section 8.3 as tests of the job. The same lists give the same file twice (BJ8). A list whose licence line has changed is held (BJ4).

**BT7. Release checks.** Of a release build only: the lists file inside it holds no list whose row is not cleared (BL5); every list in it has its lines on the page of licences and notices (BL8); the file's SHA-256 is in the build's component list (BJ10); and the file passes every check of section 7. The file that the job builds for test builds fails the first of these, which is what keeps it out of a release (BJ2).

**BT8. An old version and a new file.** The oldest version of the browser that is still supported reads the lists file of the day (BF1).

## 11. What this needs from the engine and the window

The code was read on `dev` at commit `b13e58d922`, on 11 December 2026. The files named here were compared again at `8585112f8e` on the same day: one had changed, `prefetch.rs`, and still sends what it reads ahead through `FetchChannels::Prefetch`. It was read, not run, and only the files named were looked at. **Since then** issue #249 has landed on `dev` (`cabf1b7`): `WebResourceRequest` carries `is_reading_ahead`, `is_background_refresh`, `keeps_connection_open`, `redirect_url` and `is_already_refused`, which are the fields that the second, fourth, fifth and sixth rows below say are missing; the blocker's hook (issue #248, `preck/blocker/src/hook.rs`) uses them. The table is left as it was written.

| Needed for | What was found | What is missing |
| --- | --- | --- |
| BQ1, BQ2: every request is asked about, and before a kept copy is used | `main_fetch` in `components/net/fetch/methods.rs` calls `RequestInterceptor::intercept_request` (`components/net/request_interceptor.rs`) for every request that passes through it, before it hands the request on by its scheme; the kept copies are read later, by `http_network_or_cache_fetch` and what it calls (`components/net/http_loader.rs`). That answers, by reading, what section 12 of the site button left open | Seeing it run (BT3). Whether it can be answered quickly enough for every request is still not established |
| BQ3, BQ6: telling the engine's reading ahead and its background refresh from a page's own request | The window is given the request's method, address, header fields, `destination`, `referrer_url`, `is_for_main_frame` and `is_redirect` (`WebResourceRequest` in `components/shared/embedder/lib.rs`). Reading ahead is marked by the channel `FetchChannels::Prefetch` (`components/script/dom/servoparser/prefetch.rs`, `components/net/resource_thread.rs`), and a refresh is made by `spawn_stale_while_revalidate` in `http_loader.rs`; neither mark reaches the window | A field that says so. Without it both are stopped correctly and counted wrongly |
| BQ4: no preflight for a stopped request | `http_fetch` makes the preflight with `cors_preflight_fetch`, after `main_fetch` has asked the window; the preflight goes to `http_network_or_cache_fetch` and is not asked about again | Nothing, by reading |
| BQ12: a request the engine refused is not counted | `main_fetch` sets a refused answer for a request that breaks the page's policy, uses a bad port or is an unencrypted part of an encrypted page, and calls `intercept_request` all the same | Either the window is not asked about a request that is already refused, or it is told |
| The site button's rule SN6: a redirect is asked about | `http_redirect_fetch` in `http_loader.rs` adds the new address to the request and calls `main_fetch` again, and `is_redirect` says so. But the window is handed `request.url()`, which is the first address of the request, and not `current_url()`, which is the one the redirect points to (`components/shared/net/request.rs`) | The address that the redirect points to. Without it the blocker is asked about the first address a second time, and rule SN6 cannot be carried out |
| The site button's rule SE1: a connection kept open | `websocket_connect` in `components/net/resource_thread.rs` goes through `fetch`; a comment in `methods.rs` says that for such a connection "the URL scheme is converted to http(s)" | A field that says the request opens such a connection; its `destination` does not |
| The page that a request belongs to | `referrer_url` is the address after the page's referrer policy has been applied, and can be empty. The window is told which tab the request belongs to | Which document of the tab, where a tab holds an old and a new one for a moment ([the site button's rule SN3](ux/site-button.md#61-the-rules)) |
| BQ9: a call's server | The feature is off: `dom_webrtc_enabled` is false in `components/config/prefs.rs`. The servers are handed on by `components/script/dom/webrtc/rtcpeerconnection.rs` to the media code (`configure` in `components/media/webrtc/`, as section 3.5 of own requests has it), not through `main_fetch` | A question to the window before a server is contacted, when calls are built |
| BQ10: a service worker between visits | The feature is off: `dom_serviceworker_enabled` is false. `ServoDelegate::load_web_resource` in `components/servo/servo_delegate.rs` is, by its comment, for loads that belong to no view; the comment on the method of the same name in `webview_delegate.rs` gives service workers as the example | The worker's site in what the window is given |
| BQ1: waiting at a start | Not looked for | A way to hold a page's requests until the blocker can answer |
| BK, BF, BC: the blocker and the file | No blocker is in the tree: `Cargo.lock` does not mention `adblock`. It does hold `flate2`, `sha2` and `serde_json`, which unpack gzip, work out a SHA-256 and read JSON | The blocker; the reading of conditions (BK4); the checks of section 7 |
| BJ: the job | Nothing | The job, its table, its set of requests, and a machine to run it on |

## 12. For the owner, and for the legal counsel

**No decision is needed to merge this document.** It specifies something that cannot be built until there is a blocker, and cannot be shipped until the questions below are answered. Four things are the owner's to know.

1. **No list may be shipped yet** (BL5, section 3.5). For the six lists that this document takes, the publishers state licences that name conditions for passing a list on (section 3.3). What those conditions ask of this project has to be answered in writing first. The questions are put now so that the answers are there when the blocker is built.
2. **Peter Lowe's list needs a person.** No licence was found for it (section 3.3). The plainest way to make it clear is to ask its writer, which is a letter from the project and so somebody's task. Until then it is left out, and about half of what it would stop is stopped by the other lists (section 3.4).
3. **The lists cost traffic.** A copy that keeps its lists up to date fetches the whole file each day the lists change, and they change most days: each of the six had been changed on the day it was counted (`measured.json`). At today's size that is about 1.9 MB a day for each such copy, or about 19 GB a day for every 10,000 of them; the second figure is arithmetic, not a measurement. Publishing a new file less often than daily would cost less, and the quick fixes would arrive later (BJ1).
4. **The job needs a machine, and somebody who is told** when a list is held (BJ7). That is one more reason for the host of [note 1 of section 15 of own requests](own-requests.md#15-for-the-owner-and-for-the-lawyer).

**Questions for the legal counsel.** They are questions. This document does not answer them, and gives no reasons of law. They are the author's guesses at what has to be settled, and there may be others. The last column says what in this document waits for the answer.

| # | Question | Waits for it |
| --- | --- | --- |
| 1 | EasyList and EasyPrivacy are offered under either of two licences. Under which do the makers take them, and what must the lists file, the browser's package, the page of licences and the host carry because of it? | BL5 for those two lists; the texts that #179 ships |
| 2 | May lists under different licences stand in one file, each unchanged and each with its own notices, beside the makers' own list under the project's licence? | BF2. If not, each list is a file of its own, and the index has to name several: a change to own requests |
| 3 | Does putting the lists file inside the browser's package, or reading it into the running browser, ask anything of the browser's own files, which are under the Mozilla Public License 2.0? | BJ10, and rule UV6 of own requests |
| 4 | The lists are passed on unchanged, and the browser uses some of their rules and not others (BK3); the job may pass on a list's copy of an earlier day (BJ3 to BJ6). Does either count as changing a list? | BF3, BL8: what the page of licences says |
| 5 | Peter Lowe's list: is the sentence on its homepage enough to pass the list on, and does the licence page of the same site bear on it? Or must its writer be asked? | The list's row in section 3.2 |
| 6 | Would this project's use of a list be "commercial" in the sense of the licences of Disconnect's and DuckDuckGo's lists, given that the roadmap rules out advertising and paid features and does not rule out an arrangement with a search engine? | Those two rows. Nothing is built on them |
| 7 | The EasyList Cookie List: its header names one licence, and its publisher's licence page names two others for its repository and says that some lists may be under other conditions. Which holds for this list? | That row, if hiding consent banners is ever wanted |
| 8 | The harmless copies and the scripts that some rules name are files of the uBlock Origin project's program. May they be shipped inside this browser? | Two rows of section 5.2: the copy for a stopped request, and scripts in pages |
| 9 | What must the makers' host offer besides the lists file, given that it passes the lists on to every copy that asks: the licence texts, a notice, the lists as they were on an earlier day? And for how long must published files be kept? | BJ9; the list for whoever sets up the host (test UT10 of own requests) |

## 13. Settings this specification needs

It needs no new setting. `blocking.enabled`, `blocking.off_for_sites` and `blocking.update_lists` are specified elsewhere, and there is no setting for the choice of lists (BL6), for the limits of section 7 or for the job.

The browser keeps these things in the profile for its own use, and sends them to nobody:

| Kept | Why |
| --- | --- |
| The newest lists file that was fetched and passed every check | BC9 |
| The length, the SHA-256 and the date it was accepted with | BC2, BC5 |
| The SHA-256 of a fetched file that arrived as the index names it and failed a later check | BC10: it is not fetched a second time. Forgotten when the browser is updated, since a newer version may be able to use the file |
| A compiled copy of the lists, if the blocker keeps one | BF6: made on the computer, never fetched, and made again if it does not load |

## 14. Proposed follow-ups

None has been filed.

1. **The blocker:** a piece of work of its own, with the choice of the library, the reading of conditions (BK4), the checks of section 7 and tests BT1 to BT5 and BT8. By the roadmap a new dependency gets a second review.
2. **For the site button's specification:** its section 12 can now say that, by reading, the window is asked before a kept copy is used; its rule SE1 lacks the two words of BQ11; its rule SN1 speaks of a request that "a page in this tab tried to make", which should also cover a request that the engine makes for the page, such as its icon (section 9.2); beside its rule SN5, which counts every attempt, it should say that a stop made while reading ahead or for a background refresh is not counted (BQ3, BQ6); and its rule SN6 cannot be carried out until the engine hands over the address that a redirect points to (section 11).
3. **For the engine:** a field in what the window is given about a request that tells reading ahead and a background refresh from a page's own request (BQ3, BQ6); one that tells a connection kept open; the address that a redirect points to; and no question, or a mark, for a request that the engine has already refused (BQ12). *Done in issue #249:* `WebResourceRequest` has `is_reading_ahead`, `is_background_refresh`, `keeps_connection_open`, `redirect_url` and `is_already_refused`; the window is still asked about a refused request, and the mark says it need not be counted. A `<link rel="prefetch">` that a page writes is the page's own request and is not marked as reading ahead.
4. **The makers' job:** the program, its table, its set of requests and test BT6; where it runs, and who is told (note 4 of section 12).
5. **For #179, licences and notices:** the lines of section 3.6, read from the lists file in use, and the licence texts that question 1 turns out to need.
6. **For #221, the updater:** the job hands over a file, its length, its SHA-256 and its date, and holds no key (BJ8); the SHA-256 of the lists file inside a build goes into the component list (BJ10).
7. **For the specification of settings:** its line under the date of the lists, "The lists could not be updated since {date}.", is tied to checks that did not work. A file that arrives and cannot be used (BC10) leaves the date standing just the same, and the line should cover it.
8. **For the legal counsel:** the nine questions of section 12.
9. **Peter Lowe's list:** a letter to its writer, if the answer to question 5 is that he must be asked (note 2 of section 12).
10. **Further kinds of rule,** each by a change to this document first (BK3): hiding parts of pages, which also means finding the way into a page; removing parts of addresses; the harmless copies, after question 8.
11. **For #77, the broken-site flow:** a report that a site does not work should say which lists file was in use, by its date, if the person agrees to send it; and what the browser does about a dangerous site (BQ5).
12. **Delete the model** in `docs/design/blocker-lists/model/` when tests BT1 and BT6 exist.
13. **For the specification of own requests:** its section 3.2 says when the lists file is fetched. BC10 and section 7.4 add that a file is not fetched when the index names it as too large, as older than the lists in use, or as one that this version could not use. Row 8 of its section 6.3 says that a file with the right length and SHA-256 is used; the checks of section 7 come after those two.
14. **Release checks:** test BT7, beside the checks of a release that test UT9 of own requests already lists.

## 15. Assumptions and limits

- **Nothing here has been built.** There is no blocker, no lists file, no job and no host. The tables of sections 3.2, 3.5, 4, 5.2, 5.3, 7.2, 7.3, 7.4, 8.3, 9.2, 9.3 and 9.4 and the two drawings come from a model in another language than the browser's, with a blocker of its own that knows a few shapes of rule and is no blocking library.
- **This document is not legal advice, and contains no legal text.** "May others pass it on?" in section 3.2 is what a publisher's statement says on its face. What a licence asks of the makers was not worked out here. The questions of section 12 are the author's guesses at what the legal counsel will want to settle.
- **The legal counsel could not be asked while this was written.** The ticket allows a short question to the counsel; the tool for it was not there in this run. The questions are in section 12 and in the hand-over.
- **A publisher's statement is a statement of that day.** Every page and file was read on 11 December 2026. None of the licence pages and licence files bears a date that was relied on. A licence can change; BJ4 is the watch on it.
- **The lists were counted, not read by a blocker** (section 3.4). The counts come from regular expressions over the lists as they were on 11 December 2026, and the lists change daily. The share of Peter Lowe's hosts that are already stopped counts only rules that name a host and nothing more.
- **No library was built or run.** What is said of the assumed library is from its documentation[17][18][19] and from reading four files of its published source, version 0.13.7: `request.rs`, `blocker.rs`, `lists.rs` and `filters/network.rs`. That it takes a line of a condition for a comment is concluded from a search of the whole of that source, which found nothing; a search that finds nothing does not prove that nothing is there.
- **The engine's code was read, not run** (section 11), at the two commits that section names.
- **What other blockers use from the start** is taken from uBlock Origin's own table of lists, by counting the entries that are not marked `off`, and from one sentence of Brave's.[6][14] Nothing was seen running, so the mark (seen), which the sibling documents use, appears nowhere in this one.
- **How long the blocker takes to build its rules from 6 MB of lists was not measured.** BF6 and BQ1 depend on it.
- **Judgements, not findings:** which six lists are taken, and that the four others that may be passed on are not (BL4); that a licence which forbids commercial use counts as "not clearly" until question 6 is answered (BL3); that a release waits for written answers (BL5); that the makers' own list only mends (BL7); that the first version stops and lets go and does nothing else (BK1, BK3); that no name of a condition holds until someone sets the table, and that neither side of a condition that cannot be read is used (BK4); gzip, one line of JSON, and the lists unchanged (BF2, BF3); up to 32 examples and up to 32 lists (BF5, BC5); 16 MiB and 64 MiB (BC1, BC3); that the kept file is checked again at each start (BC2); that a file which cannot be used is not fetched twice, and that the check which brought it counts as one that worked (BC10); the three rounds of BJ6; once a day, half and double, 14 days (BJ1, BJ5, BJ7); that requests wait at a start (BQ1); what is counted and what is not (BQ3, BQ6, and the icon in section 9.2); that a call's server is asked about by its host (BQ9); the two words of BQ11; and the words of section 3.6.
- **A site can tell that a request was stopped,** and so that a blocker is at work and roughly how new its lists are. [Section 17 of own requests](own-requests.md#17-assumptions-and-limits) says the same. Nothing here hides it.
- **The made-up values** are the names that end in `.example` and `.invalid`, the three short lists of the model with their rules, the issue number in the makers' own list, the dates of March 2027, the files of section 7.2 and the days of section 8.3.

## Sources

Each was fetched on 11 December 2026. Under each source stand the sentences this document relies on, copied from the page and compared with the page's text by a program. That check shows the sentence was on the page. Whether it supports what is said here is the author's reading.

<!-- sources: generated from the ledger -->

- [1] https://easylist.to/pages/licence.html — EasyList: EasyList Repository Licences
  - "Unless otherwise noted, the contents of the EasyList repository (https://github.com/easylist) is dual licensed under the GNU General Public License version 3 of the License, or (at your option) any later version, and Creative Commons Attribution-ShareAlike 3.0 Unported, or (at your option) any later version."
  - "You may use and/or modify the files as permitted by either licence; if required, "The EasyList authors (https://easylist.to/)" should be attributed as the source of the material."
  - "Please be aware that files hosted externally and referenced in the repository, including but not limited to subscriptions other than EasyList, EasyPrivacy, EasyList Germany and EasyList Italy, may be available under other conditions; permission must be granted by the respective copyright holders to authorise the use of their material."
- [2] https://www.gnu.org/licenses/gpl-3.0.txt — Free Software Foundation: GNU General Public License, version 3
  - "You may convey verbatim copies of the Program's source code as you receive it, in any medium, provided that you conspicuously and appropriately publish on each copy an appropriate copyright notice; keep intact all notices stating that this License and any non-permissive terms added in accord with section 7 apply to the code; keep intact all notices of the absence of any warranty; and give all recipients a copy of this License along with the Program."
- [3] https://creativecommons.org/licenses/by-sa/3.0 — Creative Commons: Deed, Attribution-ShareAlike 3.0 Unported
  - "Share — copy and redistribute the material in any medium or format for any purpose, even commercially."
  - "Attribution — You must give appropriate credit, provide a link to the license, and indicate if changes were made."
  - "ShareAlike — If you remix, transform, or build upon the material, you must distribute your contributions under the same license as the original."
- [4] https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/LICENSE — GitHub: uBlockOrigin/uAssets, LICENSE
  - "GNU GENERAL PUBLIC LICENSE Version 3, 29 June 2007"
- [5] https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/README.md — GitHub: uBlockOrigin/uAssets, README
  - "It is preferred to fix filter issues in EasyList."
  - "The EasyList-compatible fixes for high-traffic websites are added to uBO filters until they become added to EasyList."
- [6] https://raw.githubusercontent.com/gorhill/uBlock/master/assets/assets.json — GitHub: gorhill/uBlock, assets/assets.json (uBlock Origin's table of lists)
  - ""title": "Peter Lowe’s Ad and tracking server list","
  - ""title": "Online Malicious URL Blocklist","
- [7] https://pgl.yoyo.org/adservers — Peter Lowe: Blocking with ad server and tracking server hostnames
  - "Feel free to combine this list with yours or lists from other sites and put it up on the web, though!"
- [8] https://pgl.yoyo.org/license — Peter Lowe: The McRae General Public License (version 4.r53)
  - "This license applies to any work containing a notice placed by the copyright holder (that would be ME) saying it is uses the McRae General Public License."
  - "This license stipulates that it is strictly forbidden to redistribute or use the work in any manner that could possibly be construed as making anybody any money"
- [9] https://raw.githubusercontent.com/disconnectme/disconnect-tracking-protection/master/README.md — GitHub: disconnectme/disconnect-tracking-protection, README
  - "The Tracker Protection lists are licensed under the Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International License."
- [10] https://raw.githubusercontent.com/mozilla-services/shavar-prod-lists/master/README.md — GitHub: mozilla-services/shavar-prod-lists, README
  - "Firefox's Enhanced Tracking Protection features rely on lists of trackers maintained by Disconnect."
  - "Mozilla does not maintain these lists."
- [11] https://creativecommons.org/licenses/by-nc-sa/4.0 — Creative Commons: Deed, Attribution-NonCommercial-ShareAlike 4.0 International
  - "NonCommercial — You may not use the material for commercial purposes."
- [12] https://raw.githubusercontent.com/duckduckgo/tracker-blocklists/main/README.md — GitHub: duckduckgo/tracker-blocklists, README
  - "DuckDuckGo Tracker Blocklists are licensed under the Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International License."
- [13] https://raw.githubusercontent.com/AdguardTeam/AdguardFilters/master/LICENSE — GitHub: AdguardTeam/AdguardFilters, LICENSE
  - "GNU GENERAL PUBLIC LICENSE Version 3, 29 June 2007"
- [14] https://raw.githubusercontent.com/brave/adblock-lists/master/README.md — GitHub: brave/adblock-lists, README
  - "Brave heavily uses the community-maintained EasyList, EasyPrivacy and uBlock Origin filter lists by default to block ads and trackers."
- [15] https://raw.githubusercontent.com/brave/adblock-lists/master/LICENSE — GitHub: brave/adblock-lists, LICENSE
  - "Mozilla Public License Version 2.0"
- [16] https://gitlab.com/malware-filter/urlhaus-filter/-/raw/main/README.md — GitLab: malware-filter/urlhaus-filter, README
  - "Creative Commons Zero v1.0 Universal and MIT License"
- [17] https://docs.rs/adblock/latest/adblock/struct.Engine.html — docs.rs: adblock, struct Engine
  - "For performance optimization reasons, the Engine is not designed to have rules added or removed after its initial creation. Making changes to the rules loaded is accomplished by creating a new engine to replace it."
  - "There is no guarantee that later versions of the format will be deserializable across minor versions of adblock-rust; the format is provided only as a caching optimization."
  - "A local rewrite of the stored file is outside this crate’s threat model."
- [18] https://docs.rs/adblock/latest/adblock/lists/struct.FilterSet.html — docs.rs: adblock, struct FilterSet
  - "Filters that cannot be parsed successfully are ignored."
- [19] https://docs.rs/adblock/latest/adblock/resources/struct.PermissionMask.html — docs.rs: adblock, struct PermissionMask
  - "In practice, permissions are used to limit the risk of third-party lists having access to powerful scriptlets like uBlock Origin’s trusted-set-cookie, which has the ability to set arbitrary cookies to arbitrary values on visited sites."
- [20] https://raw.githubusercontent.com/brave/adblock-rust/master/README.md — GitHub: brave/adblock-rust, README
  - "uBlock Origin syntax extensions"
  - "adblock-rust uses uBlock Origin-compatible resources for scriptlet injection and redirect rules."
- [21] https://docs.rs/adblock/latest/src/adblock/request.rs.html — docs.rs: adblock, source of request.rs
  - "is_supported = is_http \|\| is_https \|\| is_websocket;"
- [22] https://docs.rs/adblock/latest/src/adblock/blocker.rs.html — docs.rs: adblock, source of blocker.rs
  - "It's acceptable to pass no redirection if no matching resource is loaded."

<!-- sources: end -->
