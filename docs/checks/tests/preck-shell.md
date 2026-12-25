<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of `preck-shell`

What the rows of the table [Tests of each crate](../../checks.md#tests-of-each-crate) say more about.

## `cargo test -p preck-shell --no-default-features`

- `src/access.rs`: Among them is the accessibility tree of the window (`preck/shell/src/access.rs`, issue #116), which they read back with AccessKit's own reader and which must have a node, with a name and a role, for every control.
- `src/commands.rs`: The commands and their keys (`preck/shell/src/commands.rs`, issue #73), which they compare with the page `docs/design/ux/commands.md` (the same names, labels and keys on Windows and on Linux, no key twice, and a source for every key of Firefox and Chrome), so that the page and the code cannot drift.
- `src/field.rs`: The address field's text, caret and selection (`preck/shell/src/field.rs` and `access.rs`, issue #118), which they read back from the tree for short, empty, long, accented, backwards and too-far carets, and the self-check's script of what an assistive tool does to the field.
- `src/focus.rs`: The keyboard focus of the window (`preck/shell/src/focus.rs`, issue #117), which they drive with Tab, Shift+Tab and F6 and which the accessibility tree must report as the focused node.
- `src/loading.rs`: The moving line (`loading.rs`): that it does not fill up, that it stands still with less motion, and that a screen reader is told "Loading {host}" once and "Page loaded" once and nothing in between (rules NG2 and NG3).
- `src/report_page.rs`: The report page (issue #291, `report_page.rs`, `access.rs`, `check.rs`) is tested with the table of its text (`broken/report.rs`): what is chosen and ticked, which stops there are and in what order Tab visits them, that Copy copies the text and nothing else, and the nodes of the page.
- `src/settings/`: The tables of the settings page (issue #285, `docs/design/ux/settings.md`, rule ET1) are unit tests in `preck/shell/src/settings/`: the keys of section 5.5, the searches of 6.3, the putting back of 7.3, the file of 8.2, the older profiles of 9.2 and the runs of keys of 10.3, and the words of the page.
- `src/settings/place.rs`: the field of the place in Settings (`settings/place.rs`) lists the towns, takes Down, Up, Enter and a click, keeps a town under the name that the list shows it, refuses a name that the list does not have, and says that no town is found.
- `src/settings/towns.rs`: The list of towns (issue #374, `preck/shell/src/settings/towns.rs`, `preck/shell/data/towns/`) is held to its file: every line is a comment or a row that can be read, the first line is the credit that the licence asks for, there are 31,721 rows in 244 countries (the figures of the `README.md` beside it), no two rows read alike (compared as written and with capital letters taken as small ones), a region is added where a name and a country are not enough and only there, a search by the beginning of a name finds the larger towns first and is not told apart by capital letters, marks on letters or spaces, and a name that is typed and not picked is no town.
- `src/site.rs`: The site button and its panel (issue #278, [`design/ux/site-button.md`](../../design/ux/site-button.md);
  `site.rs`, `site_button.rs`, `counter.rs`, `switch.rs`, `icons.rs`, `panel.rs`, `site_state.rs`, and the button's and the panel's nodes in `access.rs` and `focus.rs`), which they test with the tables of the specification, ported from its model: the 25 pages of section 3.4, the ten kinds of connection of section 4.2, the 13 examples of counting of section 6.3, the five cases of the switch of section 7.3, the four shapes drawn in one colour and told apart at each scaling and in each palette (rule SB6), the words of the panel (none mentions a donation), the keyboard going through the panel and staying in it (rules SK1 to SK3), and the nodes that a screen reader is given for the button and the panel (section 10).
- `tests/bookmarks_page.rs`: The page test of bookmarks (issue #345, section 4 of [`design/ux/bookmarks.md`](../../design/ux/bookmarks.md), `preck/shell/tests/bookmarks_page.rs`) runs in this command, as the page test of the settings does: it needs no window and no engine.
  It keeps a page, finds it on the page of bookmarks by search and through the suggestions of the address field, edits its name, moves it into a folder, deletes it and takes the deletion back, and starts again on the same profile folder after each stage, reading what was kept.
  The tree of the page of bookmarks and the names of the star are tested in `access.rs`, against `preck/shell/uia-expected-bookmarks-tree.txt`.
  Import and export as an HTML file (issue #83, section 5 of the same note) are tested in the same command: `preck/shell/src/bookmarks/html.rs` (what is written is read back;
  the forms of Firefox's and of Chrome's files;
  the forgiving cases) and `transfer.rs` (the typed place, free names, refusals, the folder an import goes into), and the page test imports the two files of `preck/shell/tests/data/` through the form with the keys of a person, finds their folders after a restart, exports, reads the export back as the same folders and pages, and checks that an existing file is never replaced and that a whole import is taken back with Delete and Undo.
  Those two files are made to the structure of the browsers' real exports, not copied from them;
  the reviewer imports a file that Firefox itself exported and one from Chrome.
- `tests/history_page.rs`: The page test of history (issue #358, [`design/ux/history.md`](../../design/ux/history.md), `preck/shell/tests/history_page.rs`) runs in this command in the same way, with no window and no engine: three pages are visited and found on the page of history and through the suggestions of the address field, one is deleted, a whole site is deleted and both are taken back, the window is started again on the same profile folder after each stage and what was kept is read, a page that is a bookmark is offered once, with the setting "Keep a list of the pages I visit" turned off on the page of settings with the keys of a person a visit changes nothing in the profile folder, and a file that cannot be read is left as it is.
  The tree of the page of history is tested in `access.rs`, against `preck/shell/uia-expected-history-tree.txt`.
- `tests/other_programs.rs`: the window starts other programs, such as the file manager, with `preck_process::start_program` and not with Rust's `Command` (issue #1066). It reads the source of `download_manager.rs`. It also reads `main.rs`: the window takes back the default handling of `SIGCHLD` at its start, for the programs that a library starts, such as the file window (issue #1269).
- `tests/settings_persist.rs`: The test of the page across a restart (`preck/shell/tests/settings_persist.rs`, test ET6 and rule EN3) is part of the same command: a setting is changed on the page with the keys of a person (Tab to it, Enter, Down, Enter), the settings are written to a profile folder, and the folder is read again as the window does at its start.
  The text size is found as it was left, with its mark "Changed by you" and its "Put back: …" button, and "Put back" gives the usual value, which is kept as well.
  A setting that `fixed-settings.json` fixes cannot be changed, and the page says why;
  an entry of the file that is not used is listed;
  a word of a setting's sentence finds it;
  and a file of settings that cannot be read is left exactly as it was, with the page saying so.

## `cargo test -p preck-shell --test animating_page`

The page test of what script animations cost (issue #663, `preck/shell/tests/animating_page.rs`).
The engine loads an empty page from a server on the loopback address, and the test runs scripts in it and looks whether the page still asks for rendering updates.
It must not for an animation that has ended or is paused, for one without an end whose element is not displayed, removed or never added, or for `play()` without a timeline; it must for one that moves, and again when a hidden element is shown.
An element inside an inline SVG counts as shown while its `<svg>` is (issue #849).
A CSS animation that the style drops must reject `finished` on a page that stands still, and an animation that changes nothing visible must still run to its end.
200 elements that are made, animated and removed must be collected, and of 1000 filled animations on one element one must stay and the others must be collected.
The time for a frame must grow in line with the number of animations (issue #1043): 800 of them, each on its own element, may take at most 11 times as long as 100 when one is sought or all are, and at most 5 times as long in rendering updates with filled ones; a ratio does not depend on the speed of the machine.
It needs no display.
If it fails, the printed lines say which case; the code is `components/script/dom/animations/` and `document/script_animations.rs`.

## `cargo test -p preck-shell --test blocker_no_tab`

The page test of the requests that the content blocker could miss (issue #787, `preck/shell/tests/blocker_no_tab.rs`).
A server on the loopback address says what reached it.
A page sends a beacon, a `keepalive` request, both kinds of policy report (`report-uri` and `report-to`), a notification with an icon, a picture and a badge, and the requests of a dedicated and of a shared worker to another host that the one made-up rule stops: with blocking switched off for the site each arrives, and with it on none does, each is put to the blocker with the page's address (under `no-referrer`) and its kind, and each stop is counted for the page.
A download that the window asks for itself is not stopped.
Then a tab is closed with a beacon on the way, which the server then sends on to the other host, with a beacon each of a frame of another site and of a sandboxed frame on the way, and with a shared worker that a second tab goes on using: the beacons and the worker's next request are stopped with the closed page as their source, which is also the page the switch is asked about, and counted for no other tab, and arrive where blocking is off;
when the history is cleared after the tab was closed, the frames' beacons are stopped with no known page as their source.
The `keepalive` requests of issue #876 are among them: one under way when the tab is closed and one sent from `pagehide` as the tab closes are stopped with the closed page as their source, and arrive where blocking is off; one sent from `pagehide` as a page is left for another arrives (with blocking off).
It needs no display and runs on Linux only, like the test below.

## `cargo test -p preck-shell --test blocker_page`

The page test of the content blocker (issue #248, test BT3 of [`design/blocker-lists.md`](../../design/blocker-lists.md), `preck/shell/tests/blocker_page.rs`).
The test starts a small server on the loopback address, loads a page into the engine with the blocker's lists (two made-up rules), and asks the server what reached it: the page's own document is loaded and is not put to the blocker;
a script from another host that the lists stop is put to the blocker and never reaches the server (no connection is made);
a script from the page's own host that they let go is put to the blocker and arrives;
the icon that the engine asks for when a page names none (`/favicon.ico`) is put to the blocker, stopped by a rule, and never reaches the server;
a frame of the page that goes on by its own script to a host that the lists stop is asked about as a frame, and that address never reaches the server (issue #717);
and a script whose server redirects to a host that the lists stop is let go, the blocker is asked again about the address that the redirect points to (`redirect_url`, issue #249), and that address never reaches the server.
The same engine then loads a second page of the same server whose head says `<meta name="referrer" content="no-referrer">` (issue #248, round 2): the engine applies the referrer policy before it tells the window about a request, so every request's referrer is empty, and the test checks that the tracker is still asked about as a third party of the page that made the request, stopped and never connected to, that the page's own script arrives, that the redirect's target is stopped, and that every question about this page names this page and not the previous one (issue #389: the tab's own address names the previous page for a moment after a load starts, so the page comes from the request, `WebResourceRequest::page_url`).
Then come two pages with a frame whose address the lists stop (issue #853), one from the start and one that the page sends its frame on to while it loads: each page finishes loading and gets its `load` event, the frame keeps the document it had, and the address never reaches the server.
It needs no display, since the engine draws in software, and no network beyond the loopback address.
It runs on Linux only: the engine's build for it is the one the window's step has made, and the loopback server is the only part that would differ on Windows.

## `cargo test -p preck-shell --test keep_awake`

What the window asks of a Linux desktop while a page holds a screen wake lock (issue #1152, `preck/shell/tests/keep_awake.rs`), against a screen saver that stands in, on a message bus of the test's own (`dbus-daemon`).
Without a screen saver on the bus there is nothing to give the engine; with one, a lock holds it off, the end of the lock gives it back, and so does the end of the engine.
It needs no display.

## `cargo test -p preck-shell --test kept_page`

What websites keep from one run to the next (issue #1126, [`design/ux/data-folder.md`](../../design/ux/data-folder.md), `preck/shell/tests/kept_page.rs`).
The test runs itself several times on one folder, each run with the engine and no window, against a small server on the loopback address.
After a first run that set them, a cookie with an expiry date and `localStorage` are there in the next run; a session cookie and `sessionStorage` are not, and neither the session cookie's value nor that of a cookie that expired during the run is in the cookie file.
A run that clears cookies and site data without opening the site leaves the run after it nothing.
With "Delete cookies and site data on close", a run leaves no cookie or HSTS file and the next one reads nothing; so does a start after a run that was killed.
It needs no display.
How the window uses this, and that a second start's text that is no address is refused, is a unit test with the engine (`preck/shell/src/app/kept_tests.rs`).

## `cargo test -p preck-shell --test permission_page`

The page test of permission questions (issue #322, sections 14.2 to 14.4 of [`design/ux/permission-prompts.md`](../../design/ux/permission-prompts.md), `preck/shell/tests/permission_page.rs`).
The test starts a small server on the loopback address, and a page that asks for notifications and writes the answer it got into its title, and does what the window does with the engine (`Held::step`, `Permissions`, the profile folder).
With no click first, the request is refused quietly, the page's title says `asked:default` (the request was refused and nothing is remembered, so the page may ask again), there is no question, and the panel has the row "asked, not answered" (rule PG3).
After a click the question appears, for "Show notifications?", and the page is not answered until the person answers;
a press on "Allow this time" in the first half second does nothing (rule PQ10; the test holds the clock of the rules for this press, `Permissions::hold_clock`, so a slow machine does not change the outcome, issue #1545). "Allow this time" gives the page what it asked for in this tab and writes nothing to the profile;
after a restart the question comes again. "Block" refuses, is written, and after a restart the page is refused at once with the label "Notifications blocked" and the row "blocked"; "Remove" forgets it, in the file too. "Always allow" gives the page what it asked for, is written with the day of last use, and after a restart the page is allowed with no question.
A key press brings the question as a click does, with a page that asks 300 milliseconds after a key went down on it (issue #331);
Escape, and Shift pressed on its own, do not, and that page is refused quietly (rule PG1).
Issue #332 added four checks, in the same test.
While a question is open a timer of the page goes on (a counter raised every 100 milliseconds keeps rising, rule PQ5).
In one document, with no reload: a request with no click is refused and then asks again at the next click;
after "Allow this time" or "Block" the page is answered again with no question, and after "Remove" (`Engine::reset_permission`) the same document is asked again, for each of the two;
a question closed with no answer tells the page `default`, not `denied`, and writes nothing.
A page with two frames: a frame of the page's own origin asks, the question names the page, the window is told that it is a frame and gives its origin, and "Remove" reaches the frame's document;
a frame of another host (`127.0.0.2`) is refused with no question and told `denied`.
Issue #334 added the clipboard, in the same test: a page that writes to it after a click is told it did, with no question;
the same page's write 5.6 seconds after that click, and a write 800 milliseconds after a page loads with no click, are rejected with `NotAllowedError`, with no question, and do not replace the text (the read that follows gets the text of the first write);
a page that reads with no click first gets a rejected promise (`NotAllowedError`) and no question, and the panel has the row "asked, not answered";
after a click the question "Read your clipboard?" comes and "Allow this time" gives the page the text that the first page wrote;
a second read 5.6 seconds after the click is refused with no question, also though it is allowed (rule PA5);
a click again reads with no question;
after "Remove" the same click asks again, and "Block" refuses it.
When a step fails, the process ends with a segmentation fault while the engine is stopped, and the log shows only `signal: 11` unless the test is run with `-- --nocapture`, which prints the line that failed.
It needs no display, and no network beyond the loopback address.
