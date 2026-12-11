<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# How a screen reader reaches the interface and the page on Windows

- **Status:** proposed; it becomes the route when its pull request is merged. The owner answered decisions 1 and 3 of [section 9](#9-decisions-for-the-owner) on 10 December 2026; decisions 2 and 4 are still open
- **Date:** 10 December 2026
- **Issue:** [#72](https://github.com/Preckster/project-sisu/issues/72)
- **Builds on:** [the UX direction](ux-direction.md), finding 1 in its section 9 and follow-up 1 in its section 10; the roadmap's [Architecture](../../ROADMAP.md#architecture) section

The roadmap builds the browser's interface in Iced. Iced tells the operating system nothing about what is in its window, so a screen reader finds a window with a title bar and nothing else. The UX direction rated this critical and asked for a trial before phase 2 builds on Iced. This document is the result of that trial: the routes that exist, a prototype of the one that works, what a Windows runner read out of it, what it would cost to build properly, and what nobody has checked yet.

**One thing was not done and cannot be done by this team: nobody listened to a screen reader.** The checks' Windows runner has no person and no speech. What was done instead is the step before speech: a small program of ours asked UI Automation, the interface through which NVDA and Narrator read applications,[1] what the window contains, and the answers are printed in full in [`accessibility-route/results/`](accessibility-route/results/). [Section 8](#8-what-a-person-has-to-try-by-hand) is the script for the person who can listen.

**What can be said of pages today.** The statement is the one of [section 8 of the study of what a page gives a screen reader](accessibility-page-content.md#8-how-honest-a-claim-can-be), word for word, as it is in the README and in [`shell.md`](../shell.md#what-a-screen-reader-is-given):

> With a preference switched on, the headings, links and named regions of a page are offered to assistive tools on Windows. The text of pages, lists, images, tables and forms are not yet. This comes from Servo's accessibility support, which is in development. Nobody has tested it with a screen reader.

**What was looked at.** Everything was read or run on 10 December 2026.

| | Version | Where |
| --- | --- | --- |
| This repository | branch `dev` at `028abe6` when the trial ran, and at `74dbe03` when this was finished; the engine is Servo at the baseline `5118b4a` (9 December 2026) | paths without a link are in this repository |
| Iced | 0.14.0, released 7 December 2025;[2] `master` at `2603a80` (9 December 2026), which calls itself 0.15.0-dev[3] | crates.io and GitHub |
| AccessKit | `accesskit` 0.25.2, `accesskit_windows` 0.35.2, `accesskit_consumer` 0.39.2 (all 25 October 2026): the versions in our `Cargo.lock` | crates.io |
| The fork of Iced that was tried | `plushie-iced` 0.8.4 (8 May 2026)[10] | crates.io |
| The Windows runner | GitHub's `windows-2022` image 20261129.381.1, Windows Server 2022 (10.0.20348) | [`results/environment.txt`](accessibility-route/results/environment.txt) |

## In brief

| Question | Answer |
| --- | --- |
| Is there a route? | Yes. AccessKit, the library Servo already uses to describe each page, also has the part that speaks UI Automation. It can be attached to the window Iced opens, from outside, without changing Iced. The application then describes its own interface as a tree, and Servo's tree of the page is hung into it. |
| Was it shown to work? | On the Windows runner, as far as a program can tell. With Iced 0.14.0 exactly as published, UI Automation found a button named "Back", a text field named "Address" and a heading inside the page area; pressing Back, typing an address, moving the keyboard and moving the caret from outside all reached the application. All of 15 checks passed ([4.2](#42-what-ui-automation-found)). |
| Was a real page read? | Yes, in servoshell, which already joins its interface and Servo's page tree through AccessKit. On a page of ours, UI Automation found both headings, the link and the `main` region, and following the link from outside loaded the next page ([4.4](#44-a-real-page-in-servoshell)). |
| What does a real page still lack? | The words of a paragraph, lists, buttons, form fields and images did not reach UI Automation at all. That is the state of Servo's accessibility tree, which is behind a preference that is off by default, not something the interface's toolkit decides ([limits 2 to 4](#6-the-limits-found)). |
| Does Iced have to change? | Not for this route. Three things Iced lacks had to be worked around, and each workaround is ours to keep: buttons cannot hold the keyboard, a text field does not say where its caret is, and nothing in Iced has a name or a role ([5.2](#52-what-iced-does-not-give-us)). |
| Are the forks of Iced a shortcut? | No. The one on crates.io was tried: its controls reached UI Automation only after the window was resized, typing into the field from outside did nothing, and it is built on an older AccessKit than Servo's, with no place to hang a page ([4.3](#43-the-same-toolbar-on-a-fork-of-iced)). The other is not published and pins an AccessKit from before pages could be hung in at all ([3.3](#33-forks-of-iced)). |
| What does it cost? | Six pieces of work, about 2,000 to 3,000 lines of Rust with tests, estimated at two to three weeks for one developer, a third of it keyboard focus that the UX direction asks for anyway. Afterwards, a few lines for every new control and a re-check at every Iced release ([section 5](#5-the-recommendation-and-what-it-costs)). |
| Does this change the choice of toolkit? | Not on this evidence, and the owner has decided to stay on Iced (decision 1, 10 December 2026). The other toolkits looked at have accessibility built in, and the interface is still small enough to move ([section 7](#7-if-iced-were-to-do-it-what-would-have-to-change), [decision 1](#9-decisions-for-the-owner)). |
| What must a person still do? | Listen. Section 8 gives the steps for NVDA and Narrator, and the three programs are kept as a download from the trial's last run until 10 March 2027. |

## 1. What issue #72 asks for, and where it is

| Issue #72 asks for | Where |
| --- | --- |
| How the interface and Servo's page tree reach UI Automation | [Section 2](#2-how-a-screen-reader-reads-a-window) and [section 3](#3-the-routes-that-exist) |
| A prototype in which "Back, button" and "Address, edit" are announced in the toolbar | [4.1](#41-the-probe-iced-as-published-with-accesskit-beside-it) and [4.2](#42-what-ui-automation-found): found by UI Automation with that name and that type. Not heard: [section 8](#8-what-a-person-has-to-try-by-hand) |
| A heading inside a page | [4.2](#42-what-ui-automation-found) for a stand-in page in the Iced window, [4.4](#44-a-real-page-in-servoshell) for a real page through Servo |
| A written recommendation of the route, with an estimate | [Section 5](#5-the-recommendation-and-what-it-costs) |
| The limits found | [Section 6](#6-the-limits-found) |
| If it cannot be done in Iced, what would have to change | It can be done beside Iced. [Section 7](#7-if-iced-were-to-do-it-what-would-have-to-change) gives the alternatives and their cost all the same |
| Only on Windows, which the team cannot run: use the runner, or say what a person has to try | Both: [section 4](#4-the-trial) and [section 8](#8-what-a-person-has-to-try-by-hand) |

## 2. How a screen reader reads a window

A screen reader does not look at the screen. On Windows it asks the application, through UI Automation, for a tree of elements: this is a window, in it a tool bar, in that a button whose name is "Back" and which can be pressed.[1] It says the name and the type of the element that has the keyboard, follows the keyboard as it moves, and can press, type and move the caret through the same interface. An application that draws its own controls, as Iced does, has to supply that tree itself, or it is a blank rectangle.

AccessKit is a Rust library made for exactly such applications.[4] The application hands it a tree in AccessKit's own terms, and an *adapter* for each system turns that into what the system expects; the adapter for Windows speaks UI Automation.[4] The application pushes the tree and its changes to the adapter and never waits to be asked, a design AccessKit took from Chromium.[4] Since version 0.23, in January 2026, one window's tree can contain other trees: a node says "another tree goes here" (AccessKit calls it a graft node), and the other tree arrives separately, with an identifier of its own.[5]

That last point is what Servo uses. Servo describes each page as an AccessKit tree and gives it to the program that embeds it ([3.1](#31-the-page-servos-half)). So the question of this trial comes down to one thing: can a window made by Iced be given an AccessKit tree and an adapter at all.

## 3. The routes that exist

### 3.1 The page: Servo's half

This half exists in our tree, because we carry Servo's code.

- **What an embedder does.** It calls `WebView::set_accessibility_active(true)` (`components/servo/webview.rs:915`) and gets back the identifier of the page's tree. It puts a graft node with that identifier into its own tree. From then on Servo calls `WebViewDelegate::notify_accessibility_tree_update` (`components/servo/webview_delegate.rs:1095`) with every change, and the embedder passes each one to the adapter, in order. Requests that come back from a screen reader for a node of the page go to `Servo::forward_accessibility_action` (`components/servo/servo.rs:1250`). Servo's book describes the same steps;[6] its note that requests are not supported yet is older than our baseline, which has them.
- **It is switched off.** All of it is behind the preference `accessibility_enabled`, which is `false` by default (`components/config/prefs.rs:562`). Servo's book says the preference is needed "while the system is being developed".[7] The preference arrived in February 2026, switching it on per web view in March, heading levels on 1 December 2026.[8]
- **What it describes so far.** The code is 2,066 lines in `components/layout/accessibility/`. Its table from HTML elements to roles (`accessibility_node.rs:1111`) has 25 entries: paragraphs, the landmark elements (`main`, `nav`, `header`, `footer`, `aside`, `section`, `article`), and inline elements such as `em`, `strong` and `code`. Headings and links are handled beside the table. Nothing handles lists, tables, buttons, form fields or images. [4.4](#44-a-real-page-in-servoshell) shows what that means in practice.
- **A working example.** servoshell, Servo's demo browser, does all of the above on top of egui, a toolkit with AccessKit built in: `ports/servoshell/desktop/webview_widget.rs:44-60` makes the graft node, and `ports/servoshell/desktop/headed_window.rs:841-849` switches the page trees on and forwards requests. It moved to egui 0.38 and AccessKit 0.25 on 2 December 2026.[8]

Because of servoshell, our `Cargo.lock` already holds `accesskit` 0.25.2, `accesskit_windows` 0.35.2 and `accesskit_consumer` 0.39.2. A route that uses those versions adds no crate to the lock. A route that brings another version of AccessKit brings a second copy, which the `Dependencies` check refuses (`deny.toml:96`), and, worse, a tree made by one version cannot be handed to an adapter of another: they are different Rust types.

### 3.2 Iced itself

Iced has no accessibility support, in any release or on `master`.

- The issue "Implement accessibility support" was opened on 5 October 2020 and is open, with 26 comments.[9]
- Neither 0.14.0 nor `master` at `2603a80` depends on AccessKit; a code search for `accesskit` in the repository returns nothing.[2][3]
- Three pull requests have tried. One from System76, the makers of the fork in [3.3](#33-forks-of-iced), has been a draft since 11 May 2023 (56 files, 2,642 lines added). One has been a draft since 11 November 2025 (24 files, 1,529 lines added); its thread records that the copy of winit which Iced's `master` carries does not fit AccessKit's adapter for winit. One, by the author of the other fork in 3.3, was opened on 14 March 2026 (40 files, 4,618 lines added) and closed the same day by Iced's maintainer with the words "Thanks! But I'll work on this myself."[9]
- The maintainer wrote on 20 June 2024: "Accessibility is planned for the release after the next one, which should happen relatively soon."[9] Two releases have followed, 0.13 in September 2024 and 0.14 in December 2025, without it.

So upstream intends to do it, will do it in its own way, and gives no date. Nothing can be planned on it.

### 3.3 Forks of Iced

| | pop-os/iced[11] | plushie-iced[10] |
| --- | --- | --- |
| Who | System76, for the COSMIC desktop | One developer, for the Plushie toolkit |
| Activity | Pushed to on 9 December 2026; 141 stars | Last pushed to on 8 May 2026; 4 stars; 6 versions on crates.io since March 2026 |
| Published | No. Used from git | Yes, 0.8.4 on crates.io, under its own crate names |
| Against Iced | Version 0.14.0; 300 commits of its own, 793 behind `master` | Calls itself a "vendored fork"; the probe of 4.3 uses it through the interface of Iced 0.14 |
| AccessKit | 0.22.0, from a git fork of AccessKit that is itself 130 commits behind AccessKit | 0.24 |
| Hanging a page in | Not possible: 0.22 is older than AccessKit's support for several trees (0.23)[5] | The library has it, the fork does not use it: every tree it builds is the window's own |
| What is covered | Buttons, checkboxes, togglers, sliders, scrollables, containers, images. Its text field has no accessibility code | 23 of its 65 widget source files describe themselves, the text field included. Tried in [4.3](#43-the-same-toolbar-on-a-fork-of-iced) |

Neither can carry Servo's page tree as it stands, because neither is on Servo's version of AccessKit. Both would replace Iced by a different crate for the whole interface, kept by other people on their own schedule.

### 3.4 Other toolkits

All four have AccessKit built into the toolkit: a widget describes itself, and the application adds names where a widget has none.

| Toolkit | Version read | AccessKit | State |
| --- | --- | --- | --- |
| egui[12] | 0.38.0 (1 December 2026) | 0.25.2, Servo's version | Built in since December 2022. It is what servoshell uses, so it is the one case proven in our own tree ([4.4](#44-a-real-page-in-servoshell)). Apache-2.0 or MIT. |
| Slint[13] | 1.19.1 (24 November 2026) | 0.25, on by default | Roles and names are properties of its own interface language. Its licence is GPLv3, a royalty-free licence or a commercial one, which would need the same care as any licence beside MPL 2.0. |
| Xilem and Masonry[14] | Masonry 0.5.0 (3 December 2026) | 0.25.2, not optional | Every widget must describe itself; it cannot be left out. The project calls itself "experimental". Apache-2.0. |
| gpui[15] | 0.3.0 (9 December 2026) | 0.24.0, one version behind Servo | Support was merged into Zed on 27 May 2026 (27 files, 2,781 lines added). A tester wrote on that pull request, the day after it was merged, that with NVDA and with Narrator the window stayed unread until focus had left it and come back. |

Two things follow. First, describing an interface through AccessKit is the ordinary way in Rust; Iced is the exception among the toolkits looked at. Second, "built in" does not mean "done": in servoshell's own window the address field has no name and two of its buttons cannot be pressed from outside ([4.4](#44-a-real-page-in-servoshell)). Whatever the toolkit, somebody has to give each control a name and check it.

### 3.5 AccessKit beside Iced

The remaining route leaves Iced alone and puts AccessKit next to it: the application builds the tree from its own state and attaches AccessKit's Windows adapter to the window Iced has opened. This is the route the trial takes. One other project has published the same experiment, on macOS: an audio application on Iced 0.14 attached AccessKit's macOS adapter to Iced's window in about 430 lines and had its controls read and pressed from outside.[16] Nothing found has done it on Windows, or with a page from Servo.

## 4. The trial

Everything in this section is in [`accessibility-route/`](accessibility-route/): two small programs under test, the client that reads them, the output of the runs, and a record of the workflow that ran them. [Section 10](#10-how-it-was-run) says how to run it again.

### 4.1 The probe: Iced as published, with AccessKit beside it

[`probe/`](accessibility-route/probe/) is an Iced application with a toolbar (Back, Forward, Reload, an address field), a status line, and an area that stands in for a page. It depends on `iced` 0.14.0 from crates.io with no patch, and on the AccessKit versions of our `Cargo.lock`. It is a Cargo workspace of its own, so it touches nothing of the browser. It has three parts:

- **The tree** (`src/tree.rs`, 707 lines of which 210 are tests). From plain data about the window it builds three AccessKit trees: the window's own, with the toolbar, its four controls, the status line and a graft node; the tree of the page's view, as Servo's `WebView` sends it; and the tree of the document, with a heading and a paragraph in the shape Servo gives them. The page is a stand-in, but it arrives the way a real one does: as separate trees with their own identifiers, hung into the window's tree. Nine tests feed the result to `accesskit_consumer`, the library every adapter reads a tree with, and check among other things that the heading is reached through both graft nodes.
- **The join** (`src/bridge.rs`, 177 lines). Iced offers the handle of its window to a task (`iced::window::run`). With that handle the probe creates AccessKit's `SubclassingAdapter`, which takes over the one message by which Windows asks a window what it contains and passes every other message on to Iced. Requests from a screen reader come back as ordinary messages to the application's `update`, the same path a mouse click takes.
- **What Iced is asked for.** Only three things: where each control is on screen, whether the address field has the keyboard, and where its caret is. The first two come from an `Operation`, Iced's way of asking all widgets a question. The third needed a wrapper around the text field (`src/watch.rs`, 214 lines), see [5.2](#52-what-iced-does-not-give-us).

Names and roles do not come from Iced, which has none. They come from the application's own state: the button is "Back" because the code says so, not because of what is drawn on it. This is rule 7 of the UX direction's section 8, "every control has a name and a role in the code", put to use.

### 4.2 What UI Automation found

[`probe/src/bin/uia-dump.rs`](accessibility-route/probe/src/bin/uia-dump.rs) is the stand-in for the screen reader. It is a UI Automation client: it finds the window of a process, prints every element with its control type, name and patterns, and can press, type, focus and select as a screen reader does. On the runner it was given a list of 15 things to do and check. The full output is [`results/iced-probe.txt`](accessibility-route/results/iced-probe.txt); this is the tree it printed first, with the position, the size and the `framework` property cut from each line and the title bar left out:

```text
Window "Accessibility probe" said-as="region" aria-role="region" focusable HAS-KEYBOARD
  ToolBar "Navigation" said-as="tool bar" aria-role="toolbar"
    Button "Back" said-as="button" aria-role="button" focusable patterns=[Invoke]
    Button "Forward" said-as="button" aria-role="button" disabled
    Button "Reload" said-as="button" aria-role="button" focusable patterns=[Invoke]
    Edit "Address" said-as="edit" aria-role="textbox" focusable patterns=[Value="https://example.org/second", Text text="https://example.org/second" caret-after=0 selected=""]
  StatusBar "Showing https://example.org/second" said-as="status" aria-role="status" live=polite
  Pane "" said-as="region" aria-role="region"
    Document "" said-as="document" aria-role="document"
      Text "The second page" said-as="heading" aria-role="heading" aria-properties="level=1" level=2
      Group "" said-as="group" aria-role="paragraph"
```

`said-as` is the property UI Automation calls the localised control type: the word a screen reader says after the name. The window itself comes out as a "region" in all three programs of this trial, servoshell included: AccessKit's Windows adapter gives a window that ARIA role (`accesskit_windows` 0.35.2, `src/node.rs:349-353`). What a screen reader says for it is part of step 1 in section 8.

| # | What the client did | Result (line in `iced-probe.txt`) |
| --- | --- | --- |
| 1 | Looked for a Button named "Back" | Found; name and type pair as "Back, button" (21) |
| 2 | Looked for an Edit named "Address" | Found; "Address, edit" (23) |
| 3 | Looked for a heading "The second page" in the page area | Found, under the window's pane and the document (25) |
| 4 | Pressed Back (the Invoke pattern) | The probe logged "Back was pressed" (28, 127) |
| 5 | Read the tree again | Back is now disabled, Forward can be pressed, the status line reads "Went back to https://example.org/first" (38 to 42) |
| 6 | Looked for a heading "The first page" | Found: the page's tree was replaced (47) |
| 7 | Typed an address into the field (the Value pattern) | The probe logged the new text (49) |
| 8 | Gave the field the keyboard | Done (50) |
| 9 | Asked which element has the keyboard | The Address field, caret after character 25, the end of the text (51) |
| 10 | Selected characters 8 to 15 (the Text pattern) | Asked for "example" (52) |
| 11 | Asked again | Selection "example", so Iced's own text field moved its caret (53) |
| 12 | Put the caret after character 20 | Done (54) |
| 13 | Asked again | Caret after 20, nothing selected (55) |
| 14 | Gave Reload the keyboard | Done (56) |
| 15 | Asked which element has the keyboard | The Reload button (57) |

All 15 did what was expected, in each of the last three runs. The probe's own log, in the second half of the same file, shows the other side: the adapter being attached, an assistive tool asking for the tree for the first time, and each request arriving.

### 4.3 The same toolbar on a fork of Iced

[`probe-fork/`](accessibility-route/probe-fork/) is the same toolbar written for `plushie-iced` 0.8.4 with its `a11y` feature. It has 129 lines and no accessibility code of its own beyond two `label` calls for the buttons that show a sign instead of a word. The output is [`results/fork-probe.txt`](accessibility-route/results/fork-probe.txt).

| What the client did | Result (line in `fork-probe.txt`) |
| --- | --- |
| Read the tree, twice, two seconds apart | Only the title bar: no control of the application (3 to 18) |
| Resized the window from outside, then read the tree | Back, Forward, Reload and the Address field appear, with their names (19 to 37) |
| Looked for Button "Back" and Edit "Address" | Found (38, 40) |
| Pressed Back | The application logged "Back was pressed" (43, 89) |
| Typed an address into the field | UI Automation reported success; the field still held the old address and the application logged no change (62, 83) |
| Gave the field, then Reload, the keyboard | Reported done; UI Automation still named the window as the element with the keyboard (63 to 68) |
| Selected text in the field | Failed: the field offers no Text pattern, so no caret (65) |

Reading the fork's source explains the first two rows and the fifth. When a tool first asks, the fork answers with a tree that holds the window alone, and sends the real tree the next time its event loop has something to do; an idle window has nothing to do. The fork answers the requests to focus, to press, and to step a value up or down, and logs any other as unhandled, which is where typing goes. A person would probably meet the first as "nothing is read until I touch the window", close to what Zed's tester reported ([3.4](#34-other-toolkits)); that is a guess until someone listens.

The fork also has no heading in the output, because this probe did not ask for one; the fork does have roles for a heading, a tool bar and a status line. What it has no place for is the page: [`results/fork-crates.txt`](accessibility-route/results/fork-crates.txt) shows it building on `accesskit` 0.24.1 and `accesskit_windows` 0.32.1, not Servo's 0.25.2 and 0.35.2.

### 4.4 A real page in servoshell

The stand-in page of 4.1 shows that the join carries a page's tree. It does not show what Servo puts in one. For that, the Windows build job of the trial started the servoshell it had just built, with `--pref accessibility_enabled=true`, on a page with two headings, a paragraph, a link, a list, a button, a text field, an image and a `main` element, and read its window with the same client. The output is [`results/servoshell.txt`](accessibility-route/results/servoshell.txt); the page's part of the tree was:

```text
Pane "" said-as="region" aria-role="region"
  Document "" said-as="document" aria-role="document"
    Text "A heading in a page" said-as="heading" aria-role="heading" aria-properties="level=1" level=2
    Group "" said-as="group" aria-role="paragraph"
    Text "A second heading" said-as="heading" aria-role="heading" aria-properties="level=2" level=3
    Group "" said-as="group" aria-role="paragraph"
      Hyperlink "A link in a page" said-as="link" aria-role="link" focusable patterns=[Invoke, Value="https://example.org/"]
    Group "" said-as="main" aria-role="main"
      Group "" said-as="group" aria-role="paragraph"
```

- Both headings, the link and the `main` region are there, with names and types (lines 43 to 49, and 50 to 55 for the three checks).
- Pressing the link from outside loaded `https://example.org/`: the window's title, the address field and the page's tree all changed (57 to 85). So requests reach the page.
- The paragraphs are there as empty groups. Their words are nowhere in what UI Automation was given.
- The list and its item, the button, the text field and the image are not there at all.
- In servoshell's own interface, Back, Forward and Reload are buttons with names. Its address field is an Edit with no name, and its tab and its preferences button offer nothing to press them with (lines 30 to 40).

### 4.5 What the runner can and cannot show

It can show what an application offers through UI Automation, and that requests made through UI Automation arrive. That is everything a screen reader has to work with. It cannot show what a screen reader makes of it: which words it says, in which order, whether its commands for moving through a page work, how it behaves when the window opens. Those need a person ([section 8](#8-what-a-person-has-to-try-by-hand)).

## 5. The recommendation, and what it costs

**Keep Iced as published, and put an accessibility layer of our own beside it, built on the AccessKit that Servo already brings.** The interface describes itself as an AccessKit tree, made from the same state its view is drawn from. AccessKit's adapter is attached to each window. Servo's tree of each page is hung into the window's tree, as servoshell does.

### 5.1 Why this route

- It is the only one that was shown to carry both halves, the interface and a page, on the versions we have.
- It adds no dependency. Every crate it needs is in `Cargo.lock` at the right version, because Servo and servoshell need them.
- It keeps Iced unpatched, so the roadmap's choice and every Iced release stay open to us. When Iced gains accessibility of its own, controls can move over to it one at a time; the join and the page stay as they are.
- The join needs only the window's handle. It does not go through winit, so it is not caught by the mismatch that holds up the pull requests in [3.2](#32-iced-itself).
- Its weakness is plain: the tree is a second description of the interface, and a description that disagrees with the screen is worse than none. The answer is to build both from one state and to test the pair, which pieces 2 and 6 below are for.

### 5.2 What Iced does not give us

Each of these was met in the probe and worked around there. Each is ours to maintain for as long as Iced lacks it.

1. **No names and no roles.** Iced's widgets have nothing to say about themselves. The tree is built from the application's state instead. Iced's button does not even pass an identifier to an `Operation` (`iced_widget` 0.14.0, `src/button.rs:264`), so the probe wraps each button in a container to learn where it is.
2. **No keyboard focus on buttons.** In Iced 0.14 only the text field and the text editor can hold the keyboard (`text_input.rs:691` and `text_editor.rs:1097` are the only calls to `focusable`). The probe keeps its own idea of which control has the keyboard, moves it with Tab, draws its own focus ring and presses the control on Enter or Space. A browser needs this for people who use only a keyboard, with or without a screen reader; section 5.11 of the UX direction already asks for it.
3. **The caret of a text field is private.** An `Operation` can move the caret of Iced's text field and cannot read it. A screen reader must know where the caret is to say the character or word it has reached. The probe wraps the field in a widget of its own that reads the caret out of the field's state, which Iced makes public. It works, and it depends on the insides of Iced's text field, so it has to be looked at again at each Iced release.
4. **The adapter must be attached before the window is first shown.** The probe opens its window hidden, attaches, then shows it. Iced 0.14 allows that.

### 5.3 The work, and its size

Sizes come from the probe, which did each of these for four controls, a status line and one page. The interface they would be built in is the minimal window of [#55](https://github.com/Preckster/project-sisu/issues/55), which was still an open pull request (#64) when this was written.

| # | Piece of work | What it is | Size |
| --- | --- | --- | --- |
| 1 | The join | An adapter for each window, attached before it is shown; the trees handed over after every change; requests turned into the application's messages. Nothing on other systems yet. | Small. `bridge.rs` is 177 lines. |
| 2 | The tree, from the interface's own state | A node for every control, named from the one file that already holds every word of the window (`preck/shell/src/strings.rs` on #64). Positions from a survey, as in the probe. A test that fails when a control that can be pressed has no node, name or role. | Medium. `tree.rs` is 497 lines and 210 of tests, and grows by a few lines for each control. |
| 3 | Keyboard focus for every control | The order Tab visits, a visible ring, Enter and Space, and moving between the interface and the page. | Medium. Needed with or without a screen reader. |
| 4 | The address field | Caret, selection, and what is typed, and where each character is on screen, which the probe left out. | Medium. `watch.rs` is 214 lines; this is the part most tied to Iced's insides. |
| 5 | The page | Switch Servo's trees on, hang each web view's tree in, pass changes on in order, send requests back, hand the keyboard over. | Small on our side; servoshell is the model. What a page's tree contains is Servo's work ([limits 2 to 4](#6-the-limits-found)). |
| 6 | A check that stays | `uia-dump` as a test tool, and a step in `Windows build and test` that reads the real window and fails when a control has no name. | Small. The trial's workflow is the model. |

Together: about 2,000 to 3,000 lines of Rust with their tests, in six pull requests. **My estimate is two to three weeks of work for one developer who knows the interface's code.** It rests on the sizes above and is a judgement, not a measurement. Piece 3 is about a third of it and is owed anyway. What could make it larger is the test by hand: it is the first time anyone will hear the result, and it may find things no program can.

**The running cost afterwards.** A few lines and one line of test for every new control. A look at pieces 1 and 4 at every Iced release. AccessKit moves when Servo's moves, as one step, because the two must agree.

**Not in the estimate.** Menus, pop-ups and tooltips, which Iced draws inside the same window and which would each need nodes; more than one window; high contrast, zoom and reduced motion, which are other parts of accessibility and not about screen readers; other systems than Windows (AccessKit has adapters for macOS and Linux,[4] and the tree would be the same, but nothing was tried).

### 5.4 What the address field's specification asks of it

[The specification of the address field](ux/address-field.md) reached `dev` while this trial ran. Its section 8 says what a screen reader must be given, and leaves the how to this document. Because the layer writes AccessKit nodes directly, it can say anything AccessKit can; the question is what AccessKit's Windows adapter passes on. Read from `accesskit_windows` 0.35.2, `src/node.rs`; none of it was tried on the runner.

| The specification asks | In AccessKit | What the Windows adapter does with it |
| --- | --- | --- |
| A1: the field is an editable combobox named "Address", with its value, its hint, and whether the panel is open | Role `EditableComboBox`, label, value, placeholder, expanded | Control type ComboBox (line 122); the hint as help text (1313); open or closed as the ExpandCollapse pattern (718). It still counts as a text field, so it keeps its caret (`accesskit_consumer` 0.39.2, `src/node.rs:578`). |
| A2: a description that says the site name in words | Description | UI Automation's full description (1311). |
| A3: a list box named "Suggestions", rows as options with "2 of 3", focus staying in the field | Roles `ListBox` and `ListBoxOption`, position and size of the set, active descendant | List and list item (156, 72); position and size (1326, 1327). While a row is highlighted, UI Automation is told that the row has the focus and the field has not (`accesskit_consumer`, `src/node.rs:89-102`); the keyboard itself stays in the field. |
| A5, A7: lines that are announced without taking focus | Role `Status` with a live setting | UI Automation's live setting (1319). The probe's status line already has it: `live=polite` in [4.2](#42-what-ui-automation-found). |
| A6: a message tied to the field as its error text | AccessKit has an error-message relation | The Windows adapter does not read it. The message can be announced as a live region; the tie to the field would not reach UI Automation. |

One consequence for the wording of #72: the trial's field is a plain text field, and UI Automation calls it "edit". With the role the specification asks for, the words after the name would be those of a combo box. Both are right for their role; the test that the specification plans (its section 9.6) should expect the second.

## 6. The limits found

| # | Limit | Evidence | Whose it is |
| --- | --- | --- | --- |
| 1 | **Nobody has heard a screen reader read any of this.** Everything here is what UI Automation offers, not what NVDA or Narrator say. | [4.5](#45-what-the-runner-can-and-cannot-show) | Ours: [section 8](#8-what-a-person-has-to-try-by-hand) |
| 2 | **The words of a paragraph do not reach UI Automation.** A paragraph is a group with no name. Servo puts a page's text into text-run nodes, and gives a name made from its content only to headings and links (`accessibility_node.rs:1150`). AccessKit's Windows adapter offers text through the Text pattern, and only on text fields and on nodes whose role is `Label`, `Document` or `Terminal` (`accesskit_consumer` 0.39.2, `src/text.rs:1483`); the root of a Servo page has the role `RootWebArea`, and neither document in the output offers the pattern. AccessKit's own description says its adapters "don't yet support rich text or hypertext".[4] | `servoshell.txt` lines 44, 46 and 49; `iced-probe.txt` line 20 | Servo and AccessKit. No toolkit changes it |
| 3 | **Lists, buttons, form fields and images in a page are missing.** They were in the page and not in the tree. Servo's table of roles has no entry for them. | `servoshell.txt` lines 42 to 49; `accessibility_node.rs:1111` | Servo |
| 4 | **Servo's accessibility is switched off by default** and is described by Servo as being developed. | `components/config/prefs.rs:562`;[7] | Servo; we choose when to switch it on |
| 5 | **A heading's level comes out twice, and the two disagree.** For an `h1`, UI Automation's ARIA properties say `level=1` and its Level property says 2. Servo sets the level to 1 for `h1` (`accessibility_node.rs:428-440`); AccessKit documents its level as counted from zero, and its Windows adapter adds one for the Level property (`accesskit_windows` 0.35.2, `src/node.rs:695-699`) and writes the number unchanged into the ARIA properties (`src/node.rs:500`). Which of the two a screen reader says is not known. | `servoshell.txt` lines 43 and 45; `iced-probe.txt` line 19, where the probe copies Servo | Between Servo and AccessKit |
| 6 | **Iced gives no names, no roles, no focus on buttons and no caret.** Worked around, and ours to keep. | [5.2](#52-what-iced-does-not-give-us) | Ours, until Iced changes |
| 7 | **The probe does not say where each character of the address is on screen.** It gives the length of each character and where words start, which is what reading by character and by word needs. A magnifier that follows the caret needs positions too. | `probe/src/tree.rs`, `text_runs` | Ours: piece 4 |
| 8 | **Not tried:** menus and pop-ups, a second window, a list that scrolls, finding the element under the mouse pointer, Servo with pages in separate processes, any system but Windows. | — | Ours |
| 9 | **The fork that was tried is not a way round any of this.** Its controls appeared only after a window event, typing from outside had no effect, it has no caret, and it cannot take a page. | [4.3](#43-the-same-toolbar-on-a-fork-of-iced) | — |
| 10 | **The runner is Windows Server 2022,** not Windows 10 or 11, and the probes were built with the runner's newest stable Rust, not the version `rust-toolchain.toml` names. UI Automation is the same interface on all three; the same nine tests also passed on Linux with our Rust version. | [`results/environment.txt`](accessibility-route/results/environment.txt) | — |

Limits 2 and 3 matter most for the roadmap. They mean that today a screen-reader user could work the interface and move through a page by its headings and links, but could not read an article or fill in a form. That is true of servoshell on egui just as much as of anything on Iced. It will be closed by Servo's own work on its tree, and by our monthly merges of it, or by work of ours inside Servo's layout code; it is not closed by any choice about the interface.

## 7. If Iced were to do it: what would have to change

The trial did not need Iced to change. For completeness, and because the owner may weigh it differently, these are the other ways, with what each would cost.

| Way | What it means | Cost | Why not recommended |
| --- | --- | --- | --- |
| **Wait for Iced** | Do nothing until Iced ships its own support. | None now. | No date. The issue is six years old, and the release it was planned for came without it ([3.2](#32-iced-itself)). Phase 2 would build an interface nobody can check. |
| **Patch Iced upstream** | Contribute accessibility to Iced. | The three attempts were 1,529 to 4,618 lines across 24 to 56 files. | The maintainer has said he will write it himself and closed the last attempt within a day. Not ours to decide, and the team has been told not to open anything there. |
| **Carry a fork of Iced** | Our own Iced with accessibility in its widgets, from one of those attempts or from a fork in [3.3](#33-forks-of-iced). | The same 1,500 to 4,600 lines to adopt and understand, then a merge at every Iced release. pop-os/iced shows where that leads: 300 commits of its own and 793 behind. Larger than the layer of section 5 at the start and every year after. | It trades a layer we own beside Iced for a patch we own inside it, and still needs the page joined on ([4.3](#43-the-same-toolbar-on-a-fork-of-iced)). |
| **Another toolkit** | Build the interface in egui, Slint, Masonry or gpui ([3.4](#34-other-toolkits)). | Rewriting the interface, which today is one unmerged pull request (#64: 25 files, 3,905 lines added, not all of it tied to Iced), and changing the roadmap. Pieces 2, 5 and 6 of section 5 would still be needed in some form; pieces 1, 3 and 4 would come with the toolkit. | It changes a decision of the roadmap for a problem that has a smaller answer. But it is cheapest now and dearer with every screen built on Iced, which is why it is [decision 1](#9-decisions-for-the-owner) and not assumed here. |

## 8. What a person has to try by hand

This needs a computer with Windows 10 or 11, about an hour, and no programming. It is best done by someone who uses a screen reader every day; anyone can do the first pass.

**The programs.** The trial's last run kept the three programs as a download named `a11y-probes-windows`, at the foot of [the run's page](https://github.com/Preckster/project-sisu/actions/runs/48538916811) (GitHub asks you to be signed in; it is kept until 10 March 2027). Unpack it: `a11y-probe.exe` is in `probe\target\debug`, and `a11y-probe-fork.exe` in `probe-fork\target\debug`. Windows may warn that the programs are from an unknown publisher, because they are not signed. Each opens one window, and beside it a black window of text, which is its log and can be sent along with the notes. They use no network and write no files.

**The screen readers.** Narrator is part of Windows: Ctrl + Windows + Enter starts and stops it. NVDA is free, from nvaccess.org. Try each on its own.

**A. The Iced window with the layer** (`a11y-probe.exe`). Start the screen reader first, then the program.

| Step | Do | Expect to hear | Write down |
| --- | --- | --- | --- |
| 1 | Start the program | The window's title, "Accessibility probe" | Whether anything at all is said about the window |
| 2 | Press Tab | "Back, button" | The exact words |
| 3 | Press Tab | "Reload, button". Forward is skipped because it cannot be used yet | |
| 4 | Press Tab | "Address, edit", then the address | Whether the address is read |
| 5 | Press the right arrow several times, then Ctrl + right arrow | Each character, then each part of the address | Whether characters and words are read, and whether they are the right ones |
| 6 | Type a few letters | Each letter as it is typed | |
| 7 | Press Tab until "Back, button", then Enter | Something about the new status, "Went back to…". The status line is marked as a live region | Whether the change is announced without moving |
| 8 | Press Tab once | "Forward, button", which can now be used | |
| 9 | Move through the window element by element. Narrator: Caps Lock + right arrow. NVDA: NVDA + numpad 6 for the next element, NVDA + numpad 2 to go inside one (on a laptop: NVDA + Shift + right arrow, NVDA + Shift + down arrow) | "Navigation, tool bar", the four controls, the status line, then inside the page area "The first page, heading" with a level | **The level that is said: 1 or 2** ([limit 5](#6-the-limits-found)). Whether the paragraph under it is read or skipped ([limit 2](#6-the-limits-found)) |
| 10 | Narrator only: Caps Lock + Space for scan mode, then H | A jump to the heading | Whether H finds it |
| 11 | Close the window and start the program again while the screen reader is already running; then start the screen reader while the program is already open | The same as step 1 both times | Whether one order leaves the window silent |

**B. The fork** (`a11y-probe-fork.exe`). Repeat steps 1 to 4 and 7. Write down whether anything is read before you click in the window or resize it, and whether "Address, edit" is followed by the address. This tells us whether what the runner saw in [4.3](#43-the-same-toolbar-on-a-fork-of-iced) is what a person meets.

**C. A real page.** This part needs a build of servoshell for Windows, which the download does not hold. With one, start `servoshell.exe --pref accessibility_enabled=true` on any page with headings and links, and try: Tab to the links; the screen reader's command for the next heading (H in NVDA's browse mode and in Narrator's scan mode); reading a paragraph. Write down whether NVDA enters browse mode on the page at all. Servo's own project publishes nightly builds of servoshell for Windows that should take the same switch; that was not tried here.

Send the notes to the issue that follows this one. If steps 2, 4 and 9 say what the table says, the acceptance of #72 is met in full. If a step is silent, the notes say where to look.

## 9. Decisions for the owner

| # | Decision | Options | Recommendation | Decided (10 December 2026) |
| --- | --- | --- | --- | --- |
| 1 | **Whether the interface stays on Iced.** This is the roadmap's choice, and the trial bears on it. | (a) Stay on Iced, with the layer of section 5. (b) Move to a toolkit with accessibility built in; egui is the one proven in our tree. (c) Stay on Iced and wait for its own support. | (a). It works on the evidence so far, costs weeks and not months, and leaves both other options open. (b) is cheapest today, while the interface is one pull request. What would change this recommendation: a test by hand that finds a fault the layer cannot mend, or the cost of 5.2 growing as the interface grows. (c) is not recommended at all. | **Stay on Iced:** option (a), with the AccessKit layer beside it (section 5). |
| 2 | **Who tries it with NVDA and Narrator, and when.** The team cannot. It takes a Windows computer and an hour, and the download is kept until 10 March 2027. | (a) The owner or someone the owner asks, now, on the probe. (b) Later, on the real interface. | (a), and again at (b). Doing it now costs an hour and tests the recommendation before anything is built on it. | Still open. |
| 3 | **Whether screen-reader support gates the first public release.** This is decision 5 of the UX direction, which was waiting for a cost. | (a) Yes. (b) No, it follows later. | The cost of the interface's half is now known: section 5.3. The page's half is not ours to finish alone ([limits 2 to 4](#6-the-limits-found)). A gate could therefore be set on the interface, and the state of pages reported honestly, without holding a release for Servo's work. | **No.** Answered by [decision 5 of the UX direction](ux-direction.md#7-decisions-for-the-owner): screen-reader support on Windows does not gate the first public release. The work continues; it is not a release gate. |
| 4 | **Whether to tell the upstream projects** what was found: the heading levels ([limit 5](#6-the-limits-found)), to Servo or AccessKit, and the silent first tree, to the fork's author. | (a) Report them, from an account the owner chooses. (b) Leave them. | (a) for the heading levels, once a person has heard which number is said. The team opened nothing upstream for this trial, as instructed. | Still open. |

## 10. How it was run

**The files.**

| Path under `docs/design/accessibility-route/` | What it is |
| --- | --- |
| `probe/` | The probe of 4.1 (`a11y-probe`) and the UI Automation client (`uia-dump`). A Cargo workspace of its own. |
| `probe-fork/` | The probe of 4.3 (`a11y-probe-fork`). Also its own workspace. |
| `results/` | The output of each step, cut out of the runs' logs with only the time stamps removed, and `environment.txt`, which says which run and commit each came from. |
| `trial/a11y-trial.yml` | The workflow that built and read the two probes, kept as a record. It is not under `.github/workflows/`, so it does not run. |
| `trial/servoshell-step.yml` | The one step that was added to the Windows build job for 4.4, kept the same way. |

**The runs.** The trial ran on a branch of its own behind pull request #84, titled "DO NOT MERGE" and closed without merging, so that nothing of it reached `dev`. It was pushed four times; the results are from the last two.

| Run | What | Result |
| --- | --- | --- |
| [48538916811](https://github.com/Preckster/project-sisu/actions/runs/48538916811) | Accessibility trial: nine tests of the tree, both probes built and read; the programs kept as a download | Tests 9 of 9. The Iced probe 15 of 15. The fork as in 4.3 |
| [48532548751](https://github.com/Preckster/project-sisu/actions/runs/48532548751) | Windows build and test, with the servoshell step | As in 4.4 |

Logs of runs are kept by GitHub for a limited time, which is why the output is copied into `results/`.

**To run it again.** On Windows, with Rust installed:

```text
cd docs/design/accessibility-route/probe
cargo test
cargo build
target\debug\a11y-probe.exe --dump-tree
```

and, in a second terminal, with the process number the probe printed:

```text
target\debug\uia-dump.exe --pid NUMBER dump expect Button Back expect Edit Address
```

`uia-dump`'s other commands are listed at the top of its source. On a runner: copy `trial/a11y-trial.yml` into `.github/workflows/` on a branch that will not be merged, and open a pull request against `dev`. On Linux the probe builds and its tests run; `--dump-tree` prints the AccessKit tree, and nothing reads it ([`results/linux-tree.txt`](accessibility-route/results/linux-tree.txt)).

**The probes are evidence, not part of the browser.** They are not members of the browser's workspace, are not built by any check, and their `Cargo.lock` files are not kept, as with the probe of [the engine plan](boa-swap.md).

## 11. Proposed follow-up issues

None has been filed. Each would be one pull request unless it says otherwise.

1. **The test by hand of section 8,** by a person, with its notes. Decides whether the rest goes ahead as written. (Decision 2.)
2. **The join and the tree in the interface of #55:** pieces 1 and 2 of 5.3. Acceptance: `uia-dump` finds every control of the window by name and type on the Windows runner.
3. **Keyboard focus for every control of the interface:** piece 3. It does not depend on the others.
4. **The address field read and edited through a screen reader:** piece 4.
5. **The page joined on:** piece 5, with `accessibility_enabled` switched on in our interface only when an assistive tool asks.
6. **The UI Automation check as a permanent step** of `Windows build and test`, with `docs/checks.md` changed to match: piece 6.
7. **A page a screen reader can read:** find out what it takes for a paragraph's text, lists, buttons, form fields and images to reach UI Automation through Servo's tree, what Servo already has under way, and whether any of it is ours to write. This is research, like this document, and it is the larger unknown.
8. **A Windows build that a person can download** from the checks, so that part C of section 8 and later tests by hand need no development set-up.

## Sources

Read on 10 December 2026. Figures for pull requests, stars and commits are GitHub's on that day.

- [1] https://learn.microsoft.com/en-us/windows/win32/winauto/entry-uiauto-win32 — Microsoft Learn: UI Automation
- [2] https://crates.io/crates/iced/0.14.0 — crates.io: iced 0.14.0 (7 December 2025); earlier releases at https://github.com/iced-rs/iced/releases
- [3] https://github.com/iced-rs/iced/blob/2603a80a0cf376d22d1475fb9da548607d0580ac/Cargo.toml — GitHub: iced-rs/iced, `Cargo.toml` on `master` at `2603a80`
- [4] https://github.com/AccessKit/accesskit/blob/main/README.md — GitHub: AccessKit/accesskit, README
- [5] https://github.com/AccessKit/accesskit/pull/655 — GitHub: AccessKit/accesskit pull request 655, "feat!: Multiple tree support" (merged 10 January 2026)
- [6] https://book.servo.org/design-documentation/accessibility/for-embedders.html — The Servo Book: Servo accessibility for embedders
- [7] https://book.servo.org/design-documentation/accessibility/index.html — The Servo Book: Accessibility
- [8] https://github.com/servo/servo/pull/42333 (the preference, merged 10 February 2026), https://github.com/servo/servo/pull/43029 (per web view, 19 March 2026), https://github.com/servo/servo/pull/50381 (heading levels, 1 December 2026), https://github.com/servo/servo/pull/50446 (servoshell on egui 0.38 and AccessKit 0.25, 2 December 2026) — GitHub: servo/servo
- [9] https://github.com/iced-rs/iced/issues/552 — GitHub: iced-rs/iced issue 552, with the maintainer's comment of 20 June 2024 at https://github.com/iced-rs/iced/issues/552#issuecomment-2181118234 ; pull requests https://github.com/iced-rs/iced/pull/1849 , https://github.com/iced-rs/iced/pull/3111 and https://github.com/iced-rs/iced/pull/3281
- [10] https://crates.io/crates/plushie-iced/0.8.4 — crates.io: plushie-iced 0.8.4; source at https://github.com/plushie-ui/plushie-iced
- [11] https://github.com/pop-os/iced — GitHub: pop-os/iced; its accessibility crate at https://github.com/pop-os/iced/tree/master/accessibility
- [12] https://crates.io/crates/egui/0.38.0 — crates.io: egui 0.38.0; https://github.com/emilk/egui/pull/2294 — "Implement accessibility APIs via AccessKit" (merged 4 December 2022)
- [13] https://crates.io/crates/slint/1.19.1 — crates.io: slint 1.19.1; https://github.com/slint-ui/slint/blob/master/internal/backends/winit/README.md and https://github.com/slint-ui/slint/blob/master/LICENSE.md
- [14] https://crates.io/crates/masonry/0.5.0 — crates.io: masonry 0.5.0; https://github.com/linebender/xilem/blob/main/README.md
- [15] https://crates.io/crates/gpui/0.3.0 — crates.io: gpui 0.3.0; https://github.com/zed-industries/zed/pull/56065 — "gpui: Accesskit support" (merged 27 May 2026)
- [16] https://github.com/brylie/LoomDSP/blob/main/docs/research/2026-11-a11y-beside-iced-spike.md — GitHub: brylie/LoomDSP, "Spike: an Accessibility Tree beside Iced, from the View Models" (6 November 2026)
