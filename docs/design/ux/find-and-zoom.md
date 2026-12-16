<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Find in the page, and zoom

Issue #365 ([`ux-direction.md`](../ux-direction.md), section 3.2 and the table of section 5 of [commands](commands.md)). The owner's direction is "familiar and quiet" (decision 1, section 7): where Firefox, Chrome and Edge agree we do the same, and we leave out what only some of them have. This page is short on purpose: what the browsers do, what we do and why, and the rules a test can check. Nothing here is sent anywhere, and what is kept is kept in the profile on this computer.

## 1. What the browsers do

| | Firefox | Chrome | Edge |
| --- | --- | --- | --- |
| Opening find | Ctrl+F; a bar at the bottom of the window.[1] | Ctrl+F or F3 (the key list).[3] Assumption: a box at the top right, over the page; no help page describes it, and Chrome was not run for this page. | Ctrl+F; a bar at the top right.[5][6] |
| What the bar holds | A field, Next and Previous, the options Highlight All, Match case, Match diacritics and Whole words, the match count ("2 of 3") and "Phrase not found", and a close button.[1] | Assumption, as above: a field, the count, up and down arrows, a close button, no options. | A field, the count ("1/33"), up and down arrows, an options menu (whole word, diacritics), a close button; the options start off.[6] |
| Searching | While typing: the first match is highlighted as you type.[1] | Assumption, as above: while typing. | While typing.[6] |
| Next and previous | Ctrl+G or F3; Shift+Ctrl+G or Shift+F3 (also with the bar closed).[1] | Ctrl+G; Ctrl+Shift+G.[3] | Ctrl+G; Ctrl+Shift+G; Enter and Shift+Enter in the field.[5][6] |
| Highlight | The current match in one colour, and all of them with Highlight All.[1] | Assumption, as above: the current match in orange, the others in yellow. | The current match in orange, the others in yellow.[6] |
| Closing | Esc, or the close button; "cancel highlighting".[1] | Assumption, as above: Esc or the close button. | Esc or the close button; the highlighting goes with it.[6] |
| Zoom keys | Ctrl+Plus, Ctrl+Minus, Ctrl+0.[1][2] | The same.[3][4] | The same.[5] |
| Steps | 20 to 200 per cent in steps of 10, then 220, 240, 260, 280, 300, 400, 500 (the list of its source).[7] | 25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500 per cent (the list of its source).[8] | Not looked at. |
| Where it is kept | Per host name, in the profile, after the browser is closed.[2] | Per site; the list is in Settings, "Zoom levels", where each can be removed.[4] | Per site; the list is in Settings, "Zoom levels".[9] |
| The indicator | The number in the address bar when the zoom is not the default; pressing it, or the number in the menu, resets.[2] | An icon in the address bar when the page is not at its default zoom.[4] | The same kind of icon.[9] |
| The default | A "Default zoom" in Settings; sites already set keep theirs.[2] | "Page zoom" in Settings, Appearance.[4] | "Default page zoom" in Settings.[9] |

## 2. What we do, and why

Find, in the window of a page of the web (the new tab page, the settings and the other pages of the window's own have no engine page to search; on the settings page Ctrl+F is still that page's search field).

- **FP1. Ctrl+F opens a find bar for the tab that is shown, with the keyboard in its field.** The keys are those of all three browsers.[1][3][5] F3 is not the key that opens it: it steps to the next match, as Firefox has it.[1]
- **FP2. The bar is a row of its own between the toolbar (and the line of a message) and the page,** and covers nothing. Firefox's is a row too, at the bottom;[1] Chrome and Edge draw a box over the page's corner,[3][6] which hides what is there and has to be moved out of the way of the keyboard's focus (WCAG 2.2, 2.4.11: focus is never covered). Our window already draws its messages in a row between the toolbar and the page (`broken-site.md`, rule NM3), so the page is only a little shorter while the bar is open. The bar is the same at every size of the text setting.
- **FP3. It holds** a field named "Find in page", a count, and three buttons: "Previous match", "Next match" and "Close find bar". Tab goes through them in that order, after the address field and the star, and before the page. The count reads "2 of 3", "No matches" while the field has text and nothing is found, and nothing while the field is empty; a screen reader hears it as a polite status when it changes.
- **FP4. There are no options.** Chrome has none and Edge hides its two behind a menu that starts off.[3][6] Firefox's four are what makes its bar wide. The search ignores case, and does not tell "e" from "é" apart (an accented letter is not folded to its base letter; "résumé" is not found by "resume"), and finds a part of a word. If people ask for the options, they are added in the pull request that builds them. **Highlight all is not there either:** it needs the engine to paint every match, which its embedding API has no call for (section 3). The current match is selected in the page, which every page paints, and scrolled to the middle of the page; the count says how many there are.
- **FP5. The page is searched while the person types, from the top,** and the first match is current. Enter, F3 and Ctrl+G go to the next; Shift+Enter, Shift+F3 and Ctrl+Shift+G to the previous. After the last match the next is the first, and after the first the previous is the last, and the count says which ("1 of 3"). The keys of next and previous work when the bar is closed too, as Firefox's do,[1] and then open it.
- **FP6. Escape in the bar closes it and puts the keyboard on the page.** The selected match stays selected, as in Chrome, so that Tab from it reaches the link it is in; the close button does the same. The text typed stays in the window until it is closed, and is in the field, selected, when the bar is opened again: Firefox and Chrome do this. **It is never written to the disk.**
- **FP7. What the bar searches:** the text that the page shows, in the top document and not in its frames, across the tags inside one block ("wo" in bold and "rd" after it is "word"), with runs of white space as one space. Text that is hidden (`display: none`, `visibility: hidden`), script, style and `template` are not searched. Text inside a field that the person can write in is not found.
- **FP8. The bar belongs to the window, not to the tab:** showing another tab closes it, and so does a new document in the tab. Firefox and Chrome keep one bar per tab; ours is simpler and loses only the text, which the window remembers (FP6).
- **FP9. Nothing is sent, and the engine is not changed.** The page is searched with a script that the window runs in the page and that returns a count and a place; the script has no network call and does not change the page's text or tree, only its selection and scroll. It runs in the page's own world, as the engine's embedding API has no other: a page that replaces `Array.prototype.indexOf` or `getSelection` can give a wrong count, and a page can see that its selection changed, as it can when the person selects text. That is a limit, not a choice (section 3).

Zoom, in the window of a page of the web.

- **PZ1. Ctrl+Plus and Ctrl+= zoom in, Ctrl+Minus zooms out, Ctrl+0 goes back to the default,** and so does Ctrl+wheel (up zooms in) with the pointer over the page. The steps are Chrome's, 25 to 500 per cent:[8] 25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500. A step goes from the zoom the page has to the next larger or smaller step in the list, so a page at 120%, which a file can hold, goes to 125% and then to 150%. Ctrl+= is the same key as Ctrl+Plus on a keyboard where Plus needs Shift; the Shift that types a plus is not counted as a modifier of the key.
- **PZ2. It is kept for the host name,** as Firefox does and as Chrome's list shows:[2][4] every page of `example.org` has the zoom that was last set on one of them, and `docs.example.org` has its own. Hosts that are numbers, `localhost` and the like are hosts too. A page with no host (a file, `about:`, `data:`) is zoomed for the tab only, until the tab shows another page.
- **PZ3. It is kept in the profile folder,** in `zoom.json`, written to a file beside it that is then put in its place (as `bookmarks.json`, rule BK9). A file that cannot be read is left exactly as it is, and nothing is written over it in that run. With no profile folder the zoom lasts as long as the window. The file is a list of the hosts that the person zoomed, which is a record of where they have been: it is never sent anywhere, and [clearing the data](#4-what-is-left-for-others) has to include it.
- **PZ4. The default is the setting "Zoom for web pages"** (#285): a page with no entry opens at it, and a zoom that comes back to it removes the entry, so that a later change of the setting is followed. "Reset" (Ctrl+0) is a return to the default, as in Firefox and Chrome.[2][4]
- **PZ5. The indicator is a button inside the address field, before the star,** that is there only while the page's zoom is not the default: its words are the number ("150%"), its name is "Zoom 150%", its description is "Press to go back to 100%" (the default's own number), and pressing it does what Ctrl+0 does. It is a stop of Tab between the address field and the star. Firefox shows the number and resets on a press;[2] Chrome shows an icon that opens a small panel,[4] which would be one more panel to build and to read aloud. The issue says "when not 100%": the default is 100% unless the person changed it, and a person who chose 150% as their default is not told on every page that it is 150%, which is what both browsers do.
- **PZ6. Only pages of the web are zoomed.** The window's own pages follow the text size setting (`settings.md`), and the keys do nothing there.
- **PZ7. Each tab has the zoom of its page** and the zoom follows the page when the address changes to another host, and when a tab is shown again.

## 3. What is not built, and the limits

- No highlight of all matches, no case, whole word or diacritics options, no search in frames, no search inside fields (FP4, FP7).
- The engine has no call for finding text. `WebView::evaluate_javascript` is the one call that reads and selects in a page, so find is a script (FP9) and **the engine is not changed**.
- Only the selection of the current match tells the person where it is: a page that stops selection (`user-select: none`) shows no mark, though the page is scrolled to the match.
- The page's own zoom setting (`devicePixelRatio`) moves with the zoom, and a page can read it: that is the sentence the setting already has ("a page can work out that it is zoomed").

## 4. What is left for others

Clearing the data (#358) has to take `zoom.json` into "site data", and the zoom list may want a place in Settings like Chrome's (a list with a way to remove a site). Neither is built here.

## 5. What a screen reader is given

The bar is a group named "Find in page", holding the text field "Find in page" (its value is the text), a status with the count, and the buttons "Previous match", "Next match" and "Close find bar". The indicator is a button named "Zoom 150%" with the description "Press to go back to 100%". `uia-expected-find-tree.txt` has the tree with both.

## 6. Commands

`find.open` (Ctrl+F), `find.next` (F3, Ctrl+G), `find.previous` (Shift+F3, Ctrl+Shift+G), `find.close` (no key: Escape in the field is the field's), `zoom.in` (Ctrl+Plus, Ctrl+=), `zoom.out` (Ctrl+Minus), `zoom.reset` (Ctrl+0). The rows and the notes are in [commands](commands.md) (note 16). Where both browsers list the same key we took it. Ctrl+= is not in either list; it is the key under the Plus on a keyboard of the US form, and both browsers accept it (it is the same key press as Ctrl+Plus there). F3 as a way to open the bar (Chrome) is not taken, since Firefox uses it for the next match.[1][3]

## 7. Tests

| Test | What it does |
| --- | --- |
| `find_page` (a page test, the engine and no window) | Serves a page that has a word three times, hidden and script copies of it, and the word split by a tag; finds it (3), steps through the three matches and round to the first, back to the last, reads where each is selected, finds nothing for a word that is not there, closes; zooms the site's host to 150%, writes the file, starts again from the file, applies the zoom to a page of the engine and finds the word at 150% (the page reports `devicePixelRatio` 1.5 and the same three matches), resets. |
| Unit tests of `find/` and `zoom/` | The bar's machine (opening, typing, steps, wrap-around, closing, the words of the count); the script's answer is read, and a wrong answer is refused; the steps of the zoom; the file is written and read back, a damaged file is left alone, a host and a tab are kept apart. |
| `commands.rs` | The table and this page agree, and no key is used twice. |
| `access.rs` | The tree with the bar open and a zoom indicator equals `uia-expected-find-tree.txt`. |

## Sources

Read on 16 December 2026.

- [1] Mozilla Support, "How to search the contents of the current page for text or links": https://support.mozilla.org/en-US/kb/search-contents-current-page-text-or-links (the Find bar at the bottom, the four options, the count, Esc, Ctrl+G and F3, Shift+Ctrl+G and Shift+F3).
- [2] Mozilla Support, "Font size and zoom - increase the size of web pages": https://support.mozilla.org/en-US/kb/font-size-and-zoom-increase-size-of-web-pages (Ctrl and + - 0, "saved per hostname", the number in the address bar, "Default zoom").
- [3] Google Chrome Help, "Chrome keyboard shortcuts", the "Windows & Linux" part: https://support.google.com/chrome/answer/157179?hl=en&co=GENIE.Platform%3DDesktop ("Open the Find Bar to search the current page": Ctrl+F or F3; Ctrl+G; Ctrl+Shift+G; Ctrl and +, Ctrl and -, Ctrl+0). The box at the top right and the count are what Chrome draws; its help page has no description of it.
- [4] Google Chrome Help, "Change text, image & video sizes (zoom)", Computer: https://support.google.com/chrome/answer/96810?hl=en&co=GENIE.Platform%3DDesktop (the keys; "Manage zoom levels for specific sites" under Site Settings, "Zoom levels"; "Page zoom" in Appearance).
- [5] Microsoft Support, "Keyboard shortcuts in Microsoft Edge": https://support.microsoft.com/en-us/microsoft-edge/keyboard-shortcuts-in-microsoft-edge-50d3edab-30d9-c7e4-21ce-37fe2713cfad (Ctrl+F "Open find on page", Ctrl+G, Ctrl+Shift+G, F3 "Find in the current tab", Ctrl+Plus, Ctrl+Minus, Ctrl+0).
- [6] Not Microsoft's own page, which could not be found: WindowsFAQ, "How to find text on a page in Edge", https://windowsfaq.jp/microsoft-edge/how-to-use-find-on-page (a bar at the top right, the count "1/33", Enter and Shift+Enter, the two options off by default, Esc closes and the highlighting goes; current match orange, the others yellow), and Windows Central, "How to use Find on page in Edge for Windows 10": https://www.windowscentral.com/how-use-find-page-function-edge-windows-10 (the arrows and Enter). Read for what Edge draws, not for what it promises.
- [7] Firefox source, `modules/libpref/init/all.js`, the preference `toolkit.zoomManager.zoomValues` (".2,.3,.4,.5,.6,.7,.8,.9,1,1.1,1.2,1.3,1.4,1.5,1.6,1.7,1.8,1.9,2,2.2,2.4,2.6,2.8,3,4,5"): https://github.com/mozilla-firefox/firefox/blob/main/modules/libpref/init/all.js. This is its list on the main branch on the day; the help page lists none.
- [8] Chromium source, `third_party/blink/common/page/page_zoom.cc`, `kPresetBrowserZoomFactorsArray` (0.25, 1/3, 0.5, 2/3, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0): https://github.com/chromium/chromium/blob/main/third_party/blink/common/page/page_zoom.cc.
- [9] Edge's "Zoom levels" and "Default page zoom" in Settings: Microsoft Edge Learning Center, "Easier Browsing with Accessibility Settings", https://www.microsoft.com/en-us/edge/learning-center/easier-browsing-with-accessibility-settings (a search result's own words: "Change the default page zoom levels for all webpages ... Settings > Cookies and site permissions > Zoom levels"; the page itself was not opened).
