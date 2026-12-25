<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Specification: the updater: how a newer version is trusted and put in place

- **Status:** proposed; it becomes the specification when its pull request is merged
- **Date:** 16 December 2026
- **Issue:** [#221](https://github.com/Preckster/project-sisu/issues/221)
- **Builds on:** [the specification of own requests](own-requests.md), requests O1 and O3, rules UR1 to UR4, UC1, UC6, UC8, UC9, UV1 to UV5, UV8, UL1 and UL3, UO4, UO5 and UO8, sections 6.1 and 10 and its follow-ups 5 and 23; [the specification of the blocker's lists](blocker-lists.md), rules BF7, BC1 to BC10, BJ8 and BJ10 and its follow-up 6; [the specification of settings](ux/settings.md), rules EA1 to EA9, EB1 to EB3, EG2 and EN4, section 8.3 and its follow-up 11; [the UX direction](ux-direction.md), section 5.12 and finding 4; [the specification of the first-run screen](first-run.md), rules FI1 to FI6 and FN7; [the checklist for a release](../releasing.md); and [the roadmap](../../ROADMAP.md), which counts updates among the security-critical code
- **Touches:** #77 (reporting a problem), #79 (settings), #81 (the usability test), #172 (the privacy notice), #192 (the checklist for a release), #248 (the blocker), #269 (builds without GStreamer), and the door, the host, the installer and the makers' job, which have no issue yet

[The specification of own requests](own-requests.md) says which requests the browser makes to learn of a newer version and to fetch it, and what those requests hold. It stops where the answer arrives: how the index is written and signed, where the key is kept, how a version is put in place and what a copy from a zip does are left to "the design of the updater". This is that design. It begins with the threats, as the roadmap asks of security-critical work, and then gives the rules that answer them. Each rule has a short name (VK2, VC6, VP3 and so on) so that code, tests and review comments can point at it. The names begin with V so that they cannot be confused with the rules of the other specifications.

**It is a specification for a browser that has no updater, no door, no installer and no host.** Nothing in it has been built, and nothing is fetched. Where a number, a choice or a wording is a judgement and not a finding, the text says so, and [section 21](#21-assumptions-and-limits) collects those places. What the makers' host has to serve is [section 14](#14-what-the-host-serves-and-what-the-makers-do).

**Some steps need a person.** A key on a piece of hardware has to be held, carried and touched by somebody; no program and no agent of the team can do that. Such steps are marked **[person]** where they stand, and [section 19](#19-for-the-owner) lists them for the owner of the repository. This document contains no legal text and puts no question of law.

## In brief

| Question | Answer |
| --- | --- |
| Whom does the browser trust for a newer version? | Three kinds of key, each with one task. Root keys say which keys are in force. The release key, on a piece of hardware held by a person, signs what a version is. The daily key, on a machine of the makers, signs each day's index. The host holds no key ([section 4](#4-the-design-on-one-page), [VK1 to VK5](#51-the-rules)). |
| What can each attacker do? | Whoever takes over the host can install nothing and change nothing. They can hold a copy at the version it has, and the browser says so: after an old index has run out, which is at most 14 days, its checks fail, and 14 days later About says that; and where the index is true and the package never arrives, About says that after 14 days, or after 2 for an urgent version. A copy that can use no release statement at all says so after 14 days, a new profile included ([VC8](#71-the-rules)). Whoever also steals the daily key can serve lists of their own, and no program. Only the release key together with the daily key, or two of the three root keys, let anybody install a program ([section 4.2](#42-who-can-do-what-with-what-they-hold)). |
| How is the index written and signed? | One small text file: a first line, then statements, each with its length and its signatures. What is signed is the bytes as they stand. An index holds the keys statements, one release statement and one daily statement ([section 6](#6-the-index)). |
| Where are the keys kept, and how are they replaced? | Three root keys on three hardware keys in three places, of which two must sign; a release key on a fourth; the daily key on the signing machine. A newer keys statement, signed by two root keys, replaces any of them, and reaches every copy with its next check ([section 5](#5-the-keys)). |
| Can it be shown that everybody got the same index? | Not proved, but made hard to hide. There is one index for each number; each index names the fingerprints of the 60 before it, so a copy that was given another one notices when it reaches the true host within those 60, and a copy that was given a number far ahead notices when a true index arrives that was made on a later day; every index is published in a public log outside the host; About shows the number and fingerprint; and a monitor that anyone can run compares the two ([section 8](#8-the-same-index-for-everybody)). |
| How is a version put in place? | The package is an archive of the program's folder, the same file that is offered for download by hand. It is checked in six steps, waits beside the program, and is put in place at the next start if it is newer than what is there, all or nothing, with the old version kept until the new one has come up ([sections 9](#9-the-package) and [10](#10-putting-a-version-in-place)). |
| What does a copy from a zip do? | The same as an installed one: it updates itself, if its account may change the folder it is in. A copy in a folder that its account may not change learns of the newer version, does not fetch it, and says who can install it ([section 11](#11-which-copy-does-what)). |
| Does a large download wait on a metered connection? | Yes. Where the system says that the connection is paid for by volume, the package is not fetched unless the person asks; the index and the lists still are ([VD1 to VD3](#121-the-rules)). |
| May a broken download be resumed? | Not in the first release: rule UC9 of own requests stands, and a broken download starts again from its beginning, by itself not before 24 hours have passed. A version that keeps failing to arrive is said after 14 days ([VD9](#121-the-rules)). [VD8](#121-the-rules) says what would reopen the question, and the form the answer would take. |
| What is for the owner? | The hardware keys and who holds them, the signing machine, and a public place for the log, beside the host that own requests already asks for ([section 19](#19-for-the-owner)). No decision is needed to merge this document. |

## 1. What issue #221 asks for, and where it is

| Issue #221 and its ticket ask for | Where |
| --- | --- |
| A specification under `docs/design/` that own requests can point to, with the threats it addresses | This document; the threats in [section 3](#3-the-threats), and for each its rules and its test in [section 16.1](#161-each-threat-its-answers-and-its-tests) |
| How a newer version is installed and trusted | [Sections 9](#9-the-package) and [10](#10-putting-a-version-in-place); [section 7](#7-what-the-browser-checks-before-it-uses-an-index) for the trust |
| How the index is written and signed | [Section 6](#6-the-index) |
| Where the key is kept and how it is replaced, with the steps that need a person | [Section 5](#5-the-keys); the steps in [section 5.4](#54-the-steps-that-need-a-person) |
| How it can be shown that everybody got the same index (rule UL3 of own requests) | [Section 8](#8-the-same-index-for-everybody) |
| What a copy from a zip does | [VO2 and VO3](#111-the-rules), and the table of [section 11.2](#112-the-copies-worked) |
| Whether a large download waits on a metered connection | [VD1 to VD3](#121-the-rules) |
| Whether a broken download may be resumed (rule UC9 of own requests) | [VD4 and VD8](#121-the-rules) |
| The threats first: a compromised host, a stolen key, a rollback, a freeze, a targeted index, a broken download | [Section 3](#3-the-threats): VT1 to VT8, and five more |
| A comparison with at least two established updaters, from their published documents | [Section 15](#15-beside-the-others): The Update Framework, Firefox, and Chromium's updater |
| What the host must serve | [Section 14](#14-what-the-host-serves-and-what-the-makers-do) |
| A model or script of the rules | [updater/model](updater/model/README.md) |

Other documents handed things to this one:

- **Own requests,** [follow-up 5](own-requests.md#16-proposed-follow-ups) and rules UV1, UV8, UL3 and UC9: the list above; and what the browser says of a version that mends a flaw under attack, which is [VA7](#101-the-rules). Its follow-up 23 asks what a release with both checks off does for a person who never turns one on; [section 21](#21-assumptions-and-limits) says why this document adds nothing there.
- **The blocker's lists,** [follow-up 6](blocker-lists.md#14-proposed-follow-ups) and rule BF7: the job hands over a file, its length, its SHA-256 and its date, and holds no key: that is [VH4](#141-the-rules). One signature and one key were to be enough for the lists file; it is the daily key ([VK4](#51-the-rules)).
- **Settings,** [follow-up 11](ux/settings.md#17-proposed-follow-ups) and section 8.3: an option of the installer that writes `fixed-settings.json`, that an update leaves the file where it is, and whether Windows' own ways of setting a thing for every account are wanted. They are [VO5](#111-the-rules), [VA4](#101-the-rules) and [VO6](#111-the-rules).
- **The decision that builds ship without GStreamer** (#269): an update from a build that held more libraries must not leave them lying beside the program. That is [VA4](#101-the-rules) and [section 10.3](#103-what-an-update-replaces-and-what-it-leaves).

## 2. Words used here

The words of [own requests](own-requests.md#2-words-used-here) are used as they are defined there: the makers, the host, the index, the lists file, the package, a check, the door, a copy.

| Word | Meaning |
| --- | --- |
| A statement | A small piece of text in JSON that says something and is signed. There are three kinds. |
| The keys statement | Says which keys are in force: the root keys, the release keys and the daily keys ([VK6](#51-the-rules)). |
| The release statement | Says, for each kind of computer, which version is the newest and which file holds it ([VI5](#61-the-rules)). It is the part of the index that rule UV1 of own requests calls "the newest version, the name of its file, its length and its SHA-256". |
| The daily statement | Says which index this is, how long it is good, which lists file is the newest, and which keys statement and release statement it stands beside ([VI6](#61-the-rules)). |
| The index | The answer to request O1: one file that holds keys statements, one release statement and one daily statement, each with its signatures ([VI1](#61-the-rules)). |
| The number of an index | What own requests calls its serial number. |
| The fingerprint of an index | The SHA-256 of its daily statement, written as 64 characters. Since the daily statement names the two other statements by their SHA-256, it stands for everything the index says, and not for the signature lines under it. |
| The written form | The one way in which the makers' programs write a statement, and the only one in which a browser reads it ([VI3](#61-the-rules)). |
| Held back | Of a package that arrived as named and failed in a way that may be this computer's: not fetched again by itself for 14 days ([VP7](#91-the-rules)). |
| A root key, the release key, the daily key | The three kinds of key ([section 4.1](#41-three-kinds-of-key)). |
| A hardware key | A small device that makes a key inside itself, signs with it, and cannot be made to give it up. |
| The signing machine | The machine of the makers on which the publisher runs and the daily key is ([VK4](#51-the-rules)). It is not the host. |
| The publisher | The program that makes the day's index, signs it, and puts it on the host and in the log ([VH4](#141-the-rules)). |
| The log | The public place outside the host in which every index is kept ([VS5](#81-the-rules)). |
| The program's folder | The folder that holds the browser's program and the files beside it. |
| To come up | Of a version that was just put in place: to get as far as showing its first window ([VA5](#101-the-rules)). |
| A kind of computer | A system and a kind of processor for which a package exists, such as `windows-x86_64`. |
| **[person]** | Marks a step that no program and no agent of the team can do: it needs a person's hands, a person's hardware key, or the owner's decision. |

## 3. The threats

### 3.1 Thirteen threats

Six were named when this specification was asked for: a host that has been taken over, a stolen key, a rollback to an old version, a freeze in which no updates arrive, an index for one person, and a broken download. They are VT1 to VT8 here, with the stolen key told apart by which key it is. VT9 to VT13 were added because a design that answers the first eight can still fail in these ways. The names of the first ones follow the list of attacks that The Update Framework publishes, which a design of this kind is measured against.[2]

| Threat | What it is | Whoever makes it holds | Answered by | Shown by |
| --- | --- | --- | --- | --- |
| VT1 | A host that has been taken over | Whoever can answer in the host's place: an intruder on its machines, the company that runs them, or a network on the way that holds a wrongly issued certificate. No key of the makers | VK5, VC4, VC6, VC7, VP1, VP2, VD9 | VX1, VX2, VX3 |
| VT2 | A stolen daily key | The key that signs the daily statement, and the means to answer for the host | VK4, VC8, VC9, VC10, VK8, VS3 | VX1, VX4 |
| VT3 | A stolen release key | The key that signs release statements, the daily key, and the means to answer for the host | VK3, VK8, VS5 | VX4, VX5 |
| VT4 | A stolen root key | One of the three root keys | VK2, VC3, VK10 | VX4 |
| VT5 | A rollback | Something old and properly signed, sent again: an index, a release statement, a package, a keys statement | VC3, VC6, VC10, VC11, VA1 | VX1, VX3, VX7 |
| VT6 | A freeze | Nothing new arrives: the same index for ever, no answer, a half that is never renewed, or a package that never arrives | VC7, VC10, VK6, VC8, VD9 | VX1, VX3 |
| VT7 | An index for one person | Another index for one asker than for everybody else, properly signed | VS1, VS2, VS3, VS4, VS5, VS6 | VX5, VX10 |
| VT8 | A broken download | A file that is cut short, changed on the way, without end, very slow, or another file | VP1, VP2, VD4, VD5, VD9 | VX3, VX6, VX8 |
| VT9 | A package that is signed and wrong | A mistake of the makers, or an archive made to do harm when it is unpacked | VP3, VP4, VP5, VP6, VP7, VA5 | VX6, VX7 |
| VT10 | Numbers pushed so high that nothing true is taken afterwards | A stolen daily key, used once | VS3, VK8, VK7 | VX4, VX5 |
| VT11 | A key that is lost, or a renewal that is missed | Nobody: the makers do it to themselves | VK2, VK6, VH7 | VX1, VX9, VX10, VX11 |
| VT12 | Somebody else on the same computer | Another account, which may write where every account may write | VA2, VO3, VA8 | VX7 |
| VT13 | A power cut while a version is put in place | Nobody | VA3, VA5 | VX7 |

The last two columns name the rules that answer each threat and the tests that show it; [section 16](#16-tests) has the tests.

### 3.2 The threats, tried

A small model of the rules was run against each threat, with real signatures made by test keys. The table is what it printed. "Stopped" means that nothing of the attacker's is used. "Limited" means that the attack works for a stated time and no longer. "Not stopped" means that this design does not prevent it at that moment, and the rows say so plainly; [section 3.3](#33-what-is-not-defended) says what stands against those. "Not stopped, and said" means that the browser cannot prevent it and tells its person. "Noticed" and "mended" are rows about what comes after an attack that was not stopped.

| Threat | Whoever holds | sends, or does | What the browser does | So the attack is |
| --- | --- | --- | --- | --- |
| VT1 | the host | An index of their own making, signed with a key of their own | Does not use the index: the daily statement is not signed by a daily key that is in force (VC4) | stopped |
| VT1 | the host | The true index, and under the package's address a program of their own of the same length | Does not use the file: its SHA-256 is not the one the release statement names (VP2) | stopped |
| VT5 | the host | Index 409 again, to a copy that has used 411 | Does not use the index: it is older than the index already held (VC6) | stopped |
| VT5 | the host | Under the package's address, the package of version 1.4.1 | Does not use the file: its SHA-256 is not the one the release statement names (VP2) | stopped |
| VT6 | the host | The same index 412, day after day | Used until 16 March 2027, its last day, and on no day after it. From 30 March 2027 About says that updates could not be checked | limited |
| VT6 | the host | The true index every day, and under the package's address a file that breaks off, every time | Uses each index, fetches the package once a day and uses none of what arrives. From 17 March 2027 About says that the version could not be downloaded, with a button to try at once | not stopped, and said |
| VT8 | the host, or a poor connection | The package, cut off after 40 MB | Does not use the file: its length is not the one the release statement names (VP1) | stopped |
| VT2 | the host and the daily key | An index that names lists of their own | Uses the index, and with it the lists that it names, if they pass the checks of the blocker's lists. What it says about the browser is still the makers' release statement | not stopped |
| VT2 | the host and the daily key | An index with a release statement of their own, which names a program of their own | Uses the index for the lists. The half about the browser is not usable: the release statement is not signed by a release key that is in force (VC9) | stopped |
| VT5 | the host and the daily key | A new index each day that holds release statement 56, to a copy that runs 1.4.0 and has seen no release statement | Version 1.4.1 is offered, a true and older version, until 27 March 2027, the last day of that release statement, and on no day after it | limited |
| VT10 | the host and the daily key | An index with the highest number there is | Uses the index. After it the makers' indexes are refused as older, until one arrives that says it was made on a later day than this one | not stopped |
| VT10 | nothing more: the same copy, a day later | The makers' index 414, made on 4 March, reaches that copy | Does not use the index: it has a lower number than index number 9007199254740991, which is kept, and says that it was made on a later day (VS3) | noticed |
| VT10 | nothing more: the same copy, at its next check | The makers' index 414 again | Uses the index: the copy goes on from the number of the index that was made later | mended |
| VT10 | nothing more: a copy that holds the highest number, and is not started for a while | The person installs a newer version by hand, which carries keys statement 2 | The keys statement inside the build takes over, and the copy lets go of the number and the fingerprint of the index it kept and of the number of the release statement it kept. The makers' next index is used | mended |
| VT7 | the host and the daily key | An index 412 for one person, which follows on the true 411 | Uses the index. Nothing shows at that moment that it is not the one everybody else got | not stopped |
| VT7 | nothing more: the same person, a day later | The makers' index 413 reaches that copy | Does not use the index: it disagrees with the index that is kept about what index number 412 was (VS3) | noticed |
| VT3 | the host, the daily key and the release key | An index with a release statement of their own, which names a program of their own | Uses the index, and takes the program it names as version 1.4.3. The package then passes every check that a package of the makers passes | not stopped |
| VT4 | the host, the daily key and one root key | A keys statement that names keys of their own | Does not use the index: a keys statement is not signed by enough of the root keys before it (VC3) | stopped |
| VT4 | the host and two root keys | A keys statement that names keys of their own | Follows the keys statement, and from then on takes the sender's keys for the makers' | not stopped |
| VT4 | the host and two root keys, one of which the makers took out of force with keys statement 3 | A keys statement 3 of their own, to a copy that has followed the makers' keys statement 3 | Does not use the index: it holds another keys statement under the number of the one that is kept (VC3) | stopped |
| VT4 | the same | The same, to a copy of an old build that carries keys statement 2 and has not been started since | Follows the keys statement, as that build must follow any that two of its root keys have signed, and takes the program it names as version 9.9.9 | not stopped |
| VT9 | nothing: a mistake of the makers | A package, properly named, in which a file is called `../outside.dll` | Does not use the file: a name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) | stopped |
| VT9 | nothing: a mistake of the makers | A version that does not start on this computer | Went back to 1.4.1: 1.4.2 did not come up in 2 starts (VA5) | stopped |

Every value is made up: the versions, the numbers of the indexes and the days. The copy runs version 1.4.1 on 3 March 2027, and the makers' newest index is number 412.

### 3.3 What is not defended

- **Whoever holds the release key and the daily key, or two root keys, can install a program.** No design with keys can prevent that. What stands against it is where those keys are ([VK2, VK3](#51-the-rules)), that a newer keys statement takes a stolen key out of force for every copy that reaches the host ([VK8](#51-the-rules)), and that an index made for one person is hard to hide ([section 8](#8-the-same-index-for-everybody)).
- **The machine that builds the package.** The release key signs the SHA-256 of a file that a workflow built. If that workflow is subverted, the person signs a program that is not what the source says. Nothing here prevents it; builds that anybody can make again, byte for byte, would let it be checked, and are [follow-up 9](#20-proposed-follow-ups).
- **Somebody who can write as the person's own account on the computer.** They can change the program, the profile and what the updater keeps, with no need of the updater. The checks that are made again on kept files find a failing disk and not such a person, as [rule BC2 of the blocker's lists](blocker-lists.md#71-the-rules) says of the lists.
- **A network that lets nothing through.** A copy that cannot reach the host gets no update. It can tell that this is so, and says it after 14 days ([rule UV4 of own requests](own-requests.md#62-the-rules)); it cannot mend it. The framework says the same of itself: "a client should be able to recognize that updates may exist that they haven’t been able to obtain."[2]
- **The clock.** The days of an index and of a statement are held against the computer's clock. A clock that is behind makes an old index look good for longer, though never one with a lower number than the copy has used; a clock that is more than a day behind also makes every new index look as if it had been made in the future, and none is used ([VC7](#71-the-rules)). A clock that is ahead makes every index look past its last day. In both cases the browser then says that updates could not be checked.
- **An old build, and root keys that are no longer the makers'.** A build takes the word of the root keys that the keys statement inside it names, and that statement's last day is not held against it ([VK7](#51-the-rules)), since an old copy must be able to follow to the newest keys. So two root keys that the makers have since taken out of force are still enough to give keys of the holder's own to a copy that has not followed the makers' newer statements: a build that was left unused, or one that is started with a new profile ([the last rows about threat VT4 in section 3.2](#32-the-threats-tried)). A copy that has followed the newer statements is safe from them, and stays so when an older build is started with its profile again, since the steps are kept: those it followed, and those that a newer build brought ([rows 14 and 15 of section 5.5](#55-a-build-and-a-profile-worked)). What stands against it is that a root key which goes out of use is destroyed, and that a lost one counts as stolen ([VK2](#51-the-rules)). Refusing to follow from an old build would send its person to download the browser anew, which is the one step nothing here protects.
- **The program of a package runs once before the version is put in place.** [VP6](#91-the-rules) starts it, unseen, to find out whether it can run on this computer. A program that is not the makers' can only get that far under a properly signed release statement, which is the case of the stolen release key above; but it then runs when the package has been checked and not only when the person next starts the browser, and replacing the key afterwards does not undo that.
- **A program's folder that other accounts may change.** Whoever may change the folder can change the program, and needs no updater for it. The browser does not look for this, and the updater adds nothing to what such an account can do ([VO3](#111-the-rules)).
- **The first download.** A person who fetches the browser for the first time has no key to check it with. That is the installer's and the website's subject, and whether the files are also signed in the way Windows shows to people is [follow-up 8](#20-proposed-follow-ups).

## 4. The design on one page

### 4.1 Three kinds of key

| Key | Signs | Is where | Is used | If it is stolen |
| --- | --- | --- | --- | --- |
| **Root keys** (three; two must sign) | The keys statement, and nothing else | On three hardware keys, in three places **[person]** | Once a year, and when a key is replaced | One: nothing follows; it is replaced, and a lost one counts as stolen. Two: see [VK10](#51-the-rules) |
| **The release key** | The release statement, and nothing else | On a hardware key, with the person who makes releases **[person]** | At each release, and at least every 30 days | With the daily key and the host: a program can be installed, until a newer keys statement takes the key out of force |
| **The daily key** | The daily statement, and nothing else | On the signing machine, used by the publisher | Once a day | With the host: lists can be served, a copy held back or given an index of its own; no program can be installed |

The split follows what The Update Framework asks: "online keys (keys which are used in an automated fashion) must not be used for any role that clients ultimately trust for files they may install."[1] The lists change every day, so something has to sign every day, and a person with a hardware key cannot be asked to. The daily key therefore signs only what a list can do, which by [rules BK1 and BK5 of the blocker's lists](blocker-lists.md#51-the-rules) is, in the first version, to stop requests and let requests go, and never to run or fetch anything. Both rules speak of the first version of the lists; if a later one lets a list do more, what the daily key may sign has to be looked at again before it does ([section 21](#21-assumptions-and-limits)). What a program is, a person signs.

### 4.2 Who can do what with what they hold

| Whoever holds | can make the browser use lists of their own | can make the browser install a program of their own | can put keys of their own in the place of the makers' |
| --- | --- | --- | --- |
| The host alone | no | no | no |
| The host and the daily key | yes | no | no |
| The host and the release key | no | no | no |
| The host, the daily key and the release key | yes | yes | no |
| The host, the daily key and one root key | yes | no | no |
| The host and two root keys | yes | yes | yes |
| The host and all three root keys | yes | yes | yes |

"The host" stands for the means to answer the browser in the host's place. Without that, a key alone reaches nobody: the requests go over an encrypted connection to one host ([rule UR3 of own requests](own-requests.md#4-the-rules-about-the-list)). The model tried all 32 sets of keys that an attacker can hold, each against what the rules say it should be able to do; the table shows seven of them.

## 5. The keys

### 5.1 The rules

**VK1. Three kinds of key, and each has one task.** Root keys sign keys statements. Release keys sign release statements. Daily keys sign daily statements. A signature is checked against the keys that the keys statement in force names for that kind of statement, and against no other: a release statement signed with the daily key is not signed ([row 13 of section 7.2](#72-answers-worked)). No key stands in two of the three sets ([VK6](#51-the-rules)).

**VK2. Root keys: three, on three hardware keys, in three places, and two sign.** **[person]**

- **Each root key is made on a hardware key of its own and never leaves it.** There is no copy of a root key anywhere. The other two are the spare.
- **A keys statement counts only when two different root keys have signed it.** One stolen root key can therefore sign nothing that a browser takes, and one lost root key stops nothing: the two that are left sign a keys statement that names a new third.
- **The three are kept in three places,** each locked by a number that only its holder knows, and no two are in one place except for the minutes of a signing. Who holds them is the owner's to settle. One person can hold all three in three places; that guards against a theft and a fire, and not against that person being unable or being forced. Two or three holders guard against those as well.
- **A root key is used for nothing but keys statements:** when the first one is made, once a year when it is renewed ([VK6](#51-the-rules)), and when a key is replaced. The framework's rule is that all keys but those of two of its roles "should be stored securely offline (e.g. encrypted and on a separate machine, in special-purpose hardware, etc.)."[1]
- **A root key that is lost counts as stolen, and a hardware key that goes out of use is destroyed.** A build goes on taking the word of the root keys that the keys statement inside it names, for as long as that build is used ([section 3.3](#33-what-is-not-defended)). A key that the makers no longer use is therefore still a key that must not be found.

Three and two are the smallest numbers with which both the theft of one key and the loss of one key leave the makers able to go on. They are a judgement; a keys statement can name up to eight root keys and ask for more than two of them.

**VK3. The release key: on a hardware key, with the person who makes releases.** **[person]** It is made on that hardware key and never leaves it, and the device asks for a touch before each signature, so that a program on the person's computer cannot sign by itself. It signs release statements and nothing else. Before signing, the person reads what the statement says ([VH6](#141-the-rules)). A keys statement may name up to four release keys, each of which is enough by itself; a second one, held by a second person, lets releases go on when the first person is away ([section 19](#19-for-the-owner)).

**VK4. The daily key: on the signing machine, used by a program.** The signing machine is a machine of the makers that is not the host and that accepts no connection from outside. The publisher runs on it once a day. The daily key is kept so that the publisher's account alone can use it, on a hardware key attached to that machine where one can be had, and otherwise in a file. Of the three kinds it is the one most easily stolen, which is why it can do least ([section 4.2](#42-who-can-do-what-with-what-they-hold)); the framework's principle is that keys "that are kept online or used in an automated fashion should not pose an immediate risk to clients if compromised."[2] It is replaced once a year with the renewal of the keys statement, whether or not anything has happened, so that replacing it has been done before the day it must be done in a hurry; Chromium's own updater does the like with the key that signs its update checks: "In Chromium, CUP keys are rotated annually."[8]

**VK5. The host holds no key.** The host serves files that were signed elsewhere. Neither it nor the company that runs it holds a root key, a release key or a daily key. The only key on the host is the one for its certificate, which shows that an answer came from the host and nothing more ([rule UV2 of own requests](own-requests.md#62-the-rules)). Sparkle, an updater for Mac programs, asks the same of its users: "One way to ensure this is not having your signing keys accessible from the machine that is hosting your product."[9]

**VK6. A keys statement says which keys are in force, and until when.** It holds:

- **its number,** which goes up by one with each keys statement the makers sign;
- **the day it was made and its last day,** at most 400 days apart, the second never before the first;
- **the root keys,** three to eight, each under a name, and how many of them must sign, which is at least two;
- **the release keys,** one to four, and **the daily keys,** one to four.

A name is made of small letters, digits and hyphens, begins with a letter or a digit and is at most 32 characters long. No key stands twice in it, under two names or in two sets. A keys statement is signed by as many root keys of the statement before it as that statement asks for, and by as many of its own root keys as it asks for itself. The root keys before it are asked first: nothing that a keys statement says is used before they have signed it. The second half matters when root keys change: it shows that the new keys exist and work before the old ones are let go. The Update Framework asks the same of its root file, which is to be "signed by a threshold of keys specified by its immediate predecessor as well as a threshold of keys specified by itself."[1] The keys statement is renewed once a year **[person]**: a new one with the next number is signed while the old one still has a month to run, even if no key has changed. The last day is there because trust "should expire if it is not renewed",[2] and because it is the one limit on an attacker who holds a stolen daily key or release key and keeps a copy from ever seeing the statement that takes that key out of force: the framework says of its own design that such attacks "are limited by the expiration time of the latest root metadata available to the client."[1] The 400 days are a judgement: a year, and five weeks in which a missed renewal can be made good.

**VK7. The browser carries a keys statement, and keeps the newer ones it has followed.** Every build holds the keys statement that was the newest when it was built, as the framework's clients "MUST ship with trusted root keys".[1] Beside it the build holds every keys statement before that one, from number 2 on, each as it stood in the index, with its signatures: the steps from the first keys statement to its own. It is where trust begins. Its own last day is not held against it: it is used to check the next one, and the statement in force after an index has been read is the one whose last day counts ([VC3](#71-the-rules)). The profile keeps the newest keys statement that the copy has followed, and with it each step that led there from the one inside the build, as it stood in the index, with its signatures. The steps are never dropped, also not when a newer build carries the statement they lead to; and at every start the steps that the build carries are written into the profile, in the place of kept steps with the same numbers. So the profile holds the way from keys statement 1 to the statement in force, whichever build or index put that statement there. An older build that is started with the profile again, because the browser went back ([VA5](#101-the-rules)) or because somebody put it there, then still finds the way from its own statement to the kept one. The makers put a keys statement into the index before they put it into a build ([VH4](#141-the-rules)), so a copy that the updater has updated has followed every statement that its build carries.

At every start the browser works out which of the two is in force ([section 5.5](#55-a-build-and-a-profile-worked)):

- **The kept statement is in force only if it follows from the one inside the build,** step by step, by the kept steps, each checked as VC3 checks it. Nothing in the profile is taken on its own word. The steps are taken in the order in which they are kept, and the first that cannot be read, is not in the written form or does not hold ends it: nothing behind it is looked at.
- **Otherwise the statement inside the build is in force,** and the copy lets go of everything that it kept on the word of a key, whichever key it was: the number, the fingerprint and the bytes of the last index, a fetched lists file, the number of the last release statement, what it named and the days that are counted from it ([VC8](#71-the-rules), [VD9](#121-the-rules)), a package that waits, and what is remembered of packages that failed ([VP7](#91-the-rules)). That is the case after a version was installed by hand whose build carries a newer keys statement than the copy had followed. It is also the case when what is kept cannot be read, or does not follow. The steps that the build carries are then the ones that are kept.

Letting go of everything costs a copy one check and one download of the lists. It is what makes a version that is installed by hand a new beginning: a copy that was given the highest number there is (threat VT10), or keys statements of somebody who had stolen two root keys ([VK10](#51-the-rules)), is free of them once it runs a build whose keys statement they do not follow from. A note about two answers ([VS3](#81-the-rules)) is kept through it, with the answers.

The makers keep every keys statement in the index ([VI4](#61-the-rules)). A copy that cannot follow, because the index does not hold the statement after the one it keeps, treats that as it treats any index it cannot use: the check has failed, and after 14 days the line of [rule UV4 of own requests](own-requests.md#62-the-rules) says that updates could not be checked. It says no more than that. Which keys statements an index holds is read before any signature can be checked, so whoever answers for the host can make it look as if a step were missing. A line that told the person to fetch the browser anew would be a line that such a sender could bring up at will, and it would point at the one download that nothing here protects ([section 3.3](#33-what-is-not-defended)).

**VK8. A key that is gone takes with it what was taken on its word.** The copy keeps, with each thing it took on the word of a key, which key that was: the daily key under which the last index came, and the one under which a fetched lists file came; the release key under which the last release statement came, and the one under which a package that waits came. When a keys statement that the copy follows no longer names a key that the one before it named, the copy lets go of what it kept on that key's word:

- **a daily key:** the number, the fingerprint, the bytes and the two days of the index it kept, if that index came under the key, and a lists file in the profile that came under it. The blocker goes back to the lists inside the browser until newer ones arrive ([rule BC9 of the blocker's lists](blocker-lists.md#71-the-rules));
- **a release key:** the number of the release statement it kept, if that statement came under the key, and a package that waits and came under it. What is remembered of packages that failed ([VP7](#91-the-rules)) is not kept by key, and goes when any release key goes. Otherwise whoever held a release key could have made a copy remember the makers' own package as one that cannot be used, and the copy would refuse it after the key was replaced. The cost is that such a package is fetched and tried once more.

What came under a key that stays is kept. A key is told by itself and not by the name it stands under, and a key that goes at one step is gone even if a later step in the same index names it again ([row 19 of section 5.3](#53-replacing-a-key-worked)). This is done whether the key was stolen or replaced in the ordinary way, since the copy cannot know which. It is what makes a stolen key harmless after it has been replaced: whoever held the daily key may have given a copy an index with the highest number there is, after which no true index would ever be newer (threat VT10, which the framework calls a fast-forward attack[2]), or lists dated far in the future, which by rule BC7 of the blocker's lists nothing could replace. The first of the two a copy also finds out by itself, when a true index arrives that was made on a later day ([VS3](#81-the-rules)); the second it does not. The Update Framework does the like for two of its roles: "If the timestamp and / or snapshot keys have been rotated, then delete the trusted timestamp and snapshot metadata files."[1] Two things are never let go of. One is the version that is running: no keys statement, and nothing else, makes the browser take a version that is not newer than the one in place ([VC11](#71-the-rules), [VA1](#101-the-rules)). The other is the keys statement in force: no index makes a copy go back to an older one. Only a start can, where what is kept does not follow from the statement inside the build ([VK7](#51-the-rules)). [Rows 14 to 16 of section 5.3](#53-replacing-a-key-worked) work it.

**VK9. Test keys are in test builds only.** The keys of the model, and of every test, are worked out from their names, so that anybody can make them again. A test build carries a keys statement of test keys and a stand-in host. A release build carries the makers' keys statement and no other, and no option, setting or environment variable makes it take another ([test UT9 of own requests](own-requests.md#129-ut9-release-checks) already asks this of "the key that checks the index"). A copy that was built from the source by somebody else has neither the makers' keys statement nor the host's name, and makes no check.

**VK10. Two root keys stolen, or two lost: the updater cannot mend it.** With two stolen root keys an attacker can put keys of their own in the place of the makers' ([section 4.2](#42-who-can-do-what-with-what-they-hold)). With two lost, no keys statement can be signed again, and every copy stops taking indexes when the last keys statement passes its last day. In both cases the makers build a version with new root keys, tell people through the public repository and every other way they have, and people install it by hand. The framework says the same: such keys "should be updated out-of-band, however, the threshold should be chosen so that this is extremely unlikely."[1] It is why the three are in three places. A build with new root keys carries a keys statement that the thieves' statements do not follow from, so a copy that is updated by hand lets go of theirs ([row 10 of section 5.5](#55-a-build-and-a-profile-worked)); a copy that is not updated goes on following them (row 11).

**VK11. One way of signing, and no choice in the file.** A signature is an Ed25519 signature; a fingerprint and the SHA-256 of a file are SHA-256. Nothing in an index says which way of signing was used, so nothing in an index can ask for a weaker one. Signatures of this family "are deterministic", which "protects against attacks arising from signing with bad randomness";[12] that suits a key on a small device. The check is the strict one of the library that is used: a signature that is not in its one proper form does not fit. Another way of signing, such as one of those made to withstand quantum computers, which Chromium's updater now checks on the answers to its update checks,[8] would be a new first line of the index and a change to this document ([VI1](#61-the-rules)).

### 5.2 The keys statement, worked

```text
{
 "kind": "keys",
 "number": 1,
 "issued": "2026-12-01",
 "good_until": "2028-01-05",
 "root": {
  "root-a": "mSEvk13cnuDvW9g5G3EdTO4C0ImN94dO4ax6XqGTtPo=",
  "root-b": "rqocdsoIhOSHA6IF7bPHS3RKIxXVHcRNXpsIMbk6l4E=",
  "root-c": "WRf8V4FGPQT7KAk9YfhLTMr6p4fBqBqzZ4a3BrOO8OM="
 },
 "root_needed": 2,
 "release": {
  "release-1": "Kn0KTiTzYlKgQFppPuTYy7zScBIlatIPq3hP6RSBJdw="
 },
 "daily": {
  "daily-1": "KzPV2Z5QthUw1Mv6QthjD+CJG+Du5QNH++Sfj3XbBfM="
 }
}
```

The keys are test keys, worked out from the names they stand under. A real keys statement has the same form.

### 5.3 Replacing a key, worked

| # | What happens | The copy has kept keys statement | The index | Keys statement kept afterwards | What the copy lets go | Why |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | The daily key is replaced: keys statement 2 names `daily-2` in the place of `daily-1`, and index 414 is signed with `daily-2` | 1, and index 412 | used | 2 | the number and the fingerprint of the index it kept | Signed, not older than the one held, and still good |
| 2 | After that, somebody who holds the old daily key sends index 412 again, which holds keys statement 1 alone | 2 | not used | 2 | nothing | Its newest keys statement is older than the one that is kept (VC3) |
| 3 | After that, the same sender makes a new index, signs it with `daily-1` and puts keys statements 1 and 2 in it | 2 | not used | 2 | nothing | The daily statement is not signed by a daily key that is in force (VC4) |
| 4 | Keys statement 2 is signed by one root key | 1 | not used | 1 | nothing | A keys statement is not signed by enough of the root keys before it (VC3) |
| 5 | Keys statement 2 carries the signature of one root key twice | 1 | not used | 1 | nothing | A keys statement is not signed by enough of the root keys before it (VC3) |
| 6 | A keys statement 2 that names keys of the sender's own, signed by one true root key and one key of the sender's under a root key's name | 1 | not used | 1 | nothing | A keys statement is not signed by enough of the root keys before it (VC3) |
| 7 | A keys statement 2 that names three new root keys, signed by two of the old ones and by none of the new | 1 | not used | 1 | nothing | A keys statement is not signed by enough of its own root keys (VC3) |
| 8 | A root key was lost: keys statement 3 names `root-d` in the place of `root-c`, signed by `root-a` and `root-b` | 2 | used | 3 | nothing | Signed, not older than the one held, and still good |
| 9 | The release key is replaced: keys statement 4 names `release-2`, signed by `root-b` and `root-d`. The copy holds a package that came under `release-1` | 3, and a package that waits | used | 4 | the number of the release statement it kept; the package that waited | Signed, not older than the one held, and still good |
| 10 | A copy that was not used for nine months gets the index of 2 September, which holds keys statements 1 to 4 | 1, and index 412 | used | 4 | the number and the fingerprint of the index it kept; the number of the release statement it kept | Signed, not older than the one held, and still good |
| 11 | The same copy gets an index that holds keys statements 2 to 4 | 1, and index 412 | used | 4 | the number and the fingerprint of the index it kept; the number of the release statement it kept | Signed, not older than the one held, and still good |
| 12 | The same copy gets an index that holds keys statements 3 and 4 alone | 1, and index 412 | not used | 1 | nothing | A keys statement is missing between the one that is kept and the one in the index (VC3) |
| 13 | The keys statement was not renewed: on 1 February 2028 the index still holds keys statement 1, whose last day was 5 January | 1, and index 412 | not used | 1 | nothing | The last day of the keys statement has passed (VC3) |
| 14 | Somebody who holds the daily key sends an index with the highest number there is | 1, and index 412 | used | 1 | nothing | Signed, not older than the one held, and still good |
| 15 | After that, the makers' index 413 | 1, and the highest number | not used | 1 | nothing | It is older than the index already held (VC6) |
| 16 | After that, keys statement 2 replaces the daily key, and index 414 is signed with `daily-2`. The copy holds lists that came under `daily-1` | 1, the highest number, and fetched lists | used | 2 | the number and the fingerprint of the index it kept; the lists file it had fetched | Signed, not older than the one held, and still good |
| 17 | A copy gets an index that holds keys statement 2, properly signed, and a daily statement that is signed with the old daily key | 1, and index 412 | not used | 2 | the number and the fingerprint of the index it kept | The daily statement is not signed by a daily key that is in force (VC4) |
| 18 | An index holds keys statement 2, properly signed, and a keys statement 3 that one root key has signed | 1, and index 412 | not used | 2 | the number and the fingerprint of the index it kept | A keys statement is not signed by enough of the root keys before it (VC3) |
| 19 | Keys statement 2 takes `daily-1` out, and a keys statement 3 in the same index names it again. The index is signed with `daily-1` | 1, and index 412 | used | 3 | the number and the fingerprint of the index it kept | Signed, not older than the one held, and still good |

Rows 1 to 3 are the ordinary replacement of the daily key, and what an old key is worth afterwards. Rows 4 to 7 are keys statements that are not signed as VK6 asks. Rows 8 and 9 replace a root key and the release key. Rows 10 to 12 are a copy that was away while the keys changed three times: it follows them one step at a time if the index holds each step. Row 13 is a renewal that was missed (threat VT11). Rows 14 to 16 are the highest number there is (threat VT10). Row 17 is the last sentence of VC3: the copy follows the new keys statement and lets go of what the old daily key brought, although the rest of that index is refused. Row 18 is an index of which one step holds and the next does not: the step that held stays. Row 19 is a key that goes and is named again within one index. The model also tried every copy that keeps statement 1, 2, 3 or 4 against every run of statements that an index can hold, 40 cases, and a copy follows exactly when the run begins no later than the statement after the one it keeps and ends no earlier than the one it keeps.

### 5.4 The steps that need a person

| # | Step | When | Who | Needs |
| --- | --- | --- | --- | --- |
| 1 | Make the three root keys, each on its hardware key; write keys statement 1; sign it with two of them; put the three in their places **[person]** | Once, before the first release that makes own requests | The holders of the root keys | Three hardware keys, three places |
| 2 | Make the release key on its hardware key **[person]** | With step 1, so that keys statement 1 can name it | The person who makes releases | A fourth hardware key |
| 3 | Sign a release statement **[person]** | At each release, and at least every 30 days | The person who makes releases | The release key; the steps of [VH6](#141-the-rules) |
| 4 | Renew the keys statement, with a new daily key **[person]** | Once a year, on a day that is in the calendar ([VH7](#141-the-rules)) | Two holders of root keys | Two root keys in one place for the minutes of the signing |
| 5 | Replace a key that is lost or may have been stolen **[person]** | At once | Two holders of root keys | The steps of [VH8](#141-the-rules) |
| 6 | Practise step 5 on the stand-in host **[person]** | Once a year, with step 4 | The same | [Test VX11](#16-tests) |
| 7 | Destroy a hardware key that has gone out of use **[person]** | After steps 4 and 5, when the new keys statement has reached the host | Its holder | [VK2](#51-the-rules) |

Nothing else in this document needs a person. The publisher, the log, the monitor and every check in the browser are programs.

### 5.5 A build and a profile, worked

| # | What happens | The profile keeps keys statement | The build carries | In force afterwards | taken from | What the copy lets go | Why |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | A new profile | nothing yet | 1 | 1 | either: they are the same | nothing | The keys statement that is kept is the one inside the build (VK7) |
| 2 | The copy followed keys statement 2 from an index. The build still carries 1 | 2, and the step from 1 to it | 1 | 2 | the profile | nothing | The keys statement that is kept follows from the one inside the build, step by step (VK7) |
| 3 | The browser was updated, and the new build carries keys statement 2, which the copy had followed already | 2, and the step from 1 to it | 2 | 2 | either: they are the same | nothing | The keys statement that is kept is the one inside the build (VK7) |
| 4 | The copy followed keys statements 2 to 4. The build carries 2 | 4, and the steps from 1 to it | 2 | 4 | the profile | nothing | The keys statement that is kept follows from the one inside the build, step by step (VK7) |
| 5 | A newer version was installed by hand over a copy that had been away. The profile keeps index 412, fetched lists and a package that waits | 1 | 2 | 2 | the build | the number and the fingerprint of the index it kept; the lists file it had fetched; the number of the release statement it kept; the package that waited | The keys statement inside the build is newer than the one that is kept (VK7) |
| 6 | The copy of rows 14 and 15 of section 5.3, which holds the highest number there is, gets a build by hand that carries keys statement 2 | 1, and the highest number | 2 | 2 | the build | the number and the fingerprint of the index it kept; the number of the release statement it kept | The keys statement inside the build is newer than the one that is kept (VK7) |
| 7 | The profile holds a keys statement 2 that names somebody else's keys and that one root key has signed, with that step | a false 2 | 1 | 1 | the build | the number and the fingerprint of the index it kept; the lists file it had fetched; the number of the release statement it kept; the package that waited | The keys statement that is kept does not follow from the one inside the build (VK7) |
| 8 | The profile holds the true keys statement 3 and no step that leads to it | 3, and no steps | 1 | 1 | the build | the number and the fingerprint of the index it kept; the number of the release statement it kept | The keys statement that is kept does not follow from the one inside the build (VK7) |
| 9 | The profile holds the true keys statement 3 and only the step from 2 to it | 3, and one step | 1 | 1 | the build | the number and the fingerprint of the index it kept; the number of the release statement it kept | The keys statement that is kept does not follow from the one inside the build (VK7) |
| 10 | Two root keys were stolen. The profile holds keys statements 2 to 4 of the thieves, each properly signed with those two keys. The makers' new build carries a keys statement 3 with three new root keys | the thieves' 4, and the steps to it | 3 | 3 | the build | the number and the fingerprint of the index it kept; the lists file it had fetched; the number of the release statement it kept; the package that waited | The keys statement that is kept does not follow from the one inside the build (VK7) |
| 11 | The same profile, and a build that still carries keys statement 1 | the thieves' 4, and the steps to it | 1 | 4 | the profile | nothing | The keys statement that is kept follows from the one inside the build, step by step (VK7) |
| 12 | What the profile keeps of the keys cannot be read | bytes that are no statement | 1 | 1 | the build | the number and the fingerprint of the index it kept; the lists file it had fetched; the number of the release statement it kept; the package that waited | What is kept cannot be read, and the copy begins again like a new profile (VC12) |
| 13 | The profile holds the thieves' keys statement 2, with its step. The build carries the makers' keys statement 2 | the thieves' 2 | 2 | 2 | the build | the number and the fingerprint of the index it kept; the lists file it had fetched; the number of the release statement it kept; the package that waited | The keys statement that is kept has the number of the one inside the build and is another (VK7) |
| 14 | The copy followed keys statements 2 to 4 and was then updated to a build that carries 4. A build that carries 1 is started again: the browser went back (VA5), or somebody put the old version there | 4, and the steps from 1 to it | 1 | 4 | the profile | nothing | The keys statement that is kept follows from the one inside the build, step by step (VK7) |
| 15 | A copy on a build that carries 1 followed keys statements 2 and 3. A build that carries 4 was installed by hand and took over. Then the build that carries 1 was put back | 4, and the steps that the newer build carries | 1 | 4 | the profile | nothing | The keys statement that is kept follows from the one inside the build, step by step (VK7) |

Rows 1 to 4 are the ordinary cases. Rows 5 and 6 are a version that is installed by hand; row 6 is the mend for threat VT10 that needs nothing but a newer build. Rows 7 to 9 are a profile whose kept steps do not lead from the build's statement to the kept one. Row 12 is a profile whose kept keys cannot be read. Rows 10 and 11 are [VK10](#51-the-rules): with two stolen root keys, thieves can make keys statements that an old build follows, and a build with new root keys is free of them. Row 13 is a kept statement that has the number of the build's own and is another. Row 14 is an older build that is started again with a profile which has followed further: the steps are still there, and the newest statement stays in force. Row 15 is the same after a newer build had taken over in between: the steps are those that the newer build carried. The model also tried every kept statement against every build of the made-up history, 16 cases, and each of those again with each one of the kept steps taken out.

## 6. The index

### 6.1 The rules

**VI1. One file, in one form for every version of the browser.** The index is the answer to request O1 and is at most 64,000 bytes long, which is how this document reads the 64 kB of [rule UC6 of own requests](own-requests.md#52-the-rules). Its first line is `signed-index 1`. A file with another first line is in a form this version does not know, and is not used; the form is not to change, as [rule BF1 of the blocker's lists](blocker-lists.md#61-the-rules) says of the lists file, since a copy that cannot read the index can never learn of the version that could. What may change is what a statement holds ([VI7](#61-the-rules)).

**VI2. After the first line, statements, each with its length and its signatures.** A part is one line that says its kind and its length in bytes (`keys 457`), then the statement, which is exactly that many bytes, then a line feed, then one to eight lines that each hold the name of a key and its signature (`sig root-a ...`). A statement is at most 16,000 bytes. The parts stand in one order: the keys statements, at least one and at most 32, by rising number; then one release statement; then one daily statement. Nothing follows the last signature. Lines end with a line feed alone.

**VI3. What is signed is the bytes as they stand, and a statement has one written form.** A signature (VK11) is made over one line that names the form and the kind of statement (`signed-index 1 keys`, `signed-index 1 release` or `signed-index 1 daily`, with a line feed) followed by the statement's bytes, exactly as they are in the file. The browser never writes a statement out again in order to check a signature, and it uses nothing of what a statement says before its signature has been checked; the one thing it does earlier is to read each keys statement of the index for its number, which decides only whether that statement is looked at ([VC3](#71-the-rules)). It reads them in the written form, like every statement, so an index in which a keys statement cannot be read so is not used, whether or not the copy needs that statement. The line in front keeps a signature under one kind of statement from ever being taken for a signature under another.

The makers' programs write a statement in one way: as in sections 5.2 and 6.2, with one member to a line, each level indented by one space, a number as a whole number in plain digits, nothing escaped that JSON does not require to be, and a line feed at the end. A statement that is properly signed and not written so is not read: the browser writes out what it has read, and the bytes must be the same. So a member cannot stand twice with two values, a number cannot be written as `4.12e2`, and what a person reads in a statement before signing it ([VH6](#141-the-rules)) is what every browser reads. A number is at most 9,007,199,254,740,991. A list that holds nothing is written `[]`, as in the first index, which names no index before it. In each kind of statement the last day is the day of making or a later one. The Update Framework advises a form "that allows for canonicalization, or one that will decode data deterministically by default so that signatures can be accurately verified";[1] here the bytes themselves are signed, which leaves nothing to decode in order to check a signature, and the one form is asked for when a statement is read.

**VI4. The keys statements: every one, in order.** The index holds every keys statement from number 1 to the newest, so that a copy of any age can follow from the one it keeps ([VC3](#71-the-rules), [VK7](#51-the-rules)). They stand by rising number with none left out between the first and the last that the index holds; an index in which one is left out is not used, also by a copy that would have passed it over. Each is a few hundred bytes, and there is about one a year, so the 32 that an index may hold (VI2) last about thirty years. If there are ever more, the oldest are left out, and a build that is older than the oldest that is left can no longer follow.

**VI5. The release statement says what the newest version is, for every kind of computer.** It holds its number, which goes up by one with each release statement; the day it was made and its last day; and for every kind of computer that a package exists for: the version, the name of the file, its length, its SHA-256, how many bytes it unpacks to at most, and whether the version mends a flaw that is being attacked (`urgent`). An entry may also name up to eight versions before its own that it takes back (`takes_back`): versions that must not be put in place any more ([VA1](#101-the-rules), [VH6](#141-the-rules)). It is signed with a release key **[person]**. A version is three numbers with dots between, each of at most five digits and written without a zero in front. A release statement is good for 45 days when it is made, so the person who holds the release key signs a new one at least every 30 days, whether or not there is a new version: that is the price of threat VT6 being limited where the daily key is stolen ([section 3.2](#32-the-threats-tried), the row that ends on 27 March). The 45 days are a judgement.

**VI6. The daily statement says which index this is.** It holds the number of the index; the day it was made and its last day, 14 days later; the lists file, by its date, its length and its SHA-256, as the job of the blocker's lists hands them over ([rule BJ8](blocker-lists.md#81-the-rules)); the number and the SHA-256 of the newest keys statement in the index, and of the release statement; and the fingerprints of the 60 indexes before it, or of all of them while there are fewer, with the number of the first ([VS2](#81-the-rules)). It is signed with a daily key. Because it names the two other statements by their SHA-256, an index is one whole: parts that were never together cannot be put together, which is the attack that the framework calls mix-and-match.[2]

**VI7. A member that this version does not know is not looked at.** A later version of the makers' programs may add a member to a statement. A browser reads the members it knows and passes over the others, in each of the three kinds of statement: [row 21 of section 7.2](#72-answers-worked) is a release statement and a daily statement with such a member, and the model also follows a keys statement with one. Nothing may be added that differs from one asker to the next ([rule UL3 of own requests](own-requests.md#82-the-rules)).

**VI8. What an index never holds.** No address and no name of a host: the browser builds the address of a file from the one host name in its code and the name or the SHA-256 that the index gives ([rule UR3 of own requests](own-requests.md#4-the-rules-about-the-list)). No command, no script, and nothing that is run. The name of a package is made of small letters, digits, dots, hyphens and underscores, begins with a letter or a digit, is at most 100 characters long and holds no two dots in a row, so that it can stand in the address of request O3 and nowhere else. An entry whose name is otherwise is not used ([row 17 of section 7.2](#72-answers-worked)).

### 6.2 An index

```text
signed-index 1
keys 457
{
 "kind": "keys",
 "number": 1,
 "issued": "2026-12-01",
 "good_until": "2028-01-05",
 "root": {
  "root-a": "mSEvk13cnuDvW9g5G3EdTO4C0ImN94dO4ax6XqGTtPo=",
  "root-b": "rqocdsoIhOSHA6IF7bPHS3RKIxXVHcRNXpsIMbk6l4E=",
  "root-c": "WRf8V4FGPQT7KAk9YfhLTMr6p4fBqBqzZ4a3BrOO8OM="
 },
 "root_needed": 2,
 "release": {
  "release-1": "Kn0KTiTzYlKgQFppPuTYy7zScBIlatIPq3hP6RSBJdw="
 },
 "daily": {
  "daily-1": "KzPV2Z5QthUw1Mv6QthjD+CJG+Du5QNH++Sfj3XbBfM="
 }
}

sig root-a eAyG9IckDu+geYWYe1HeOt+TxowZA6H3Z7Jsyu8tFeqhBSP0/dSh3q+bcunyLw+wnKylzPNOzP4Aw0gV/nKYCg==
sig root-b X2XjCwJ1HgAPdqKTV7wiCaRmLUZFCnxAuFnj8KpfZFrAo2MhjNXHbVyV23ZOh51CLVww4tEWynz4LAPtYJUQDQ==
release 600
{
 "kind": "release",
 "number": 57,
 "issued": "2027-03-02",
 "good_until": "2027-04-16",
 "browser": {
  "windows-x86_64": {
   "version": "1.4.2",
   "file": "browser-1.4.2-windows-x86_64.zip",
   "length": 61234567,
   "sha256": "0ba0c7e643ec5fd56e91e38041a90b1eaff38c70845b18e5f4f611d230e6a97a",
   "unpacked": 187654321,
   "urgent": false
  },
  "linux-x86_64": {
   "version": "1.4.2",
   "file": "browser-1.4.2-linux-x86_64.tar.gz",
   "length": 58765432,
   "sha256": "d7c3c8c839f3be2d29c6522cecf5a5c4c3b6044ea265d5a58a6fd6c1c21348a9",
   "unpacked": 176543210,
   "urgent": false
  }
 }
}

sig release-1 nQWR9RL+DVEhasF5z/t05nJkp+gGaPsQNs06eeINJUNe+s0UPoj6IjFfwk7Jj3jyP6EvIKvTbGvN24vKCwbRBg==
daily 4762
{
 "kind": "daily",
 "serial": 412,
 "issued": "2027-03-02",
 "good_until": "2027-03-16",
 "keys": {
  "number": 1,
  "sha256": "8d625285a383bfcb9ea52bf1b4c36879af7c50ca0de4cd6460ecc146b00e6010"
 },
 "release": {
  "number": 57,
  "sha256": "a8fa5777d4c5e9263a5bbf1a66de2cc0226967dcaf65fda5c3d0280f31d35cc5"
 },
 "lists": {
  "date": "2027-03-02",
  "length": 4002000,
  "sha256": "1c313efb6f2447effc213b2fba4a777c1d2577914db3ef26c35ce6f6293f4803"
 },
 "before": {
  "from": 352,
  "sha256": [
   "1d807a5caf272b6fccc6e9a1a8552519216268edcf9f24c1bfb1303f5865c2e6",
   "ada92636f4026ee1d607e80ab38178398d8cdb3fae9e0dc5e1d5a8f45671a8a4",
   ... (56 more lines like these, left out of this page) ...
   "574319cb5c3ef3e99a1cde7d69dbba517101bfc2431c6e11fc1f5e2ba6248a27",
   "2084174763ecc6455f3a14532a120ad7bf6d7b14fdf7aeb45d4ffc37adbdaf56"
  ]
 }
}

sig daily-1 B58OYC4OzkwLVd0M//SO+yiZtd0hFcBjhrBMYoUDZfbJc7bo1Is4pQQ36nsgSOVTo+0kCSHRwz7OkCYPpYI0CQ==
```

This is index 412 of the made-up history that the worked tables use, with real signatures by test keys. It is printed whole but for 56 of its 60 fingerprints of earlier indexes, which are left out where the line of dots stands; the files that the model prints for the tests hold it whole ([section 16](#16-tests)). Every value in it is made up, the lengths and the long numbers included, and so are the fingerprints of the indexes before number 405. It is the index of [section 6.1 of own requests](own-requests.md#61-an-index) in the form this document gives it: what that example has under `browser` is in the release statement here, and what it has under `lists`, `serial`, `issued` and `good_until` is in the daily statement. That example names an installer (`.exe`) for Windows; by [VO1](#111-the-rules) the package is the zip.

## 7. What the browser checks before it uses an index

### 7.1 The rules

The checks are made in this order, each on the whole of what it looks at before the next, and the first that fails ends them, as in [section 7 of the blocker's lists](blocker-lists.md#7-what-the-browser-checks-before-it-uses-a-file). The order is VC1 to VC6, with what [VS3](#81-the-rules) says about two answers looked at within VC6, then VC7; VC9 to VC11 follow in a copy that reads versions. A check of the index that fails is a failed check in the sense of own requests: nothing is sent because of it ([its rule UC8](own-requests.md#52-the-rules)), the browser goes on with what it had, and the check is tried again by [its rule UW5](own-requests.md#71-the-rules).

**VC1. Its size.** The answer is at most 64,000 bytes. By [rule UC6 of own requests](own-requests.md#52-the-rules) an answer counts only if its body is no longer than the request allows, and the door reads no further than that.

**VC2. Its form.** The first line, the parts, their lengths and their order are as VI1 and VI2 say, to the byte. This check reads nothing of what a statement says.

**VC3. The keys, one step at a time.** Starting from the keys statement in force ([VK7](#51-the-rules)), the browser takes each keys statement of the index in turn. One with a lower number is passed over. One with the same number must be the same bytes as the one in force. One with the next number must be signed as VK6 asks by root keys of the statement in force, must hold what VK6 asks, and must be signed by its own root keys, in that order; it is then in force, and it is written to the profile at once, with its signatures ([VC12](#71-the-rules)). A number that is not the next one cannot be followed. If the newest keys statement of the index is older than the one in force, the index is not used: somebody is sending an old one. If the statement in force after this is past its last day, no index is used. A key counts once towards the number that must sign, however often its name stands under the statement ([rows 4 and 5 of section 5.3](#53-replacing-a-key-worked)). Where one step holds and a later one does not, the index is not used and the step that held stays in force ([row 18](#53-replacing-a-key-worked)). What VK8 says is done here, before anything else of the index is read, and stays done if a later check fails ([row 17](#53-replacing-a-key-worked)).

**VC4. The daily statement's signature.** It fits a daily key of the keys statement in force. One is enough, wherever it stands among the signature lines.

**VC5. The daily statement, and what it stands beside.** It is in the written form of VI3 and holds what VI6 asks, each member of the kind it should be, and the list of earlier indexes at its full length. The keys statement it names is the one in force, by number and SHA-256, and the release statement it names is the one in the index, by SHA-256.

**VC6. Never backwards, and never two answers.** An index with a lower number than the one the copy last used is not used ([rule UV3 of own requests](own-requests.md#62-the-rules)). The framework's words for the attack are that nobody may be tricked "into installing software that is older than that which the client previously knew to be available."[1] Before that is said, the index is held against the one that the copy keeps: where the two give different fingerprints for one number, the case is that of [VS3](#81-the-rules), whichever of the two has the higher number. So is an index with a lower number that says it was made on a later day than the one that is kept, if its own days are such that it could be used (VC7). The number that a copy keeps is let go of in two cases only: when the daily key it came under is gone ([VK8](#51-the-rules)), and when the keys statement inside a build takes over ([VK7](#51-the-rules)). In a third it is changed for a lower one: that of an index which says it was made later ([VS3](#81-the-rules)).

**VC7. Its days.** An index whose last day has passed is not used ([rule UV4 of own requests](own-requests.md#62-the-rules)). Neither is one that claims to be good for more than 31 days: the makers' indexes are good for 14, and a statement that claims more is a mistake or an attempt to make a stolen signature last. Neither is one that says it was made more than one day after today: without that, somebody who held the daily key for a moment could sign indexes for days that have not come, and use them long after. The days are held against the computer's clock, in universal time; the one day allows for a clock that is a little behind. And an index that says it was made on an earlier day than the index which the copy last used is not used, whatever its number: never backwards by the day, as VC6 has it for the number.

**VC8. Two halves, and each fails by itself.** With VC1 to VC7 passed, the index is used: its number and fingerprint are kept, with the index itself and the daily key it came under ([VC12](#71-the-rules)), and what it says of the lists goes to the blocker with that key, whose own checks follow ([rules BC1 to BC10 of the blocker's lists](blocker-lists.md#71-the-rules)). What it says about the browser is read only by a copy that looks for a newer version ([rule UO4 of own requests](own-requests.md#91-the-rules), and [section 11](#11-which-copy-does-what)), and is held to VC9 to VC11. If one of those fails, the half about the browser is not usable and the lists' half still is, and nothing that the copy keeps of releases changes. A release statement that was not renewed therefore does not stop the lists, and whoever holds a stolen daily key cannot use the lists' half to say anything about versions. For the timing of own requests the check has worked, since the host answered with a signed index. That leaves a gap in rule UV4 of own requests, which shows the line "Updates could not be checked since {date}." when no check has worked for 14 days. So a copy that reads versions shows that line in a second case as well: when 14 days have passed since the last day on which it could use a release statement. A copy that has never used one, which is a new profile or a copy whose build has just taken over ([VK7](#51-the-rules)), counts from the day of its first check, whatever became of that check. Without that, whoever answers for the host could send such a copy each true index with another signature line under its release statement, which nothing binds, and the copy would stay at its version without a word ([row 7 of section 12.3](#123-a-version-that-does-not-arrive-and-checks-that-stop-working)). The count begins with the first check and not with the first index that is used, so that a host which gives no answer at first and then sends such indexes gains no days by it. [Follow-up 1](#20-proposed-follow-ups) hands this to own requests, and [section 12.3](#123-a-version-that-does-not-arrive-and-checks-that-stop-working) works both cases by the day.

**VC9. The release statement's signature, and that it can be read.** It fits a release key of the keys statement in force. The statement is in the written form of VI3 and holds its number, its two days and its list of kinds of computer, and its number is the one the daily statement names.

**VC10. The release statement's number and days.** A release statement with a lower number than one this copy has used is not usable. Neither is one whose last day has passed, one that claims to be good for more than 62 days, or one that says it was made more than one day after today (VC7).

**VC11. The entry for this kind of computer, and the version.** The browser reads the entry for its own kind of computer and no other. The entry holds what VI5 and VI8 ask: a version of three numbers, a name that may stand in an address, a length of at most 512 MiB, an unpacked size of at most 2 GiB, a SHA-256 in small letters, and the mark for urgency; and, where it takes versions back, one to eight of them, each a version of three numbers that is older than the one it names. A version is offered only if it is newer than the one that is running, compared number by number and not as text ([section 7.3](#73-versions-compared)). A version that is not newer than the one that is running is never offered, whatever else has been let go ([VK8](#51-the-rules)), and a package is put in place only if it is newer than the version that is in place at that moment ([VA1](#101-the-rules)). A copy whose own version is in no form that section 7.3 shows is offered nothing; [test VX9](#16-tests) has a release build's version be three numbers. The two sizes are judgements. The first is about nine times today's zip, which [the page about the checks](../checks/releases.md#releases) gives as 60,065,487 bytes.

**VC12. What is kept is written before it is acted on.** The keys statement in force and the steps that led to it; the number and the fingerprint of the last index used, that index itself, the day it was used, the day it says it was made, and the daily key it came under; the number of the last release statement used, the release key it came under, what it named for this kind of computer, and the days that VC8 and VD9 count from: each is written to the profile as soon as it is known, and before a file that the index names is fetched. Each is written whole or not at all. A copy whose kept values cannot be read begins again from the keys statement inside the browser, like a new profile ([VK7](#51-the-rules)). They are for the browser's own use and are sent to nobody ([section 18](#18-what-is-kept-and-settings)).

### 7.2 Answers, worked

| # | The host answers | The index | What it says about the browser | Why |
| --- | --- | --- | --- | --- |
| 1 | The index of section 6.2 | used | version 1.4.2 is offered | Signed, not older than the one held, and still good |
| 2 | The same, with the number in its daily statement changed to 413 and the signature left as it was | not used | not read | The daily statement is not signed by a daily key that is in force (VC4) |
| 3 | Index number 409, properly signed: an old one, sent again | not used | not read | It is older than the index already held (VC6) |
| 4 | A properly signed index number 412 whose last day was 1 March 2027 | not used | not read | Its last day has passed (VC7) |
| 5 | A properly signed index that says it is good for 90 days | not used | not read | It claims to be good for longer than an index may be (VC7) |
| 6 | The index of section 6.2 with two million spaces after it | not used | not read | The answer is larger than an index may be (VC1) |
| 7 | The same index under the first line `signed-index 2` | not used | not read | Its first line is not the one this version knows (VC2) |
| 8 | The index of section 6.2, cut off 200 bytes before its end | not used | not read | A statement is not as long as its line says (VC2) |
| 9 | The index of section 6.2 with its release statement and its daily statement in each other's place | not used | not read | Its parts are not keys statements, one release statement and one daily statement, in that order (VC2) |
| 10 | An index number 412 signed with a key of the sender's own, under the name `daily-1` | not used | not read | The daily statement is not signed by a daily key that is in force (VC4) |
| 11 | The daily statement of section 6.2 beside release statement 56, which it was not made for | not used | not read | The daily statement was not made for the release statement beside it (VC5) |
| 12 | An index with a properly signed daily statement that lacks its lists | not used | not read | The daily statement does not hold what one must hold (VC5) |
| 13 | A properly signed index whose release statement is signed with the daily key | used | not usable | The release statement is not signed by a release key that is in force (VC9) |
| 14 | A properly signed index number 413 that holds release statement 56 again, for a copy that has used 57 | used | not usable | The release statement is older than one this copy has used (VC10) |
| 15 | A properly signed index of 20 April 2027 that still holds release statement 57, whose last day was 16 April | used | not usable | The last day of the release statement has passed (VC10) |
| 16 | A properly signed index whose release statement says it is good for 90 days | used | not usable | The release statement claims to be good for longer than one may be (VC10) |
| 17 | A properly signed index whose release statement names the file `../browser.exe` for this kind of computer | used | not usable | The entry for this kind of computer does not hold what one must hold (VC11) |
| 18 | The index of section 6.2, in a copy whose switch for updates is off | used | not read | This copy does not look for a newer version |
| 19 | The index of section 6.2, in a copy for linux-x86_64 that runs 1.4.2 | used | nothing newer | The version it names is not newer than the one that is running (VC11) |
| 20 | The index of section 6.2, in a copy for a kind of computer that it does not name | used | nothing newer | The release statement names no package for this kind of computer |
| 21 | A properly signed index with a member that this version does not know in its release statement and in its daily statement | used | version 1.4.2 is offered | Signed, not older than the one held, and still good |
| 22 | The index of section 6.2, in a new copy that has kept no index yet | used | version 1.4.2 is offered | Signed, not older than the one held, and still good |
| 23 | A properly signed index that says it was made on 10 March 2027, a week after today | not used | not read | It says that it was made on a later day than today (VC7) |
| 24 | A properly signed index whose release statement says it was made on 10 March 2027 | used | not usable | The release statement says that it was made on a later day than today (VC10) |
| 25 | A properly signed index whose daily statement gives its number twice, as 412 and then as 9999 | not used | not read | The daily statement does not hold what one must hold (VC5) |

The copy has kept index 411 and runs version 1.4.1 for `windows-x86_64` on 3 March 2027, except where a row says otherwise. Rows 1, 3 and 4 are rows 1, 3 and 4 of [section 6.3 of own requests](own-requests.md#63-answers-worked), and row 2 is its row 2 with the change spelt out. Rows 13 to 17 and row 24 are indexes that are used while their half about the browser is not (VC8). Rows 23 and 24 are statements that are dated ahead of the clock, and row 25 is a daily statement that is properly signed and not in the written form. The model also changed every byte of the index of section 6.2 in three ways, one byte at a time: no changed file said anything that the true one does not say. A change in a signature under the keys statement that the copy already keeps changes nothing that is read, since that statement is known by its bytes (VC3).

### 7.3 Versions, compared

| The release statement names | The version that is running | Offered? |
| --- | --- | --- |
| `1.4.2` | `1.4.1` | yes |
| `1.4.2` | `1.4.2` | no |
| `1.4.1` | `1.4.2` | no |
| `1.10.0` | `1.9.9` | yes |
| `2.0.0` | `1.99.99` | yes |
| `0.2.0` | `0.2.0-rc.1` | yes |
| `0.2.0` | `0.3.0-rc.1` | no |
| `1.4` | `1.3.0` | no |
| `1.4.2-rc.1` | `1.4.1` | no |
| `01.4.2` | `1.4.1` | no |
| `1.4.2` | `one` | no |
| `99999.0.0` | `1.4.1` | yes |
| `100000.0.0` | `1.4.1` | no |
| `1.4.2` | `1.4.1+build5` | no |

A version in a release statement is three numbers, each of at most five digits and with no zero in front, and anything else is no version. The version that is running may have a tail, as a test build has: a hyphen and up to 32 small letters, digits, dots and hyphens. With the same three numbers the one without a tail is the newer. That last rule is a judgement.

## 8. The same index for everybody

[Rule UL3 of own requests](own-requests.md#82-the-rules) says that the host gives every asker the same index, and that a signature "cannot show that everybody got the same one".

Whoever holds the daily key and can answer for the host can make a second index and give it to one person. The authors of Go's checksum database describe the danger in a design with one trusted signer: a compromised version "can be served to a target victim without easy detection."[11] Nothing a single copy does can prove that it was not singled out. What can be done is to make a second index something that leaves evidence, and that many eyes can find.

### 8.1 The rules

**VS1. One index for each number.** The makers publish one index under each number, and never a second. The numbers and the days go up together: an index with a higher number never says that it was made on an earlier day than one with a lower number ([VH4](#141-the-rules)). Two different daily statements with one number, both properly signed, are proof that the daily key was misused or the publisher went wrong; either is an incident ([VH8](#141-the-rules)).

**VS2. Each index names the fingerprints of those before it, and the copy keeps the last index it used.** The daily statement holds the fingerprints of the 60 indexes before it, or of all of them while there are fewer; an index whose list is shorter or longer than that is not used ([VC5](#71-the-rules)). The browser keeps the last index it used, whole. When another index arrives, every number of which both give a fingerprint, their own numbers included, must have the same fingerprint in both. With one index a day, 60 reach back two months; a copy that was away for longer has no number in common with the new index, cannot compare, and takes it ([row 7 of section 8.2](#82-two-answers-worked)). The 60 are a judgement.

**VS3. Two answers are noticed, kept and said.** When the index that arrives and the index that is kept give different fingerprints for one number, the copy was given two answers that cannot both be the makers'. So it was when the index that arrives has a lower number than the one that is kept and says that it was made on a later day: the makers' numbers and days go up together ([VS1](#81-the-rules)), and an old index that is sent again was made earlier. This second kind counts only where the days of the index that arrives would let it be used ([VC7](#71-the-rules)): it is not dated more than a day ahead, does not claim more than 31 days, and is not past its last day. An index that fails one of these is old and nothing more. Otherwise a single file dated far ahead would move the day that the copy keeps beyond every true index. It cannot tell which was the false one. Fingerprints that differ are looked at before the number of the new index is held against the kept one, and before its days are: an older index that differs is evidence too, and so is one that is past its last day. So:

- **The index that disagrees is not used,** and the check has failed. At the next check it is an index like any other, and is used if it passes ([rows 6 and 13 of section 8.2](#82-two-answers-worked)): the copy cannot tell which of the two was the false one.
- **Both are kept as evidence,** whole, as they arrived: the two files, the number they disagree about, the two fingerprints and the day, in a folder of the profile. Eight pairs are kept at most: the first that was found, always, and the newest seven beside it, so that whoever made the first cannot push it out with more.
- **The copy lets go of the fingerprint it kept, and keeps the number.** Its next check takes an index with that number or a higher one without comparing, since the copy no longer knows which history is the true one; it takes none with a lower number ([row 8 of section 8.2](#82-two-answers-worked)). A package that waits is kept: it came on the word of the release key, which this is not about. Where the two answers are a higher number and a lower one that was made later, the number itself is the thing in doubt: the copy goes on from the lower number, that of the index which says it is the later one, and keeps its day ([rows 10 to 13 of section 8.2](#82-two-answers-worked)). No index that was made before that day is used afterwards ([VC7](#71-the-rules)), so the lower number opens no way back to older indexes. Where the copy had already let go of the bytes and the fingerprint of its index, after an earlier pair, the new pair holds one file and one fingerprint. The note names the number that the copy kept, the higher of the two, which is the sender's where the higher one was false.
- **About says so,** with the string `about_two_answers` of [section 13](#13-what-the-person-sees), until the person removes the note, and a line in the menu says it for 14 days. One button shows the two answers; it opens a folder and sends nothing. Where a person reports a problem with the browser itself is for #77 to say ([rule EB6 of settings](ux/settings.md#57-about)); nothing is sent by itself ([rule UC8 of own requests](own-requests.md#52-the-rules)).

The copy does not stop updating after this. Stopping would hold back the very person who has just come back to the true host, and would stop nobody who holds the key: such an attacker can keep a copy on an index of their own for as long as they can answer for the host, without ever disagreeing with themselves. The rule's worth is that they have to keep answering: once the copy reaches the true host, the disagreement is found, within 60 indexes by the fingerprints and beyond that by the day, and what the copy then holds is two files that a daily key has signed and that cannot both be true. Since no request says who is asking ([rule UC1 of own requests](own-requests.md#52-the-rules)), an attacker can pick a person out only by the address they come from, and loses them when it changes.

**VS4. About shows which index the copy last used.** Under the version, in small type: the number of the index and its fingerprint (the string `about_index`). It is there so that a person, or somebody helping them, can hold it against the log. It is one line; whether it stays on the page or goes behind a button is for #79.

**VS5. Every index is published outside the host.** The publisher puts each index, as it was signed, into a public log that the operator of the host does not run, within an hour of putting it on the host. This document proposes a public repository of its own on the code host that holds the browser's source, which keeps every state it was ever in. Every release statement is also in the notes of its release, by its SHA-256 **[person]** ([VH6](#141-the-rules)). An index that a copy was given and that is not in the log is evidence; so is a release statement that belongs to no release. Mozilla set out the same aim for Firefox, to let third parties check "that they have gotten the same version as the rest of the world and not a special, possibly compromised version", and names what it is for: "protecting against deliberate action by Mozilla (e.g., as a result of coercion)."[10]

**VS6. A monitor that anyone can run.** A small program in the repository fetches the index from the host as the browser does, checks it as the browser does, and holds it against the log: the same number must have the same fingerprint, and the fingerprints an index names must be those of the log. An index is its statements: a file with another signature line under the same statements has the same fingerprint and is the same index. Where an index differs from the log in more than one place, the monitor names its own number first, and of the earlier numbers the lowest. A file that is the same index can still be one that some copies cannot use: with another signature line under its release statement, or with an older keys statement changed. So the monitor also checks every signature as a copy does that begins from keys statement 1 and reads versions, and holds every statement and every signature line against what the makers published; a difference there is a fault of the host, and is reported as one. The model's monitor does only the first half ([its README](updater/model/README.md)). The makers run it every day from at least two networks that are neither the signing machine's nor the host's. Anybody else can run it too. Go's design names the purpose: "Clients and auditors can also compare observations to ensure that the server is showing the same data to everyone involved."[11] A difference is an incident ([VH8](#141-the-rules)).

### 8.2 Two answers, worked

| # | What happens | The index | Noticed? | What the copy lets go | Why |
| --- | --- | --- | --- | --- | --- |
| 1 | A copy that kept index 411 gets the makers' index 412, which names the fingerprint of 411 as the copy has it | used | no | nothing | Signed, not older than the one held, and still good |
| 2 | A copy that kept index 411 gets an index 413 that names another fingerprint for 411 | not used | yes: the line of section 13 is shown, and both answers are kept | the fingerprint of the index it kept | It disagrees with the index that is kept about what index number 411 was (VS3) |
| 3 | A copy that kept index 412 gets another index 412 | not used | yes: the line of section 13 is shown, and both answers are kept | the fingerprint of the index it kept | It disagrees with the index that is kept about what index number 412 was (VS3) |
| 4 | A copy that kept index 411 gets an index 412 that was made for it alone, by somebody who holds the daily key. It follows on 411 as the true one does | used | no | nothing | Signed, not older than the one held, and still good |
| 5 | A day later that copy reaches the makers' host and gets index 413, which names the true 412. A package is waiting in the copy | not used | yes: the line of section 13 is shown, and both answers are kept | the fingerprint of the index it kept | It disagrees with the index that is kept about what index number 412 was (VS3) |
| 6 | At its next check the copy gets index 413 again | used | no | nothing | Signed, not older than the one held, and still good |
| 7 | A copy that kept index 340 and was not used for ten weeks gets index 412, which names the 60 before it | used | no | nothing | Signed, not older than the one held, and still good |
| 8 | After row 5, the host sends index 406 again: true, and old | not used | no | nothing | It is older than the index already held (VC6) |
| 9 | A copy that kept index 412 is sent an index 410 that is properly signed and is not the 410 that index 412 names | not used | yes: the line of section 13 is shown, and both answers are kept | the fingerprint of the index it kept | It disagrees with the index that is kept about what index number 410 was (VS3) |
| 10 | A copy that kept index 411 gets an index 480 from somebody who holds the daily key. It names 420 to 479 and none of the numbers that the copy knows | used | no | nothing | Signed, not older than the one held, and still good |
| 11 | After that, the makers' index 413 reaches that copy. It was made on the same day as the index 480 | not used | no | nothing | It is older than the index already held (VC6) |
| 12 | A day later the makers' index 414 reaches it: a lower number than 480, and made on a later day | not used | yes: the line of section 13 is shown, and both answers are kept | the number and the fingerprint of the index it kept | It has a lower number than index number 480, which is kept, and says that it was made on a later day (VS3) |
| 13 | At its next check the copy gets index 414 again | used | no | nothing | Signed, not older than the one held, and still good |

Rows 4 to 6 are the attack and its end: the index for one person is used, since it follows on the true history; a day later the true host is reached and the two answers are found; the check after that takes the true index. Row 8 is why the number is kept. Row 9 is an older index that differs. Rows 10 to 13 are an index that runs more than 60 ahead: the fingerprints have nothing to say; a true index of the same day is refused as older, without a note; one of the next day is noticed by its day; and the check after that uses it ([section 8.4](#84-what-this-does-not-show)). The model also gave each copy that keeps one of seven indexes an index with a false fingerprint at each of its 60 places, 420 cases: it is noticed exactly when the false place is a number of which the copy's own index gives a fingerprint. And it sent each of those copies another index under each older number of the history, and the true one: the first is noticed each time, and the second is refused without a note.

### 8.3 What a monitor finds

| The host answers the monitor with | The monitor finds |
| --- | --- |
| The index of section 6.2 | The same as the log |
| The index of section 6.2 with a second signature line under its daily statement, made with a key that is no key of the makers | The same as the log |
| The other index 412 of row 3 above | Another index than the one the log holds under this number |
| The index 413 of row 2 above, which names another 411 | It names another index number 411 than the log holds |
| The makers' index 413, before it has reached the log | Not in the log |
| An index 413 of somebody who holds the daily key, which follows on the true 412 | Not in the log |
| A page that says the host is being looked after | It is not an index |

Row 2 is the index with another signature line under it, which is the same index. Row 6 is what the monitor cannot find by itself: an index that follows on the true history and was never in the log looks, to somebody who sees only it, like one that has not reached the log yet. It is found when the log gets its own index of that number, which by VS5 is within the hour, and the two differ.

### 8.4 What this does not show

- **A person who is given their own index and never compares** is not told, for as long as the attacker answers every one of their checks. The rules make that hard to keep up and costly to be caught at. They do not make it impossible.
- **An index that runs ahead, for as long as its sender answers.** Somebody who holds the daily key can give a copy an index whose number is more than 60 above the true one. It names no number that the copy knows, so no fingerprint is compared. A true index that arrives afterwards has a lower number, and is noticed only if it says that it was made on a later day than the false one; and a false one may be dated a day ahead ([VC7](#71-the-rules)). So the copy notices within two days of reaching the true host, and goes on from there ([rows 10 to 13 of section 8.2](#82-two-answers-worked)). For as long as the sender answers in the host's place, the copy is held at the sender's indexes and notices nothing. Once the copy has used a true index of a later day, the false one is of no more use to whoever answers for the host: it is refused as made earlier ([VC7](#71-the-rules)). The log and the monitor are what find that, and not the copy.
- **The log is kept by the makers' publisher.** Somebody who holds the daily key and the publisher's access to the log could put a false index there as well; it would then be public, and the monitor of anybody who had seen the true one would find the difference.
- **Witnesses are the next step, and not this one.** In designs of this kind, parties that do not belong to the makers sign that they have seen an index, and a client takes none that lacks their word; Go's authors call the general idea gossip, "so that different users can check whether they are seeing different logs".[11] Mozilla's plan has the updater refuse an update that is not in a public log.[10] Both need a party that the makers do not have, as the relay of own requests does. It is [follow-up 6](#20-proposed-follow-ups).

## 9. The package

### 9.1 The rules

The checks are made in this order on a package that has arrived, each on the whole file before the next.

**VP1. Its length.** It is as long as the release statement says. The door reads no further than that length ([rule UC6 of own requests](own-requests.md#52-the-rules)), so a file without end is cut there; the framework's name for that attack is "endless data".[2]

**VP2. Its SHA-256.** It is the one the release statement names ([rule UV5 of own requests](own-requests.md#62-the-rules)). This is the check that ties the file to the release key's signature. A file that fails VP1 or VP2 did not arrive as named: it is deleted, the check has failed, and it is fetched again later ([VD4](#121-the-rules)).

**VP3. It unpacks, safely and within limits.** The package is unpacked into a new, empty folder that only this account may change ([VA2](#101-the-rules)). While it is unpacked, and not afterwards:

- it is an archive of the kind its name says, a zip for Windows and a gzipped tar for Linux;
- it holds at most 20,000 files and folders, and nothing that is neither: no link, no device;
- its files add up to no more than the release statement names as its unpacked size;
- every name stays inside the folder and can be written on every system. A name is made of the letters A to Z and a to z, digits, the dot, the underscore, the hyphen, the plus sign, the at sign and the space, with slashes between its pieces, and of nothing else: a backslash, a colon, a tilde, a dollar sign, a control character and a letter with an accent are all refused. No name begins with a slash; no piece is empty, begins or ends with a space or ends with a dot, which also rules out `.` and `..`; none is a name Windows keeps for itself (`con`, `prn`, `aux`, `nul`, `com0` to `com9` and `lpt0` to `lpt9`, in any capitals and with any ending); and no name is longer than 240 characters;
- every file has a size, a whole number of bytes that is 0 or more;
- no two names are the same when capitals are set aside, and no name lies under a name that is a file, however many folders lie between;
- what the archive says about the owner of a file, about who may read or change it and about its times is not applied: a file is written as this account writes any file, and the program is made runnable where the system needs that.

**VP4. It says what it is.** At its top is a file `package-info.json` that names the version, the kind of computer, and every file in the package. The version is the one the release statement names, the kind is this computer's, and the list is the files that were unpacked, no more and no fewer. The framework lists "wrong software installation" among its attacks: "a trusted file that is just not the one the client wanted."[2] The list is also what a later update needs in order to know which files belong to this version ([VA4](#101-the-rules)).

**VP5. It holds what every package holds, and nothing it must not.** Every package holds the program, `LICENSE`, `LICENCES.html`, `TERMS.txt`, `PRIVACY.txt` and the lists file ([the checklist for a release](../releasing.md), steps 3, 5, 6 and 11). No package holds a `fixed-settings.json`, which is an administrator's file and never the makers' ([rule EA1 of settings](ux/settings.md#81-the-rules)), or anything in a folder `update`, which is the updater's own ([VA2](#101-the-rules)). Both names are told with capitals set aside. The first is looked for at the top of the package, where the browser reads it ([`fixed.rs`](../shell.md)); a file of that name inside a folder of the package is a file like any other.

**VP6. Its program starts and says its version.** The new program is started once from where it was unpacked, with the option that makes it print its version and end. It must print the version that the release statement names, within 30 seconds, having loaded its libraries and checked the lists file beside it as [rule BC9 of the blocker's lists](blocker-lists.md#71-the-rules) has every start do. Nothing is shown, no profile is opened and nothing is sent. This finds a package that cannot run on this computer before it is put in place. It does not show that every part of the version works; [VA5](#101-the-rules) is for what it misses. The program is run at this moment, before the version is put in place and before the person has restarted anything, which [section 3.3](#33-what-is-not-defended) counts among the things that are not defended where the release key is stolen.

**VP7. A package that passes waits; one that fails is not used, and nothing is sent because of it.** A package that passes all six waits to be put in place, and the copy keeps its version, its SHA-256 and the release key it came under ([VK8](#51-the-rules)). It takes the place of a package of an older version that waited ([VA1](#101-the-rules)). A package that passes VP1 and VP2 and fails a later check is the file the makers published. It is deleted, and what follows depends on whose fault the failure can be:

- **A fault of the bytes:** a name, a link, a size, a list of files that is not the files, a file that is missing or must not be there (VP3 to VP5, but for an archive that cannot be unpacked at all). Fetching the file again would bring the same bytes and the same fault. Its SHA-256 is kept and it is not fetched a second time, as [rule BC10 of the blocker's lists](blocker-lists.md#71-the-rules) has it for a lists file. About says that this version could not be installed (the string `about_not_usable`), and the next version is tried when the release statement names one.
- **A fault that may be this computer's:** the archive could not be unpacked, or the program did not start and say its version (VP6). A full disk, a busy machine or a fault of the moment can bring either about, and so can another account on the computer (threat VT12). The package is held back for 14 days and then fetched again by itself; "Check now" and "Download now" fetch it at once. If it fails in such a way again, the 14 days begin again from that day. About says so, with the day on which it is tried again (the string `about_held_back`). A package that fails in this way every time is held back every time, and the line is the same each time ([section 21](#21-assumptions-and-limits)).

Nothing is sent to anybody because a package failed ([rule UC8 of own requests](own-requests.md#52-the-rules)). The 14 days are a judgement: short enough that a version which mends a flaw is not lost to one bad day, and long enough that a package which never starts on this computer is not fetched every day.

### 9.2 Packages, worked

| # | What arrives | Used | Fetched again later? | Why |
| --- | --- | --- | --- | --- |
| 1 | The package that release statement 57 names | yes | no: it waits | It is the file the release statement names, and it unpacks, says what it is and starts |
| 2 | The same file, cut off after 40 MB | no | yes, by the timing of own requests, and not by itself within 24 hours (VD4) | Its length is not the one the release statement names (VP1) |
| 3 | A file of the right length with another SHA-256 | no | yes, by the timing of own requests, and not by itself within 24 hours (VD4) | Its SHA-256 is not the one the release statement names (VP2) |
| 4 | The file that is named, and it cannot be unpacked | no | yes: by itself after 14 days, and at once when the person asks | It cannot be unpacked (VP3) |
| 5 | A file in it is named `../outside.dll` | no | no: it is the file the makers published, and its bytes are at fault | A name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) |
| 6 | A file in it is named `licences/../../outside.dll` | no | no: it is the file the makers published, and its bytes are at fault | A name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) |
| 7 | A file in it is named `/etc/outside` | no | no: it is the file the makers published, and its bytes are at fault | A name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) |
| 8 | A file in it is named `C:/outside.dll` | no | no: it is the file the makers published, and its bytes are at fault | A name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) |
| 9 | A file in it is named `licences\outside.dll`, with a backslash | no | no: it is the file the makers published, and its bytes are at fault | A name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) |
| 10 | A file in it is named `nul.txt`, a name that Windows keeps for itself | no | no: it is the file the makers published, and its bytes are at fault | A name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) |
| 11 | It holds a link to another file | no | no: it is the file the makers published, and its bytes are at fault | It holds something that is neither a file nor a folder (VP3) |
| 12 | It holds `Readme.TXT` beside `README.txt` | no | no: it is the file the makers published, and its bytes are at fault | Two names in it are the same, capitals apart (VP3) |
| 13 | Its files add up to more than the 187,654,321 bytes that the release statement names | no | no: it is the file the makers published, and its bytes are at fault | It unpacks to more than the release statement names (VP3) |
| 14 | It holds 20,001 files and folders | no | no: it is the file the makers published, and its bytes are at fault | It holds more files and folders than a package may (VP3) |
| 15 | Its `package-info.json` says version 1.4.1 | no | no: it is the file the makers published, and its bytes are at fault | It does not say that it is this version for this kind of computer (VP4) |
| 16 | Its `package-info.json` says linux-x86_64 | no | no: it is the file the makers published, and its bytes are at fault | It does not say that it is this version for this kind of computer (VP4) |
| 17 | It holds a file that its `package-info.json` does not list | no | no: it is the file the makers published, and its bytes are at fault | Its list of files is not the files in it (VP4) |
| 18 | It lacks `LICENCES.html` | no | no: it is the file the makers published, and its bytes are at fault | It lacks a file that every package holds: LICENCES.html (VP5) |
| 19 | It lacks the lists file | no | no: it is the file the makers published, and its bytes are at fault | It lacks a file that every package holds: lists/blocker-lists.gz (VP5) |
| 20 | It lacks the program | no | no: it is the file the makers published, and its bytes are at fault | It lacks a file that every package holds: browser.exe (VP5) |
| 21 | It holds a `fixed-settings.json` | no | no: it is the file the makers published, and its bytes are at fault | It holds what a package never holds: fixed-settings.json (VP5) |
| 22 | It holds a file in a folder `update` | no | no: it is the file the makers published, and its bytes are at fault | It holds what a package never holds: update/waiting.json (VP5) |
| 23 | The program in it does not start | no | yes: by itself after 14 days, and at once when the person asks | The program in it does not start and say its version (VP6) |
| 24 | The program in it starts and says 1.4.1 | no | yes: by itself after 14 days, and at once when the person asks | The program in it does not start and say its version (VP6) |
| 25 | A file in it is named `LICENC~1.HTM`, as Windows shortens a long name | no | no: it is the file the makers published, and its bytes are at fault | A name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3) |
| 26 | It holds a file `licences/index.txt/more.txt`, under a name that is a file | no | no: it is the file the makers published, and its bytes are at fault | A name in it lies under a name that is a file (VP3) |

The model does not unpack a real archive: it is given what an unpacking would find. The names of the files in the package are those of the rules; `browser.exe` stands for the program, whatever it is called. The model also put names together from their pieces and took as safe only those that VP3 allows; left out each file that every package holds, one at a time; put each thing that a package never holds, and each of seven other faults, at the first place, in the middle and at the last place of a package; and worked out for every row, day by day for 20 days, when the package is fetched again by itself and when the person asks.

## 10. Putting a version in place

### 10.1 The rules

How the files are moved is for whoever builds the updater, with the second review that the roadmap asks for. These rules say what must hold whichever way it is done. No way of doing it is drawn here, since none could be tried.

**VA1. At a start, and only then, and only a newer version.** A version that waits is put in place when the browser is next started, before a window is opened; that updates are applied at a start is [section 5.12 of the UX direction](ux-direction.md#512-updates-and-attention). The browser never closes or restarts itself to do it. It is not done while another window of this copy is open: that start goes on with the version in place, and a later one does it. One start does it; a second start at the same moment waits. What waits is put in place only if it is newer than the version that is in place at that moment: a copy may have been updated by hand since the package was fetched, and a package that is not newer is deleted ([rows 8 and 9 of section 10.2](#102-starts-worked)). What waits stays while the newest release statement names it, and also while that statement names a still newer version: the newer one is fetched, and takes the place of what waits once it has passed its checks ([VP7](#91-the-rules)). A package that has been checked is not thrown away for one that has not arrived. What waits is let go of in three cases: when a release statement is used that names nothing newer than the version in place for this kind of computer; when it names another file that is not a newer version than the one that waits; and when it names a newer version whose entry takes back the version that waits ([VI5](#61-the-rules)). The first and the third are how a release is taken back from the copies that had fetched it and not yet started it ([VH6](#141-the-rules)). The first reaches only a copy that uses that very statement. The third is repeated in the statements that follow, so that a copy which was away, or was kept from one statement, learns of it all the same.

**VA2. What waits is kept where only this account can change it, and is checked again.** The package is unpacked, and waits, in a folder `update` inside the program's folder, which holds what the updater keeps and nothing of a version. It is made so that no other account on the computer may write in it; a folder that every account may write in, such as a shared folder for temporary files, is never used (threat VT12). When the package has passed its checks, the length and the SHA-256 of each unpacked file are kept, and at the start that puts the version in place they are checked again. If they no longer fit, what waited is deleted and the browser starts as it was; the package is fetched again later. This is looked at before the version of what waits is (VA1). The folder `update` is the browser's own: if something of that name is there that is not a plain folder which this account alone may change, such as a link, a file, or a folder that others may write in, the browser does not use it and fetches no package, as in a copy whose folder it may not change ([VO3](#111-the-rules)). As with the lists, this finds a failing disk, and not somebody who can write as this account ([section 3.3](#33-what-is-not-defended)).

**VA3. All or nothing.** At every moment, the program's folder holds one whole version that can start: the old one or the new one, and never files of both. That holds if the power is cut or the program is ended at any point of the work (threat VT13). Whichever way the files are moved, there is one step before which the old version starts and after which the new one does.

**VA4. A version is replaced whole, and what is no file of a version is left.** After the update the program's folder holds every file that the new version's `package-info.json` lists, and no file that the old version's lists and the new one's does not. A version that has fewer libraries than the one before it leaves none of the old ones behind; an update from a build that still held the libraries of the media framework to one that is built without them (#269) removes them, and their licence texts with them ([section 10.3](#103-what-an-update-replaces-and-what-it-leaves)). The old version's list is read from the folder at that moment, and is held to the rules for names of VP3 and to VP5 again before anything is removed by it: a name that no package may hold is never removed. Everything else in the folder is left where it is: `fixed-settings.json` ([follow-up 11 of settings](ux/settings.md#17-proposed-follow-ups)), the folder `update`, and any file that a person has put there. The profile is not in the program's folder and is not touched. The lists file is a file of the version and is replaced with it; which lists the blocker then reads is [rule BC9 of the blocker's lists](blocker-lists.md#71-the-rules): the newer of the one in the package and the one in the profile.

**VA5. The old version is kept until the new one has come up, and after two starts that fail the browser goes back.** The old version stays beside the new one, complete, until the new one has shown its first window. If the new one is started twice and does not get that far either time, the next start puts the old one back, holds the package back for 14 days as [VP7](#91-the-rules) does for a package whose program did not start, and says so (the string `about_went_back`). A power cut straight after the version was put in place counts as one of the two starts, which is one reason why the package is held back and not given up for good. Where another window of this copy is open, or the folder can no longer be changed, the browser cannot go back at that start, and starts the new version again. Going back is not a rollback in the sense of VC6: the version that is put back is the one that was running, and nobody outside chose it. Firefox's design has a like step for an update that could not be applied: where the whole package had been tried, it "notifies the user of the failure and gives them a link to the current version."[3] The two starts are a judgement.

**VA6. A version changes the profile only after it has come up.** Until it has shown its first window, a new version reads the profile and writes nothing into it that the old version could not read. Otherwise going back would leave the old version with a profile it does not know. The same holds for what [VK7](#51-the-rules) keeps: a version that has not come up changes neither the kept keys statement nor its steps, and lets go of nothing.

**VA7. What the person sees.** Nothing while a package is fetched and checked. Once it waits: the line of own requests under About, "Version {version} has been downloaded. It is installed when you next start the browser.", a line in the menu, and a dot on the menu button after a few days ([section 5.12 of the UX direction](ux-direction.md#512-updates-and-attention)). After the update the tabs come back ([rule EG2 of settings](ux/settings.md#51-general)), no page opens, and what changed is under About ([rule EB3 of settings](ux/settings.md#57-about)). Where the release statement marks the version as mending a flaw that is being attacked, the UX direction lets the browser say more, and [rule UV1 of own requests](own-requests.md#62-the-rules) left what to this document: the dot is shown at once and not after a few days, and the line says why (the string `about_urgent`). In both cases the line has a button "Restart now", which closes the browser and starts it again with its tabs; nothing restarts unless the person presses it. Who may mark a version as urgent is whoever holds the release key, and nobody else: the mark is in the release statement.

**VA8. With the rights of the person, and no more.** The updater is part of the browser and runs as the account that runs the browser. There is no service, no scheduled task and no program that runs while the browser is closed ([rule UW2 of own requests](own-requests.md#71-the-rules)), and the browser never asks for an administrator's rights in order to update. Firefox installs "an optional service" so that updates need no such question,[6] and without it starts a process "with elevated privileges" that "causes a UAC prompt to display";[3] Chromium's updater has a mode that "requires administrator privileges".[7] A part that runs with more rights than the person has is the part of an updater that is most worth attacking, and the first version has none. The price is [VO3](#111-the-rules).

### 10.2 Starts, worked

| # | What happens | What each start does | The version in the end | Held back afterwards |
| --- | --- | --- | --- | --- |
| 1 | A package waits. The browser is started, and the new version shows its window | 1. Put 1.4.2 in place, and kept 1.4.1 beside it (VA1, VA3). 2. It shows its first window | 1.4.2 | nothing |
| 2 | Another window of this copy is open at the start; at a later start none is | 1. Started 1.4.1: another window of this copy is open (VA1). 2. It shows its first window. 3. Put 1.4.2 in place, and kept 1.4.1 beside it (VA1, VA3). 4. It shows its first window | 1.4.2 | nothing |
| 3 | What waits is no longer what was checked | 1. What waited no longer was what had been checked, and was deleted (VA2). 2. It shows its first window | 1.4.1 | nothing |
| 4 | The new version does not come up at its first start, and does at its second | 1. Put 1.4.2 in place, and kept 1.4.1 beside it (VA1, VA3). 2. Started 1.4.2 again, which has not come up yet. 3. It shows its first window | 1.4.2 | nothing |
| 5 | The new version comes up at neither start, and the browser is started a third time | 1. Put 1.4.2 in place, and kept 1.4.1 beside it (VA1, VA3). 2. Started 1.4.2 again, which has not come up yet. 3. Went back to 1.4.1: 1.4.2 did not come up in 2 starts (VA5). 4. It shows its first window | 1.4.1 | version 1.4.2, for 14 days |
| 6 | The power is cut straight after the new version was put in place, and the browser is started again | 1. Put 1.4.2 in place, and kept 1.4.1 beside it (VA1, VA3). 2. Started 1.4.2 again, which has not come up yet. 3. It shows its first window | 1.4.2 | nothing |
| 7 | The folder can no longer be changed by this account when the browser is started | 1. Started 1.4.1: this account may not change the folder (VO3). 2. It shows its first window | 1.4.1 | nothing |
| 8 | What waits is version 1.4.0: somebody has put 1.4.1 in place by hand since it was fetched | 1. What waited was version 1.4.0, which is not newer than the one in place, and was deleted (VA1). 2. It shows its first window | 1.4.1 | nothing |
| 9 | What waits is version 1.4.1, the version that is in place | 1. What waited was version 1.4.1, which is not newer than the one in place, and was deleted (VA1). 2. It shows its first window | 1.4.1 | nothing |

Version 1.4.1 is in place and 1.4.2 waits, in every row but the last two. Rows 4 and 6 are the same run: a new version that does not come up at its first start, for whatever reason, is started again. Rows 8 and 9 are a package that is not newer than the version in place. The model also walked every run of up to five events, each a start in one of eight states of the computer, a first window, a newer package that comes to wait, or an older one. In none of them does another version run than the one in place, is a version put in place that is not newer or while another window is open, or does the browser go back before two starts have failed.

### 10.3 What an update replaces, and what it leaves

| File in the folder | Before | After the update | Why |
| --- | --- | --- | --- |
| `LICENCES.html` | there | there, new | Replaced by the new version's file of that name |
| `LICENSE` | there | there, new | Replaced by the new version's file of that name |
| `PRIVACY.txt` | there | there, new | Replaced by the new version's file of that name |
| `README.txt` | there | there, new | Replaced by the new version's file of that name |
| `SOURCE.txt` | there | there, new | Replaced by the new version's file of that name |
| `TERMS.txt` | there | there, new | Replaced by the new version's file of that name |
| `angle.dll` | there | there, new | Replaced by the new version's file of that name |
| `browser.exe` | there | there, new | Replaced by the new version's file of that name |
| `fixed-settings.json` | there | there | Left where it is: it is no file of a version (VA4) |
| `licences/index.txt` | there | there, new | Replaced by the new version's file of that name |
| `licences/media.txt` | there | gone | A file of the old version, which the new one does not have |
| `licences/runtime.txt` | there | there, new | Replaced by the new version's file of that name |
| `lists/blocker-lists.gz` | there | there, new | Replaced by the new version's file of that name |
| `media-a.dll` | there | gone | A file of the old version, which the new one does not have |
| `media-b.dll` | there | gone | A file of the old version, which the new one does not have |
| `notes of my own.txt` | there | there | Left where it is: it is no file of a version (VA4) |
| `package-info.json` | there | there, new | Replaced by the new version's file of that name |
| `runtime.dll` | there | there, new | Replaced by the new version's file of that name |
| `update/state.json` | there | there | The updater's own folder (VA2) |
| `what-is-new.txt` | not there | there | A file of the new version |

The old version in this example held two libraries and a licence text that the new one does not have; their names are made up. `fixed-settings.json` and the person's own file are left. The model also tried all 81 ways in which four files can belong to the old version alone, to both versions, or to neither, and an old list that names the administrator's file, the updater's folder and files outside the program's folder, none of which is removed.

## 11. Which copy does what

### 11.1 The rules

**VO1. One package for each kind of computer, and it is the file that is offered for download by hand.** The package that request O3 fetches is an archive of the program's folder: for Windows the zip that a release carries today, for Linux a gzipped tar. There is no second form for the updater, no installer inside it, and the updater never runs an installer. One file is built, checked by [the checklist for a release](../releasing.md) and signed, and it is what a person downloads and what a copy fetches.

**VO2. A copy from a zip updates itself like an installed one.** What matters is whether the account that runs the browser may change the program's folder, and not how the browser got there. A copy that a person unpacked into a folder of their own fetches the package and puts it in place by the rules of sections 9 and 10. Since a version is replaced by its list of files (VA4), anything else that the person keeps in that folder is left alone.

**VO3. A copy in a folder that its account may not change learns of the newer version and does not fetch it.** That is a copy installed for every account by an administrator, or unpacked onto a medium that cannot be written. With the switch for updates on, it reads what the index says about versions, so that it can tell its person; it fetches no package, which it could not put in place (VA8); and About says that a newer version exists and who can install it (the string `about_cannot_install`). Whoever installed the copy updates it, by unpacking the newer package over it or with the installer. Whether the folder may be changed is found out by trying, each time, and not kept. The browser does not look at whether other accounts may change the folder as well: where they may, they can change the program itself, and the updater adds nothing to what they can do ([section 3.3](#33-what-is-not-defended)).

**VO4. A copy that someone else updates, and a copy whose updates are fixed to off, are as their own rules say.** [Rule UO8 of own requests](own-requests.md#91-the-rules) and [rule EA5 of settings](ux/settings.md#81-the-rules) stand: neither reads what the index says about versions, and neither has "Check now".

**VO5. What this asks of the installer.** There is no installer yet, and it is not specified here. When there is one:

- **It installs for the account that runs it, into a folder which that account may change, and asks for no administrator's rights,** unless it is told otherwise. Such a copy updates itself.
- **Run by an administrator and told to, it installs for every account.** Such a copy is the case of VO3.
- **It can put a `fixed-settings.json` in place:** an option names a file that the administrator has written, and the installer copies it beside the program, having read it as the browser does ([rules EA1 and EA2 of settings](ux/settings.md#81-the-rules)) and said which of its entries will not be used. It writes no such file of its own making. Run over a copy that has one, it leaves that file unless a new one is named.
- **It puts the files of the package in place and nothing else,** after the checks VP3 to VP5, and keeps to [rules FI1 to FI6 of the first-run screen](first-run.md#32-the-installer).

**VO6. Windows' own ways of setting a thing for every account are not used in the first version.** [Section 8.3 of settings](ux/settings.md#83-what-is-not-specified) left open whether the registry or Group Policy should be able to fix the two switches. This document's answer is no, for now: the file is the one place where a fixed setting comes from, a person who wonders why a switch does not turn can find and read it, and an administrator's tools can put a file on many computers. A second source would need a rule for which of the two wins, and a line in About that names it. If people who look after many computers ask for it, it is a change to the specification of settings first ([follow-up 10](#20-proposed-follow-ups)). This is a judgement.

### 11.2 The copies, worked

| # | The copy | Reads what the index says about versions | Fetches the package | Puts it in place at the next start | "Check now" | About says, once a newer version is known |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Installed for one account, in a folder that the account may change; the switch for updates is on | yes | yes | yes | there | "Version {version} has been downloaded. It is installed when you next start the browser." |
| 2 | Unpacked from the zip into a folder of the person's own; the switch is on | yes | yes | yes | there | "Version {version} has been downloaded. It is installed when you next start the browser." |
| 3 | Either of the two, with the switch off | no | no | no | there | "Automatic checks are off. This browser learns of security fixes only when you press "Check now"." |
| 4 | Either of the two, with the switch off, and the person presses "Check now" | yes | yes | yes | there | "Version {version} has been downloaded. It is installed when you next start the browser." |
| 5 | Installed for every account, in a folder that only an administrator may change; the switch is on | yes | no | no | there | "Version {version} is available. This copy cannot install it: your account may not change the folder the browser is in. Whoever installed the browser can install the newer version." |
| 6 | Unpacked from the zip into a folder that the account may not change, or onto a medium that cannot be written; the switch is on | yes | no | no | there | "Version {version} is available. This copy cannot install it: your account may not change the folder the browser is in. Whoever installed the browser can install the newer version." |
| 7 | A copy that someone else updates (rule UO8 of own requests) | no | no | no | not there | "Updates for this copy come from where you installed it." |
| 8 | A copy whose `fixed-settings.json` fixes updates to off (rule EA5 of settings) | no | no | no | not there | "This copy does not check for updates." |

Rows 3 and 4 are [rule UO4 of own requests](own-requests.md#91-the-rules); rows 7 and 8 are VO4. The lists are not in this table: every one of these copies keeps `blocking.update_lists`, and fetches the index for it where that switch is on. The model tried all 32 combinations of the four things a copy can be and of "Check now".

## 12. Large downloads, and broken ones

### 12.1 The rules

**VD1. On a connection that is paid for by volume, the package waits.** Where the system says that the connection in use is metered, a check that the browser makes by itself fetches the index, and the lists file if the index names a newer one, and does not fetch a package. On Windows that is a connection whose cost the system gives as one that "is costed on a per-byte basis" or whose use "is unrestricted up to a specific limit";[13] Windows treats mobile networks so from the start, and a person can mark any other: "Users can manually set Wi‑Fi or Ethernet connections as metered, while cellular networks are metered by default."[14] On Linux it is what NetworkManager reports, read as its own documentation advises: "treat the runtime state NM_METERED_GUESS_YES like NM_METERED_YES, and all other states as not metered."[15] Where the system says nothing, the connection counts as not metered. Windows does much the same with its own updates on such a connection: "Windows Update will only download priority updates."[14] The lists do not wait: a lists file is a few megabytes, and [rule BC1 of the blocker's lists](blocker-lists.md#71-the-rules) lets it be 16 MiB at most. That a package waits and a lists file does not is a judgement.

**VD2. A package that waits to be fetched is said, and an urgent one is said at once.** About says that a newer version is available, how large it is, and why it has not been downloaded (the string `about_metered`); the line in the menu says the same, and the dot on the menu button follows after a few days, as for a package that waits to be put in place. Where the release statement marks the version as urgent, the line says so and the dot is shown at once (`about_metered_urgent`). The package is still not fetched unasked: what the connection costs is the person's to weigh, and the line gives them what they need to do it.

**VD3. "Download now" fetches it.** The button beside either line makes a check as "Check now" does, with not a byte changed ([rule UW6 of own requests](own-requests.md#71-the-rules)), and that check fetches the package whatever the connection costs. "Check now" itself does the same: a person who asks gets the version. When the connection is no longer metered, nothing happens at that moment, since a change of network sets off no check ([its rule UW7](own-requests.md#71-the-rules)); the next check that the browser makes by itself fetches the package.

**VD4. Whole files, and a download that broke is not repeated the same day.** [Rule UC9 of own requests](own-requests.md#52-the-rules) stands for the first release: there is no request for the rest of a file. A package that broke off, or that arrived other than as named (VP1, VP2), is deleted, and the check has failed. The tries that follow by [rule UW5 of own requests](own-requests.md#71-the-rules) fetch the index, and the lists if need be, and not the package: after a download of a package that broke off, the browser fetches no package by itself for 24 hours. Without this, a copy on a poor connection would fetch the better part of a package up to four times a day and keep none of it. A person who presses "Check now" gets a try at once. This narrows when request O3 is made and changes nothing in it; [follow-up 1](#20-proposed-follow-ups) hands it to own requests.

**VD5. The door gives up on a package that stops arriving.** Rule UC6 of own requests has the door give up "after a fixed time". For the index that is 30 seconds. One time for a package would either cut off a slow connection or let a host hold a connection open for hours while it sends almost nothing. So for a package the door gives up when fewer than 256,000 bytes have arrived in any full minute, and in any case after six hours. The numbers are judgements. The first lets through a connection of about 34 kilobits a second. At that speed six hours bring about 92 MB, half as much again as today's package; a package of the 512 MiB that VC11 allows would need about 199 kilobits a second to arrive within the six hours.

**VD6. Not without room.** A package is not fetched unless the computer has room for it, for what it unpacks to, and 64 MiB more. About says so (the string `about_no_space`).

**VD7. None of this is told to anybody.** Whether a connection is metered, how much room there is, and whether a download broke are read on the computer and used on the computer. No request holds them ([rule UC3 of own requests](own-requests.md#52-the-rules)). The host cannot tell a copy that waits from a copy that is up to date, since no request says which version is running: both ask for the index and for nothing after it.

**VD8. When resuming would be looked at again, and what form it would take.** HTTP has a way to ask for the rest of a file, made for this: "it is desirable to request the remainder of that representation in a subsequent request rather than transfer the entire representation."[16] Firefox uses the like: "If Firefox is closed before download completes, the download resumes the next time Firefox launches."[3] Own requests left it out because such a request says how far the last download got, and that number joins two requests of one copy, which may have come from two addresses. The cost is that a copy whose connection always breaks before the package is whole never gets a newer version. Whether that happens to many people can be seen without learning anything about anybody: the host's fault log may name each answer that broke off, with its file and its time and no address ([rule UL1 of own requests](own-requests.md#82-the-rules)). **If in any month more than one in twenty answers for a package breaks off, the question is opened again.** The form the answer would take is not a request for the rest. It is a package cut into pieces of one fixed size, each a file of its own that the release statement names with its SHA-256, so that each request is still the same from every copy, and the host learns only that some copy lacks the later pieces. That would be a change to own requests first ([its rule UR4](own-requests.md#4-the-rules-about-the-list)), and is [follow-up 5](#20-proposed-follow-ups). The one in twenty is a judgement.

**VD9. A newer version that does not arrive is said.** A copy that reads versions keeps what the last release statement it used named for its kind of computer, and the day since which it has known of a newer version without having its package. When 14 days have passed, About and the line in the menu say that the version is available and could not be downloaded since that day (the string `about_not_downloaded`), with the button "Download now". For a version that is marked as urgent it is 2 days, the dot is shown at once, and the line says why (`about_not_downloaded_urgent`). The lines of VO3, VP7, VD6 and VD1 come first where they hold, since each says more exactly what stands in the way. The day is let go of when the package waits, when no newer version is named any more, when the copy stops looking for versions, and when the keys statement inside a build takes over ([VK7](#51-the-rules)); it is not moved when the makers name a still newer version. While an older package waits and a still newer version is named, the day is counted for the newer one. Without this rule, whoever answers for the host could serve the true index every day and break every download of the package, and the copy would stay at its version for ever without a word, since its checks would work (threats VT1, VT6 and VT8). The browser cannot make a package arrive. It can say that one has not. The two numbers are judgements.

### 12.2 Before a package is fetched

| # | The moment | Fetched? | About says | Why |
| --- | --- | --- | --- | --- |
| 1 | A newer version is named, and nothing holds it back | yes | nothing new | It is newer, and nothing holds it back |
| 2 | The system says that the connection is paid for by volume | no | "Version 1.4.2 is available (61 MB). It has not been downloaded, because this connection is paid for by volume." | The system says that this connection is paid for by volume, and nobody asked (VD1) |
| 3 | The same, and the version is marked as urgent | no | "Version 1.4.2 mends a security flaw that is being attacked (61 MB). It has not been downloaded, because this connection is paid for by volume." | The system says that this connection is paid for by volume, and nobody asked (VD1) |
| 4 | The same, and the person presses "Download now" | yes | nothing new | The person asked for it |
| 5 | The account may not change the folder the browser is in | no | "Version 1.4.2 is available. This copy cannot install it: your account may not change the folder the browser is in. Whoever installed the browser can install the newer version." | This account may not change the folder the browser is in (VO3) |
| 6 | The same, on a connection that is paid for by volume | no | "Version 1.4.2 is available. This copy cannot install it: your account may not change the folder the browser is in. Whoever installed the browser can install the newer version." | This account may not change the folder the browser is in (VO3) |
| 7 | The computer has 200 MB of room left | no | "Version 1.4.2 is available (61 MB). There is not enough room on this computer to download it." | There is not room for the package and what it unpacks to (VD6) |
| 8 | A download of a package broke off three hours ago | no | nothing new | A download of a package broke off within the last 24 hours, and nobody asked (VD4) |
| 9 | The same, and the person presses "Check now" | yes | nothing new | The person asked for it |
| 10 | This package arrived once as named, and its bytes are at fault | no | "Version 1.4.2 could not be installed on this computer. The next version will be tried." | It arrived once as the release statement names it, and its bytes are at fault (VP7) |
| 11 | The same, and the person presses "Check now" | no | "Version 1.4.2 could not be installed on this computer. The next version will be tried." | It arrived once as the release statement names it, and its bytes are at fault (VP7) |
| 12 | This package has been fetched and checked, and waits | no | "Version 1.4.2 has been downloaded. It is installed when you next start the browser." | It is the package that waits to be put in place |
| 13 | This package arrived as named today, and its program did not start on this computer | no | "Version 1.4.2 could not be installed on this computer. It will be tried again on 17 March 2027." | It arrived as named and could not be used on this computer; it is tried again from 2027-03-17, and nobody asked (VP7) |
| 14 | The same, and the person presses "Download now" | yes | nothing new | The person asked for it |
| 15 | The same, fourteen days later: it is fetched again, and the line says since when it has not arrived | yes | "Version 1.4.2 is available. It could not be downloaded since 3 March 2027." | It is newer, and nothing holds it back |
| 16 | The version has been known for fourteen days, and a download broke off three hours ago | no | "Version 1.4.2 is available. It could not be downloaded since 17 February 2027." | A download of a package broke off within the last 24 hours, and nobody asked (VD4) |
| 17 | The same, and the next download is about to begin | yes | "Version 1.4.2 is available. It could not be downloaded since 17 February 2027." | It is newer, and nothing holds it back |
| 18 | An urgent version has been known for two days, and a download broke off three hours ago | no | "Version 1.4.2 mends a security flaw that is being attacked. It could not be downloaded since 1 March 2027." | A download of a package broke off within the last 24 hours, and nobody asked (VD4) |

The index names version 1.4.2 as newer, in every row. Own requests says that the package is fetched "if the index names a version newer than the one that is running"; this table adds the cases in which it is not, as [section 7.4 of the blocker's lists](blocker-lists.md#74-before-a-file-is-fetched) did for the lists file. Nothing here changes a request. The model tried all 2,048 combinations of the eleven things that the table varies, and worked out for each, a second time, whether the package is fetched and which line is shown.

### 12.3 A version that does not arrive, and checks that stop working

| # | What the host does, from 3 March 2027 | The first day on which About says so | With the line |
| --- | --- | --- | --- |
| 1 | The makers' index every day, and the package arrives | 3 March 2027 | `about_waiting` |
| 2 | The makers' index every day, and every download of the package breaks off or is another file | 17 March 2027 | `about_not_downloaded` |
| 3 | The same, and the version is marked as urgent | 5 March 2027 | `about_not_downloaded_urgent` |
| 4 | The same index 412 every day, and no package | 17 March 2027; then 30 March 2027 | `about_not_downloaded`; then `about_failed` |
| 5 | A new index every day from somebody who holds the daily key, with release statement 57 never renewed | 17 March 2027; then 30 April 2027 | `about_not_downloaded`; then `about_failed` |
| 6 | No answer at all | 17 March 2027 | `about_failed` |
| 7 | To a new profile, which has used no release statement yet: the makers' index every day, with another signature line under its release statement | 17 March 2027 | `about_failed` |

The copy has used index 412 and runs version 1.4.1, and it makes one check a day. Each row is a host that does one thing from 3 March 2027 on, watched for 80 days, and for 40 in the third row. Rows 2 and 3 are VD9. Row 4 is a host that sends the same index again: the index is used until its last day, 16 March; the package has not come, which is said from 17 March; and from 30 March, 14 days after the last release statement that could be used, the line of rule UV4 is shown (VC8). Row 5 is somebody who holds the daily key and lets the release statement run out. Row 6 is rule UV4 of own requests as it stands. Row 7 is a new profile, which has used no release statement yet: the host sends it each true index with another signature line under the release statement, the index is used, the half about the browser is not, and the line of rule UV4 comes 14 days after the copy's first check (VC8).

## 13. What the person sees

A check shows nothing while it runs ([section 10 of own requests](own-requests.md#10-what-the-person-sees)), and the updater keeps to that. Everything it says, it says under About, in the line in the menu, and with the dot. The page belongs to #79, which owns Settings; the words below are proposals for that ticket, as the words of own requests were, and no screen is drawn here.

| Name | Text | Where |
| --- | --- | --- |
| `about_index` | Update information number {serial}, fingerprint {fingerprint} | About, under the version, in small type: the index that was last used (VS4). The fingerprint is shown in groups of four characters |
| `about_metered` | Version {version} is available ({size}). It has not been downloaded, because this connection is paid for by volume. | About, and the line in the menu, while a package waits to be fetched (VD1, VD2) |
| `about_metered_urgent` | Version {version} mends a security flaw that is being attacked ({size}). It has not been downloaded, because this connection is paid for by volume. | The same, for a version that the release statement marks as urgent (VD2) |
| `download_now` | Download now | About, and the line in the menu: the button beside the two lines above, the two lines below, and the lines `about_held_back` and `about_went_back` (VD3, VD9, VP7, VA5) |
| `about_not_downloaded` | Version {version} is available. It could not be downloaded since {date}. | About, and the line in the menu, when a newer version has been known for 14 days and has not arrived (VD9) |
| `about_not_downloaded_urgent` | Version {version} mends a security flaw that is being attacked. It could not be downloaded since {date}. | The same, for a version that is marked as urgent, after 2 days; the dot is shown at once (VD9) |
| `about_urgent` | Version {version} mends a security flaw that is being attacked. It is installed when you next start the browser. | About, and the line in the menu, when a package that is marked as urgent waits to be put in place (VA7); the dot is shown at once |
| `restart_now` | Restart now | The button beside the line above, and beside the line of own requests for a package that waits (VA7) |
| `about_cannot_install` | Version {version} is available. This copy cannot install it: your account may not change the folder the browser is in. Whoever installed the browser can install the newer version. | About, and the line in the menu, in a copy whose folder the account may not change (VO3) |
| `about_no_space` | Version {version} is available ({size}). There is not enough room on this computer to download it. | About, while there is not room (VD6) |
| `about_not_usable` | Version {version} could not be installed on this computer. The next version will be tried. | About, after a package that arrived as named and whose bytes are at fault (VP7) |
| `about_held_back` | Version {version} could not be installed on this computer. It will be tried again on {date}. | About, and the line in the menu, after a package that arrived as named and failed in a way that may be this computer's (VP7) |
| `about_went_back` | Version {version} did not start. This is version {previous} again. Version {version} will be tried again on {date}. | About, and the line in the menu, after the browser has gone back (VA5) |
| `about_two_answers` | On {date} the update server gave this browser two answers that cannot both be true (update information number {serial}). It may have been a fault, or an attack. The browser has kept both answers. | About, until the person removes it, and a line in the menu for 14 days, once two answers have disagreed (VS3) |
| `about_evidence` | Show the two answers | About: a button under the line above. It opens the folder in which the browser has kept them, and sends nothing (VS3) |
| `about_remove_note` | Remove this note and the kept answers | About: the second button under that line (VS3) |

Sixteen strings. They stand beside the strings that own requests and settings already have for About: `about_version`, `about_newest`, `about_waiting`, `about_last`, `about_failed`, `updates_off`, `check_now` and `packaged_note` ([section 10.3 of own requests](own-requests.md#103-the-words)), and "This copy does not check for updates." ([rule EA4 of settings](ux/settings.md#81-the-rules)). At most one of the lines about a version is shown at a time: the one that says why the newer version is not yet running, in the order that [section 12.2](#122-before-a-package-is-fetched) works out. None of them urges, none names the makers or anybody else, and of the four buttons only "Download now" makes a request, and its words say so. The model fails if a string has a gap that nothing fills, if one urges or holds a name, or if a line about a metered connection does not say why and how large.

## 14. What the host serves, and what the makers do

### 14.1 The rules

There is no host. These rules are for whoever sets one up, beside [rules UL1 to UL4 of own requests](own-requests.md#82-the-rules) and the list of [its test UT10](own-requests.md#1210-ut10-the-host).

**VH1. Three kinds of file, as plain files.** The host answers three kinds of address, and no other:

| Address | Answers with | Changes |
| --- | --- | --- |
| `/v1/index` | The newest index, as the publisher signed it | Once a day, and at a release or a change of keys |
| `/v1/lists/{SHA-256}` | The lists file with that SHA-256 | Never: a new file has a new address |
| `/v1/packages/{name}` | The package of that name | Never: a new version has a new name |

Each answer is the file as it is, with its length, with status 200, without compression and without a redirect, the same for every asker ([rules UC2, UC6 and UL3 of own requests](own-requests.md#52-the-rules)). The addresses are those of own requests, whose host name is made up. The host needs to run no program of the makers to do this: it serves files.

**VH2. A file is there before the index that names it, and stays while an index names it.** The publisher puts a new lists file or package on the host first, reads it back, and only then replaces the index. The index is replaced in one step, so that no asker gets half of one. A file stays on the host for at least 24 hours after the last index that named it was replaced, so that a copy which got that index a moment before still finds its file. A package also stays for as long as its release is offered ([step 13 of the checklist for a release](../releasing.md) has the like for the lists).

**VH3. The host can lose nothing but time.** Because it holds no key (VK5), the worst that a taken-over host can do is to answer with something old or with nothing: threats VT1, VT5 and VT6, each of which is stopped or limited ([section 3.2](#32-the-threats-tried)). What reaches the host is kept apart from what signs: the publisher pushes files to the host, and the host can reach neither the signing machine nor the log.

**VH4. The publisher makes one index a day, tries it, and publishes it.** It is a program on the signing machine. Once a day, after the job of the blocker's lists, and again when a release statement or a keys statement is new, it:

1. takes the lists file's date, length and SHA-256 from the job ([rule BJ8 of the blocker's lists](blocker-lists.md#81-the-rules)), the newest release statement and the keys statements;
2. writes the daily statement with the next number and the fingerprints of the indexes before it, and signs it with the daily key;
3. **tries the index as a browser would,** with the browser's own code: as a copy that kept yesterday's index, as a new copy, and as a copy for each kind of computer running the version before the newest. If any of them would not use it, nothing is published and somebody is told ([rule BJ6 of the blocker's lists](blocker-lists.md#81-the-rules) has the lists' job do the like);
4. puts the files on the host (VH2), then the index, then the index into the log ([VS5](#81-the-rules));
5. fetches the index from the host from outside and holds it against what it signed.

It never signs two indexes with one number ([VS1](#81-the-rules)): the number it will use next is kept on the signing machine and written before the signature is made. The day on which a statement says it was made is the signing machine's day in universal time; a browser takes no statement that is dated more than a day ahead of its own clock ([VC7](#71-the-rules)). A higher number never carries an earlier day than a lower one: where the clock of the signing machine has been put back, the publisher signs nothing until the day has caught up, since a browser takes a lower number that was made on a later day for a second answer, and uses no index that was made on an earlier day than the one it keeps ([VS3](#81-the-rules), [VC7](#71-the-rules)). An index that was published with a wrong day is an incident ([VH8](#141-the-rules)): the daily key is replaced, and with that every copy lets go of what it kept of the index ([VK8](#51-the-rules)). And a keys statement is in the index that the host serves before a build that carries it is released ([VK7](#51-the-rules), [test VX9](#16-tests)).

**VH5. The signing machine does one thing.** It runs the publisher and the job of the blocker's lists and nothing else, accepts no connection from outside, and is reached only by the people who look after it. It is not the host, not a machine that builds the browser, and not anybody's desk. Where it is, and what it costs, is for the owner ([section 19](#19-for-the-owner)).

**VH6. A release, step by step.**

1. The build of the release is made by the workflow, from the tag, and [the checklist for a release](../releasing.md) is gone through for each package.
2. **[person]** The person who makes the release downloads each package, works out its SHA-256 on their own computer, and holds it against the checksum file of the release.
3. A program writes the release statement from the packages: for each kind of computer the version, the name, the length, the SHA-256 and the unpacked size, with the next number and a last day 45 days on. It runs the checks VP3 to VP6 on each package and stops if one fails.
4. **[person]** The person reads the statement: the version, the kinds of computer, that the number is the next one, and whether `urgent` is as intended. Then they sign it with the release key, which asks for a touch.
5. **[person]** The signed statement is added to the public repository, and its SHA-256 to the notes of the release ([VS5](#81-the-rules)).
6. The publisher puts the packages on the host and makes an index with the new statement (VH4).
7. The monitor shows that the host serves it ([VS6](#81-the-rules)).

A release reaches every copy that checks within about a day, and nothing spreads it out ([section 21](#21-assumptions-and-limits)). A release that turns out bad is taken back by a new release statement that names the version before it again: copies that have not yet fetched the bad version then find nothing newer, and copies in which it waits let go of it ([VA1](#101-the-rules)). Naming a still newer version does not do that by itself. Its entry takes the bad version back by name ([VI5](#61-the-rules)), and the entries of the statements after it go on doing so for as long as a copy may still hold that package, which is for the person who signs to judge. Without that, a copy in which the bad version waits would put it in place at its next start if the newer one had not arrived by then. Copies that already run it are not taken back, since no index ever moves a copy to an older version (VC11); they get the next version.

**VH7. The days that must not be missed are in a calendar.** **[person]** A release statement is good for 45 days and is signed anew at least every 30. A keys statement is good for 400 days and is renewed after a year, when it has 35 days left. The publisher tells the people who look after it when a release statement has fewer than 15 days left, and when a keys statement has fewer than 45, which is ten days before its renewal is due. A release statement that runs out stops updates of the browser for everybody, though not the lists ([VC8](#71-the-rules)); a keys statement that runs out stops both ([row 13 of section 5.3](#53-replacing-a-key-worked)).

**VH8. When a key may have been stolen, or two answers are found.**

1. **[person]** Two holders of root keys sign a keys statement with the next number that leaves the key out and names a new one. For a root key, the new statement is signed by the two that are left. A key that is lost is treated as one that was stolen.
2. The publisher makes an index with it. Every copy that reaches the host follows it at its next check and lets go of what it took on the old key's word ([VK8](#51-the-rules)).
3. The log is read from the first index that the key could have signed: every index in it is held against what the signing machine made.
4. If the release key was the one, every release statement since is held against the releases in the repository, and a version is built and released under the new key.
5. What happened is written in the public repository, by the route of [`SECURITY.md`](../../SECURITY.md).
6. **[person]** The hardware key that went out of use is destroyed, if the makers still have it ([VK2](#51-the-rules)).

Step 1 takes as long as it takes two people to bring two hardware keys together. Until then the stolen key is worth what [section 4.2](#42-who-can-do-what-with-what-they-hold) says.

## 15. Beside the others

No updater was run for this document. What others do is taken from their makers' published documents, read on 16 December 2026; [section 21](#21-assumptions-and-limits) gives their dates. "Not looked up" means that the documents read here do not say.

| Question | The Update Framework | Firefox | Chromium's updater | Ours |
| --- | --- | --- | --- | --- |
| Who signs what is installed, and where is the key that checks it? | A role of its own signs the list of files, and clients "MUST ship with trusted root keys"[1] | "MARs are signed by Mozilla"; on Windows the check "happens in the updater binary"; where the key is kept was not looked up[5][4] | Updates are "signed with a publisher key. The corresponding public key is hardcoded into the updater."[7] | The release key signs the release statement, which names the package by its SHA-256; the browser carries the keys statement (VK3, VK7, VP2) |
| Is the answer to the check signed, and not only sent over an encrypted connection? | Yes: every file of its metadata is signed by its role[1] | Not looked up | Yes: its protocol is for "when TLS is untrustworthy or impractical", and "the server signs request-response pairs"[8] | Yes: the daily statement (VC4), since the connection shows only that the host answered |
| How is an old answer told from a new one? | Version numbers that may not go down, and a last day[1] | Not looked up | The client sends "a random value to be used as a nonce for freshness"[8] | A number that may not go down, a last day, and a day of making that may not be more than a day ahead of the clock (VC6, VC7). A random value in the request is one of the things an own request never holds ([section 5.3 of own requests](own-requests.md#53-what-is-never-in-a-request)) |
| May a key that a program uses by itself decide what is installed? | No[1] | Not looked up | The key that signs the answers is used by the server; the package has its own signature[8][7] | No: the daily key signs lists and days, the release key what a version is (VK1, VC8) |
| How many keys must agree? | A threshold of keys for a role, "with the exception of minimally trusted roles designed to use a single key"[1] | "A MAR file is only verified if all signatures are verified", with at most 8[4] | A second signature with "a pinned public key" can be required[7] | Two of three root keys for a keys statement; one release key for a release statement (VK2, VK3) |
| How is a key replaced? | A new root file, signed by the old keys and the new, followed one step at a time[1] | Not looked up | The keys that sign the answers "are rotated annually"[8] | A keys statement with the next number, followed one step at a time (VK6, VC3); the daily key once a year (VK4) |
| What becomes of what was taken on a replaced key's word? | The files of its timestamp and snapshot roles are deleted[1] | Not looked up | Not looked up | It is let go of, key by key (VK8) |
| Does everybody get the same answer? | Not its subject: it "is not concerned with exposing information about what software is being updated"[1] | No: the server "may indicate to some clients that there is not an update yet"; a plan exists to log every release publicly[3][10] | Not looked up | One index for everybody, numbered, chained, logged and watched (section 8). No release is held back from some copies |
| Is a broken download resumed? | Not its subject | Yes[3] | Not looked up | No, for the first release (VD4, VD8) |
| When is a version put in place? | Not its subject | Prepared in the background, and used when Firefox "next launches"; after 4 days "a green arrow" asks for a restart[3] | Not looked up | At the next start; a dot after a few days, at once if urgent (VA1, VA7) |
| With whose rights? | Not its subject | "An optional service", or a process "with elevated privileges"[6][3] | Per user, or per system, which "requires administrator privileges"; both "can run side by side"[7] | The person's own, and no more (VA8, VO3) |
| Can an administrator switch it off? | Not its subject | A file of policies ([rule EA1 of settings](ux/settings.md#81-the-rules) quotes it) | "Background updates can be disabled entirely through policy."[7] | The file `fixed-settings.json` ([rule EA5 of settings](ux/settings.md#81-the-rules)); not the registry (VO6) |

Sparkle is quoted under VK5 and is not in the table. It signs the archive with an Ed25519 key, and from its version 2.9 on can check a signed list of versions as well, for the reason this design has a daily statement: so that "an attacker that compromises an app’s update server will not be able to inform and trick existing users to update from another location."[9]

Three differences from The Update Framework are on purpose:

- **One file where it has four.** The framework's client fetches a root file for each step, then three more files. Own requests allows one request for all of it ([rule UR1](own-requests.md#4-the-rules-about-the-list)), so the index holds the keys statements, the release statement and the daily statement together, and the daily statement names the other two by their SHA-256.
- **The bytes are signed, and the form is checked apart.** The framework's examples sign a canonical form of JSON. Here the bytes as they stand are signed, and a statement that is not in the one written form is refused when it is read: a daily or a release statement after its signature has been checked, a keys statement before (VI3).
- **Privacy is its subject here.** The framework says that it is not concerned with what a request gives away;[1] own requests is, and nothing in this document adds to a request.

## 16. Tests

None of these can be run today: there is no updater. Until there is, the model stands in for VX1, VX2, VX4 and VX5. A second script in the model's folder breaks the model on purpose, one fault at a time, and the model's checks must fail each time; [its README](updater/model/README.md) says how many faults there are and what became of each. With an option, the model's script prints each worked index of sections 5.3, 7.2 and 8.2 as a file, with what the copy kept, the day, and what the rules give, for the code that will be written to be tried on.

### 16.1 Each threat, its answers and its tests

The table is the one of [section 3.1](#31-thirteen-threats): for each threat, the rules that answer it and the tests that show it. The model fails if a threat has no rule that answers it or no test that shows it, or names other rules and tests than are written down a second time in its examples.

### 16.2 The tests

**VX1. The worked tables, as tests of the code that takes an index.** Every row of sections 5.3, 5.5, 7.2, 7.3 and 8.2, with the files that the model prints for sections 5.3, 7.2 and 8.2: the code is given the file, what the copy kept and the day, and must give what the row gives, for the reason the row names, and must keep afterwards what the row keeps. Beside the rows: each limit of sections 6 and 7 at the very number and one beyond it, and a properly signed statement in each of the forms that VI3 refuses. An index number 1, whose list of earlier indexes is empty. And the strict check of a signature (VK11), with signatures that a loose check takes and a strict one refuses.

**VX2. Every byte.** Each byte of a true index is changed in turn, in several ways, and the code is given each changed file. None may be used to say anything that the true one does not say. The model does this for one index; the test does it for one of each kind of row.

**VX3. A host that lies, watched from outside.** Against the stand-in host of [test UT3 of own requests](own-requests.md#123-ut3-a-host-that-tries), which here: answers with an older index; answers with the same index for 30 days by the clock; answers with an index and another file under the package's address; cuts the package short; sends a package without end; sends four bytes a second; answers the package with a redirect. In each case nothing of the host's is used, nothing is sent because of the failure, and the lines of sections 12 and 13 appear when their rules say. For the same index over 30 days: it is used through its last day and not after, and the line of rule UV4 appears 14 days later. For a host that serves the true index and breaks every package: the line of VD9 appears after 14 days, after 2 for an urgent version, and the rows of section 12.3 hold by the day. For a new profile that is sent each true index with another signature line under its release statement: the line of rule UV4 appears 14 days after the copy's first check, also where the host gave no answer on the first 13 of them (row 7 of section 12.3).

**VX4. The keys.** The table of section 4.2 for all 32 sets of keys; the tables of sections 5.3 and 5.5; every copy against every run of keys statements, and every kept statement against every build; and that what VK8 names is let go of, and nothing else, when each key is replaced: a copy that keeps one thing under each of two daily keys and two release keys loses exactly what came under the key that goes. A profile that has followed the keys statements, has run a newer build and is started with an older one again keeps the newest statement in force, also where the newer build had taken over (rows 14 and 15 of section 5.5). What is remembered of packages that failed goes with a release key and with no other.

**VX5. Two answers.** The rows of section 8.2 on the code, with the two files of the evidence read back from the profile and held against what was sent; the note in About and its two buttons; the line of VS4, held against the index that was last used; a lower number that says it was made on a later day and is dated far ahead, which is old and nothing more; a higher number that was made on an earlier day than the kept index, which is not used; ten pairs of answers, of which the first and the newest seven are kept; and the monitor against the rows of section 8.3.

**VX6. The package, with real archives.** For each row of section 9.2 a real zip and a real gzipped tar is made that has the fault, and the code must refuse it for the reason the row names, having written nothing outside the folder it unpacks into. The test looks at the whole disk of the test machine for files that were not there before, and at the owner and the rights of every file that was unpacked.

**VX7. Putting in place, stopped at every step.** A version is put in place while the test ends the program after each single change to the disk, one run for each. After every run the browser is started: it must come up, as the old version or as the new, and the program's folder must hold exactly one version's files and what VA4 leaves. Then the rows of sections 10.2 and 10.3; an update with a second account of the test machine trying to write into `update`; a copy in whose folder `update` is a link, a file, or a folder that another account may write in; a package that waits and is older than a version put in place by hand; a package that waits while a still newer version is named and does not arrive, which is put in place at the next start; one that waits when its release is taken back, by a statement that names the older version again or by a newer entry that takes its version back, which is not; a version that is ended before its first window and has written nothing into the profile, the kept keys among it (VA6); the program ended between the writing of a kept value and the use of it (VC12); and going back.

**VX8. Which copy, which moment.** The tables of sections 11.2 and 12.2 on a test machine: a folder that cannot be changed, a connection that the system reports as metered, a disk that is nearly full, a download that broke, and a package whose program does not start, which is held back and fetched again after 14 days. The line and the button of VA7 for a package that waits, and "Download now" beside each line that section 13 names for it.

**VX9. Release checks,** beside [test UT9 of own requests](own-requests.md#129-ut9-release-checks). Of a release build: the keys statement inside it is the makers' newest, is signed by two root keys, is in the index that the host serves, stands in the build with every keys statement before it, each following from the one before as VC3 asks, holds no test key, and has more than 30 days left (35 are left at a renewal that is on time); the release statement for this version is properly signed and names this package by its length and SHA-256; the package passes VP3 to VP6 and its `package-info.json` lists its files; and no option, setting or environment variable makes the build take another keys statement.

**VX10. The host and the publisher,** beside [the list of test UT10 of own requests](own-requests.md#1210-ut10-the-host): the three kinds of address answer as VH1 says and no other address answers; the monitor has run from two networks and found the log and the host the same; the publisher refused to publish an index that a browser would not use, tried with one made for the purpose; and the host holds no key but its certificate's.

**VX11. The yearly drill.** **[person]** Once a year, with the renewal of the keys statement, the replacement of each kind of key is carried out on the stand-in host with test keys held on hardware keys of the same kind, by the people who would do it in earnest, with a copy of the browser that is watched to follow. Chromium's document says why: "Regularly exercising a key rotation process is important preparation."[8]

## 17. What this needs from the engine and the window

The code was read on `dev` at commit `44263d622d`, on 16 December 2026. It was read, not run, and only the files named were looked at. "Nothing found" is a search of `preck/` for the words named.

| Needed for | What was found | What is missing |
| --- | --- | --- |
| VC1 to VC12: reading and checking an index | Nothing that reads an index. `Cargo.lock` holds a library for Ed25519, `ed25519-dalek`, which the engine's code for the web's own cryptography brings in (`servo-script-webcrypto`), and `sha2` | The code that takes an index, as a small package of its own that is given bytes, what the copy keeps and the day, and nothing else. Which library checks the signatures is for the second review that the roadmap asks for |
| Requests O1 and O3 | No door: nothing in `preck/` names a host of the makers or makes a request of its own ([section 3.4 of own requests](own-requests.md#34-what-the-programs-in-the-repository-do-today) says the same) | The door ([follow-up 6 of own requests](own-requests.md#16-proposed-follow-ups)) |
| VC8: handing the lists' half to the blocker | `Blocker::worth_fetching` and `Blocker::offer` in `preck/blocker/src/blocker.rs` take what the index names of a lists file as a `Named` (`preck/blocker/src/file.rs`): its length, its SHA-256 and its date | Nothing for this. For VK8, the blocker has to keep the daily key that a fetched file came under, and drop the file when told ([follow-up 2](#20-proposed-follow-ups)) |
| VO1, VP4, VP5: the package | The workflow `.github/workflows/release-build.yml` makes `shell-<version>-windows-x64.zip` and a checksum file beside it. The zip holds the program as `preck-shell.exe`, `LICENSE`, `LICENCES.html`, `README.txt`, `SOURCE.txt`, the folders `licences` and `resources` and five libraries ([the checklist for a release](../releasing.md), steps 3 and 9) | `package-info.json`; the lists file, `TERMS.txt` and `PRIVACY.txt`, which the checklist's steps 6 and 10 to 13 already wait for; a package for Linux |
| VP6: a start that says the version | `preck-shell --version` prints the program's name and version and ends (`Command::Version` in `preck/shell/src/cli.rs` and `main.rs`). The self-check, `--check`, opens the window (`preck/shell/src/check.rs`) and is not what VP6 means | That the start for VP6 also loads the libraries and checks the lists file beside the program |
| VA1 to VA6: putting a version in place | Nothing | All of it: the folder `update`, the step that changes the version, the mark that a version has come up, and going back |
| VK7: which keys statement is in force at a start | Nothing | The keys statement inside the build with the ones before it, the check of the kept steps against it, and the writing of the build's steps into the profile |
| VO3, VO4: which copy | `preck/shell/src/settings/fixed.rs` reads `fixed-settings.json` beside the program (`read_file`) and knows a copy that someone else updates and one whose updates are fixed to off (`checks_view`). "Check now" is on no page of today's build (the comment in `settings_changed`, `preck/shell/src/app.rs`) | Whether this account may change the program's folder |
| VD1, VD6: the cost of the connection, and room | Nothing found for `metered` or `NetworkCost` | Reading the system's word on the connection, on Windows and on Linux, and the free room on the disk |
| Section 13: the words | `ABOUT_WAITING`, `ABOUT_FAILED`, `UPDATES_OFF` and `CHECK_NOW` of own requests are in `preck/shell/src/strings/settings.rs` | The sixteen strings of section 13, when #79 has taken them |
| VS5, VS6, VH4: the makers' side | Nothing | The publisher, the log, the monitor, and the program that writes a release statement |

## 18. What is kept, and settings

This document adds no setting. There is no setting for the host, for a key, for how long anything is good, or for whether a metered connection counts.

| Kept | Where | Why |
| --- | --- | --- |
| The keys statement in force, and each step that leads to it from keys statement 1, with its signatures: those that a build carried and those that the copy followed | The profile | VK7, VC3 |
| The last index used, whole; its number and fingerprint; the daily key it came under; the day it was used, and the day it says it was made | The profile. Own requests already keeps "the serial number of the last index used" ([its section 14](own-requests.md#14-settings-this-specification-needs)); the rest is new | VC6, VS2, VS3, VK8 |
| The number of the last release statement used, the release key it came under, and the day; in a copy that has used none, the day of its first check | The profile | VC10, VK8; the line of rule UV4 (VC8) |
| What that release statement named for this kind of computer, if it is a newer version, and the day since which a newer version is known and has not arrived | The profile | VD9 |
| For a lists file in the profile: the daily key it came under | With the file, as the blocker keeps its length and SHA-256 | VK8 |
| A note that two answers were found, and the answers, whole, at most eight pairs | The profile | VS3 |
| The package that waits, unpacked, with the length and SHA-256 of each file; its version, its SHA-256 and the release key it came under | The folder `update` in the program's folder | VP7, VA2, VK8 |
| The old version, until the new one has come up; how often the new one was started; the SHA-256 of packages whose bytes are at fault; the SHA-256 of packages that are held back, each with the day until which | The folder `update` | VA5, VP7 |
| When a download of a package last broke off | The folder `update` | VD4 |

None of it is a setting, none is put back by "Put all settings back" ([rule EN4 of settings](ux/settings.md#111-the-rules) lists what the profile keeps beside the settings, and these are of that kind), and none is sent to anybody.

## 19. For the owner

**No decision is needed to merge this document.** It specifies something that cannot be built until there is a host, as [note 1 of section 15 of own requests](own-requests.md#15-for-the-owner-and-for-the-lawyer) already says. What follows is what only the owner can provide before the first release that updates itself. The choices that this document made by itself are listed as judgements in section 21, and none of them waits for an answer.

1. **Four hardware keys, and who holds them** **[person]**. Three for the root keys and one for the release key ([VK2, VK3](#51-the-rules)). The root keys can all be the owner's, in three places; a second and a third holder would be better, and a second release key with a second person lets releases go on when the first is away. Until there are such people, the design works with one. A hardware key that goes out of use is destroyed.
2. **Three places** for the root keys, of which no two are the same building **[person]**.
3. **The signing machine** ([VK4, VH5](#51-the-rules)): a small machine that does nothing else. It costs little, and it is one more thing to look after.
4. **A public place for the log** ([VS5](#81-the-rules)): this document proposes a second public repository beside the browser's. Making something public is the owner's to do.
5. **A calendar** ([VH7](#141-the-rules)) **[person]**: a release statement is signed at least every 30 days and the keys statement is renewed once a year. If no release statement is signed for 45 days, no copy takes a newer version until one is; if the keys statement is not renewed within the 400 days for which it is good, which is five weeks after the renewal was due, no copy takes anything.
6. **The host** is note 1 of own requests. This document adds to it only that the host holds no key and serves three kinds of file ([VH1, VH3](#141-the-rules)).

## 20. Proposed follow-ups

None has been filed.

1. **For the specification of own requests:** its rules UV8, UL3 and UC9 and its follow-up 5 can point here. Its section 3.2 says when the package is fetched; [section 12.2](#122-before-a-package-is-fetched) adds the cases in which it is not, VD4 that no package is fetched unasked within 24 hours of a download that broke off, and VP7 that a package which failed on the computer is held back for 14 days. Its rule UC6 has the door give up "after a fixed time"; VD5 gives the times, and for a package a least speed in place of one time. The index of its section 6.1 names an installer for Windows; by VO1 it is the zip. Its section 14 keeps the number of the last index; section 18 here adds the fingerprint and the rest. Its test UT9 speaks of "the key that checks the index"; it is a keys statement (VK7, VX9). And its rule UV4 has the browser say that updates could not be checked after 14 days without a check that worked. A host that sends the same index again is answered by checks that work until that index runs out, so the line comes up to 28 days after the index was made; whether it should come sooner is that document's to weigh ([section 21](#21-assumptions-and-limits)). VC8 adds a second case for the same line, 14 days without a release statement that could be used, counted in a new profile from its first check, and VD9 adds two lines of its own for a version that is known and does not arrive; both belong in its section 10 beside the line of rule UV4.
2. **For the blocker (#248) and the specification of the blocker's lists:** a lists file in the profile is kept with the daily key it came under, and is dropped when the copy follows a keys statement that no longer names that key (VK8). Its rule BC7, "never backwards", would otherwise keep lists that a stolen key dated into the future.
3. **For #79, settings:** the sixteen strings of section 13 and where they stand under About; the four buttons of section 13; whether the line with the index's number and fingerprint (VS4) stays on the page; and that "Put all settings back" leaves what section 18 lists.
4. **The updater itself:** the code that takes an index (tests VX1, VX2 and VX4), the package checks (VX6) and putting a version in place (VX7), each with the second review that the roadmap asks for.
5. **Resuming, in pieces** (VD8): only if the host's fault log shows that more than one in twenty answers for a package breaks off, and by a change to own requests first.
6. **Witnesses** ([section 8.4](#84-what-this-does-not-show)): parties outside the makers who sign that they have seen an index. It needs such parties.
7. **The makers' side:** the publisher (VH4), the log (VS5), the monitor (VS6), the program that writes a release statement (VH6), and tests VX9 and VX10. The steps of VH6 belong in [the checklist for a release](../releasing.md) when they can be carried out.
8. **Signing the files in the way the system shows to people:** Windows and macOS have their own signatures for programs, which a person sees when they first start a download. They are not the updater's signatures, they cost money, and they need the owner. Not specified here.
9. **Builds that anybody can make again, byte for byte,** so that the SHA-256 which the release key signs can be checked against the source by others ([section 3.3](#33-what-is-not-defended)).
10. **Windows' own ways of setting a thing for every account** (VO6): only if asked for, and by a change to the specification of settings first.
11. **The installer:** what VO5 asks of it, beside rules FI1 to FI6 of the first-run screen.
12. **Spreading a release out:** a copy could wait a number of days that it draws by itself before it fetches a version that is not urgent, so that a bad release is found before everybody has it, with no asker treated differently by the host. Not specified here ([section 21](#21-assumptions-and-limits)).
13. **For #81, the usability test:** whether people understand the lines of section 13, the one about two answers above all, and what they do when a newer version waits on a metered connection.
14. **Delete the model** in `docs/design/updater/model/` when tests VX1, VX2, VX4 and VX5 exist.
15. **For #77, reporting a problem:** a way for a person to hand the makers the two answers that VS3 keeps, which nothing sends by itself.
16. **For the UX direction:** its section 5.12 lists the times at which the browser speaks first. The lines of VD9, of VS3 and of a package that is held back (VP7, VA5) are shown under About and as a line in the menu, like the line for a package that waits, and the line of a package whose bytes are at fault under About alone; whether the dot goes with them at once is that document's to say.

## 21. Assumptions and limits

- **Nothing here has been built, and no host exists.** The index, the keys, the checks and the words are a design. The tables of sections 3.1, 3.2, 4.2, 5.3, 5.5, 7.2, 7.3, 8.2, 8.3, 9.2, 10.2, 10.3, 11.2, 12.2, 12.3 and 13, the keys statement of section 5.2 and the index of section 6.2 come from a model in another language than the browser's. Its signatures are real, and its keys are test keys (VK9).
- **The model checks the rules against each other. It does not show that the design is secure.** That needs the second review which the roadmap asks for, and people who look for what the author did not think of. Two readers went through the first draft and two through the second, each time one for attacks and one for what the model's checks miss, and one more went through the changes that followed the second. Their findings changed the design in thirteen places the first time, in six the second and in six the third. Those last six have been read by nobody but their author: the model's checks and its faults are what stands behind them; the model's own README says what was tried, what they found and what was not tried.
- **The model does not unpack an archive, move a file, or read a clock.** Sections 9 and 10 are rules about things it is told. Tests VX6 and VX7 are where they are first tried.
- **This document contains no legal text and puts no question of law.** What an update does that the privacy notice has to say is the same as before: the requests are those of own requests, and nothing is added to them (VD7).
- **The code was read, not run** (section 17), at the commit that section names.
- **What other updaters do** is taken from their makers' documents, read on 16 December 2026, and nothing was seen running, so the mark (seen) appears nowhere. The framework's specification was last changed on 8 October 2026,[1] and its page on security on 12 October 2024.[2] Firefox's description of its update process is headed "Written April 2018".[3] The proposal for Go's checksum database was last updated on 24 April 2019.[11] The standards are of January 2017[12] and June 2022.[16] The two pages of Mozilla's wiki,[4][10] Firefox's page on an update server,[5] Mozilla's help page,[6] Chromium's two documents,[7][8] Sparkle's,[9] Microsoft's two pages[13][14] and NetworkManager's[15] bear no date that was relied on. The wiki page on binary transparency describes a plan, with parts marked as still to be decided; whether Firefox does it today was not looked up. A statement about another product is a statement about its document on that day.
- **Nothing is claimed about Chrome.** What is quoted is the documentation of Chromium's updater.
- **A copy that is started from inside a zip,** without being unpacked, runs from a folder that the system makes for the moment. It would fetch a package and lose it. Nothing here finds that case.
- **How long a copy can be held back before it says so.** By a host that sends the same index again: until that index runs out, at most 14 days, and then the 14 days of rule UV4 of own requests, 28 days in all; a newer version that it already knew of is said after 14. By a host that serves true indexes and no package: 14 days, or 2 for an urgent version (VD9). By somebody who also holds the daily key and sends an old, true release statement: until that statement runs out, at most 45 days, and then the same 14. The limits are the last days of VI5 and VI6, and shorter ones would mean signing more often. A copy that has not yet learnt of a newer version cannot say that one is being kept from it. A copy that can use no release statement at all says that after 14 days (VC8). By somebody who holds the daily key and sends an index that runs ahead: for as long as the sender answers, and then for up to two days more ([section 8.4](#84-what-this-does-not-show)).
- **A signature that was made for a later day** is refused until that day is at most one day off (VC7, VC10). A statement lasts as long as it says, and no longer than 31 or 62 days from the day it names. The makers' publisher names the day of signing. Whoever holds a key can name a later day, and a statement is taken no earlier than the day before the one it names.
- **The daily key signs what a list can do, and the lists' rules are for their first version.** Rules BK1 and BK5 of the blocker's lists say what a list may do in the first version. If a later version lets a list do more, the split of section 4.1 has to be weighed again before it ships.
- **The written form is that of the model's language.** The model checks it by writing a statement out again with its own library. The code that is written has to give the same bytes for the same statement; the files that the model prints for test VX1 are what it is held against. A name of a member that is all digits would be moved by the model's library and is used nowhere.
- **A package that fails on this computer every time** is held back every time, 14 days at a time, and the line that says so is the same each time: it does not say that the version is urgent, or since when it has been failing (VP7). Another account that can load the machine or fill the disk can bring that about (threat VT12).
- **One copy that several profiles use.** The folder `update` belongs to the copy, and what a copy keeps of keys and indexes belongs to each profile. Where one copy is run with more than one profile, a package that one of them fetched waits for all, and a profile that lets go of it (VK7, VK8) does so for all. The package is checked again by the kept lengths and SHA-256 before it is put in place (VA2), whichever profile starts the browser; but which profile's keys it must have come under is not worked out here. It belongs to the plan of the implementation ([follow-up 4](#20-proposed-follow-ups)).
- **Numbers and days.** That a lower number which was made on a later day is a second answer (VS3), and that an index made on an earlier day than the kept one is not used (VC7), rest on the makers' numbers and days going up together (VH4). An index of the makers that was published with a day in the future is refused by every copy until the day before that one. In the days in which it could then be used, whoever answers for the host can send it again: a copy takes it for a second answer, shows the note once, goes on from its number, and uses the makers' next index. A signing machine whose clock was put back, and which signs all the same, makes indexes that copies refuse as made earlier, until the day has caught up. Both are incidents, and replacing the daily key ends both (VH8, VK8).
- **A release reaches every copy within about a day.** Nothing spreads it out, and nothing holds it back from some copies, as Firefox's server can.[3] A bad release therefore reaches many people before it is taken back (VH6). Follow-up 12 names a way that keeps one index for everybody.
- **A person who never turns the switch for updates on** learns of no newer version, and by [rule UO5 of own requests](own-requests.md#91-the-rules) nothing reminds them. Its follow-up 23 hands that case to the usability test and to this document. This document adds nothing: any reminder would be a change to rule UO5, and the browser knows nothing without a check that it could say, except how old the version is that runs.
- **The lists are not held back on a metered connection** (VD1), which costs such a person a few megabytes on each day the lists change.
- **Judgements, not findings:** three kinds of key (VK1); three root keys of which two sign (VK2); one release key being enough for a release statement (VK3); replacing the daily key once a year (VK4); 400 days, 45 days with a new signature every 30, and 14 days, and the limits of 31 and 62 days (VK6, VI5, VI6, VC7, VC10); that the keys statement inside the browser is not held to its last day, and that a build which takes over lets go of everything (VK7); letting go on every replacement, stolen or not (VK8); the form of the index: a text file with lengths, JSON statements, at most 32 keys statements, 8 signatures and 16,000 bytes to a statement (VI1, VI2); reading 64 kB as 64,000 bytes (VI1); signing the bytes as they stand (VI3); every keys statement since number 1 (VI4); the limits of 512 MiB and 2 GiB (VC11); that the two halves fail apart (VC8); 60 fingerprints (VS2); that a copy which finds two answers goes on updating, keeps its number and what waits, and keeps eight pairs, the first among them (VS3); that a lower number which was made on a later day is a second answer, and that the copy goes on from it (VS3); that a package which waits is kept while a still newer one is named (VA1); that what is remembered of packages goes with any release key (VK8); that an entry may take back eight versions by name (VI5, VA1); that a build carries the steps to its keys statement (VK7); never backwards by the day (VC7); that a copy which has used no release statement counts from its first check (VC8); one day by which a statement may be dated ahead (VC7); one written form (VI3); the log as a repository of its own, within an hour (VS5); two networks for the monitor (VS6); 20,000 entries, 240 characters and the characters that a name may hold (VP3); 14 days for which a package is held back (VP7, VA5); 14 days and 2 days before a version that does not arrive is said (VD9); `package-info.json` and what it lists (VP4); the start that says the version, and its 30 seconds (VP6); the folder `update` inside the program's folder (VA2); two starts before going back (VA5); "Restart now" and the dot at once for an urgent version (VA7); no part with more rights than the person (VA8); that a copy from a zip updates itself (VO2); no use of the registry (VO6); that the package waits on a metered connection and the lists do not, and that an urgent one waits too (VD1, VD2); 24 hours without a package after a download that broke off (VD4); 30 seconds, 256,000 bytes a minute and six hours (VD5); 64 MiB (VD6); one in twenty (VD8); 24 hours on the host (VH2); the warnings at 15 and 45 days (VH7); and every word of section 13.
- **The made-up values** are the keys, which are test keys; the versions 1.4.0 to 1.4.3 and 9.9.9, and those of section 7.3; the numbers of the indexes, of the release statements and of the keys statements; every day and date; the lengths, sizes and long numbers of the packages and the lists; the names of the files in a package, `browser.exe` among them; and the names of the libraries in section 10.3.

## Sources

Each was fetched on 16 December 2026. Under each source stand the sentences this document relies on, copied from the page and compared with the page's text by a program. That check shows the sentence was on the page. Whether it supports what is said here is the author's reading. Sources 7, 8 and 11 were read in the form in which their repositories hold them, which is Markdown.

<!-- sources: generated from the ledger -->

- [1] https://theupdateframework.github.io/specification/latest — The Update Framework: Specification (last modified 8 October 2026)
  - "Therefore, online keys (keys which are used in an automated fashion) must not be used for any role that clients ultimately trust for files they may install."
  - "Indefinite freeze attacks. An attacker cannot respond to client requests with the same, outdated metadata without the client being aware of the problem."
  - "Rollback attacks. An attacker cannot trick clients into installing software that is older than that which the client previously knew to be available."
  - "The client-side of the framework MUST ship with trusted root keys for each configured repository."
  - "If a threshold of root keys is compromised, the Root keys should be updated out-of-band, however, the threshold should be chosen so that this is extremely unlikely."
  - "If the timestamp and / or snapshot keys have been rotated, then delete the trusted timestamp and snapshot metadata files."
  - "Clients that have outdated root keys can update to the latest set of trusted root keys, by incrementally downloading all intermediate root metadata files, and verifying that each current version of the root metadata is signed by a threshold of keys specified by its immediate predecessor as well as a threshold of keys specified by itself."
  - "However, these freeze attacks are limited by the expiration time of the latest root metadata available to the client."
  - "It is not concerned with exposing information about what software is being updated (and thus what software the client may be running) or the contents of updates."
  - "All keys, except those for the timestamp and mirrors roles, should be stored securely offline (e.g. encrypted and on a separate machine, in special-purpose hardware, etc.)."
  - "Implementers should choose a data format that allows for canonicalization, or one that will decode data deterministically by default so that signatures can be accurately verified."
  - "To do so, it must support roles with multiple keys and threshold/quorum trust (with the exception of minimally trusted roles designed to use a single key)."
- [2] https://theupdateframework.io/docs/security — The Update Framework: Security (last modified 12 October 2024)
  - "Fast-forward attacks. An attacker arbitrarily increases the version numbers of project metadata files in the snapshot metadata well beyond the current value, thus tricking a software update system into thinking that any subsequent updates are trying to rollback the package to a previous, out-of-date version."
  - "Endless data attacks. An attacker responds to a file download request with an endless stream of data, causing harm to clients (e.g. a disk partition filling up or memory exhaustion)."
  - "Wrong software installation. An attacker provides a client with a trusted file that is just not the one the client wanted."
  - "Mix-and-match attacks. An attacker presents clients with a view of a repository that includes files that did not exist there together at the same time."
  - "Trust should not be granted forever. Trust should expire if it is not renewed."
  - "Keys that are kept online or used in an automated fashion should not pose an immediate risk to clients if compromised."
  - "However, a client should be able to recognize that updates may exist that they haven’t been able to obtain."
- [3] https://raw.githubusercontent.com/mozilla-firefox/firefox/main/toolkit/mozapps/update/docs/InAppUpdateProcess.md — Firefox source documentation: In-App Update Process (written April 2018)
  - "If Firefox is closed before download completes, the download resumes the next time Firefox launches."
  - "Firefox runs the updater, which copies the install files into a directory within the installation and updates them"
  - "When Firefox next launches, it reads the update status file very early in startup."
  - "If the user keeps the browser open for more than 4 days, a green arrow will be displayed on the menu icon, prompting the user to restart to update."
  - "a new process is started with elevated privileges. This causes a UAC prompt to display."
  - "Are updates currently being throttled? If so, Balrog may indicate to some clients that there is not an update yet."
  - "If it was a complete MAR, Firefox notifies the user of the failure and gives them a link to the current version."
- [4] https://wiki.mozilla.org/Software_Update:MAR_Signing_and_Verification — MozillaWiki: Software Update: MAR Signing and Verification
  - "MAR verification is always done for Firefox updates in Windows. During an update operation, it happens in the updater binary, even if the Mozilla Maintenance service is used on Windows."
  - "A MAR file is only verified if all signatures are verified."
  - "A MAR file can be signed by at most 8 different parties."
- [5] https://firefox-source-docs.mozilla.org/toolkit/mozapps/update/docs/SettingUpAnUpdateServer.html — Firefox source documentation: Setting Up An Update Server
  - "MARs are signed by Mozilla and so you cannot really build an “official” MAR yourself. This is a security measure designed to prevent anyone from serving malicious updates."
- [6] https://support.mozilla.org/en-US/kb/what-mozilla-maintenance-service — Mozilla Support: What is the Mozilla Maintenance Service?
  - "Firefox and Thunderbird install an optional service called the Mozilla Maintenance Service which allows application updates to occur in the background, without requiring you to click Yes in the Windows User Account Control (UAC) dialog."
- [7] https://chromium.googlesource.com/chromium/src/+/main/docs/updater/functional_spec.md — The Chromium Authors: Chromium Updater Functional Specification
  - "The updater accepts updates packaged as CRX₃ files. All files are signed with a publisher key. The corresponding public key is hardcoded into the updater."
  - "per-system (or per-machine). This mode requires administrator privileges."
  - "Per-machine and per-user instances of the updater can run side by side."
  - "Background updates can be disabled entirely through policy."
  - "The updater can be configured at compile-time to require an additional signature using a pinned public key"
- [8] https://chromium.googlesource.com/chromium/src/+/main/docs/updater/cup.md — The Chromium Authors: Client Update Protocol (CUP)
  - "CUP is a protocol, typically carried over HTTP, used to secure communication with CUP-capable servers when TLS is untrustworthy or impractical for other reasons."
  - "The client has the public key hardcoded into the application binary. The server signs request-response pairs with the private key, and the client verifies using the public key."
  - "In Chromium, CUP keys are rotated annually."
  - "A random value to be used as a nonce for freshness (at least 256 bits)."
  - "Regularly exercising a key rotation process is important preparation."
  - "Chromium clients verify ML-DSA-44 signatures. ML-DSA is designed to resist attacks by quantum computers, which ECDSA is not."
- [9] https://sparkle-project.org/documentation — Sparkle Project: Documentation
  - "Sign the published update archive (dmg, zip, etc), binary delta updates, and installer packages with Sparkle’s EdDSA (ed25519) signature."
  - "Please ensure your signing keys are kept safe and cannot be stolen if your web server is compromised. One way to ensure this is not having your signing keys accessible from the machine that is hosting your product."
  - "For example, with a signed feed, an attacker that compromises an app’s update server will not be able to inform and trick existing users to update from another location."
- [10] https://wiki.mozilla.org/Security/Binary_Transparency — MozillaWiki: Security: Binary Transparency
  - "Allow third parties to verify that all Firefox binaries are public, i.e., that they have gotten the same version as the rest of the world and not a special, possibly compromised version."
  - "The goal of this work is to provide external controls that will bound the impact of any compromise as well as protecting against deliberate action by Mozilla (e.g., as a result of coercion)."
  - "Once Firefox releases are being logged, the Firefox updater should not accept an update unless it comes from a logged release."
- [11] https://go.googlesource.com/proposal/+/master/design/25530-sumdb.md — Russ Cox and Filippo Valsorda: Proposal: Secure the Public Go Module Ecosystem (last updated 24 April 2019)
  - "The drawback of this approach is that a compromised server can be used to sign a certificate for a compromised module version, and then that compromised module version and certificate can be served to a target victim without easy detection."
  - "Clients and auditors can also compare observations to ensure that the server is showing the same data to everyone involved."
  - "the usual way to further improve detection of fork attacks is to add gossip, so that different users can check whether they are seeing different logs."
- [12] https://www.rfc-editor.org/rfc/rfc8032.txt — IETF: RFC 8032, Edwards-Curve Digital Signature Algorithm (EdDSA) (January 2017)
  - "EdDSA signatures are deterministic. This protects against attacks arising from signing with bad randomness; the effects of which can, depending on the algorithm, range up to full private key compromise."
- [13] https://learn.microsoft.com/en-us/uwp/api/windows.networking.connectivity.networkcosttype — Microsoft Learn: NetworkCostType Enum
  - "The connection is costed on a per-byte basis."
  - "The use of this connection is unrestricted up to a specific limit."
- [14] https://support.microsoft.com/en-us/windows/metered-connections-in-windows-7b33928f-a144-b265-97b6-f2e95a87c408 — Microsoft Support: Metered connections in Windows
  - "Users can manually set Wi‑Fi or Ethernet connections as metered, while cellular networks are metered by default."
  - "Windows Update will only download priority updates."
- [15] https://networkmanager.dev/docs/api/latest/nm-dbus-types.html — NetworkManager: D-Bus API reference, types (NMMetered)
  - "Most applications probably should treat the runtime state NM_METERED_GUESS_YES like NM_METERED_YES, and all other states as not metered."
- [16] https://www.rfc-editor.org/rfc/rfc9110.txt — IETF: RFC 9110, HTTP Semantics (June 2022)
  - "When a client has stored a partial representation, it is desirable to request the remainder of that representation in a subsequent request rather than transfer the entire representation."

<!-- sources: end -->
