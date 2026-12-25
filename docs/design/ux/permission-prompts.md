<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Specification: permission prompts

- **Status:** proposed; it becomes the specification when its pull request is merged
- **Date:** 10 December 2026
- **Issue:** [#76](https://github.com/Preckster/project-sisu/issues/76)
- **Builds on:** [the UX direction](../ux-direction.md), section 5.7 and the owner's decisions of its section 7; [the specification of the site button](site-button.md), rules SB12, SB13 and SP9, its section 5.5 and its follow-up 4; [the specification of the first-run screen](../first-run.md), its section 7.2, rule FC10 and its follow-up 5; and [the specification of the address field](address-field.md), rules D5 to D8 and D12
- **Touches:** #75 (the site button), #79 (settings), #73 (commands and keys), #77 (the broken-site flow), #81 (the usability test), #82 (palette and sizes), #72 ([the route for screen readers](../accessibility-route.md)), #129 (the first-run screen), and three things that have no issue yet: the row of tabs, full screen, and how a notification is shown

A site sometimes wants something that a page does not get by itself: to know where the person is, to use the camera or the microphone, to show notifications, to read what was last copied. The browser then asks the person. This document specifies that question as one component: what it looks like and says, its three answers and what each remembers, that it appears only after the person has clicked or pressed a key on the page, when an allowance that is not used is taken back, how the browser shows that the camera, the microphone or the location is in use and how one click stops it, and how all of it works from the keyboard and with a screen reader. The same component will ask for consent to protected video in phase 4 ([section 10](#10-protected-video-in-phase-4)). Each rule has a short name (PQ4, PA3, PG2 and so on) so that code, tests and review comments can point at it. The names begin with P so that they cannot be confused with the rules of the address field, the site button or the first-run screen.

It is a specification for a browser that cannot yet ask anything: the window answers no request of this kind, so the engine refuses them all ([section 15](#15-what-this-needs-from-the-browsers-engine-and-the-window)). Nothing in it has been tried with people. Where a number, an order or a wording is a judgement and not a finding, the text says so, and [section 19](#19-assumptions-and-limits) collects those places.

## In brief

| Question | Answer |
| --- | --- |
| What does a question look like? | A small panel that hangs from the site button, with one sentence that names the site, three answers drawn alike, and one line that says where the answer can be changed. A label beside the site button repeats the question in three or four words. It does not cover the middle of the page and the page goes on working under it ([section 3](#3-the-question)). |
| What are the three answers, and what does each remember? | **Block**: this site may not, now or later, until the person removes the answer. **Allow this time**: this site may, in this tab, until the tab is closed or leaves the site; nothing is written to the computer. **Always allow**: this site may, in every tab, until the person removes the answer or it has gone unused for eight weeks. Closing the question without an answer (Escape, or a click elsewhere) remembers nothing ([section 4](#4-the-three-answers-and-what-each-remembers)). |
| For whom is an answer remembered? | For the exact host that is named in the question, and for one kind of thing. Not for the other hosts of the same site, and not for private windows, which start with no answers and forget their own when the last one is closed. |
| When may a site ask? | Only within five seconds of a click or a key press on its page, with its tab in front, and over a connection that is secure. A request at any other time is refused quietly: no question appears, nothing is remembered, and the site button's panel says that the page asked ([section 5](#5-a-click-or-a-key-press-first)). |
| When is an allowance taken back? | An "Always allow" that has not been used for eight weeks is removed. The next time the site asks, the question says so. A "Block" is never taken back ([section 6](#6-taking-back-what-is-not-used)). |
| How is use shown? | In words, beside the site button: "Camera in use", "Microphone in use", "Location in use", with a "Stop" button. The tab carries the same mark, so a tab that is not in front shows it too. One click on "Stop" ends the use, and the page cannot start again until the person clicks or presses a key on it ([section 7](#7-while-the-camera-the-microphone-or-the-location-is-in-use)). |
| Do the two protection modes change any of this? | No. Every default here is the same in User-friendly and in Privacy first: every site has to ask, in both. [Section 9](#9-the-two-protection-modes) says why, shows the defaults side by side, and says how the modes' own four settings meet permissions. One possible difference is put to the owner in [section 17](#17-for-the-owner). |
| Keyboard and screen reader? | The question does not take focus when it opens, so that a key in flight cannot answer it. F6 goes to it; Tab moves between the answers; Escape closes it. A screen reader is told at once that a question is open, and is told when the camera, the microphone or the location comes into use and when it stops ([section 11](#11-keyboard-pointer-and-focus) and [section 12](#12-what-a-screen-reader-is-given)). |
| What can be built today? | The question itself, the answers and their memory. Not yet: the engine tells the window too little about a request, remembers answers by itself where the window cannot reach them, and starts the camera without asking the window at all ([section 15](#15-what-this-needs-from-the-browsers-engine-and-the-window)). Words that promise something must not ship before the browser does it ([PX5](#13-every-word)). |
| What is for the owner? | Seven notes in [section 17](#17-for-the-owner). None blocks building the component. |

## 1. What issue #76 asks for, and where it is

| Issue #76 and its ticket ask for | Where |
| --- | --- |
| One component for every permission | [Section 3](#3-the-question): rules PQ1 to PQ14, the kinds in 3.3, and what is answered for everything else the engine can ask in 3.4 |
| The three answers and what each remembers | [Section 4](#4-the-three-answers-and-what-each-remembers): rules PA1 to PA12, the table of 4.2 and 21 worked steps in 4.3 |
| That a prompt needs a click or key press on the page first | [Section 5](#5-a-click-or-a-key-press-first): rules PG1 to PG10, and 18 worked requests in 5.2 |
| When an unused allowance is taken back | [Section 6](#6-taking-back-what-is-not-used): rules PU1 to PU9, and eight worked cases in 6.2 |
| The indicator while camera, microphone or location is in use | [Section 7](#7-while-the-camera-the-microphone-or-the-location-is-in-use): rules PI1 to PI12, and 13 worked examples in 7.3 |
| Keyboard use and focus described | [Section 11](#11-keyboard-pointer-and-focus): rules PK1 to PK10, and 17 worked runs in 11.3 |
| What a screen reader announces | [Section 12](#12-what-a-screen-reader-is-given) |
| The consent to protected video in phase 4 | [Section 10](#10-protected-video-in-phase-4) |
| How the two protection modes change the defaults | [Section 9](#9-the-two-protection-modes) |
| Built on the site button's specification, where permissions are listed and changed | [Section 8](#8-in-the-site-buttons-panel) |
| Sources for any claim about other browsers | The numbers in square brackets, and [Sources](#sources); "(seen)" is what [observations.md](observations.md) records |

Three documents handed questions to this one. The answers:

| Asked by | The question | Answer | Where |
| --- | --- | --- | --- |
| [The site button](site-button.md#15-proposed-follow-ups), follow-up 4 | The vocabulary of the rows of its section 5.5 | Five rows and six states, in the table of 8.2 | [PL1, PL2](#81-the-rules) |
| The same | What "Remove" forgets | The answer for this host and this kind, at once, and with it any use that is going on | [PL3](#81-the-rules) |
| The same | The mark for a camera, microphone or location in use, within its rule SB13 | Words beside the button, with a "Stop" button; the button's shape, number and words are not touched | [PI2, PI9](#72-the-rules) |
| The same | That a prompt takes the button before the panel does (its rule SP9) | Kept. Pressing the site button while a question is open moves focus into the question | [PK2](#112-focus), [PL6](#81-the-rules) |
| [The first-run screen](../first-run.md#17-proposed-follow-ups), follow-up 5 | Whether an embedded site may ask the person for its own cookies, in which mode, and with what words | Not in this version, in either mode: the engine cannot do it, and in Privacy first it would make a sentence of the first-run screen untrue. It is put to the owner | [PM4](#92-the-rules), [section 17](#17-for-the-owner), note 6 |
| [The first-run screen](../first-run.md#72-the-same-in-both-modes), section 7.2 | Answers to permission questions "as #76 specifies", the same in both modes | They are the same in both modes | [PM1](#92-the-rules) |
| [The UX direction](../ux-direction.md#57-permission-prompts), section 5.7 | Six sentences about the prompt | Each is kept; the table of [section 3.6](#36-how-this-fits-the-ux-direction) says where | Section 3.6 |

## 2. Words used here

| Word | Meaning |
| --- | --- |
| The question | What this document specifies: the small panel in which the browser asks the person whether a site may do something. Other browsers call it a permission prompt. |
| Kind | What is asked for: the location, the camera, the microphone, notifications, reading the clipboard; later, protected video. |
| Answer | One of the three: Block, Allow this time, Always allow. |
| Allowance | An answer that allows: "Allow this time" or "Always allow". |
| Host | The part of an address that names the computer the page came from, with its port if that is not the usual one: `www.example.org`, `localhost:3000`. It is shown by [rules D5, D6 and D8 of the address field](address-field.md#32-the-rules). |
| Site name | As in [the address field's specification](address-field.md#2-words-used-here): the public suffix and the one label before it. `www.example.org` and `shop.example.org` are two hosts with one site name. |
| The page in the address field | The tab's own document, whose address the address field shows. A frame inside it is not it. |
| A click or key press on the page | A press of a mouse button, a touch, or a press of a key, that the window passes on to the page of this tab ([PG1](#51-the-rules)). |
| In front | A tab is in front when it is the one shown in its window. |
| In use | The camera or the microphone is in use while a page is being given pictures or sound from it; the location, while a page is being told where the person is ([PI1](#72-the-rules)). |
| The mark | The words beside the site button that say what is in use, with their "Stop" button. |
| The panel | The panel that the site button opens ([its specification](site-button.md#5-the-panel)). |
| The window | The program's own interface, as against the engine that loads and draws pages. |

Names such as `example.org`, `example.net` and `meet.example.net` are reserved for documents and tests and belong to nobody.[29]

## 3. The question

### 3.1 What it looks like

```text
 (S) Use your location?   example.org/guide/start
  +----------------------------------------------------------+
  | example.org wants to know your location.                 |
  |                                                          |
  | [ Block ]      [ Allow this time ]      [ Always allow ] |
  |                                                          |
  | You can change your answer later, in Site information.   |
  +----------------------------------------------------------+
```

`(S)` is the site button in its state "blocking on". The label "Use your location?" stands beside it for as long as the question is open.

In a private window, for a kind that has a second line:

```text
 (S) 4 Show notifications?   mail.example.org/inbox
  +----------------------------------------------------------+
  | mail.example.org wants to show you notifications.        |
  | They can appear while you are looking at another tab.    |
  | In a private window, your answer is forgotten when the   |
  | last private window is closed.                           |
  |                                                          |
  | [ Block ]      [ Allow this time ]      [ Always allow ] |
  |                                                          |
  | You can change your answer later, in Site information.   |
  +----------------------------------------------------------+
```

For the camera and the microphone asked for together, after an earlier allowance was taken back ([section 6](#6-taking-back-what-is-not-used)):

```text
 (S) Use your camera and microphone?   meet.example.net/room/blue
  +----------------------------------------------------------+
  | meet.example.net wants to use your camera and            |
  | microphone.                                              |
  | You allowed this before. It was taken back after 8 weeks |
  | without use.                                             |
  |                                                          |
  | [ Block ]      [ Allow this time ]      [ Always allow ] |
  |                                                          |
  | You can change your answer later, in Site information.   |
  +----------------------------------------------------------+
```

The three drawings are made by a small model of the rules from the strings of [section 13](#13-every-word), so the words here are the words there. The model was run on 10 December 2026 with Node 22.23.3. It was a throwaway: its tables are now unit tests ([section 14.1](#141-pt1-the-tables-of-this-document-as-unit-tests); `preck/shell/src/permission/tests.rs`), and it was deleted with issue #322. The number 4 in the second drawing is made up.

### 3.2 The rules

**PQ1. One component.** Every question about what a site may do is this component: the same place, the same three answers in the same order, the same keys. A kind differs from another only in its words ([section 3.3](#33-the-kinds-and-their-words)). Nothing else in the browser asks such a question in another form.

**PQ2. A question is asked only when there is no answer.** If an answer for this host and this kind is remembered, it is carried out without a question ([PA3 to PA5](#41-the-rules)). For the location, an answer that allows is remembered with the source that the position came from when it was given, and counts only while that is still the source: under the other source the site is as a site with no answer, and is asked again, with the line for that source ([rule LO5 of the location](../location.md#51-the-rules)). "Block" holds under both. The browser never asks "are you still sure".

**PQ3. Five kinds in the first version:** the location, the camera, the microphone, notifications, and reading the clipboard. Protected video joins them in phase 4 ([section 10](#10-protected-video-in-phase-4)). Two of the five wait for something else: the camera and the microphone can be asked for only when the browser can capture from them, which the roadmap places with calls, in phase 5. The location no longer waits. The question for it ships with the place that it names, since it is known and stated where the position comes from (the place that the person chooses in Settings, which is the usual value) and that finding it sends nothing from the computer ([section 17](#17-for-the-owner), note 5; rules LQ1 to LQ4 of [the location](../location.md#61-with-the-usual-value)). The system's own location service is a second source, off until the person turns it on, and its question says who is sent what (rule LS2 of the location).

**PQ4. What a question says,** and nothing more:

- **One sentence that names the host and the kind:** "example.org wants to know your location." The host is that of the page in the address field (PQ7), written whole by [rules D5, D6 and D8 of the address field](address-field.md#32-the-rules), with the site name set off from the rest of the host as its rule D7 sets it off in the address field, and never by colour alone.[1] A host that is too long for the line wraps, breaking after a dot; it is never cut.
- **A second line, for three kinds only,** where the first does not say enough: what a notification is able to do, what the clipboard holds, and which place the page will be told for the location ("It will be told the place you chose: Tampere, Finland. You can change the place in Settings."; with none chosen, the line says so and says what an allowing answer will do: rules LQ1 and LQ2 of [the location](../location.md#61-with-the-usual-value)). The line for the location shows the place as it is at that moment, and changes with it while the question is open. With the system's location service chosen in Settings (issue #376), the line says instead that the system will be asked where the computer is and, on Windows, what Microsoft says it sends, or, on Linux, that services on the internet may be asked ([rule LS2 of the location](../location.md#63-with-the-systems-service)); the place does not come into it (rule LO4).
- **Where it applies, one more line:** that an earlier allowance was taken back ([PU6](#61-the-rules)), or that the answer will be forgotten with the private window ([PA9](#41-the-rules)).
- **The three answers.**
- **One last line:** "You can change your answer later, in Site information." "Site information" is the name of the site button and of its panel ([rules SA1 and SA4 of the site button](site-button.md#10-what-a-screen-reader-announces)). Brave ends its question in the same way: "You can change your site permission at any time." (seen).

**Nothing that a site writes appears in the question:** no text of the site's own, no reason it gives, no name it gives itself, no icon. Only its host, which the browser knows for itself. This is [rule D16 of the address field](address-field.md#32-the-rules) applied here.

**PQ5. Where it is.** The question hangs from the site button, below the toolbar, with its left edge under the button, where the site button's own panel opens ([rule SP1 of the site button](site-button.md#52-the-rules)). It never covers the address field, never stands in the middle of the page, and opens and closes without animation. In a window that is too low for all of it, the question scrolls inside its frame: with the wheel or the scrollbar, the keyboard's place is scrolled into view, and Up and Down scroll while the keyboard is in the question. In a window lower than 480 logical pixels it also hangs over the line under the toolbar and the find bar, so that they take none of its room (issue #1188). While it is open, a label with the question in three or four words ("Use your location?") stands beside the site button, to the right of whatever the button already carries ([PI8](#72-the-rules)). **The page is not stopped:** it can be read, scrolled, clicked and typed into while the question is open, and its scripts go on running. Firefox and Brave both hang the question from the left end of the address field, and in Firefox the page was noted to stay usable (seen).

**PQ6. The camera and the microphone are asked for in one question when a page asks for both in one request.** The answer is remembered for each of the two by itself, so the panel has two rows, and one can be removed without the other. If one of the two is already allowed, the question is about the other only; if one of them is blocked, the whole request is refused ([PA6](#41-the-rules)).

**PQ7. Who may ask, and who is named.**

- **Only a page from a site, over a secure connection.** A page whose connection the site button calls not encrypted, unverified or weak ([its rule SC2](site-button.md#41-the-rules)) cannot ask: what it would be given could be read or changed on the way. The request is refused without a question. A page from this computer itself (`localhost`, `127.0.0.1`) may ask, although it carries the words "Not secure": nothing travels over a network, and the W3C's rules count `127.0.0.1` and its neighbours as potentially trustworthy, and let a browser count `localhost` so if that name can never lead to another computer.[28] A file, a page of the browser's own, a `data:` address and a `blob:` address with no known maker cannot ask in this version: there is no host to remember an answer for.
- **The question names the page in the address field,** always. The W3C's model is the same: a permission is granted "to the top-level origin", which may pass it on to a frame.[13]
- **A frame from another host may ask only if the page passed that kind on to it.** The engine checks this before the window hears of the request. The question then names the page's host, not the frame's, and the answer is the page's: the person sees one address, and that is the one they are asked about. A frame the page passed nothing to is refused by the engine without a question.

**PQ8. One question at a time in a tab.** A request for the same kind while its question is open joins that question: one answer serves both. A request for another kind waits, and its question is shown when the first is answered or closed; it is shown although its click is by then older than [PG2](#51-the-rules) allows, because it was asked in time. No more than one question waits for each kind.

**PQ9. A question belongs to its tab and to its document.** It is shown only while its tab is in front; when the person goes to another tab it goes with its tab, and it is there when they come back. When the document is replaced, by a link, an address typed or a reload, the question closes, with focus returned to where it was before ([PK7](#112-focus)); nothing is remembered, and it is not counted as closed without an answer ([PG6](#51-the-rules)). A question must not outlive the page that asked.

**PQ10. The two answers that allow wait half a second.** Until half a second after the first picture that shows the question, a click or a key press on "Allow this time" or "Always allow" does nothing, and a press in that half second starts it again. A question that appears again because its tab or its window came to the front waits in the same way from the first picture that shows it again. The time counts from the picture, not from the site's request, so that a window that stalls in between does not shorten it (issue #1557). A person who is clicking or typing in the page when the question comes up under the pointer must not allow something by accident, and a page must not be able to arrange that they do. "Block" acts at once: refusing cannot harm. Firefox's code for such panels has the same distinction: an answer may skip what it calls "the clickjacking security delay" only if it "cannot harm the user", with "Block" as an example, and never an answer "that grant a permission".[18] The answers are not greyed during the half second ([rule SK5 of the site button](site-button.md#92-focus)); the half second is a judgement.

**PQ11. Three answers of equal weight, and no answer in advance.** The three buttons have the same height, shape, colours and weight of text. None is the default: no key answers the question unless a button has focus ([PK5](#112-focus)). There is no tick box, no "recommended", and no timer: the question waits until it is answered, closed, or its page is left. The order is fixed, with the answer that gives nothing first: Block, Allow this time, Always allow. The order and the words are those of [section 5.7 of the UX direction](../ux-direction.md#57-permission-prompts). In a window narrower than 480 logical pixels (issue #1106) the three stand one under the other, in the same order and all as wide as the question. Firefox draws "Allow" as the coloured one of its two; Brave draws its two alike (seen).

**PQ12. A kind that has no question is refused without one,** unless the table of [section 3.4](#34-what-the-engine-can-ask-and-what-is-answered) says otherwise. The engine can ask the window for thirteen kinds; four of them have a question here.

**PQ13. The question never opens by itself.** It opens when a page asks and the rules of [section 5](#5-a-click-or-a-key-press-first) are met, or when the person presses "Show the question" in the panel ([PL4](#81-the-rules)). Opening it sends nothing from the computer.

**PQ14. Every word is in the text module** ([section 13](#13-every-word)).

### 3.3 The kinds, and their words

| Kind | Label beside the site button | First line | Second line | Row in the panel | Can be "in use" |
| --- | --- | --- | --- | --- | --- |
| location | Use your location? | example.org wants to know your location. | It will be told the place you chose: Tampere, Finland. You can change the place in Settings. With no place: You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings. With the system's service chosen (issue #376): the line of `q_more_location_windows` or `q_more_location_linux` (section 13). | Use your location | yes |
| camera | Use your camera? | example.org wants to use your camera. |  | Use your camera | yes |
| microphone | Use your microphone? | example.org wants to use your microphone. |  | Use your microphone | yes |
| camera and microphone, asked for together | Use your camera and microphone? | example.org wants to use your camera and microphone. |  | Use your camera; Use your microphone | yes |
| notifications | Show notifications? | example.org wants to show you notifications. | They can appear while you are looking at another tab. | Show notifications | no |
| clipboard, reading | Read your clipboard? | example.org wants to read your clipboard. | The clipboard holds what you last copied, in any program. | Read your clipboard | no |

`example.org` stands for the host. A page that asks for the camera and the microphone separately gets two questions, one after the other (PQ8).

Three things about the kinds that the table does not say:

- **Notifications.** An allowance lets a page that is open show a notification. With nothing in the roadmap that delivers messages to a page that is not open, a site that has no page open cannot notify (section 3.4). How a notification is shown, that it names its site, and how it is silenced are not specified here ([follow-up 9](#18-proposed-follow-ups)).
- **The clipboard.** The question is about a page reading the clipboard by itself. When the person pastes with the keyboard or the menu, the page is given what was pasted, and no question is asked: the person did it. A page may write to the clipboard after a click or key press on it without a question, and at no other time. Other browsers differ on reading, by Mozilla's developer pages: in Chromium a read brings up a request for a permission which, once granted, "persists", and in Firefox and Safari it brings up a small menu "with a single "Paste" option" each time.[17] This document takes the first form, because the issue asks for one component, and takes one thing from the second: also when reading is allowed, each read needs a click or key press just before it ([PA5](#41-the-rules)), which is what the standard asks for.[17]
- **Which camera, which microphone.** The first version uses the system's default device. A choice of device in the question is not specified ([follow-up 12](#18-proposed-follow-ups)).

### 3.4 What the engine can ask, and what is answered

The engine's list of kinds is `PermissionFeature` in `components/shared/embedder/lib.rs` ([section 15](#15-what-this-needs-from-the-browsers-engine-and-the-window)). Reading the clipboard is not in that list; it reaches the window by another way (`ClipboardDelegate`, issue #334).

| In the engine's list | What the component does |
| --- | --- |
| `Geolocation` | The question for the location |
| `Camera` | The question for the camera |
| `Microphone` | The question for the microphone |
| `Notifications` | The question for notifications |
| `DeviceInfo` | No question of its own. The names of cameras and microphones are given only to a page that is allowed one of them |
| `ScreenWakeLock` | Allowed without a question, while the tab is in front. It keeps the screen from dimming and gives the page nothing |
| `Push` | Refused without a question. Nothing in the roadmap delivers messages to a page that is not open |
| `BackgroundSync` | Refused without a question, for the same reason |
| `PersistentStorage` | Refused without a question. What a site stores is kept or deleted by the rules of the first-run screen's specification, and a site cannot ask to be exempt |
| `Midi` | Refused without a question. Not offered in the first version |
| `Speaker` | Refused without a question. Not offered in the first version |
| `Bluetooth` | Refused without a question. Not offered in the first version |
| `Gamepad` | Refused without a question, until the window passes gamepads on to pages at all |

Each line that is not a question is a judgement, made so that no request is left without an answer; each can be revisited when someone needs the thing.

### 3.5 Not this component

These also look like a site asking for something. They are not questions of this kind, and are specified elsewhere or not yet.

| Thing | Why it is not here | Where |
| --- | --- | --- |
| Opening a new window or tab from a page | It is decided by whether the person clicked, not by an answer that is remembered | With tabs; the window ignores such requests today ([docs/shell.md](../../shell.md#what-is-there-and-what-is-not)) |
| Downloads | A file is never opened by itself, and the downloads panel shows where it came from | [The UX direction](../ux-direction.md#510-downloads-bookmarks-history), section 5.10 |
| Full screen, and locking the pointer | The page takes over the screen for a moment and Escape gives it back; no answer is remembered | With full screen ([follow-up 8](#18-proposed-follow-ups)) |
| A user name and password asked for by the server | It is a sign-in, not an allowance | With the dialogs of the window |
| Choosing a file, a colour, a date | The person chooses each time; nothing is remembered | With the dialogs of the window |
| Sharing the screen | It needs a picker of windows and screens | Phase 5 of the roadmap |
| Registering a site to open `mailto:` links and the like | It changes a setting of the browser | #79 |
| An embedded site asking for its own cookies | [PM4](#92-the-rules) | Section 17, note 6 |

### 3.6 How this fits the UX direction

| [Section 5.7 of the UX direction](../ux-direction.md#57-permission-prompts) says | Here |
| --- | --- |
| "Hangs from the site button; never covers the middle of the page; never blocks the page." | PQ5. |
| "Appears only after the person has clicked or pressed a key on the page, for every permission" | [Section 5](#5-a-click-or-a-key-press-first). The direction does not say for how long a click counts; PG2 says five seconds. |
| "Three answers of equal weight, Chrome's three in other words." | PQ11 and [section 4](#4-the-three-answers-and-what-each-remembers). The words are the direction's: Block, Allow this time, Always allow. |
| "Pressing Escape or clicking elsewhere means 'not now' and is not remembered." | [PA7](#41-the-rules). Escape closes the question when focus is in it; when focus is in the page, Escape belongs to the page ([PK6](#112-focus)). A click elsewhere is passed on to what was clicked ([PK9](#112-focus)). |
| "An allowance not used for some weeks is taken back, as Chrome does." | [Section 6](#6-taking-back-what-is-not-used): eight weeks, and "used" means used, not visited. |
| "While the camera, microphone or location is in use, the site button shows it, and one click stops it." | [Section 7](#7-while-the-camera-the-microphone-or-the-location-is-in-use). The words stand beside the site button, as [its rule SB13](site-button.md#32-the-rules) asks; the one click is on "Stop". |
| "The same component asks for protected video in phase 4" | [Section 10](#10-protected-video-in-phase-4). |
| The drawing: the label "Use your location?", the sentence "example.org wants to know your location." | Kept word for word; the model checks it. One line is added under the answers (PQ4), and a second line for the place under the first (LQ1, LQ2). |

### 3.7 Beside the other browsers

"(seen)" means seen running on 10 December 2026 and written down in [observations.md](observations.md): one request for the location in Firefox 162 and one in Brave 1.101, on Linux. Nothing else about another browser's question was seen; the rest is from the pages cited.

| Question | What others do | Ours |
| --- | --- | --- |
| Where is the question? | Firefox: a panel hanging from an icon at the left of the address field. Brave: a label "Use your location?" at the left of the address field, and a panel hanging from it. In Firefox the page stays usable; for Brave this was not written down (seen). | The same place, from the one button that is already there (PQ5). |
| How many answers? | Chrome: three, "Allow this time", "Allow while visiting the site" and "Never allow".[2] Firefox: Block and Allow, with a box "Remember this decision".[10] Brave: Block and Allow, with a list for how long the answer holds, set to "until I close this site" (seen). | Three buttons, no box and no list (PQ11). |
| Are the answers drawn alike? | Firefox: "Allow" is the coloured one. Brave: alike (seen). | Alike (PQ11). |
| Is closing without an answer possible? | Chrome's close button is a "Temporary block".[3] | Escape or a click elsewhere; nothing is remembered ([PA7](#41-the-rules)). |
| Can an answer that allows be pressed at once? | Firefox's code makes allowing answers wait, and lets "Block" skip the wait.[18] | The same (PQ10). |

## 4. The three answers, and what each remembers

### 4.1 The rules

**PA1. Three answers, and one way to give none.** Block, Allow this time, Always allow; and closing the question without an answer (PA7). There is no fourth button for "not now": Escape and a click elsewhere are that.

**PA2. An answer is for one host and one kind.** It is remembered for the exact host named in the question, with its scheme and its port, and for the kind asked about; for an answer that allows the location, also for the source that the position came from when it was given (PQ2). It does not reach the other hosts of the same site name: an allowance for `meet.example.org` gives `forum.example.org` nothing. The W3C's model has a grant scoped in the same way, "usually per-origin",[13] and Chrome's makers write that, by default, "all web permissions are bound to an origin".[3] This is narrower than the site button's switch for blocking, which is for the whole site name ([its rule SW1](site-button.md#71-the-rules)); the switch takes protection away from a site the person is looking at, and an allowance hands something of the person's to whoever controls that host, so the narrower reach is the safer one (a judgement).

**PA3. Block.** The host may not have this, now or on later visits, in any tab or window of the same sort (PA9), until the person removes the answer. The page is told that it was refused. A later request from that host for that kind is refused without a question (PA6). It is written to the profile.

**PA4. Allow this time.** The host may have this in the tab in which the answer was given, and nowhere else. It ends, whichever comes first, when:

- the tab is closed;
- the tab shows a page of another host, even if the person then comes back;
- the browser is closed (tabs that are brought back at the next start come back without it);
- the person presses "Stop" on the mark ([PI6](#72-the-rules)) or "Remove" in the panel ([PL3](#81-the-rules)).

A reload, or another page of the same host in the same tab, keeps it. Nothing is written to the computer: it lives in memory with its tab. The W3C's document on the location recommends such a lifetime, "a single session", and gives as examples of its end that "the end-user navigates away from the origin, or the relevant browser tab is closed".[14] There is no clock on it: Firefox removes its temporary permissions "after one hour or when the tab is closed",[9] and Chrome's one-time grant ends, among other things, when "16 hours have passed".[3] A clock is one more thing to explain, and the mark of section 7 shows a use for as long as it lasts; leaving it out is a judgement ([follow-up 10](#18-proposed-follow-ups)).

**PA5. Always allow.** The host may have this in every tab and window of the same sort, now and on later visits, until the person removes the answer or it is taken back after eight weeks without use ([section 6](#6-taking-back-what-is-not-used)). It is written to the profile. "Always" has three limits, which hold for "Allow this time" as well:

- **The camera and the microphone can be started only while the tab is in front.** A use that has begun may go on when the person goes to another tab, with the mark on the tab ([PI3](#72-the-rules)). Chrome's help says the same of sites that are allowed: they "can start to record when you're on the site", and not from another tab.[6]
- **The location is given only while the tab is in front,** which is the W3C's rule for it.[14]
- **Each read of the clipboard needs a click or key press on the page in the two seconds before it, and a read uses the click or key press up** ([PG9, PG10](#51-the-rules)). An allowance to read the clipboard is not an allowance to watch it.

**PA6. A blocked request is refused without a question, and the person can find out.** When a page asks for something that is blocked for its host, no question appears. If the request followed a click or key press on the page ([PG1, PG2](#51-the-rules)), a label appears beside the site button: "Location blocked". It stays for as long as that document is on screen, and pressing it opens the panel at the row where the answer can be removed. If no click came first, there is no label, so that a page cannot put words into the toolbar by asking; the row in the panel is there in both cases. The label is why a "Block" given by mistake can be mended: Chrome's makers write of people who block "reflexively or accidentally, unaware that this decision creates a permanent block that is difficult to reverse".[4] When a request asks for two kinds and one is blocked, the whole request is refused. A second label, "No place chosen", stands in the same place for a page that is allowed to know the location and was told that no position is available because no place is chosen ([rule LQ3 of the location](../location.md#61-with-the-usual-value)). It does not wait for a click, because the person has allowed that site, and a site that asks as it loads would otherwise fail with nothing to show for it; it stays for as long as that document is on screen, or until a place is chosen. Pressing it opens Settings at the place, in the tab of the page, and not the panel; Back shows the page again.

**PA7. Closing the question without an answer remembers nothing.** Escape with focus in the question, or a click anywhere outside it ([PK6, PK9](#112-focus)), closes it. The page is told that this one request was refused, and nothing is kept for later visits. So that a page cannot ask again and again, [PG6 and PG7](#51-the-rules) limit what it may do next. A way out that costs nothing is one of the oldest usability rules.[22]

**PA8. Where the answers are.** "Block" and "Always allow" given in an ordinary window are kept in the profile, with the other settings, as a list of hosts with a kind, an answer and, for "Always allow", the day it was last used ([PU5](#61-the-rules)) and, for the location, the source that the position came from when it was given, if that was the system's service (PQ2; the file says `"source": "system"`, and a line with none is for the place). The list of answers in Settings says "(with this computer's location service)" after such a line. The list is not sent to the makers or to anyone else, and no page can read it. It is a list of sites the person has answered, on the person's own computer, like history and bookmarks.

**PA9. Private windows have their own answers, and forget them.** A private window starts with no answers: what was answered in ordinary windows does not apply there, neither an allowance nor a block. If it did, a site could tell that the person in the private window is the one it knows, from the mere fact that it is already allowed or already blocked. An answer given in a private window holds in all private windows, is kept in memory only, and is forgotten when the last private window is closed. The question says so in one line: "In a private window, your answer is forgotten when the last private window is closed." Nothing is taken back there for lack of use (section 6), because nothing lasts that long.

**PA10. What the site can tell.** A site can ask the browser what the state of a kind is, without asking the person. It learns "granted", "denied" or "prompt" for its own host. It cannot tell "Allow this time" from "Always allow"; Chrome answers alike, its makers writing that the two "are indistinguishable".[3] After a quiet refusal (section 5) the state is still "prompt". The site never learns that a question was shown and closed, only that its request failed.

**PA11. An answer can be changed in two places:** the site button's panel, for the host on screen ([section 8](#8-in-the-site-buttons-panel)), and Settings, under Privacy and protection, for every host at once (#79). The W3C's document on the camera calls it important that "it is easy to find the list of granted permissions and revoke permissions that the user wishes to revoke".[15] Changing an answer does not reload the page ([PL3](#81-the-rules)).

**PA12. Clearing a site's data does not clear its answers.** "Clear this site's cookies and data" in the panel leaves them, as [rule SD2 of the site button](site-button.md#57-the-sites-data) already says: they are the person's records about the site, not the site's. The same holds for the deletion at close in Privacy first ([PM3](#92-the-rules)).

### 4.2 What each answer remembers

| Answer | For | Where it holds | Until | Written to the profile | What the site learns |
| --- | --- | --- | --- | --- | --- |
| Block | The host named, and the kind | Every tab and window of the same sort | The person removes it | Yes; in a private window, no | Its request is refused, now and later |
| Allow this time | The host named, and the kind | The tab in which it was given | The tab is closed or shows another host; the browser is closed; "Stop"; "Remove" | No | It is allowed; it cannot tell this from "Always allow" |
| Always allow | The host named, and the kind | Every tab and window of the same sort | The person removes it, or eight weeks pass without use | Yes; in a private window, no | It is allowed |
| None: Escape, or a click elsewhere | Nothing | | | No: only a count in memory (PG6, PG7) | This one request is refused |

"Of the same sort" means ordinary windows, or private windows (PA9).

### 4.3 Worked examples

From the model. One site, `example.org`, asks for the location in several tabs, over a few days. The last column is what the panel of that tab shows for the location afterwards ([section 8](#8-in-the-site-buttons-panel)); "no row" means the panel has nothing to say about it.

| # | What happens | Result | The row for the location in that tab's panel |
| --- | --- | --- | --- |
| 1 | Tab 1 shows `example.org`. The person clicks "Find a shop near me", and the page asks | The question is shown | no row |
| 2 | The person chooses "Allow this time" | Allowed, in tab 1 | allowed this time, in this tab [Remove] |
| 3 | Ten minutes later the page asks again, with no click | Allowed without a question | allowed this time, in this tab [Remove] |
| 4 | Tab 2 opens the same site. A click, and the page asks | The question is shown | no row |
| 5 | The person presses F6 and then Escape | Closed without an answer | asked, not answered [Show the question] |
| 6 | A click in tab 2, and the page asks again | Refused quietly: this page's question was already closed without an answer | asked, not answered [Show the question] |
| 7 | Tab 1 is reloaded, and the page asks with no click | Allowed without a question | allowed this time, in this tab [Remove] |
| 8 | Tab 1 goes to `example.net` and comes back to `example.org`. A click, and the page asks | The question is shown | no row |
| 9 | The person chooses "Always allow" | Allowed, in every tab | always allowed [Remove] |
| 10 | Tab 2 is reloaded, and the page asks with no click | Allowed without a question | always allowed [Remove] |
| 11 | The browser is closed and started again. A tab opens `example.org`, and the page asks with no click | Allowed without a question | always allowed [Remove] |
| 12 | A private window opens `example.org`. The page asks with no click | Refused quietly: no click or key press on the page in the last 5 seconds | asked, not answered [Show the question] |
| 13 | A click in the private window, and the page asks | The question is shown | no row |
| 14 | The person chooses "Block" there | Blocked, in private windows | blocked [Remove] |
| 15 | In the ordinary window, the page asks with no click | Allowed without a question | always allowed [Remove] |
| 16 | The last private window is closed. A new one opens `example.org`; a click, and the page asks | The question is shown | no row |
| 17 | In the ordinary window, the person presses "Remove" in the panel | Forgotten | no row |
| 18 | The page asks with no click | Refused quietly: no click or key press on the page in the last 5 seconds | asked, not answered [Show the question] |
| 19 | A click, and the page asks | The question is shown | no row |
| 20 | The person chooses "Block" | Blocked, in every tab | blocked [Remove] |
| 21 | Next week the person clicks "Find a shop near me" again | Refused without a question: blocked. The label "Location blocked" stands beside the site button | blocked [Remove] |

Rows 3 and 7 are an allowance at work: no question, though nobody clicked. Row 4 shows that "Allow this time" is for one tab. Rows 5 and 6 are PG6. Row 8 is the end of PA4 that people will meet most: leaving the site, even for a moment, ends "this time". Rows 12 to 16 are PA9: the private window knows nothing of the "Always allow" of row 9, and its own "Block" neither reaches the ordinary window nor outlives the private one. Row 21 is PA6.

### 4.4 Beside the other browsers

| Question | What others do | Ours |
| --- | --- | --- |
| What does the short answer last? | Chrome: "only during your current visit".[2] Its makers give the detail: until the page is closed or left, or 16 hours have passed, or the page "has been in the background for at least 5 minutes", with an exception for a camera or microphone that is in use.[3] Firefox: an hour, or until the tab is closed.[9] Mozilla's WebRTC blog describes the short grant as one "which the browser forgets once the user closes the page".[8] Brave says that it offers lifetimes, where Safari and Firefox give "either permanent access, page-length access, or no access".[11] | Until the tab is closed or leaves the host; no clock (PA4). |
| Is the short answer the one a person gets without doing anything more? | In Firefox it is: a temporary permission is what "Allow" gives unless a box is ticked.[9][10] Brave's list starts on its shortest entry (seen). | No answer is chosen in advance. The short one stands before the long one ([PQ11](#32-the-rules)). |
| Does a refusal last? | Chrome: "Never allow".[2] Firefox remembers the choice when the box "Remember this decision" is ticked, and its panel of permissions has a state "Blocked Temporarily" beside "Blocked".[10] Safari's settings have Ask, Deny and Allow for each site.[12] | "Block" lasts; closing without an answer does not (PA3, PA7). |
| Why offer a short answer at all? | Chrome's makers: their research "has shown that users often are not ready to make a persistent decision for website permissions".[3] | The same reason; and the short answer writes nothing to the computer. |

## 5. A click or a key press first

### 5.1 The rules

**PG1. What counts.** A press of a mouse button on the page, a touch on the page, or a press of a key while the page has focus, in this tab. Not Escape, not a key that the browser keeps for itself (Ctrl+T, F6 and the like), not Shift, Ctrl or Alt pressed with nothing else, and not moving the pointer, scrolling or resting on something: none of these shows that the person meant to do something with the page. The HTML Standard names the same events for the same purpose, and makes the same exception for Escape and for the keys a browser reserves;[16] leaving out a key such as Shift or Ctrl pressed alone is this document's addition. A click or key press in a frame counts for the tab.

**PG2. For five seconds.** A page may ask within five seconds of such a press. The HTML Standard leaves the length to the browser and expects "at most a few seconds, so that the user can possibly perceive the link between an interaction with the page and the page calling the activation-gated API".[16] Five seconds is the value the engine has for its own use of the same idea (`dom_transient_activation_duration_ms` in `components/config/prefs.rs`), and using one number for both is the reason for choosing it; it is a judgement. A page that needs longer, because it first fetches something, can ask the person to press its button again.

**PG3. A request without a click or key press is refused quietly.** No question appears. Nothing is remembered: the state of the kind stays what it was, and the page may ask again when the person has acted on it. The page is told only that this request failed. So that the person can find out why something on the page did not work, the panel has a row for it, "asked, not answered", with a button that shows the question ([PL4](#81-the-rules)). Nothing marks the site button: a page must not be able to draw attention to itself by asking ([rule SB12 of the site button](site-button.md#32-the-rules)). Mozilla's rule for notifications works alike: a prompt without interaction shows "a small icon in the url bar" from which the person can still answer.[7]

**PG4. The tab has to be in front.** A page in a tab behind another cannot open a question; its request is refused quietly, as in PG3.

**PG5. The window keeps the time itself.** The window is what passes clicks and key presses on to the page, so it knows when the last one was, for each tab. It does not depend on the page's own account of whether the person acted.

**PG6. One question for each kind in each document.** When a question has been closed without an answer, the same document cannot bring it up again; a further request for that kind is refused quietly. A new document, by a reload or a link, may ask again after a new click or key press.

**PG7. Three closings, and the host stops being able to ask for that kind until the browser is closed.** The count is kept in memory, for the host and the kind; it is not written to the profile, because closing a question is not an answer and should leave no record of the site. After the third, requests for that kind from that host are refused quietly, in every tab of the same sort, until the browser is closed, or until the person answers from the panel. Chrome does more: after three dismissals it stops a site from asking for "one week".[4] Being asked again and again for something one has declined is a named deceptive pattern, nagging.[23] Three is Chrome's number; that the count ends with the browser is a judgement.

**PG8. "Show the question" in the panel needs no click on the page.** The press on that button is the person's own request ([PL4](#81-the-rules)).

**PG9. The rule is for asking, and for one use.** A question needs a click or key press, for every kind. A use that is already allowed does not, with two exceptions: a read of the clipboard always does ([PA5](#41-the-rules)), and so does starting again after "Stop" ([PI6](#72-the-rules)).

**PG10. A read of the clipboard needs a fresher click, and uses it up.** For the kinds that ask a question the click or key press counts for five seconds (PG2). A read of the clipboard is made in the handler of the click that causes it, or soon after, so the click counts for **two seconds** only, and **a read uses it up**: a second read needs a second click or key press, and a page that reads from a timer four seconds after a click is refused, as one that reads twice from one click is, in both cases with no question (the label says why, PA6). A read that is refused for another reason (blocked, or not secure) does not use the click up. This is the HTML Standard's transient activation as the standard has it, which is consumed by use and leaves its length to the browser (the length is a judgement, as PG2's is). The first process holds a content process to the same two seconds and the same use for a read that a page makes (`READ_WINDOW`, [the broker note](../process-broker.md), check 5), so that a content process that has been taken over cannot read with a click that the window would not have counted. In `preck/shell` the length is `CLIPBOARD_GESTURE_MS` in `permission/world.rs`.

### 5.2 Worked requests

From the model. Each row starts from a new profile, with one tab in front showing the page.

| # | What happens | What the person sees | Why |
| --- | --- | --- | --- |
| 1 | The person clicks a button on the page. One second later the page asks for the location | The question "Use your location?", naming `example.org` | The question is shown |
| 2 | The page asks for the location while it is loading. Nobody has clicked | No question. A row in the panel: "asked, not answered" | Refused quietly: no click or key press on the page in the last 5 seconds |
| 3 | The person clicks. Six seconds later the page asks to show notifications | No question. A row in the panel: "asked, not answered" | Refused quietly: no click or key press on the page in the last 5 seconds |
| 4 | The person presses a key in a field of the page. Two seconds later the page asks for the microphone | The question "Use your microphone?", naming `example.org` | The question is shown |
| 5 | The person clicks, and at once goes to another tab. The page, now behind, asks for the location | No question. A row in the panel: "asked, not answered" | Refused quietly: the tab is not in front |
| 6 | The person clicks "Join". The page asks for the camera and the microphone in one request | The question "Use your camera and microphone?", naming `meet.example.net` | The question is shown |
| 7 | A question for the location is open. The page also asks to show notifications | The first question stays; the second waits behind it | Waits: another question is open in this tab |
| 8 | A page loaded without encryption (`http://example.com/login`) asks for the location after a click | No question | Refused without a question: the connection is not secure |
| 9 | A page from this computer (`http://localhost:3000/`) asks for the camera after a click | The question "Use your camera?", naming `localhost:3000` | The question is shown |
| 10 | A file on this computer asks for the microphone after a click | No question | Refused without a question: the page is not from a site |
| 11 | A map from `maps.example.net`, shown inside a page of `example.org` that passes the location on to it, asks after a click on the map | The question "Use your location?", naming `example.org` | The question is shown |
| 12 | The question about notifications was closed without an answer on 3 visits to the page today. On the fourth, after a click, the page asks again | No question. A row in the panel: "asked, not answered" | Refused quietly: closed without an answer 3 times since the browser was started |
| 13 | The camera is always allowed. The page tries to start it while its tab is behind another | No question | Refused this once: a page can start only while its tab is in front |
| 14 | Reading the clipboard is always allowed. A minute after the last click, the page reads it | No question | Refused this once: a read needs a click or key press in the last 2 seconds that no earlier read used, also when it is allowed |
| 15 | The person clicks "Paste" on the page, and the page reads the clipboard | No question. It is allowed | Allowed without a question |
| 16 | The camera is always allowed and in use. The person presses "Stop". Two seconds later the page starts it again | No question | Refused this once: stopped by the person, and no click or key press since |
| 17 | The person clicks "Turn camera on" on the page | No question. It is allowed | Allowed without a question |
| 18 | The page asks for something this browser does not offer (MIDI devices) | No question | Refused without a question: not offered |

Row 11 is PQ7: the map is from another host, and the question names the page the person sees in the address field. Rows 13, 14 and 16 are the three limits on an allowance (PA5, PG9, PG10).

### 5.3 Why, and what it costs

Mozilla measured what happens without such a rule: "about 99% of notification prompts go unaccepted, with 48% being actively denied by the user", and prompts that followed an interaction did "significantly better".[7] It then required that "the user will have to perform a tap, click, or press a key" before a site can ask for notifications.[7] Chrome went another way for the same problem and moved people who keep refusing to a quieter question.[27] The UX direction takes Mozilla's rule and applies it to every kind.

The cost is real for one kind of page: the one that asks for the location as it loads, to show the nearest shop. With this rule it gets no answer, shows what it shows to a person who has refused, and the person has to find the page's own "use my location" button, or the row in the panel. Whether people find either is a question for #81. For the camera and the microphone the rule is stricter than the web requires: Mozilla's WebRTC blog notes that the call that starts them "doesn’t require transient activation. This means open tabs might turn on the camera or microphone at any time."[8] Here a page that has no allowance cannot bring up the question without a click, and a page that has one can start only in front (PA5).

## 6. Taking back what is not used

### 6.1 The rules

**PU1. Only "Always allow" is taken back.** "Allow this time" ends by itself (PA4). "Block" is never taken back: it protects, and a block that lapsed would bring back a question the person has already refused.

**PU2. After eight weeks without use.** An "Always allow" whose last use is 56 days ago or more is removed. The state of the kind for that host is then what it was before the person answered: the site has to ask. Chrome removes permissions too; its help says it does so "from sites you haven't used recently",[2] and an announcement of December 2023 speaks of sites that were not visited "in a long time".[5] Neither page gives a number. Eight weeks is a judgement: long enough that a thing used once a month stays, short enough that a site tried once does not keep a camera for a year.

**PU3. "Used" means used, not visited.** For the camera, the microphone, the location and the clipboard, the day of last use is the last day on which a page of that host was given pictures, sound, a position or the clipboard's text. Visiting the site without using the thing does not count. Chrome's pages speak of sites not used or not visited;[2][5] this rule is stricter, and follows the words of the UX direction, "an allowance not used". For notifications a page being open counts as use: whether a notification comes is up to the site, and an allowance that vanished while the person still visits would show only as a reminder that never came. An allowance for notifications is therefore taken back when no page of the host has been in front for eight weeks.

**PU4. When it is done.** At every start of the browser, before any page is loaded, and once a day while it runs. It needs no network.

**PU5. What is kept for it.** For each "Always allow": the day of last use. A day, not a time. It is in the profile with the answer, goes when the answer goes, and is sent nowhere.

**PU6. It is done quietly, and it is not hidden.** Nothing is shown when an allowance is taken back: it is not one of the times the browser speaks first ([section 5.12 of the UX direction](../ux-direction.md#512-updates-and-attention)). The person learns of it in two places. The panel's row for that kind reads "taken back after 8 weeks without use", with "Show the question", until the person answers again. And the next question for that host and kind has one more line: "You allowed this before. It was taken back after 8 weeks without use." Showing what the system did is the first rule on Nielsen's list.[22] The note that something was taken back is kept in the profile with the answers, and goes when the person answers or removes the row.

**PU7. Time is the calendar's.** Days on which the browser was not started count. A person who comes back after three months finds their allowances taken back and is asked again; that is the safe side.

**PU8. Private windows:** nothing to take back (PA9).

**PU9. The length can be changed** in Settings, under Privacy and protection: 4, 8 or 26 weeks. There is no "never": the UX direction's rule is that an unused allowance is taken back. Which lengths are offered is a judgement, and the setting is #79's to draw.

### 6.2 Worked examples

From the model, for `meet.example.net` and `mail.example.org`. Every allowance is given on 10 December 2026.

| # | What was answered, and what happened since | On | Then |
| --- | --- | --- | --- |
| 1 | "Always allow" for the camera on 10 December 2026, used that day and not since | 3 February 2027 | Still allowed |
| 2 | The same, one day later | 4 February 2027 | Taken back |
| 3 | "Always allow" for the camera on 10 December 2026, used again on 20 January 2027 | 17 March 2027 | Taken back |
| 4 | "Always allow" for the camera on 10 December 2026. The site is visited every day, and the camera is never used | 4 February 2027 | Taken back |
| 5 | "Always allow" for notifications on 10 December 2026. A page of the site was last open on 1 January 2027 | 26 February 2027 | Taken back |
| 6 | "Block" for the location on 10 December 2026 | 10 December 2027 | Still blocked |
| 7 | "Always allow" for the microphone on 10 December 2026. The browser is not started for eleven weeks | 25 February 2027 | Taken back, at the start, before any page is loaded |
| 8 | After that, the person opens the site and clicks "Join" | 25 February 2027 | The question, with the line "You allowed this before. It was taken back after 8 weeks without use." Until then the panel's row reads "taken back after 8 weeks without use" |

Rows 1 and 2 are the day on which it happens. Row 4 is PU3: a daily visit does not keep the camera. Row 5 is the exception for notifications. Row 8 is PU6.

## 7. While the camera, the microphone or the location is in use

### 7.1 What it looks like

```text
 nothing in use              (S) 11  example.org/guide/start                       * |
 camera in use               (S) 11  Camera in use [Stop]  example.org/guide/star… * |
 camera and microphone       (S)  Camera and microphone in use [Stop]  meet.examp… * |
 the row of tabs             [ (o) Blue room      x ][ Example Domain   x ][ + ]
```

`(o)` on the tab is the tab's mark (PI3), `*` is the bookmark star at the right end of the address field, and `[Stop]` is a button. This drawing is made by hand, to show the places; the rows of [section 7.3](#73-worked-examples) are the model's. The number 11 is made up. The address is cut by the address field's own rule ([D12](address-field.md#32-the-rules)), which keeps the site name in view.

### 7.2 The rules

**PI1. What "in use" means.** The camera or the microphone is in use from the moment the browser begins to take pictures or sound from it for a page of this tab, until it stops. The location is in use while a page of this tab has asked to be told of every change of position, and for three seconds after each single position it is given (PI5). A frame inside the page counts for the tab. An allowance that is not being used at the moment is not "in use": the panel shows it as a row, and the mark is for what is happening now.

**PI2. The mark is words beside the site button, and a button.** While something is in use in the tab in front, the words "Camera in use", "Microphone in use" or "Location in use" stand to the right of the site button, followed by a button, "Stop". For two or three things the words are joined: "Camera and microphone in use", "Camera, microphone and location in use". The W3C's document on the camera and the microphone requires that the browser "MUST indicate to the user" when a device goes live or stops, and encourages "ongoing indication" of it;[15] this mark is that indication, and the location is given the same.

**PI3. The tab carries the mark too.** A tab whose page is using something shows a mark in the row of tabs, whether or not it is in front, and its name for assistive tools ends with what is in use: "Blue room, camera and microphone in use". Without it a page could listen from a tab the person is not looking at with nothing on screen to say so. Chrome puts an indicator on the tab for things that go on when a tab is not in front.[3] How the mark is drawn belongs with the row of tabs, which is not specified yet ([follow-up 7](#18-proposed-follow-ups)); what is fixed here is that it differs from the tab's other parts by its shape and not by colour alone,[1] that it is not dropped while the tab is in the row, however narrow the tab, and that the tab's name says it.

**PI4. The mark comes first.** The mark is drawn in the same frame in which the browser starts the device, and no picture, sound or position reaches the page before it. The window is what starts the device ([section 15](#15-what-this-needs-from-the-browsers-engine-and-the-window)), so it can keep this order.

**PI5. The mark stays for at least three seconds,** however short the use. A page that takes one picture, or asks once for the position, still leaves the words on screen long enough to be seen. The W3C's document asks that such a change "remain observable" and gives the length: "This SHOULD be at least 3 seconds."[15]

**PI6. "Stop" ends it with one press.** Pressing "Stop":

- ends every use in that tab at once: the page gets no more pictures, sound or positions, and the devices are released;
- ends an "Allow this time" for what was in use (PA4);
- leaves an "Always allow" remembered for later, but the page in this tab cannot start again until the person has clicked or pressed a key on the page after the "Stop" ([PG9](#51-the-rules)). Otherwise a page could turn the camera back on a moment after it was turned off.

It asks nothing first: stopping is the safe direction, and the page can be asked to start again. It does not reload the page and does not close the tab.

**PI7. It keeps still.** The mark does not blink, pulse or move, like everything about the site button ([its rule SB9](site-button.md#32-the-rules)).[1] A colour may be added to it, and nothing depends on the colour:[1] the words say it.

**PI8. When the address field is narrow.** Beside the site button there can be, in this order: the button's own number or its words "Not secure"; the mark with "Stop"; and one label, which is the question's ("Use your location?"), or else the one of PA6 ("Location blocked"), or else the one of rule LQ3 of [the location](../location.md#61-with-the-usual-value) ("No place chosen"): the question's comes first when more than one is true, then the one that says something is blocked, then the one that says no place is chosen. The address field never gives up the site name for them ([its rule D12](address-field.md#32-the-rules)). **As built** (issue #1188): in a window narrower than 640 logical pixels the whole of the label gives way to a picture of its kind (a place, a bell, a clipboard), with the words as its tooltip and, for a screen reader, as its name. The order below, with its short words, is not built. When there is not room for all:

1. the question's label goes first: the question itself is open below and says the same;
2. the label "Location blocked" becomes "Blocked";
3. the label "No place chosen" becomes "No place";
4. the mark's words become "In use".

"Stop" and the mark never go. What is in use is always given in full in the site button's description, in the tab's name and in the panel.

**PI9. The site button itself is not changed.** Its shape, its number and its words "Not secure" stay what [its specification](site-button.md#32-the-rules) makes them, as its rule SB13 asks. The mark is a control of its own beside it. One sentence is added to the end of the button's description for assistive tools, so that the state is heard in one place: "Camera in use." ([section 12](#12-what-a-screen-reader-is-given)).

**PI10. A use ends with its document.** When the document is replaced or the tab is closed, every use ends and the mark goes. A page that was left cannot go on listening.

**PI11. Notifications and the clipboard have no mark.** Neither is something that goes on: a notification is seen when it is shown, and a read of the clipboard needs the person's click each time (PA5).

**PI12. Where the mark cannot be seen.** When a page fills the whole screen the toolbar is hidden, and the mark with it; whoever specifies full screen has to keep a mark and a way to stop in view ([follow-up 8](#18-proposed-follow-ups)). When the browser's window is hidden behind another program, nothing of the browser is on screen; some systems then show a sign of their own, which was not looked at and is not relied on here.

### 7.3 Worked examples

From the model. What the site button itself shows (its shape, its number, "Not secure", and the first sentences of its description) was asked of the site button's model (deleted with issue #278; its tables are now unit tests of `preck/shell/src/site_button.rs`), so the two could not disagree. `(S)`, `(S/)` and `(!)` are that document's signs for blocking on, blocking off and not secure. The counts are made up.

| # | Page on screen | In use | Also | Room in the field | Beside the address | Description of the site button | Name of the tab |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `https://example.org/guide/start` |  |  | wide | `(S)  11` | Blocking is on. 11 requests blocked on this page. | Example Domain |
| 2 | `https://example.org/guide/start` | camera |  | wide | `(S)  11  Camera in use [Stop]` | Blocking is on. 11 requests blocked on this page. Camera in use. | Example Domain, camera in use |
| 3 | `https://meet.example.net/room/blue` | camera, microphone |  | wide | `(S)  Camera and microphone in use [Stop]` | Blocking is on. Camera and microphone in use. | Blue room, camera and microphone in use |
| 4 | `https://meet.example.net/room/blue` | camera, microphone, location |  | wide | `(S)  Camera, microphone and location in use [Stop]` | Blocking is on. Camera, microphone and location in use. | Blue room, camera, microphone and location in use |
| 5 | `https://example.org/guide/start` | location |  | wide | `(S)  11  Location in use [Stop]` | Blocking is on. 11 requests blocked on this page. Location in use. | Example Domain, location in use |
| 6 | `https://meet.example.net/room/blue` | camera | a question is open: Use your microphone? | wide | `(S)  Camera in use [Stop]  Use your microphone?` | Blocking is on. Camera in use. | Blue room, camera in use |
| 7 | `https://example.org/guide/start` |  | a question is open: Use your location? | wide | `(S)  11  Use your location?` | Blocking is on. 11 requests blocked on this page. | Example Domain |
| 8 | `https://example.org/guide/start` |  | a blocked request followed a click | wide | `(S)  11  Location blocked` | Blocking is on. 11 requests blocked on this page. Location blocked. | Example Domain |
| 9 | `http://localhost:3000/` | microphone |  | wide | `(!)  Not secure  Microphone in use [Stop]` | Not secure. The connection is not encrypted. This page comes from this computer. Blocking is on. Microphone in use. | Test page, microphone in use |
| 10 | `https://meet.example.net/room/blue` | camera |  | wide | `(S/)  Camera in use [Stop]` | Blocking is off for this site. Camera in use. | Blue room, camera in use |
| 11 | `https://meet.example.net/room/blue` | camera | a question is open: Use your microphone? | narrow | `(S)  Camera in use [Stop]` | Blocking is on. Camera in use. | Blue room, camera in use |
| 12 | `https://example.org/guide/start` |  | a blocked request followed a click | narrow | `(S)  11  Blocked` | Blocking is on. 11 requests blocked on this page. Location blocked. | Example Domain |
| 13 | `https://meet.example.net/room/blue` | camera, microphone |  | narrowest | `(S)  In use [Stop]` | Blocking is on. Camera and microphone in use. | Blue room, camera and microphone in use |

Row 9 is a page from this computer: it may ask (PQ7), and the words "Not secure" and the mark stand side by side. Rows 11 to 13 are PI8.

### 7.4 Beside the other browsers

| Question | What others do | Ours |
| --- | --- | --- |
| Is use shown on the tab? | Chrome: "Capabilities that continue to run when the tab is in the background have a tab strip indicator."[3] | Yes, for all three (PI3). |
| Is the location shown? | Chrome: "Geolocation has an address bar indicator, but no tab strip indicator.", because it pauses when the tab is not in front.[3] | Beside the site button, and on the tab like the others, so that there is one rule. |
| Can a site start recording from a tab that is not in front? | Chrome: no.[6] | No ([PA5](#41-the-rules)). |

Firefox and Brave were not seen with a camera or microphone in use, and their help pages were not read for this.

## 8. In the site button's panel

[Section 5.5 of the site button's specification](site-button.md#55-what-this-site-may-do) fixes a frame: a section headed "What this site may do", one row for each remembered answer with a "Remove" button, a row with "in use now" and "Stop" for something in use, and one line when nothing is remembered. It leaves to this document what can be remembered and for how long. This section fills the frame.

### 8.1 The rules

**PL1. One row for each kind about which there is something to say,** in a fixed order: the location, the camera, the microphone, notifications, the clipboard. A kind with nothing to say has no row. When no kind has a row, the section shows the site button's line, "Nothing beyond showing its pages. It has to ask first."

**PL2. A row has three parts:** what ("Use your location"), its state in words, and one button. The states and their buttons are in the table of 8.2. When several things are true of a kind, the row shows the first that applies of: in use now; the answer that is remembered; asked, not answered; taken back. **A line under the state, for the location only:** while the answer is "always allowed", "allowed this time, in this tab" or "in use now" and no place is chosen, the row has a line of its own under it, "No place chosen", with the button "Choose a place", which opens Settings at the place (rule LQ3 of [the location](../location.md#61-with-the-usual-value)). The row keeps its own state and its own button, so that the answer can still be removed. The line is not a state: it is true beside every state that allows. **A second line under the row of the location,** while the system's location service is the source and gave the page no position the last time it was asked (rule LS4 of [the location](../location.md#63-with-the-systems-service)): "Windows does not let this program use the location." with the button "Open Windows settings" if the system refused, or "{system} found no position." with no button if it found nothing; on Linux "{system}" is "This computer's location service" and there is no button. An allowing answer that was given under the other source of the position is not a state of the row (PQ2): the row is as for a site with no answer.

**PL3. "Remove" forgets the answer for this host and this kind.** It takes effect at once, in every tab, and the page is not reloaded. If the thing is in use, the use is stopped. After it the state is as if the person had never answered: the site has to ask, and may, after a click or key press. A label "Location blocked" beside the site button goes. "Remove" asks nothing first: it can only take away, and the site can ask again.

**PL4. "Asked, not answered" has a button, "Show the question".** The row appears when a request was refused quietly ([PG3, PG4, PG6, PG7](#51-the-rules)) or a question was closed without an answer, and stays while that document is on screen. "Show the question" closes the panel and opens the question ([PQ13](#32-the-rules)), with focus in it, since the person asked for it. If the person then allows, the answer is remembered as always; a page that has already been told its request failed may have to be asked again by the person, with the button on the page that needed it, or be reloaded. The panel does not reload it for them.

**PL5. The rows are those of the host on screen.** The panel is headed by the site name, and its switch for blocking is for the site name; the rows of this section are for the host, because answers are (PA2). On `www.example.org` the panel does not list what was answered for `meet.example.org`. Settings list every host (#79).

**PL6. A question takes the site button before the panel does,** as [rule SP9 of the site button](site-button.md#52-the-rules) says: while a question is open, pressing the site button moves focus into the question and does not open the panel. The mark's "Stop" does not need the panel, so a use can always be stopped.

**PL7. In a private window** the rows are those of the private windows' own answers (PA9).

### 8.2 The rows

| The row begins | State, in the row's words | Button | When |
| --- | --- | --- | --- |
| Use your location | in use now | Stop | The thing is in use in this tab (PI1). "Stop" is the "Stop" of the mark (PI6) |
| Use your camera | always allowed | Remove | "Always allow" is remembered for this host |
| Use your microphone | allowed this time, in this tab | Remove | "Allow this time" was given in this tab and has not ended |
| Show notifications | blocked | Remove | "Block" is remembered for this host |
| Read your clipboard | asked, not answered | Show the question | PL4 |
| (any of the five) | taken back after 8 weeks without use | Show the question | PU6 |
| Use your location, with a line under it: "Windows does not let this program use the location." | the state of the row above it | Open Windows settings | The system's service is the source and refused the page (rule LS4 of the location). On Linux the line is "This computer's location service does not let this program use the location." with no button; with no refusal and no position it is "{system} found no position." with no button |
| Use your location, with a line under it: "No place chosen" | the state of the row above it, one of: in use now, always allowed, allowed this time in this tab | Choose a place | No place is chosen (rule LQ3 of the location). The button opens Settings at the place; the row's own button is as above |

The first column lists the five beginnings; any row can be in any state, except that notifications and the clipboard are never "in use now" (PI11). The last column of [the table in section 4.3](#43-worked-examples) shows rows as they change.

The site button's specification drew one row as "Use your location", "until you close the tab", "Remove", and said that the permission in its drawing was made up to show the layout. The words for that state are now "allowed this time, in this tab", because the tab being closed is only one of the ways it ends (PA4); the change to that drawing is [follow-up 1](#18-proposed-follow-ups).

## 9. The two protection modes

The owner decided on 10 December 2026 that there are two protection modes, User-friendly and Privacy first, chosen by the person before first use ([decision 3 of the UX direction](../ux-direction.md#7-decisions-for-the-owner)). The ticket for this document asks how the modes change the defaults of permission questions.

### 9.1 The defaults, side by side

From the model, which takes the names of the modes from [the model of the first-run screen](../first-run/model/README.md) and fails if a row has two values.

| Default | What it decides | User-friendly | Privacy first |
| --- | --- | --- | --- |
| `permissions.location` | What a site that wants the location gets with no answer remembered | `ask` | `ask` |
| `permissions.camera` | The same, for the camera | `ask` | `ask` |
| `permissions.microphone` | The same, for the microphone | `ask` | `ask` |
| `permissions.notifications` | The same, for notifications | `ask` | `ask` |
| `permissions.clipboard_read` | The same, for reading the clipboard | `ask` | `ask` |
| `permissions.take_back_after_weeks` | How long an "Always allow" may go unused before it is taken back | `8` | `8` |
| The three answers | Which answers a question offers, and in which order | Block, Allow this time, Always allow | Block, Allow this time, Always allow |
| The answer that is chosen in advance | Which answer has focus or is marked when the question opens | none | none |
| A click or key press first | Whether a question needs one | always | always |
| The mark while something is in use | Whether it is shown | always | always |

### 9.2 The rules

**PM1. A mode changes no default of this document.** In both modes every site has to ask, the question has the same three answers with none chosen, a click or key press is needed, an unused allowance is taken back after the same eight weeks, and use is marked. There are three reasons.

- **The first-run screen's specification already says so.** By [its rule FP1](../first-run.md#73-the-rules) a mode gives four settings their values; by its rule FP2 everything else is the same in both; and the table of [its section 7.2](../first-run.md#72-the-same-in-both-modes), "The same in both modes", has the row "Answers to permission questions: as #76 specifies". A difference made here would be a fifth setting of the mode.
- **The screen on which the person chooses says what differs, sentence by sentence.** Each sentence there states a setting ([its rule FM5](../first-run.md#62-the-rules)). A difference that the screen does not state would be a thing done to the person because of a choice whose consequences they were told in full, and were not.
- **A question is itself the person's choice, each time.** A mode is a way to decide many things at once that nobody is asked about one by one: what happens to cookies, to data at close, to pages without encryption. A permission is asked about one by one already, and the careful answer, "Allow this time", is there in both modes for whoever wants it.

One difference could be defended, and is put to the owner with what it would cost ([section 17](#17-for-the-owner), note 1): a shorter time before an unused allowance is taken back in Privacy first.

**PM2. Where the modes' own four settings meet permissions.**

| Setting of the mode ([first-run, section 7.1](../first-run.md#71-what-each-mode-sets)) | What it means for permissions |
| --- | --- |
| `cookies.third_party` | Nothing. An allowance is for the page in the address field (PQ7), whatever a frame may store. PM4 is about the one request that would connect the two. |
| `site_data.clear_on_close` | PM3: in Privacy first, cookies and site data go at every close; answers to permission questions stay. |
| `connections.https_only` | In Privacy first a page without encryption is opened only after the person agrees. Having agreed does not make the connection secure: such a page cannot ask (PQ7), in either mode. |
| `fingerprinting.protection` | Nothing yet: there is no protection to turn on. When there is one, what a page can learn about cameras and microphones without asking belongs to it ([follow-up 11](#18-proposed-follow-ups)). |

**PM3. Answers are not deleted at close in Privacy first.** [Rule FC10 of the first-run screen](../first-run.md#81-the-rules) lists what the deletion at close removes and what it leaves, and "the answers to permission questions" are among what it leaves. This document agrees, for the reason that rule gives: they are the person's records, not the site's. A person in Privacy first who allowed a site the microphone "always" is signed out of that site at every close, and still not asked about the microphone again. What that leaves on the computer is the list of PA8, a list of hosts that the person answered about; like history, which Privacy first also keeps, it is there for the person and is sent nowhere. A person who wants no such list has "Allow this time", which writes nothing.

**PM4. An embedded site cannot ask for its own cookies, in either mode, in this version.** The first-run screen's specification asked whether it should be able to ([its follow-up 5](../first-run.md#17-proposed-follow-ups)), as a standard interface allows elsewhere. Not now, for two reasons. The engine has nothing of the kind: a search of `components/script` for "storage access", on the commit of section 15, found nothing. And in Privacy first the first-run screen says, in so many words, "A site shown inside another site cannot store cookies at all."; a question that let the person allow it would make that sentence untrue until it is reworded, and its words are that document's and the owner's ([section 17](#17-for-the-owner), note 6). If it is ever built, it is a kind of this component, with the page's host and the embedded host both named in the sentence.

## 10. Protected video, in phase 4

The roadmap places protected video in phase 4, on Windows through a part of the system, and commits to this: it "is off until the user agrees, runs in the media process, and can be reset and turned off".[^roadmap] The engine has none of it today: a search of `components/script/dom` for the interface that pages use for it found nothing. Until phase 4 a page that needs it gets the line of [section 5.14 of the UX direction](../ux-direction.md#514-saying-what-it-cannot-do), "This browser cannot play protected video yet.", and no question. What follows is the frame for phase 4, so that the component built now has room for it. The words in it are proposals for that phase.

[^roadmap]: [ROADMAP.md](../../../ROADMAP.md), "Protected video (phase 4)" and "Privacy commitments".

**PV1. The agreement is given through this component.** When a page first asks to play protected video and nothing is remembered for its host, the question appears, by all the rules of sections 3 to 5: label "Play protected video?", first line "example.org wants to play protected video.", the same three answers. The W3C's document on the interface says that where the part that decrypts cannot be made safe by the browser, the browser should "ensure that users are fully informed and/or give explicit consent".[24]

**PV2. The second line has to say what agreeing gives away, and it is not written yet.** It must state, truthfully and in one or two sentences, what the system's part does that the browser cannot look into, and whether the site is given something by which it can recognise this computer again. What that is depends on the part of Windows used and has to be found out in phase 4; until it is known the question must not ship ([PX5](#13-every-word)).

**PV3. An answer is for one host,** like every answer (PA2). Agreeing for one site does not agree for the next: each has to ask. The roadmap's "off until the user agrees" is carried out for each host by itself, which is what the W3C's document requires of consent to an identifier that could tell this computer from others: it "MUST be per origin".[24] Brave does it once for all sites: its component is "disabled in Brave by default", and choosing "Block" in its prompt keeps it disabled "until it’s changed in Settings".[25]

**PV4. It can be turned off and reset,** as the roadmap commits. In Settings (#79): one switch that turns protected video off for every site, after which no site can ask and pages get a line that says so; and "Reset", which forgets every answer of this kind and whatever the system's part has stored for sites. Firefox has such a switch: its help speaks of "the choice to globally opt out".[26]

**PV5. While protected video plays, the panel's row says "in use now".** There is no mark beside the site button: nothing of the person's is being recorded. Firefox tells the person when its part is at work: "you will be notified when a CDM is in use".[26]

**PV6. What the system's part stores for a site is site data.** It is cleared by "Clear this site's cookies and data" in the panel, and at close in Privacy first, like cookies; the W3C's document asks browsers to let people clear it "along with cookies".[24] The answer itself is not site data, and stays (PA12, PM3).

**PV7. Taking back applies:** an "Always allow" for protected video that has gone unused for eight weeks is taken back like any other (section 6).

## 11. Keyboard, pointer and focus

### 11.1 Keys

The whole table of commands and keys is #73's. These rows go into it. No key of its own is proposed for the question: F6 reaches it.

| Key | When | What it does |
| --- | --- | --- |
| F6 | A question is open, focus is in the page | Moves focus into the question, onto its sentence (PK3). |
| F6 | Focus is in the question | Moves on to the toolbar. The question stays open. |
| F6 | Focus is in the toolbar | Moves on to the page, as always. |
| Shift+F6 | Anywhere | The same round, the other way. |
| Enter, Space | Focus is on the site button, a question is open | Moves focus into the question ([rule SP9 of the site button](site-button.md#52-the-rules)). |
| Tab, Shift+Tab | In the question | To the next or the previous answer. After "Always allow" comes "Block" again. |
| Enter, Space | On an answer | Gives that answer (after the half second of [PQ10](#32-the-rules), for the two that allow). |
| Enter, Space | On the sentence | Nothing. |
| Escape | Focus is in the question | Closes the question without an answer ([PA7](#41-the-rules)). |
| Escape | Focus is in the page | Goes to the page, like any key. The question stays open. |
| Tab, Shift+Tab | In the toolbar | The order is: Back, Forward, Reload, the site button, "Stop" when there is a mark, the label "Location blocked" when there is one, the address field. So Shift+Tab from the address field reaches the site button in one press, as [its specification](site-button.md#91-keys) says, only when neither of the two is there; with one of them it takes two presses, and with both, three. |
| Ctrl+L, Alt+D | A question is open | Focus the address field, as always ([section 7.1 of the address field](address-field.md#71-keys)). The question stays open. |
| Enter, Space | On "Stop" | Stops (PI6). |
| Enter, Space | On the label "Location blocked" | Opens the panel, with focus on the row for that kind. |

### 11.2 Focus

**PK1. The question does not take focus when it opens.** Focus stays where it was, which is in the page: the person has just clicked or pressed a key there. A question that took focus would receive the next key the person was already about to press, and Enter or Space would then answer it; and a page could time its request to catch one. It would also move the person from what they were doing without their having asked: the W3C's guide says of messages that must not interrupt work that it is "crucial they do not affect keyboard focus".[19] The person is told that there is a question by the label beside the site button, by the question itself, and through a screen reader ([PS1](#12-what-a-screen-reader-is-given)).

**PK2. F6 goes round three places while a question is open:** the page, the question, the toolbar. Without a question F6 moves between the page and the toolbar ([section 5.11 of the UX direction](../ux-direction.md#511-keyboard-and-accessibility)); the question is put between them, so that from the page it is one key away. Pressing the site button, with the keyboard or the pointer, or clicking the label, also moves focus into the question (PL6).

**PK3. Focus lands on the sentence.** The sentence is not a control, but it can hold focus, and it is where a screen reader should start. From it no answer is one key press away: Enter and Space do nothing there. The W3C's guidance for a dialog whose content has to be read to be understood is to focus "a static element at the start of the content".[20] One press of Tab reaches "Block".

**PK4. Tab goes round the three answers in the order in which they stand,**[1] Block, Allow this time, Always allow, and round again. The sentence is not in the round. Tab does not leave the question; F6 and Escape do, each in one press, so there is no trap.[1]

**PK5. Nothing is answered by accident.** No answer is the default; no letter key answers; moving focus to an answer does not give it;[1] the question has no time limit; and the two answers that allow wait half a second ([PQ10](#32-the-rules)).

**PK6. Escape closes the question only when focus is in it.** With focus in the page, Escape is the page's: pages use it to close their own things, and a key that did two things at once would surprise. The UX direction says "Pressing Escape or clicking elsewhere means 'not now'"; this is that, made exact. With the pointer the question is closed by a click elsewhere (PK9).

**PK7. When the question closes, focus goes back to where it was before it went into the question,**[20] the page as a rule. If focus was never in the question, it does not move.

**PK8. Focus is always visible.**[1] The question covers a strip of the page under the toolbar, at the left. If the page's own focus is on something in that strip, it is hidden for as long as the question is open; WCAG 2.2 asks that the thing with focus is "not entirely hidden" by what the browser's author puts over it.[1] The question is small and at the edge, so this will be rare, and Escape or an answer uncovers it; it has not been measured ([follow-up 10](#18-proposed-follow-ups)).

**PK9. Pointer.** Every answer is at least 24 by 24 logical pixels, and preferably 32 high.[1] A click on an answer gives it, wherever focus is. A click anywhere outside the question closes it without an answer, and is passed on to what was clicked: the question was put there by the site, and a person who clicks on the page means to use the page. This differs from the site button's panel, where a click outside is not passed on ([its section 9.3](site-button.md#93-pointer)): that panel was opened by the person, and closing it is what the click is for. For the half second of PQ10 a click outside does not close the question, so that the second click of a double click does not take away a question that the first one brought up; the click still reaches the page.

**PK10. All of this rests on focus that the interface keeps for itself.** In the toolkit as published, only text fields can hold the keyboard; [the route for screen readers](../accessibility-route.md#52-what-iced-does-not-give-us) found this, and counts keyboard focus for every control as a piece of work that is owed with or without a screen reader. The sentence of PK3, which is not a control at all, needs the same piece, as the heading of the site button's panel does ([its rule SK8](site-button.md#92-focus)).

### 11.3 The question from the keyboard, worked

From the model. Each row starts with a question that has just appeared and focus in the page, except row 10, which starts in the address field. Steps are 0.7 seconds apart unless a time is given. The model fails if a run ends somewhere else than was meant, or if anything is remembered without a press on an answer.

| # | The person | Keys and clicks | The question | Remembered | Focus ends on | The page received |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Goes on typing in the page | h, e, Enter | still open | nothing | the page | h, e, Enter |
| 2 | Presses Escape while focus is in the page | Escape | still open | nothing | the page | Escape |
| 3 | Goes to the question with F6 and reads it | F6 | still open | nothing | question: the sentence | nothing |
| 4 | Blocks | F6, Tab, Enter | answered: Block | blocked | the page | nothing |
| 5 | Allows this time | F6, Tab, Tab, Space | answered: Allow this time | allowed this time | the page | nothing |
| 6 | Allows always, going backwards with Shift+Tab | F6, Shift+Tab, Enter | answered: Always allow | always allowed | the page | nothing |
| 7 | Goes round the three answers and back to the first | F6, Tab, Tab, Tab, Tab | still open | nothing | question: Block | nothing |
| 8 | Closes the question with Escape | F6, Escape | closed without an answer | nothing | the page | nothing |
| 9 | Passes through the question to the toolbar and back to the page | F6, F6, F6 | still open | nothing | the page | nothing |
| 10 | Comes from the address field: Shift+Tab to the site button, Enter, then blocks | Shift+Tab, Enter, Tab, Enter | answered: Block | blocked | the site button | nothing |
| 11 | Presses Enter on the sentence | F6, Enter | still open | nothing | question: the sentence | nothing |
| 12 | Double-clicks on the page as the question appears, with the pointer where "Allow this time" comes up | click: Allow this time (after 0.2 s) | still open; 1 click dropped | nothing | the page | nothing |
| 13 | Clicks "Allow this time" twice in quick succession, then once more after a pause | click: Allow this time (after 0.2 s), click: Allow this time (after 0.3 s), click: Allow this time (after 0.9 s) | answered: Allow this time; 2 clicks dropped | allowed this time | the page | nothing |
| 14 | Clicks "Block" a fifth of a second after the question appears | click: Block (after 0.2 s) | answered: Block | blocked | the page | nothing |
| 15 | Clicks on the page two seconds after the question appears | click: the page (after 2 s) | closed without an answer | nothing | the page | a click |
| 16 | Clicks on the page a fifth of a second after the question appears | click: the page (after 0.2 s) | still open | nothing | the page | a click |
| 17 | Clicks the label beside the site button, then presses Tab and Enter | click: the label, Tab, Enter | answered: Block | blocked | the page | nothing |

Rows 1 and 2 are PK1 and PK6: the person goes on typing, and the page gets every key. Rows 12 and 13 are PQ10. Rows 15 and 16 are PK9.

## 12. What a screen reader is given

Screen-reader support does not gate the first release ([decision 5 of the UX direction](../ux-direction.md#7-decisions-for-the-owner)), and the route by which the interface reaches a screen reader is [its own document](../accessibility-route.md). This section says what that route will need from this component. The types are named as the AccessKit library names them; each is in its list.[21] The examples are for `example.org` and `meet.example.net`.

| Part | Type | Name | Description |
| --- | --- | --- | --- |
| The question | `Dialog` | Use your location? | example.org wants to know your location. You can change your answer later, in Site information. |
| Its opening | `Alert` |  | example.org wants to know your location. Press F6 to answer. |
| The sentence, where focus lands | `Group` | example.org wants to know your location. |  |
| "Block" | `Button` | Block | Refuses this now and on later visits, until you change it. |
| "Allow this time" | `Button` | Allow this time | Allows this in this tab, until you close the tab or leave example.org. |
| "Always allow" | `Button` | Always allow | Allows this now and on later visits. It is taken back if it is not used for 8 weeks. |
| The label beside the site button | none of its own: it is part of the question |  |  |
| The mark | `Group` | Camera in use |  |
| "Stop" in the mark | `Button` | Stop: camera | Camera in use. |
| The label after a blocked request | `Button` | Location blocked | Opens Site information. |
| The label for a place that is not chosen (LQ3) | `Button` | No place chosen | Opens Settings at the place. |
| An answer given | `Status` |  | Allowed this time for example.org: Use your location. |
| A use beginning | `Status` |  | meet.example.net is using your camera and microphone. |
| A use ending | `Status` |  | meet.example.net has stopped using your camera and microphone. |
| After "Stop" | `Status` |  | Stopped for meet.example.net: camera and microphone. |
| A tab whose page is using something | `Tab` | Blue room, camera and microphone in use |  |

**PS1. The question is announced when it opens, and focus does not move.** An element of the type `Alert` says the sentence and how to reach the question: "example.org wants to know your location. Press F6 to answer." This is the first of two places where something a page caused is said aloud without the person asking; the other is PS5. [Rule SA7 of the site button](site-button.md#10-what-a-screen-reader-announces) keeps everything else that pages do silent. It is on the list of times the browser speaks first ([section 5.12 of the UX direction](../ux-direction.md#512-updates-and-attention)), and a person who cannot see the label has no other way to know that the page is waiting for them.

**PS2. The question** has the type `Dialog`, the label as its name, and the sentence and the last line as its description. It is not modal: the rest of the window stays reachable (PK2).

**PS3. Each answer's name is the word that is drawn,**[1] and its description says what it remembers: the three sentences of the table. They are also the answers' tooltips, so that a person who sees the screen can read them too. Nothing a person needs to decide is in text that Tab passes over: the sentence has focus first (PK3), and the rest is in descriptions.

**PS4. What the person did is confirmed without moving focus,** as elements of the type `Status`:[1] the answer given, a question closed without an answer ("Question closed for example.org. Nothing was remembered."), a question closed because the page was left, a use stopped.

**PS5. The beginning and the end of a use are said,** as `Status`: "meet.example.net is using your camera and microphone." and "meet.example.net has stopped using your camera and microphone." This is the second of the two exceptions to the site button's rule that what a page does is not announced (PS1 is the first): the W3C's document requires the browser to indicate the change,[15] and for a person who cannot see the mark, saying it is the indication. A beginning of the same kind is not said again within a minute, so that a page that asks for the position every few seconds does not talk without end; the minute is a judgement.

**PS6. The mark** is a `Group` named by its words, and its "Stop" is a `Button` named "Stop: camera", which begins with the word that is drawn.[1] The site button's own description gains one sentence at its end, "Camera in use." ([PI9](#72-the-rules)), and, after a blocked request, "Location blocked.", so that going to the site button tells everything about the page in one place.

**PS7. A tab's name** ends with what its page is using (PI3).

**PS8. Colour says nothing alone.**[1] The mark, the labels and the answers are words; text has a contrast of at least 4.5 to 1.[1] The question works in the system's high-contrast themes, at 200% text size and at 100%, 150% and 200% scaling: its text wraps, and the three answers go one under the other when they do not fit in a row, in the same order.

None of this has been heard through a screen reader, and whether one reads a description when focus arrives is not known; [the site button's specification](site-button.md#10-what-a-screen-reader-announces) has the same open point. If it does not, what each answer remembers has to be reached another way, and that is a thing to listen for in [the test by hand of the route for screen readers](../accessibility-route.md#8-what-a-person-has-to-try-by-hand). A panel that opens over the page without taking focus is also a thing its trial did not try.

## 13. Every word

**PX1. All of it is in the one text module** that [item 14 of section 8 of the UX direction](../ux-direction.md#8-what-the-minimal-window-of-55-should-already-respect) asks for, under the names below.

**PX2. English only** ([decision 7](../ux-direction.md#7-decisions-for-the-owner)). The sentences are built from whole strings with one place for the host, so that a translation can order the words as it needs.

**PX3. No name, and no mention of donations.** No string holds the name of a product, a project or a company ([decision 4](../ux-direction.md#7-decisions-for-the-owner) for the second). One exception, made with the system's location service as a choice (issue #376, [note 4 of section 9 of the location](../location.md#9-for-the-owner)): saying to whom something is sent needs the name of the system and of its maker. The second line of the question for the location with the system's service on Windows (`q_more_location_windows`) and the button "Open Windows settings" (`sys_open_settings`) name Windows, and the line also names Microsoft, as what Microsoft says it sends; no other string of this component does, and a test of the text module fails if one does. The words for Linux name neither.

**PX4. No string calls a site safe or trusted,** and none says that allowing is recommended, as [rule SC4 of the site button](site-button.md#41-the-rules) asks of the panel. The model checks every string.

**PX5. A word is shipped only when the browser does what it says.** "Stop" must stop; "Allow this time" must end when the tab is closed or leaves the host; "It is taken back if it is not used for 8 weeks" needs the taking back to exist; "Camera in use" must appear whenever the camera is in use and never when it is not. [Section 15](#15-what-this-needs-from-the-browsers-engine-and-the-window) lists what the engine cannot yet do. A kind whose words cannot yet be made true is not offered: its requests are refused without a question, which is what happens to every request today.

The words are proposals. The tone of voice is the owner's; a change of words must not change what a sentence states.

| Name | Text | Where |
| --- | --- | --- |
| `q_label_location` | Use your location? | The label beside the site button while the question is open, and the name of the question |
| `q_label_camera` | Use your camera? | The same, for the camera |
| `q_label_microphone` | Use your microphone? | The same, for the microphone |
| `q_label_camera_microphone` | Use your camera and microphone? | The same, when a page asks for both at once |
| `q_label_notifications` | Show notifications? | The same, for notifications |
| `q_label_clipboard` | Read your clipboard? | The same, for reading the clipboard |
| `q_sentence_location` | {host} wants to know your location. | The question, first line |
| `q_sentence_camera` | {host} wants to use your camera. | The question, first line |
| `q_sentence_microphone` | {host} wants to use your microphone. | The question, first line |
| `q_sentence_camera_microphone` | {host} wants to use your camera and microphone. | The question, first line |
| `q_sentence_notifications` | {host} wants to show you notifications. | The question, first line |
| `q_sentence_clipboard` | {host} wants to read your clipboard. | The question, first line |
| `q_more_notifications` | They can appear while you are looking at another tab. | The question, second line, for notifications only |
| `q_more_clipboard` | The clipboard holds what you last copied, in any program. | The question, second line, for the clipboard only |
| `q_more_location_place` | It will be told the place you chose: {place}. You can change the place in Settings. | The question, second line, for the location when a place is chosen (LQ1); {place} is the town as the list names it, or "latitude 61.498, longitude 23.761" |
| `q_more_location_none` | You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings. | The question, second line, for the location when no place is chosen (LQ2) |
| `q_more_location_windows` | Windows will be asked where this computer is. Microsoft says that while its location service is on, this computer sends location information, nearby Wi-Fi networks and your internet address to Microsoft. | The question, second line, for the location when the person chose the system's service, on Windows (rule LS2 of the location; the exception to PX3) |
| `q_more_location_linux` | This computer's location service will be asked where it is. It may ask services on the internet to do that; which ones is set on this computer. | The same on Linux |
| `sys_refused` | {system} does not let this program use the location. | The panel, under the row of the location, when the system refuses (rule LS4 of the location); {system} is "Windows" or "This computer's location service" |
| `sys_nothing` | {system} found no position. | The same, when the system's service is on and finds nothing |
| `sys_open_settings` | Open Windows settings | The button beside `sys_refused` on Windows; it opens Windows' settings at the page of the location |
| `q_taken_back` | You allowed this before. It was taken back after {weeks} weeks without use. | The question, when an earlier "Always allow" was taken back (PU6) |
| `q_private` | In a private window, your answer is forgotten when the last private window is closed. | The question, in a private window (PA9) |
| `q_change` | You can change your answer later, in Site information. | The question, last line |
| `answer_block` | Block | The question, first answer |
| `answer_once` | Allow this time | The question, second answer |
| `answer_always` | Always allow | The question, third answer |
| `tip_block` | Refuses this now and on later visits, until you change it. | Tooltip and description of "Block" |
| `tip_once` | Allows this in this tab, until you close the tab or leave {host}. | Tooltip and description of "Allow this time" |
| `tip_always` | Allows this now and on later visits. It is taken back if it is not used for {weeks} weeks. | Tooltip and description of "Always allow" |
| `mark_in_use` | {what} in use | The mark beside the site button (PI2); {what} is "Camera", "Microphone", "Location", or two or three of them joined |
| `mark_short` | In use | The mark, when the address field is too narrow for its words (PI8) |
| `stop` | Stop | The button of the mark, and of a row that is in use |
| `stop_name` | Stop: {what} | The name of that button for assistive tools |
| `blocked_label` | {what} blocked | The label beside the site button after a blocked request that followed a click or key press (PA6); {what} is "Location", "Camera", "Microphone", "Camera and microphone", "Notifications" or "Clipboard" |
| `blocked_short` | Blocked | That label, when the address field is narrow (PI8) |
| `no_place_label` | No place chosen | The label beside the site button for a page that was told that no place is chosen (PA6, LQ3), and the line under the row for the location in the panel (PL2); in Settings, where the place's name would stand |
| `no_place_short` | No place | That label, when the address field is narrow (PI8) |
| `no_place_button` | Choose a place | The button of the line under the row for the location (PL2); it opens Settings at the place |
| `row_location` | Use your location | The site button's panel, the row for the location |
| `row_camera` | Use your camera | The panel, the row for the camera |
| `row_microphone` | Use your microphone | The panel, the row for the microphone |
| `row_notifications` | Show notifications | The panel, the row for notifications |
| `row_clipboard` | Read your clipboard | The panel, the row for the clipboard |
| `state_always` | always allowed | A row, after "Always allow" |
| `state_once` | allowed this time, in this tab | A row, after "Allow this time" |
| `state_block` | blocked | A row, after "Block" |
| `state_in_use` | in use now | A row, while the thing is in use |
| `state_asked` | asked, not answered | A row, when the page asked and no question was answered (PL4) |
| `state_taken_back` | taken back after {weeks} weeks without use | A row, after an allowance was taken back (PU6) |
| `btn_remove` | Remove | A row's button (the word is the site button's) |
| `btn_show` | Show the question | A row's button, on "asked, not answered" and "taken back" |
| `said_question` | {sentence} Press F6 to answer. | Said when the question opens (PS1) |
| `said_block` | Blocked for {host}: {row}. | Said after "Block" |
| `said_once` | Allowed this time for {host}: {row}. | Said after "Allow this time" |
| `said_always` | Always allowed for {host}: {row}. | Said after "Always allow" |
| `said_not_now` | Question closed for {host}. Nothing was remembered. | Said when the question is closed without an answer |
| `said_gone` | Question closed. The page changed. | Said when the question closes because the page was left |
| `n_from` | Notification from {host} | The first line of the card that shows a notification, and the name of the card (section 15.1) |
| `n_said` | {host} shows a notification: {title} | Said when the card appears |
| `n_close` | Close | The card's button |
| `n_close_name` | Close the notification from {host} | The name of that button for assistive tools |
| `n_waiting_one` | 1 more notification is waiting. | The card, when one other is kept |
| `n_waiting_many` | {count} more notifications are waiting. | The card, when more are kept |
| `said_start` | {host} is using your {what}. | Said when the camera, the microphone or the location comes into use (PS5) |
| `said_end` | {host} has stopped using your {what}. | Said when the page itself stops using it |
| `said_stopped` | Stopped for {host}: {what}. | Said after "Stop" |
| `tab_mark` | {title}, {mark} | The name of a tab whose page is using something (PI3) |

The braces mark a place for a value. Fifty-two strings.

## 14. Tests

### 14.1 PT1: the tables of this document as unit tests

Every row of the tables in [sections 4.3](#43-worked-examples) and [5.2](#52-worked-requests) is a test of the function that decides what happens to a request, fed the tabs, answers, clicks and clocks of its row. The rows of [section 6.2](#62-worked-examples) are tests of the taking back, with a calendar that the test sets. The rows of [section 7.3](#73-worked-examples) are tests of what stands beside the site button, and are run together with the tests of the site button's own table. The rows of [section 11.3](#113-the-question-from-the-keyboard-worked) are tests of the question's handling of keys and clicks, with a clock that the test sets. The tables of [sections 3.3](#33-the-kinds-and-their-words), [12](#12-what-a-screen-reader-is-given) and [13](#13-every-word) are tests of the text module. The tables are the test data; a row that the real code decides differently is a finding, and either the rule or the table is corrected in this document in the same pull request as the code.

### 14.2 PT2: a click or key press first, in the window

In the window's self-check, with a test page from the repository, served by the test's own server on `127.0.0.1`, that asks for the location when its script is told to, and writes into its title what answer it got.

| Do | Must hold |
| --- | --- |
| Load the page; tell it to ask, with no click | No question; the title says the request failed; the panel has the row "asked, not answered" (PG3) |
| Click on the page; tell it to ask one second later | The question, with the label beside the site button (PQ5) |
| Click on the page; wait six seconds; tell it to ask | No question (PG2) |
| With the question open, type into a field of the page | The field has the text; the question is still open (PK1) |
| Press F6, Tab, Enter | The title says the request was refused; the panel has the row "blocked" (PA3) |
| Reload; click; tell the page to ask | No question; the label "Location blocked" (PA6) |

### 14.3 PT3: what is remembered

With the same page, and a second copy of it on `127.0.0.2`, which is another host: after "Always allow" for the first, the second still gets a question (PA2). After closing the window and starting again with the same profile, the first is allowed without a question and the profile holds one answer (PA5, PA8). After "Allow this time" in one tab, a second tab with the same page gets a question, and after the first tab has shown the other host and come back, it gets one too (PA4). In a private window the first page gets a question although the profile holds its "Always allow"; after "Block" there, and after the private window is closed, the profile is as it was (PA9).

### 14.4 PT4: the half second

With the question open, a click on "Allow this time" sent 200 milliseconds after it appeared changes nothing; a second click a second later allows (PQ10). A click on "Block" sent 200 milliseconds after it appeared blocks.

### 14.5 PT5: the mark, and "Stop"

Needs a camera that the test supplies in place of a real one. The page asks for the camera and counts the pictures it is given. Must hold: at the moment the page has its first picture, the mark was already drawn (PI4); the tab's name ends with "camera in use"; after "Stop" the count no longer rises, the mark is gone after three seconds at most, and a request by the page to start again with no click fails (PI6); after a click on the page it starts. The same with a position in place of the camera, using the engine's test position (`dom_geolocation_test_position_enabled`).

### 14.6 PT6: taking back

With a profile that holds an "Always allow" whose day of last use the test writes as 56 days ago: at start the answer is gone before the first page is loaded, the panel's row reads "taken back after 8 weeks without use", and the question has the extra line (PU2, PU4, PU6). With 55 days, nothing changes. A "Block" of any age stays (PU1).

### 14.7 PT7: nothing is sent, and the page is not stopped

The method of [test T1 of the address field](address-field.md#91-t1-typing-with-default-settings-causes-no-network-request): the program is watched from outside while a question is opened, answered and its answer removed in the panel. The log must show no network connection that the test's page did not make (PQ13). While the question is open, a counter that the test page raises every 100 milliseconds must go on rising (PQ5).

### 14.8 PT8: alike

When a question opens, the three answers are drawn and their boxes compared: the same height, and widths that differ only by the length of their words. None has focus, and none is marked as the default in the tree of PT9 (PQ11).

### 14.9 PT9: names and types

Once the window builds the tree of [the route for screen readers](../accessibility-route.md): a test that reads the tree and compares the question, its answers, the mark, "Stop" and a tab's name with the table of section 12.

## 15. What this needs from the browser's engine and the window

The code was read on `dev` at commit `d3d51ca57b`, on 10 December 2026. It was read, not run, and only the files named were looked at, so "not found" means not found there.

| Needed for | What was found | What is missing |
| --- | --- | --- |
| Any question at all | `WebViewDelegate::request_permission` in `components/servo/webview_delegate.rs` hands the window a `PermissionRequest`, which it answers with `allow` or `deny`; a request that is dropped counts as denied. The window's delegate (`preck/shell/src/engine.rs`) does not take it up, so every request is refused today. The engine's settings `dom_permissions_enabled`, `dom_notification_enabled` and `dom_geolocation_enabled` are off by default (`components/config/prefs.rs`). | The window's side of all of this document. |
| PQ7: who is asking | The window is handed the tab and a `PermissionRequest`, which carries the kind (`feature`) and nothing more. `descriptor_permission_state` in `components/script/dom/permission/permissions.rs` refuses a document that is not a secure context, and one that the page did not pass the kind on to, before the window is asked. | The request does not say which document asked, or from which host. The window can name the tab's own page, which is what PQ7 wants, but cannot tell a request of the page from one of a frame. **Done (issue #332):** the engine hands over the origin of the document that asks and whether it is a frame (`PermissionRequest::source`, `PermissionSource` in `components/shared/embedder/lib.rs`). The question still names the page in the address field, as PQ7 says. **What was found was wrong in one place:** the engine does not refuse a frame that the page passed nothing on to. `Document::allowed_to_use_feature` in `components/script/dom/document/document.rs` returns true for every document, because the permissions policy is not built, so a frame of any host reaches the window. The window therefore refuses a frame of another host without a question, whatever the page passed on (`Held::ask`, `Outcome::FrameOfAnotherHost`), and a frame of the page's own origin asks in the page's name. A request of the page itself from a document that is no longer the one on screen is refused quietly, so that it is not put to the person under the name of the page that replaced it (`Outcome::NotThePage`). Passing a kind on to a frame of another host waits for the permissions policy. |
| PQ5: the page is not stopped | Two ways lead to the window. `request_permission_to_use_async` sends the message `RequestPermission` and goes on; the location uses it, and the screen's wake lock sends the same message itself (`components/script/dom/wakelock/wakelock.rs`). `request_permission_to_use` sends `PromptPermission` and waits for the answer with the page's scripts halted; notifications (`components/script/dom/serviceworker/notification.rs`, through `Permissions::permission_request`) and persistent storage use it. | Every kind by the way that does not wait. Until then a question for notifications would stop the page for as long as it is open. **Done (issue #332):** `request_permission_to_use` and `PromptPermission` are gone. Notifications, persistent storage and `navigator.permissions.request` ask by the way that does not wait (`request_permission_to_use_then`), and the page's scripts go on while a question is open; the page test raises a counter every 100 milliseconds and watches it rise. |
| PA3 to PA7, PL3: the window's memory is the only one | The engine keeps each answer by itself, for the document that asked (`permission_state_invocation_results` in `components/script/dom/globalscope/globalscope.rs`), and does not ask the window again while that document lives. | A way for the window to take an answer back from an open document ("Remove", "Stop", the end of "Allow this time"). And a third answer beside allow and deny: "not now", which the engine must not remember, for PG3 and PA7. Today a quiet refusal would stand as a refusal until the page is reloaded. **Done (issue #332):** `WebView::reset_permission(feature)` makes the page and its frames forget their answer for the kind ("Remove" calls it), and `PermissionRequest::not_now` refuses a request without the document remembering it (quiet refusals and a question closed without an answer use it). "Stop" waits for the mark of section 7. |
| PG1, PG2: a click or key press first | The engine knows whether a window has had a recent click or key press (`has_transient_activation` in `components/script/dom/window/window.rs`, with a length of 5000 milliseconds), and asks for a permission without looking at it. | Nothing, for the rule as written: the window keeps the time itself (PG5). The window passes the keyboard on to pages since issue #331, and a key press that counts (not Escape; not Shift, Ctrl or Alt on their own) is a click for the window's time ([docs/shell.md](../../shell.md#typing-into-a-page-issue-331)). |
| The location | `GeolocationDelegate` in `components/servo/geolocation_delegate.rs`: the window is asked for one position (`request_position`) and told when a page starts and stops watching (`start_watch`, `stop_watch`). The engine's own source of positions exists for Linux only (`geoclue.rs`); elsewhere it answers that none is available. The engine asks for permission by the way that does not wait, and gives positions to visible documents only. | **Done (issues #372 and #375):** the window answers for positions itself (`LocationGate` in `preck/shell/src/engine/location.rs`, installed for every page), with the place that the person chose and with nothing guessed, so the engine's own source is never reached; the question names the place (LQ1, LQ2) and the label and the row say when none is chosen (LQ3). Left: the system's service as a choice, on Windows and on Linux (item 6 and 7 of section 10 of [the location](../location.md#10-implementation-issues-to-file)). |
| The camera and the microphone | `GetUserMedia` in `components/script/dom/media/mediadevices.rs` makes the streams at once. It asks for no permission and tells the window nothing. | Everything: a request to the window before a device is opened; the window being the one that starts and stops the device (PI4, PI6); being told when a use ends. The roadmap places capture in phase 5. |
| Notifications | `Notification::requestPermission` asks, by the way that does not wait (issue #332). `WebViewDelegate::show_notification` hands the window a notification to show. | See PQ5. Showing a notification is [section 15.1](#151-showing-a-notification-issue-333), which the window does since issue #333. |
| The clipboard | `Clipboard::ReadText` in `components/script/dom/clipboard/clipboard.rs` has a note in place of the permission check and sends the read straight to `ClipboardDelegate::get_text`, which the window can replace. | The window can refuse or answer there, and so can ask its question there; it is not told which document reads. The window does not yet pass the clipboard on at all. **Done (issue #334):** a read names the reader (`ClipboardReader` in `components/shared/embedder/lib.rs`, `StringRequest::reader`): the person, by pasting in a field or by a paste event, or a page, with the document's origin and whether it is a frame. The window implements `ClipboardDelegate` (`ClipboardGate` in `preck/shell/src/engine.rs`): the person's paste is answered at once from the system's clipboard; a page's read goes through the same rules as a question for any kind (`Held::ask`, kind "clipboard", now in `OFFERED`): with no click or key press in the five seconds before, it is refused quietly, also when it is allowed (PA5); after one, the question of section 4.3 is asked, and "Block", Escape or a click elsewhere refuse it. A refused read rejects the page's promise with `NotAllowedError` (step 3.2.1 of the standard's `readText`), where before it was given an empty text. A page's write (`navigator.clipboard.writeText`) is refused with `NotAllowedError` unless the page has transient activation, a click or key press on it in the last five seconds (`Clipboard::WriteText`), as section 3.3 says; the engine does this itself, since a write asks no question. |
| PI3: a mark on the tab | The row of tabs holds one tab ([docs/shell.md](../../shell.md#what-is-there-and-what-is-not)). | The row of tabs. |
| PK1 to PK10: focus | [The route for screen readers](../accessibility-route.md#52-what-iced-does-not-give-us): in the toolkit as published, only the text field and the text editor can hold the keyboard. | Focus kept by the interface, for the answers, the sentence, "Stop" and the labels. |
| Section 10 | Not found. | Phase 4. |
| PM4 | Not found. | Not asked for. |

### 15.1 Showing a notification (issue #333)

Issue #333 is follow-up 9 of section 18, in part. The engine sends the window a notification (`WebViewDelegate::show_notification`) only for a page that was allowed to show notifications; a page that was refused is told so, and nothing is sent (`preck/shell/tests/notification_page.rs` shows both). The window shows it. What was decided, and why:

- **In the window, not in the system's notifications.** Windows' own notifications (toasts) were looked at for the Windows build and are not used, for four reasons. (1) A desktop program that was not installed by an installer cannot raise one without a registration: Microsoft's page for desktop programs says that "a shortcut to your app, with a System.AppUserModel.ID, must be installed to the Start screen" ([Quickstart: Sending a toast notification from the desktop](https://learn.microsoft.com/en-us/windows/win32/shell/quickstart-sending-desktop-toast), read on 13 December 2026), and that this is best done by the installer rather than by the program ([How to enable desktop toast notifications through an AppUserModelID](https://learn.microsoft.com/en-us/windows/win32/shell/enable-desktop-toast-with-appusermodelid), read on 13 December 2026). The Windows download is a folder that is unpacked and run, with no installer, so the program would have to write a shortcut into the person's Start menu by itself: a change to their computer that nobody asked for, and not something they could be left to do. (2) The newer way, the Windows App SDK, takes a library from Microsoft and a registration of its own when the program starts ([Quickstart: App notifications in the Windows App SDK](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/notifications/app-notifications/app-notifications-quickstart), read on 13 December 2026). (3) A toast is drawn and kept by Windows, outside the browser: it is named by the program and not by the site, and "Close" in the window cannot take it back. (4) The tree of the window that the Windows job reads ([docs/checks.md](../../checks.md)) says nothing about a toast, and the Linux job has no such notification at all, so neither could check what a person is shown. The cost of the choice is that a notification is seen only while the browser's window is on screen. The second line of the question, "They can appear while you are looking at another tab" ([`q_more_notifications`](#13-every-word)), stays true; a person who is in another program does not see one. A system notification, once the browser is installed by an installer, is a later decision. What Windows' own notifications would look like for this program was not tried: the choice rests on what each needs, as above.
- **Where.** A card over the lower right corner of the page, with a gap to the edges. It covers a small part of the page and stops nothing: a click outside it goes to the page, and a click inside it is the card's. It is not a window of its own. It does not take the keyboard when it appears, as the question does not (PK1).
- **What it says.** The first line is the window's own words, "Notification from {host}" ([`n_from`](#13-every-word)), and names the host that made it, as the question names it. The page's title is under it in bold, then its text. The page cannot write the first line, so a title that looks like a sentence of the window's is still under a line that says who sent it. The host is that of the page's origin, which the engine now says with the notification (`origin` in `embedder_traits::Notification`, filled in where the engine makes the notification), so a frame of another site that shows a notification is named by its own host and not by the tab's. A notification whose origin has no name (a sandboxed frame, a `data:` page) is not shown, because the card could not say who sent it. A notification with no title is not shown.
- **What of the page's words is used.** The title and the text, each as one line (line breaks and tabs become spaces, other control characters are left out), cut at 80 and 240 characters with "…", without the characters that change the direction of the text. The picture, the badge, the image, the actions, the sound and the vibration of a notification are not used. The window fetches nothing and sends nothing to show a card. The engine fetches the pictures that a page names before it hands the notification over, as it does for an image on the page; whether the content blocker sees those requests was not looked at.
- **How long.** Until the person closes it. A card that went by itself would be missed by a person who reads slowly or who is looking at the page (WCAG 2.2, success criterion 2.2.1). One card is shown at a time, the oldest first, with the line "{count} more notifications are waiting." when others are kept; "Close" shows the next. At most ten are kept, the one shown included: a page that makes more while none is closed has the later ones dropped, so that a page cannot fill the window. A notification with the tag and host of one that is kept takes its place where it stands.
- **How it is closed and reached.** "Close" is a button: a click, Enter or Space on it, or Escape when it has the keyboard. It stands after the line under the toolbar and before the page in the round of Tab. F6 goes from the page to it (after the question, if one is open) and from it to the toolbar, which is the order of PK2 with one stop more. Closing it gives the keyboard to the page if it was on the card.
- **What a click on a notification does.** Nothing beyond what a click inside the card does. The engine is not told that a notification was clicked or closed, so the page's `onclick` and `onclose` do not run; `onshow` and `onerror` do. A click does not take the person anywhere: the window has one tab, which is where the page was if it is still there.
- **How a screen reader meets it.** A dialog that is not modal, named "Notification from {host}" and described by the title and the text. An alert inside it says "{host} shows a notification: {title}" ([`n_said`](#13-every-word)) when it appears, and the keyboard does not move. The title and the text are text, and "Close" is a button named "Close the notification from {host}" ([`n_close_name`](#13-every-word)), a name that begins with the word that is drawn. The tree of the window is compared with `preck/shell/uia-expected-notification-tree.txt` in the Windows job.
- **Two changes in Servo's files,** both small, carried at every monthly merge, and not offered upstream. In `components/shared/embedder/lib.rs` the notification has a field `origin`, filled in by `components/script/dom/serviceworker/notification.rs` from the notification's own origin. And in that same file, `fetch_resources_and_show_when_ready` called `show` only when a fetch of a picture had finished, so a notification with a title and a text and no picture, icon, badge or action was never handed to the embedder; it now calls `show` at once when there is nothing to fetch. Before this change no page could have a notification shown, whatever the window did.
- **Not built: silencing one site from the card.** Follow-up 9 asks for it. The only way the window gives a site a remembered "Block" is one of the question's three answers, and it acts on a question that is open. A "Block" from the card needs the window to set an answer with no question open, and to take back (`Engine::reset_permission`, which issue #332 added) what the open document was told. That is the window's own work and a change to the rules of `permission/`, so it is not done here. Until then a person who wants no more from a site removes its allowance in the site button's panel ("Remove", rule PL3); the page has to ask again, and the person answers "Block".

## 16. Settings this specification needs

| Setting | Values | Default | Where a person changes it |
| --- | --- | --- | --- |
| `permissions.location`, `permissions.camera`, `permissions.microphone`, `permissions.notifications`, `permissions.clipboard_read` | `ask`, `block` | `ask`, in both protection modes | Settings, Privacy and protection, "permissions by kind" ([section 5.9 of the UX direction](../ux-direction.md#59-settings)). `block` means that no site can ask for that kind: requests are refused without a question, and answers that allow stay remembered and are not used |
| `permissions.take_back_after_weeks` | `4`, `8`, `26` | `8`, in both protection modes | The same place (PU9) |
| The answers | a list: host, kind, "always" or "block", for "always" the day of last use, and for the location the source that the answer was given under (`system`, or none for the place; PQ2, PA8) | empty | The question; the site button's panel; a list in Settings from which an answer can be removed |
| The notes of what was taken back | a list: host, kind, day | empty | Nowhere; an entry goes when the person answers again or removes the row |

The names are proposals for #79, which owns how settings are named and stored. There is no value "allow" for a kind: nothing is allowed for every site at once. There is no setting for the five seconds, the half second, the three closings or the three seconds of the mark.

## 17. For the owner

**No decision is needed for the component to be built.** Seven things are the owner's to know or to weigh.

1. **The protection modes change nothing here, and one difference is possible.** [Section 9](#9-the-two-protection-modes) gives the reasons for no difference. If the owner wants Privacy first to be stricter about permissions, the smallest honest way is a shorter time before an unused allowance is taken back: four weeks in Privacy first, eight in User-friendly. It would cost a fifth setting of the mode in the first-run screen's specification, a row in the comparison on that screen, and possibly a sentence in each description there; without those, the screen would no longer say everything that the choice changes. The recommendation is to leave the modes alike.
2. **The words are proposals.** Every sentence is in [section 13](#13-every-word). The three answers and the question for the location are the UX direction's.
3. **"Block" lasts from one click.** That is the UX direction's design, "Chrome's three in other words", and Chrome's own makers describe people who block by accident and cannot find the way back.[4] This document adds the label "Location blocked" and the row with "Remove" so that the way back is on screen when it is needed (PA6). The alternative is a "Block" that lasts only if the person asks for it to be remembered, which is what Firefox's box "Remember this decision" is for;[10] it would bring back questions that people have already refused.
4. **The numbers are judgements:** five seconds for a click to count (PG2), two seconds and one use for a read of the clipboard (PG10), half a second before an allowing answer acts (PQ10), three closings (PG7), eight weeks (PU2), three seconds for the mark (PI5, which is the W3C's figure).
5. **The location needs a source, and a sentence about it.** Settled by [the location](../location.md): the source is a place that the person chooses in Settings, from a list of towns in the build or as coordinates typed in, and finding it sends nothing from the computer. A site that is allowed is told that place, and nothing else; with none chosen, it is told that no position is available. The question says which (PQ4), so the question for the location is offered (PQ3), since issue #375. The system's own location service is a choice in Settings since issue #376, off until the person turns it on (items 6 and 7 of the section on implementation of the location document): the question then says, in the words of the system, that the system will be asked and, on Windows, what Microsoft says it sends (rule LS2 of the location; the exception to PX3 above), and an answer that allows holds only for the source it was given under (PQ2). The sentence for the privacy notice is in [the specification of own requests](../own-requests.md). Firefox's help, for comparison, says that it estimates the position from "your device’s IP address and nearby Wi-Fi networks", and that this is sent to a location service of Google's, "but only if you allow the request".[9]
6. **An embedded site asking for its own cookies** (PM4) is not offered. Offering it in Privacy first would change what that mode says of itself on the first-run screen, so it is the owner's to decide, not a detail of this component.
7. **What the question for protected video says** (PV2) has to be written in phase 4 from what the system's part really does, and may be for the lawyer as much as for this team, since it is the person's agreement to something the browser cannot inspect.

## 18. Proposed follow-ups

None has been filed.

1. **For #75, the site button:** the words of the rows ([section 8.2](#82-the-rows)) in place of the made-up row of its drawings; that the rows are for the host on screen and not for the site name (PL5), which its section 5.5 words as "for this site"; the mark and the two labels beside the button, with the order of PI8, as additions under its rule SB13; the sentence added to the button's description (PI9, PS6); the toolbar's order with "Stop" and the label in it ([section 11.1](#111-keys)).
2. **For #79, settings:** the settings of [section 16](#16-settings-this-specification-needs); the list of every answer for every host, with a way to remove one and to remove all; the length of PU9; for phase 4, the switch and "Reset" of PV4.
3. **For #73, commands and keys:** the rows of [section 11.1](#111-keys); F6 with a question between the page and the toolbar (PK2); whether "Stop" deserves a key of its own.
4. **For #77, the broken-site flow:** what a page that was refused quietly looks like to the person, and whether the report of a broken site should say that a question was refused; the line for protected video before phase 4.
5. **The engine:** the gaps of [section 15](#15-what-this-needs-from-the-browsers-engine-and-the-window), each as its own piece of work: which document asks; every kind by the way that does not wait; a "not now" that the engine does not remember, and a way to take an answer back from an open document; the camera and the microphone asked for and started through the window; the clipboard read with the document that reads; a source of positions on Windows.
6. **The window:** `request_permission` taken up; the time of the last click or key press kept for each tab (PG5); the answers in the profile (PA8).
7. **The row of tabs,** when it is specified: the mark of PI3, and its place in the tab's name.
8. **Full screen,** when it is specified: a mark and a way to stop that stay in view (PI12); and that a question cannot be answered by a page that has taken the screen.
9. **Showing a notification:** ~~where it appears, that it names its host~~ done in issue #333 ([section 15.1](#151-showing-a-notification-issue-333)): a card in the window, named by its host, closed by the person. Still open: what a click on it does, and how the person silences one site from the notification itself.
10. **For #81, the usability test:** its task "let a site use the location once" is this component. Also: whether people notice a question that does not take focus; whether they find the page's own button, or the row in the panel, after a quiet refusal (section 5.3); whether "Block" is understood as lasting; whether "Allow this time" ending on leaving the site surprises; whether the mark is noticed and "Stop" understood; whether a clock on "Allow this time" is missed (PA4); PK8.
11. **Fingerprinting:** what a page learns about cameras and microphones without asking, when the first protection exists (PM2).
12. **Choosing a device:** which camera and which microphone, when there is more than one.
13. **History:** whether "forget this site" in history also forgets the answers for its hosts. This document's answers are the person's records, like history; forgetting a site should forget both.
14. **For #72, the accessibility layer:** a panel that opens without taking focus and is announced as an alert (PS1), which its trial did not try; focus on a sentence (PK3).
15. **For #82, palette and sizes:** the mark and the labels in the script that checks contrast.
16. ~~**Delete the model** in `docs/design/ux/permission-prompts/model/` when the unit tests of section 14.1 exist.~~ Done in issue #322.

## 19. Assumptions and limits

- **Nothing here has been built, and nobody has used it.** The drawings of section 3.1 and the tables of sections 3.3, 3.4, 4.3, 5.2, 6.2, 7.3, 9.1, 11.3, 12 and 13 come from a model in another language than the browser's. Section 14.1 exists to catch the differences.
- **The browser can ask nothing today** (section 15). Two of the five kinds, the camera and the microphone, wait for capture, which the roadmap places in phase 5. The location is asked since issue #375, with the place that the person chose; the system's own source of positions is not a choice yet.
- **Judgements, not findings:** the numbers of note 4 in section 17; an answer for the host and not for the site name (PA2); no clock on "Allow this time" (PA4); that leaving the host ends it even if the person comes back (PA4); that private windows start with no answers (PA9); that the count of closings ends with the browser (PG7); "used" as used and not visited, and a page being open as use for notifications (PU3); the lengths offered (PU9); the mark for the location on the tab (PI3); that "Stop" asks nothing (PI6); the order in which labels give way (PI8); that the question does not take focus (PK1) and that a click elsewhere is passed on (PK9); once a minute (PS5); each line of section 3.4 that is not a question; the second lines for notifications and the clipboard.
- **What other browsers do** is taken from their makers' pages, read on 10 December 2026, and from the record of what was seen that day ([observations.md](observations.md)): one request for the location in Firefox and one in Brave, on Linux. No camera or microphone was used in any browser, no notification was allowed, and no clipboard was read. The browsers were not run again for this document. Seven sources are makers' statements that carry a date, and say what was measured, announced or true then: [7] is from November 2019, [27] from January 2020, [11] from July 2021, [3] was last updated in August 2023, [5] is from December 2023, [8] from June 2025 and [4] from January 2026. The help pages [2], [6], [9], [10], [12], [25] and [26] carry no date that was noted, and say what each maker's help said on the day they were read.
- **Mozilla's figures** in section 5.3 are its own, from its own studies of Firefox in 2019.[7] They are not a forecast for this browser.
- **Source [18] is a file of Firefox's code,** read as it stood on its main branch that day. It shows what the code says about which answers wait, not how long they wait or how Firefox behaves in every case.
- **Source [26] holds two sentences about whether Firefox fetches its part for protected video by default or on demand,** one for each of two versions of Firefox; neither is relied on here.
- **The engine's code was read, not run** (section 15), and only the files named.
- **What Windows itself shows** when the camera or the microphone is in use, and what it asks before a program may use them, was not looked at. Nothing here relies on it.
- **No user of a keyboard alone, of a screen reader, of a high-contrast theme or of large text has been asked.** The sentences in section 12 are what a screen reader is expected to be given. None was heard.
- **The made-up values** are the counts beside the site button, the titles of the tabs, and the dates of section 6.2.

## Sources

Each page was fetched on 10 December 2026. Under each is the wording this document relies on, copied from the page and compared with the page's text by a program before it was accepted. That check shows the words were on the page; whether they support what is said here is the author's reading. Source [21] is a list of names, and the lines under it are entries of that list.

<!-- sources: generated from the ledger -->

- [1] https://www.w3.org/TR/WCAG22 — W3C: Web Content Accessibility Guidelines (WCAG) 2.2
  - "Color is not used as the only visual means of conveying information"
  - "The visual presentation of text and images of text has a contrast ratio of at least 4.5:1"
  - "The size of the target for pointer inputs is at least 24 by 24 CSS pixels"
  - "All functionality of the content is operable through a keyboard interface without requiring specific timings for individual keystrokes"
  - "then focus can be moved away from that component using only a keyboard interface"
  - "focus in an order that preserves meaning and operability"
  - "Any keyboard operable user interface has a mode of operation where the keyboard focus indicator is visible."
  - "When a user interface component receives keyboard focus, the component is not entirely hidden due to author-created content."
  - "When any user interface component receives focus, it does not initiate a change of context."
  - "status messages can be programmatically determined through role or properties such that they can be presented to the user by assistive technologies without receiving focus."
  - "the name contains the text that is presented visually"
  - "For any moving, blinking or scrolling information that (1) starts automatically, (2)"
- [2] https://support.google.com/chrome/answer/114662?hl=en — Google Chrome Help: Change site settings permissions
  - "Allow this time: The site will be able to use the requested feature only during your current visit. However, the site will need to ask again on future visits."
  - "Allow while visiting the site: The site will be able to use the requested feature during your current visit as well as during future visits."
  - "Never allow: The site can't use the requested feature."
  - "To protect your data, Chrome removes permissions from sites you haven't used recently."
- [3] https://developer.chrome.com/blog/one-time-permissions — Chrome for Developers blog: One-time permissions in Chrome
  - "Clicking the x button: Temporary block."
  - "Chrome user research has shown that users often are not ready to make a persistent decision for website permissions"
  - "By default, all web permissions are bound to an origin"
  - "The page has been closed, was navigated away from, or was discarded. This includes closing Chrome."
  - "16 hours have passed since granting permission."
  - "an unexpired one-time permission and a persistent permission are indistinguishable"
  - "Capabilities that continue to run when the tab is in the background have a tab strip indicator."
  - "Geolocation has an address bar indicator, but no tab strip indicator."
  - "The page has been in the background for at least 5 minutes"
- [4] https://developer.chrome.com/blog/geolocation-html-element — Chrome for Developers blog: Introducing the <geolocation> HTML element
  - "user has dismissed the prompt three times, enforcing a temporary quiet block that initially lasts for one week"
  - "users may block it reflexively or accidentally, unaware that this decision creates a permanent block that is difficult to reverse"
- [5] https://blog.google/products-and-platforms/products/chrome/google-chrome-december-2023-update — Google blog: Google Chrome December update: new performance and security features (December 2023)
  - "We’re also extending Safety Check to revoke sites' permissions — like access to your location or microphone — if you haven't visited them in a long time."
- [6] https://support.google.com/chrome/answer/2693767?hl=en — Google Chrome Help: Use your camera and microphone in Chrome
  - "Allowed sites: Sites can start to record when you're on the site. If you're using a different Chrome tab or a different app, a site can't start recording."
- [7] https://blog.mozilla.org/futurereleases/2019/11/04/restricting-notification-permission-prompts-in-firefox — Mozilla Future Releases blog: Restricting Notification Permission Prompts in Firefox (4 November 2019)
  - "about 99% of notification prompts go unaccepted, with 48% being actively denied by the user"
  - "before a site can ask for notification permission, the user will have to perform a tap, click, or press a key"
  - "Prompts that are shown as a result of user interaction have significantly better interaction metrics."
  - "Prompts without interaction will only show a small icon in the url bar."
  - "the user still has the ability to override this automatic decision by clicking the small permission icon that appears in the address bar"
- [8] https://blog.mozilla.org/webrtc/one-time-permissions-are-here-to-stay — Mozilla, Advancing WebRTC blog: One-time permissions are here to stay! (11 June 2025)
  - "which the browser forgets once the user closes the page. This is the default in Firefox and Safari."
  - "doesn’t require transient activation. This means open tabs might turn on the camera or microphone at any time."
- [9] https://support.mozilla.org/en-US/kb/does-firefox-share-my-location-websites — Mozilla Support: Does Firefox share my location with websites?
  - "If you allow a website location access but you do not check the box, Firefox will allow that permission on a temporary basis."
  - "Temporary permissions are automatically removed either after one hour or when the tab is closed."
  - "Firefox uses information like your device’s IP address and nearby Wi-Fi networks to estimate your location."
  - "This information is sent to Google Location Services over a secure connection, but only if you allow the request."
- [10] https://support.mozilla.org/en-US/kb/how-manage-your-camera-and-microphone-permissions — Mozilla Support: How to manage your camera and microphone permissions with Firefox
  - "Select the Remember this decision checkbox if you want Firefox to remember your selections for this site so that they can be used by default in the future."
  - "to clear the status so that Firefox will ask again for permission when you next visit the site"
  - "Click the X next to Allowed, Allowed Temporarily, Blocked or Blocked Temporarily to clear the status"
- [11] https://brave.com/privacy-updates/8-grab-bag-2 — Brave: Grab bag 2: permission lifetimes, bounce tracking, and fingerprinting protections (21 July 2021)
  - "Brave users can now choose to give sites temporary access to permission-protected capabilities to better protect their privacy."
  - "Safari and Firefox allow users to give sites either permanent access, page-length access, or no access."
- [12] https://support.apple.com/guide/safari/websites-ibrwe2159f50/mac — Apple Support: Change Websites settings in Safari on Mac
  - "Ask: The site must ask if it can use the camera on your Mac."
  - "Deny: The site can’t use your camera."
  - "Allow: The site can always use your camera."
- [13] https://www.w3.org/TR/permissions — W3C: Permissions
  - "which is the duration for which a particular permission remains "granted""
  - "The permission key defines the scope of a permission grant, which is usually per-origin."
  - "Most powerful features grant permission to the top-level origin and delegate access to"
- [14] https://www.w3.org/TR/geolocation — W3C: Geolocation
  - "it is RECOMMENDED that a user agent prioritize restricting the permission lifetime to a single session"
  - "the end-user navigates away from the origin, or the relevant browser tab is closed"
  - "Position updates are exclusively for fully-active visible documents"
- [15] https://www.w3.org/TR/mediacapture-streams — W3C: Media Capture and Streams
  - "The User Agent MUST indicate to the user when the value of anyLive changes."
  - "This SHOULD be at least 3 seconds."
  - "The User Agent is encouraged to provide ongoing indication of the current state of anyLive"
  - "it is easy to find the list of granted permissions and revoke permissions that the user wishes to revoke"
  - "Any false-to-true transition indicated MUST remain observable for a"
- [16] https://html.spec.whatwg.org/multipage/interaction.html — WHATWG: HTML Standard, User interaction (user activation)
  - "The transient activation duration is expected be at most a few seconds, so that the user can possibly perceive the link between an interaction with the page and the page calling the activation-gated API."
  - "An activation triggering input event is any event whose isTrusted attribute is true and whose type is one of:"
  - "provided the key is neither the Esc key nor a shortcut key reserved by the user agent"
- [17] https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API — MDN: Clipboard API
  - "When reading from the clipboard, the specification requires that a user has recently interacted with the page (transient user activation)"
  - "it triggers a request to use permission clipboard-read"
  - "it triggers a user prompt in the form of an ephemeral context menu with a single "Paste" option"
  - "Writing requires transient activation."
  - "If the permission is granted, it persists, and further transient activation is not required."
- [18] https://raw.githubusercontent.com/mozilla-firefox/firefox/main/toolkit/modules/PopupNotifications.sys.mjs — GitHub: mozilla-firefox/firefox, toolkit/modules/PopupNotifications.sys.mjs on main (read 10 December 2026)
  - "this action skips the clickjacking security delay. Use only"
  - ""Cancel", "Don't Allow", "Block"). Never set this for actions"
  - "that grant a permission, install software, or otherwise"
  - "for actions whose semantics cannot harm the user (e.g."
- [19] https://www.w3.org/WAI/ARIA/apg/patterns/alert — W3C WAI-ARIA Authoring Practices Guide: Alert Pattern
  - "it is crucial they do not affect keyboard focus"
- [20] https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal — W3C WAI-ARIA Authoring Practices Guide: Dialog (Modal) Pattern
  - "to a static element at the start of the content and initially focus that element"
  - "it may be advisable to set focus on the least destructive action"
  - "When a dialog closes, focus returns to the element that invoked the dialog unless either:"
  - "Escape: Closes the dialog."
- [21] https://docs.rs/accesskit/latest/accesskit/enum.Role.html — docs.rs: accesskit 0.25.2, enum Role
  - "Dialog = 66,"
  - "Alert = 44,"
  - "Button = 18,"
  - "Group = 78,"
  - "Status = 116,"
  - "Tab = 120,"
- [22] https://www.nngroup.com/articles/ten-usability-heuristics — Nielsen Norman Group: 10 Usability Heuristics for User Interface Design
  - "The design should always keep users informed about what is going on, through appropriate feedback within a reasonable amount of time."
  - "They need a clearly marked "emergency exit" to leave the unwanted action without having to go through an extended process."
- [23] https://www.deceptive.design/types/nagging — Deceptive Patterns: Nagging
  - "The user tries to do something, but they are persistently interrupted by requests to do something else that may not be in their best interests."
- [24] https://www.w3.org/TR/encrypted-media-2 — W3C: Encrypted Media Extensions
  - "the user agent SHOULD ensure that users are fully informed and/or give explicit consent"
  - "Allow users to clear Persistent Data along with cookies"
  - "User agents MUST ensure that users are fully informed and/or give explicit consent"
  - "Such mechanisms MUST be per origin to avoid valid uses enabling subsequent"
- [25] https://support.brave.app/hc/en-us/articles/360023851591-How-do-I-view-DRM-protected-content — Brave Help Center: How do I view DRM protected content?
  - "Widevine is disabled in Brave by default and must be explicitly installed before it can be enabled."
  - "while selecting Block in the prompt will keep Widevine disabled until it’s changed in Settings"
- [26] https://support.mozilla.org/en-US/kb/enable-drm — Mozilla Support: Watch DRM content on Firefox
  - "you will be notified when a CDM is in use"
  - "You have the choice to globally opt out of HTML5 DRM playback."
- [27] https://blog.chromium.org/2020/01/introducing-quieter-permission-ui-for.html — Chromium Blog: Introducing quieter permission UI for notifications (7 January 2020)
  - "Users who repeatedly deny notifications across websites will be automatically enrolled in the quieter notifications UI."
- [28] https://www.w3.org/TR/secure-contexts — W3C: Secure Contexts
  - "notations 127.0.0.0/8 or ::1/128 [RFC4632], return "Potentially Trustworthy"."
  - "user agents MAY treat localhost names as having potentially trustworthy origins if and only if they also adhere to the"
- [29] https://www.rfc-editor.org/rfc/rfc6761.txt — RFC 6761: Special-Use Domain Names
  - "Domain Name Reservation Considerations for Example Domains"

<!-- sources: end -->
