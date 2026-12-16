<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Bookmarks: the star, the page and the suggestions

Issue #345 (the first part of #83's follow-up 12 of [`ux-direction.md`](../ux-direction.md), section 10; import and export as an HTML file is #83 and has its own section at the end). The owner's direction is "familiar and quiet" ([section 5.10](../ux-direction.md#510-downloads-bookmarks-history): the star in the address field adds and edits; the manager is a tab). This page is short on purpose: what the browsers do, what we do, and the rules a test can check. Everything is kept in the profile on this computer, and nothing is sent anywhere.

## 1. What the browsers do

| | Firefox | Chrome |
| --- | --- | --- |
| The star | In the address bar. It turns blue when the page is bookmarked, and a small window opens to name, move or tag it. Clicking it again opens the same window to edit.[1] | At the right of the address bar.[2] |
| Folders | Three roots (Bookmarks Menu, Toolbar, Other); a folder is chosen in the small window.[1] | The bookmarks bar, Other bookmarks, folders inside them.[2] |
| The bar | Shown on a new profile (seen, `ux-direction.md` section 5.2); the Toolbar folder is what it shows.[1] | Turned on from the menu.[2] |
| Where they are managed | The Library window, Ctrl+Shift+O.[1] | A page, the Bookmark Manager, Ctrl+Shift+O.[2] |
| Finding one | The address bar suggests them; the Library has a search field.[1] | The address bar, by typing `@bookmarks`, the menu, or the manager.[2] |
| Ctrl+D | Bookmark this page.[3] | Bookmark this page.[3] |

## 2. What we do, and why

- **BK1. The star is inside the right end of the address field,** a button named "Bookmark this page". It is a stop of Tab after the field. Chrome and Firefox put it there, so nobody has to look for it.[1][2] Its picture is a star, empty or filled, and it never carries colour alone: its name changes too, to "Edit this bookmark" when the page is kept.
- **BK2. One press keeps the page, and nothing opens.** The star fills, the status line says "Bookmark kept" and a screen reader hears it. The bookmark goes to the top level, named by the page's title (the address if it has none). Firefox opens a window here; we do not, because a second small window is more to build, to reach with the keyboard and to read aloud, and the page of BK5 already edits.
- **BK3. Pressing the star of a page that is kept opens the bookmarks page, with that bookmark's edit form open.** Firefox and Chrome both edit on the second press. Nothing is removed by a slip of the star.
- **BK4. Only pages of the web are kept:** `http`, `https` and `file`. The new tab page, the settings, the report and `about:` pages have no star press; the star is there, greyed, and says why in its description ("This page cannot be bookmarked"); its name stays "Bookmark this page".
- **BK5. The bookmarks page is `about:bookmarks`,** a tab like Settings, drawn by the window and asking the engine for nothing. There is one in a window: the command, the star and the address bring forward the tab that shows it, and a closed one comes back with "Reopen the last closed tab" ([tabs](tabs.md)). It has: the heading "Bookmarks", a search field "Search bookmarks", the button "New folder", and the list of folders and bookmarks as the person ordered them. A bookmark row has its name (a button that opens the page in this tab), its address, and two buttons, "Edit" and "Delete". A folder row has its name, "Edit" and "Delete", and what is in it is indented below it. Chrome's manager is a page too.[2]
- **BK6. Edit** opens a form in the row: Name, Address and Folder (a button that goes to the next folder, the top level included), with "Save" and "Cancel". Enter in a field saves, Escape cancels. An address that is not one of BK4's kinds is refused in words, and the form stays. A folder has only its name.
- **BK7. Delete takes it away at once, and says so with a way back:** "Deleted: Name" with the button "Undo", which puts it back where it was. Deleting a folder takes what is in it, and the line says how many ("Deleted: Name and 3 bookmarks"). The line stays until the next change or until the page is left. This replaces a question for every deletion, which people answer without reading.
- **BK8. Search finds what contains every word typed,** ignoring case, in the name or the address, as the address field does (rule G4 of [the address field](address-field.md)). While there is text in the search field the list is flat, and each result says its folder.
- **BK9. Kept in the profile folder,** in one file, `bookmarks.json`, written to a temporary file and renamed, so that a crash leaves the old or the new file. A file that cannot be read is left where it is, untouched, and nothing is written while it stays unreadable; the page starts empty and says so. With no profile folder the bookmarks last as long as the window.
- **BK10. No bookmarks bar yet.** Section 5.2 of the direction shows the bar on the new tab page only. It is a second row of things to build, to reach with Tab, and to read aloud, and the manager and the suggestions already find a bookmark. It is a follow-up, with the new tab page's own list.
- **BK11. The address field suggests bookmarks as the person types.** The rules are those of [the address field](address-field.md), section 4, for the one kind that exists: the panel opens when the text changes by typing (G3), a page matches when every word is found (G4), up to seven rows, because no other kind has rows to take the places (G5, G6), ordered by where the first word is found (G7; the rest of G7 has no visits to use, so ties go to the one added last, then to the address), each row named by its title and address with the words "Bookmark" at its end (G9). Down and Up move the highlight, Enter opens the highlighted row in this tab, Escape closes the panel, a click on a row opens it. Building the list sends nothing: no request, no name lookup, no icon fetched (G2). Left out here, and for the address field's own ticket: the Enter line, open tabs and history rows, and rows from a search engine.
- **BK12. The commands:** `bookmark.add` ("Bookmark this page", Ctrl+D) and `bookmark.show` ("Bookmarks", Ctrl+Shift+O). Both are the keys Firefox and Chrome share.[1][2][3] Pressing Ctrl+D on a kept page does what BK3 says.

## 3. What a screen reader is given

The page is a document named "Bookmarks". The search field is a search field named "Search bookmarks". The list is a list named "Bookmarks"; a row is a list item named by the bookmark's name and address; its buttons are "Edit: Name" and "Delete: Name". A folder row says "folder, 3 bookmarks". The line of BK2 and BK7 is a polite status. The star is a button; the panel of BK11 is a list box named "Suggestions", each row an option "Name, address, bookmark", and the address field says that it has a list. Windows' UI Automation reads the star and the page, and `uia-expected-bookmarks-tree.txt` has the expected tree.

## 4. Tests

| Test | What it does |
| --- | --- |
| `bookmarks_page` (a page test, no window) | Keeps a page with the star's command; finds it on the page by search and in the address field's suggestions; edits its name; moves it into a new folder; deletes it and undoes the deletion; deletes it again; starts the browser again on the same profile folder at each stage and reads what was kept. |
| Unit tests of `bookmarks/` | The file is written and read back; a damaged file is left alone; matching and order of suggestions; the page's keys; the HTML of section 5 (after #83). |
| `access.rs` | The tree of `about:bookmarks` equals `uia-expected-bookmarks-tree.txt`; the star is in the main tree. |
| `--check-start-pages` and the strace step | The step "No network call while the window's own pages open (strace)" has a run for `about:bookmarks` with a new profile folder, beside the run for `about:settings`: opening the page, with its file read from the folder, causes no internet connection (the check of #78). The page test of the row above keeps, finds and edits with no window and so with no network code at all; keeping a page from the window and typing in the address field are in the same program as the page, which has no network call of its own for them. |

## 5. Import and export as an HTML file (#83)

Written when #83 is built, in the pull request that closes it.

## Sources

Read on 13 December 2026.

- [1] Mozilla Support, "Bookmarks in Firefox": https://support.mozilla.org/en-US/kb/bookmarks-firefox (the star, the edit window, folders, the Library and Ctrl+Shift+O).
- [2] Google Chrome Help, "Create, find and edit bookmarks in Chrome": https://support.google.com/chrome/answer/188842?hl=en&co=GENIE.Platform%3DDesktop (the bookmark button to the right of the address bar, the bar, the Bookmark Manager, `@bookmarks`).
- [3] The key lists of both browsers, as read for [commands.md](commands.md), section 5 (its sources 1 and 2): Ctrl+D is "Bookmark this page" in both. Ctrl+Shift+O opens the Library in Firefox [1] and the Bookmark Manager in Chrome (https://support.google.com/chrome/answer/157179, the "Google Chrome feature shortcuts" part).
