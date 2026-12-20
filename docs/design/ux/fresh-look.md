<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# UX direction: a fresh look at the big browsers, 20 December 2026

- **Status:** a short note beside [the UX direction](../ux-direction.md). It changes nothing in that document and reopens none of the owner's decisions
- **Date:** 20 December 2026
- **Issue:** [#480](https://github.com/Preckster/project-sisu/issues/480), item 1
- **Builds on:** [the UX direction](../ux-direction.md) (#63), which looked at nine browsers on 10 December 2026, and [its record of what was seen running](observations.md)
- **Goes with:** [the sketches of the whole window](sketches.md), which were drawn after this look

Issue #480 asks what has changed in the big browsers' interfaces since the UX direction was written, in layout, tabs, the address field, menus and how protection is shown, and wants only what changes or sharpens our direction. This note is that, and it is short on purpose.

## In brief

| Question | Answer |
| --- | --- |
| Does anything that was read change the decided direction? | No. Tabs along the top with one toolbar is how Firefox, Chromium, Edge and Brave started on 10 December (seen), no page read since says that one of them moved its tabs or its address field, and nothing read argues against the owner's seven decisions. |
| What sharpens it? | Four things, each of which the specifications already do: a menu stays short enough to need no search of its own; a toolbar button is there only once there is something for it; one button holds everything about the site; and a suggestion says in words why it is offered. [Section 2](#2-what-was-read-and-what-it-means-for-us) has them. |
| Is there a question for the owner? | One, about closing the last tab. It stands with the others on [the sketches' page](sketches.md#questions-for-the-owner). |
| How was it done? | From public pages only, read on 20 December 2026. Nothing was installed or run this time. |

## 1. How it was done

For each browser, the maker's release notes, help page or announcement was read for what changed in the interface. The pages are in [Sources](#sources), each with the sentences relied on; a program compared every one of those sentences with the page's text. Most pages are from the weeks around 10 December 2026. Three things are older and are here because the UX direction did not take them up: Firefox's new look of September, Vivaldi's release of November, and Safari's layouts.

Nothing was run. Where this note says **(seen)**, it repeats what [the record of 10 December](observations.md) holds, and nothing newer. One source is a press report and not a maker's page; it is marked where it is used.

## 2. What was read, and what it means for us

| Part | What the pages say | What it means for us |
| --- | --- | --- |
| Layout | Firefox 157, of 29 September 2026, brought "Firefox's biggest visual refresh in years", "with a modernized look across the browser toolbars, sidebar, menus and individual features", and a "compact mode that reduces toolbar and tab spacing".[1] | The notes speak of looks and spacing and name no control that moved; Firefox 162 had its tabs along the top and one toolbar on 10 December (seen). Nothing changes. We have one spacing, from one palette, and [sketch 11](sketches.md#11-a-narrow-window) shows what a narrow window does instead. |
| Layout | Safari documents two layouts: "Separate: Tabs remain in the tab bar, below the toolbar", and "Compact: Tabs move up to the toolbar".[7] A press report says that Apple "quietly removed Safari's Compact tab layout" in 2025 and that "the Compact tab bar is once again available" since macOS 26.4.[8] | The report does not say why it came back. It is read here as one more sign that a layout people know is not taken away lightly, which is principle 1 of the direction ("nothing to learn"). That is a reading, not a finding. |
| Layout | Arc is "being shut down on December 22, 2026", and its maker says that "Spaces, Folders, and Tab Groups are in Dia", its new browser.[12] Firefox 162 "can now import data from the Arc browser",[2] and Zen mended its own import of Arc's spaces.[11] | The layout that keeps everything in a panel at the side goes on in Zen and in Arc's successor. That was known on 10 December, and decision 1 stands. What the three have in common is that they take a person's things in: our way in is the bookmarks file ([bookmarks](bookmarks.md), section 5). |
| Tabs | Vivaldi 8.3 lets its vertical tab bar stay "slim, with just favicons showing" until the pointer is on it.[9] | Tabs down the side are still a choice that a person makes, in every browser read. Decision 1 stands: ours are along the top, and only there. |
| Tabs | In Firefox's beta, "the first time a tab group is created, a Tab Groups button is now added to the toolbar".[3] The same page warns that what it lists "may or may not make a final release".[3] | This is the rule our downloads button already follows: it is in the toolbar only from the first download ([downloads](downloads.md), rule DL5). It sharpens "the toolbar holds seven things at most": a new button earns its place by being used, and is not there before. |
| Tabs | Edge 159, of 10 December 2026: "When all tabs are closed, Microsoft Edge asks whether to continue using the browser after the last tab closes", with a setting that keeps the window open.[6] | Our rule closes the window with its last tab, "as both browsers do on Windows and Linux" ([tabs](tabs.md), rule TB5). Edge now treats that as something people do by accident. This is [question 1 for the owner](sketches.md#questions-for-the-owner). |
| Address field | In Firefox Nightly, "the address bar in Firefox Nightly explains why some results are shown, such as when a page was last visited or bookmarked".[4] | Our rows already end with their kind in words: Switch to tab, Bookmark, History ([the address field](address-field.md), rule G9; [sketch 2](sketches.md#2-the-address-field-open-with-what-it-suggests)). Nothing changes. |
| Address field | "Firefox Suggest now offers suggestions in the address bar in Canada."[2] Zen added a way to search one site from the address bar: type its name "and press Tab to search it directly".[11] | Suggestions that come from a service keep spreading. Ours come from the computer alone until the person turns the one switch on ([the direction](../ux-direction.md#54-the-address-field), section 5.4). Searching one site from the field is not taken up; a leading `?` already forces a search (rule S2). |
| Menu | Chrome has "an updated Chrome menu design" with a "new search bar to locate features or change settings faster".[5] | A menu needs a search when it has grown long. Ours has eleven lines ([sketch 6](sketches.md#6-the-menu)), and Settings has its own search field. Nothing changes, and it is a reason to keep the menu to the list of section 5.2. |
| Menu | "Gemini’s side panel in Chrome has a refreshed design".[5] | The side panel is where Chrome's assistant lives. We have neither ([the direction](../ux-direction.md#41-patterns-that-serve-a-business-we-do-not-have), section 4.1, and decision 1). Nothing changes. |
| Protection | Firefox's notes speak of "the site information panel (the shield icon in the address bar)".[1] Vivaldi 8.3: "To set a level for the site you’re on, click the shield icon in the Address Bar"; one of its four usual levels is "Strong: blocks more trackers and ads, sites may break".[9] | One shield in the address field that opens what is true of this site is now the common way: Firefox, Brave (seen) and Vivaldi. It is our site button ([the site button](site-button.md), rule SB1; [sketch 3](sketches.md#3-the-site-buttons-panel)). Vivaldi sets a level for each site; ours has one switch for each site and names the mode, and that stays. |
| Protection | Brave 1.101.63, of 9 December 2026: "Updated the tab page design for Private and Tor windows", and "Improved privacy by proxying requests for search engine icons".[10] | Our new tab page fetches no icon at all, which needs no proxy ([sketch 5](sketches.md#5-the-new-tab-page)). The first page of a private window is still only the four lines of section 5.8 of the direction; no sketch of it was asked for, and private windows are not built. |

## 3. What follows

1. **No decided point is reopened.** Nothing read argues for a sidebar, for tabs down the side, for another search engine, or against the two modes.
2. **One question goes to the owner:** whether closing the last tab should go on closing the window. It is [question 1](sketches.md#questions-for-the-owner) on the sketches' page, with a recommendation.
3. **Four things are sharpened, and the sketches draw them:** a short menu with no search of its own (sketch 6); a toolbar button only once there is something for it (sketch 1, the downloads button); one button for everything about the site (sketches 1 and 3); a suggestion that says its kind in words (sketch 2).
4. **Four things were read and not taken up:** a second, tighter spacing of the toolbar; a level of blocking for each site; searching one site from the address field; a tab list at the side that opens under the pointer. The first three are small and can be asked for later by the people who use the browser; the fourth is ruled out by decision 1.

## 4. Assumptions and limits

- **Nothing was run.** A release note says what a maker chose to announce; it does not show the window. What a browser looks like today on Windows, which is our first platform, is still not known from our own eyes ([the direction](../ux-direction.md#11-assumptions-and-limits), section 11).
- **The makers' pages describe their own products** and are taken at their word for what a feature does, not for how well it works.
- **Two of Firefox's pages are of versions that are not released:** the beta notes [3] and the Nightly notes [4] both say that what they list may not reach a release.
- **One source is a press report** [8]. It is used for one fact, that a layout was removed and came back, and Apple's own page [7] is beside it for what the two layouts are.
- **Dates.** Firefox 157 is of September 2026 [1], Firefox 162 of December 2026 [2], the beta and Nightly notes were first offered in December 2026 [3][4]; Edge 159 is of December 2026 [6]; the press report is of May 2026 [8]; Vivaldi 8.3 is of November 2026 [9]; Brave 1.101.63 and Zen 1.27b are of December 2026 [10][11]. Chrome's page [5], Apple's page [7] and Arc's page [12] carry no date of their own and were read on 20 December 2026.
- **"Nothing changes" is a judgement** in each row where it stands, made against the direction as the owner decided it.

## Sources

Each page was fetched on 20 December 2026. Under each source are the sentences that this note relies on, as they stand on the page.

<!-- sources: generated from the ledger -->

- [1] https://www.firefox.com/en-US/firefox/157.0/releasenotes — Mozilla: Firefox 157.0 release notes (29 September 2026)
  - "Firefox's biggest visual refresh in years is now available, with a modernized look across the browser toolbars, sidebar, menus and individual features, built with our updated design system."
  - "A new compact mode that reduces toolbar and tab spacing to leave more room for web content, useful on smaller screens and in split-screen layouts."
  - "Firefox now shows a warning in the site information panel (the shield icon in the address bar) and in Settings when it has been set up to record its encryption keys"
- [2] https://www.firefox.com/en-US/firefox/162.0/releasenotes — Mozilla: Firefox 162.0 release notes (8 December 2026)
  - "Firefox can now import data from the Arc browser, bringing Arc spaces and favorites over as bookmarks."
  - "Firefox Suggest now offers suggestions in the address bar in Canada."
- [3] https://www.firefox.com/en-US/firefox/163.0beta/releasenotes — Mozilla: Firefox Beta 163.0beta release notes (first offered 7 December 2026)
  - "The first time a tab group is created, a Tab Groups button is now added to the toolbar to quickly find and reopen tab groups."
  - "Warning: Features listed here may or may not make a final release of Firefox"
- [4] https://www.firefox.com/en-US/firefox/164.0a1/releasenotes — Mozilla: Firefox Nightly 164.0a1 release notes (first offered 3 December 2026)
  - "the address bar in Firefox Nightly explains why some results are shown, such as when a page was last visited or bookmarked."
- [5] https://www.google.com/chrome/see-whats-new — Google: What's New in Chrome
  - "Find the tools you need with an updated Chrome menu design. Try the new search bar to locate features or change settings faster."
  - "Gemini’s side panel in Chrome has a refreshed design that makes it easier to find and use the tools you already had"
- [6] https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel — Microsoft Learn: Microsoft Edge release notes for Stable Channel (version 159, 10 December 2026)
  - "When all tabs are closed, Microsoft Edge asks whether to continue using the browser after the last tab closes."
  - "Users can manage the experience through the Keep the Edge window open when closing the last tab setting"
- [7] https://support.apple.com/guide/safari/change-tabs-settings-ibrw1045/mac — Apple Support: Change Tabs settings in Safari on Mac
  - "Separate: Tabs remain in the tab bar, below the toolbar."
  - "Compact: Tabs move up to the toolbar. The active tab is the Smart Search field."
- [8] https://www.macrumors.com/how-to/safaris-compact-tab-bar-back-on-mac-and-ipad — MacRumors: Safari's Compact Tab Bar Is Back on Mac and iPad (13 May 2026)
  - "Apple quietly removed Safari's Compact tab layout"
  - "In macOS 26.4 and iPadOS 26.4, the Compact tab bar is once again available as an alternative to the default Separate layout."
- [9] https://vivaldi.com/blog/vivaldi-on-desktop-8-3 — Vivaldi blog: Vivaldi 8.3 for Desktop: make bad ads sad (5 November 2026)
  - "To set a level for the site you’re on, click the shield icon in the Address Bar."
  - "Strong: blocks more trackers and ads, sites may break"
  - "With Expand Tab Bar on Hover, you can keep the vertical Tab Bar slim, with just favicons showing"
- [10] https://brave.com/latest — Brave: Brave Release Notes (desktop 1.101.63, 9 December 2026)
  - "Updated the tab page design for Private and Tor windows."
  - "Improved privacy by proxying requests for search engine icons."
- [11] https://zen-browser.app/release-notes — Zen Browser: Release notes (1.27b, 16 December 2026)
  - "Fixed spaces imported from Arc having their pinned tabs in reverse order and their folders at the end."
  - "Type the name or address of a site like YouTube, GitHub, Reddit or Wikipedia in the address bar and press Tab to search it directly."
- [12] https://arc.net — The Browser Company: A farewell to Arc (read 20 December 2026)
  - "Arc, the original browser by The Browser Company, is being shut down on December 22, 2026."
  - "Spaces, Folders, and Tab Groups are in Dia and import over with your data intact."

<!-- sources: end -->
