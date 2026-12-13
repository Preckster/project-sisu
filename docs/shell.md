<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The browser window

`preck-shell` is the first slice of the browser's interface: a window that shows a page, with an address bar and Back, Forward and Reload buttons. The window is written from scratch in [Iced](https://iced.rs), a native Rust toolkit. The engine is Servo, used through its embedding API, in the same process. The roadmap puts the interface under *Engine, Architecture (Interface)*.

This page says how to build and run it, how the engine's picture gets into the window and what that costs, what is in the window and what is not, and where it was tested.

![The window after the self-check: the tab row, Back, Forward and Reload, the address bar with its text selected and the focus in it, the second test page, and a panel drawn by the window over the page.](images/shell-window.png)

*The window after its self-check (see [The self-check](#the-self-check-and-the-screenshot)), taken in a virtual display on Linux. The address bar has the keyboard (a blue ring round it, and all its text selected, as after Ctrl+L). The grey panel in the bottom left corner is drawn by the window over the page; the check shows it on purpose.*

## What it is

A package in `preck/shell/`, `preck-shell`, which builds the program `preck-shell`. It does not change Servo: the engine is used as a library, through `servo::Servo` and `servo::WebView`, as Servo's own `winit_minimal` example does. The only code that touches that API is `preck/shell/src/engine.rs`. The window is `preck/shell/src/app.rs`, and the widget that shows the page is `preck/shell/src/page_view.rs`.

The window opens, starts the engine with a software rendering context, loads the page, and then:

- takes the engine's picture of the page whenever it has a new one, and draws it in the page area;
- passes the pointer (moving, pressing, the wheel) over the page area on to the engine;
- gives the engine the size of the page area, in physical pixels, whenever the window changes size;
- shows the address, and the title of the page (in the window's title bar), as the engine reports them;
- sends Back, Forward, Reload, and the address typed in the address bar to the engine;
- draws its own panel over the page where it has something to say (see [The interface over the page](#the-interface-over-the-page)).

## Building and running

### Linux

Build the engine's own dependencies as in [building.md](building.md) (`./mach bootstrap`), then:

```sh
./mach build -p preck-shell
target/debug/preck-shell https://example.org/
```

`./mach build -p preck-shell` is a debug build, like `./mach build`. The window is built without GStreamer, so `<audio>` and `<video>` play nothing in it, as in the download; [building.md](building.md#building-with-gstreamer) says how to build it with GStreamer, for testing media on your own machine. It is built without `--use-crown`: the engine's features are not quite servoshell's, so Cargo builds the engine again for it, and crown (Servo's own lints, which the first build in the checks has run) fails on a second build of the engine. A first build of the engine takes as long as building.md says (about six minutes with 8 jobs). The window's own code, Iced and its dependencies add a few minutes to that the first time.

It needs a display (X11 or Wayland, as for any window) and no graphics card: the engine draws in software, and so does Iced.

```sh
target/debug/preck-shell                    # the new tab page
target/debug/preck-shell --welcome          # the welcome page
target/debug/preck-shell example.org        # an address, or the path of a file
target/debug/preck-shell --help
```

### Windows

```powershell
.\mach build --media-stack dummy -p preck-shell
target\debug\preck-shell.exe https://example.org/
```

`--media-stack dummy` is how the download is built: without GStreamer, with no audio or video, and without GStreamer to install first. Without it, `mach` expects GStreamer to be installed on Windows (`.\mach bootstrap-gstreamer`) and copies its DLLs beside the program, though the window itself has no GStreamer in it unless you ask for it; see [building.md](building.md#building-with-gstreamer).

The automated checks build it on Windows in every pull request and run its unit tests there. See [Where it was tested](#where-it-was-tested) for what has been run on Windows and what has not.

### Download a Windows build

You do not need to build anything to try the window, or to test servoshell with a screen reader. Every time a change is merged into `dev`, the Windows check builds both programs, runs them once to see that they start, and keeps them as a download.

**This is a test build, and it is not signed.** It is a debug build of an unfinished browser. The browser cannot yet run real web sites well: pages may be slow, broken or blank, forms on a page cannot be typed into in `preck-shell.exe`, and the move of the JavaScript engine from SpiderMonkey to Boa (which has no JIT compiler, so it will be slower at first) is not finished. The programs in the download still use SpiderMonkey. Nobody has signed the programs with a certificate, so Windows will warn you about them (see below). Use it to try the interface and for testing, not for banking or anything else that matters. **It is an unsigned test build, and it is distributed under the licences of what is in it**: the programs under the Mozilla Public Licence 2.0, and the libraries beside them (ANGLE's, and Microsoft's Visual C++ runtime) under their own. **It has no audio and no video:** the download is built without GStreamer, so `<audio>` and `<video>` elements play nothing. The licences are in the download (see "What is in it" below).

**Where to get it.**

1. Open [the runs of the Windows check on `dev`](https://github.com/Preckster/project-sisu/actions/workflows/build-windows.yml?query=branch%3Adev+event%3Apush) and choose the newest run with a green tick. (A run for a pull request has no download.)
2. At the bottom of the run's page, under **Artifacts**, click `windows-test-build-<commit>`. The name ends with the commit that was built.
3. **You must be signed in to GitHub** to download an artifact, even though the repository is public. That is GitHub's rule, not ours.
4. The download is a zip file of **158 MiB (166 million bytes)** (**509 MiB, 42 files** once unpacked). Right-click it and choose **Extract All**. Do not run the programs from inside the zip.
5. **It is kept for 30 days** after the run. After that GitHub deletes it, and you must take a newer one (every merge into `dev` makes one).

**What is in it.** `preck-shell.exe` (the window of this page), `servoshell.exe` (the engine's own test shell, which has its own interface), the DLLs that both load (the graphics layer ANGLE and the Visual C++ runtime: five DLLs, and no GStreamer), a `resources` folder and a `README.txt` that names the commit. Keep the files together in one folder: each program fails to start, or stops, if a DLL or the `resources` folder is missing. Each program contains the whole engine, which is why the folder is so large.

**The licences, in the same folder.** `LICENSE` is the Mozilla Public Licence 2.0, which covers the programs. `SOURCE.txt` names the repository, the full commit that was built and the address of that commit's source, and says that the programs are built without GStreamer. The folder `licences` holds the licence text of every library whose DLL is there (ANGLE's, and the note that Visual Studio ships for its runtime), and `licences\index.txt` says which DLLs each text covers, what the library is and where to get its source. The check that makes the download fails if any of this is missing, if a DLL has no line in the index, or if anything of GStreamer is in the download ([checks.md](checks.md#the-windows-download)). Each library is a separate DLL, so you may replace it with your own build.

**What Windows will say.** The first time you start either program, Windows SmartScreen is likely to show a blue window titled **Windows protected your PC**, with the text "Microsoft Defender SmartScreen prevented an unrecognised app from starting. Running this app might put your PC at risk", and the line "Publisher: Unknown publisher". There is only a **Don't run** button at first. Click **More info** (a link in the window's text), and a **Run anyway** button appears. It shows because the files came from the internet and are unsigned and not widely known, not because something was found in them. A company's antivirus program may also ask about the DLLs. If you do not trust the files, do not run them: the source is in this repository, and the build log of the run that made them is one click from the artifact. Whether SmartScreen appears at all depends on your Windows settings and on the file's reputation, and it has not been seen on a real machine yet: the programs were only run in the check, on a hosted runner.

**How to run them.** Double-click, or in PowerShell, from the folder you extracted:

```powershell
.\preck-shell.exe https://example.org/        # the browser window; no address gives the new tab page
.\preck-shell.exe --help
.\servoshell.exe https://example.org/         # the engine's own shell
.\servoshell.exe --help
```

**For the screen-reader test** (issue #115) start servoshell with the accessibility support turned on:

```powershell
.\servoshell.exe --pref accessibility_enabled=true https://example.org/
```

`preck-shell.exe` does not take that setting. Its window is drawn by Iced, which does not tell a screen reader about its parts yet (see [What the window respects](#what-the-window-respects-for-what-comes-next)), so a screen reader will not read it; test servoshell for that.

**What the check does before it offers the files.** Only a push to `dev` makes a download, and only after every step of the check has passed. The programs are then copied, with what they need, to a clean folder. Both are started from that copy, in another directory and with nothing but Windows' own folders on the `PATH`: servoshell loads Servo's page that closes itself and must exit with code 0, and `preck-shell.exe --check` must pass its five steps. A file missing from the copy therefore fails the check, and not your first start. The workflow is `.github/workflows/build-windows.yml`, and [checks.md](checks.md#the-windows-download) says what the artifact may and may not contain.

**Download from a release (issue #234).** Every published release has, in its list of files, `shell-<version>-windows-x64.zip` and `shell-<version>-windows-x64.zip.sha256`, made from the release's tag and attached by `.github/workflows/release-build.yml` ([checks.md](checks.md#releases)). Unlike the test download, no sign-in is needed, and it does not expire. It is a release build of `preck-shell.exe` only (no `servoshell.exe`), with the DLLs, the `resources` folder, `LICENSE`, `SOURCE.txt`, the folder `licences` and a `README.txt`, and the same remarks as above apply: unsigned, unfinished, SmartScreen. To check the zip, compare `(Get-FileHash -Algorithm SHA256 shell-<version>-windows-x64.zip).Hash` with the digits in the `.sha256` file (on Linux, `sha256sum -c shell-<version>-windows-x64.zip.sha256`). If a release has no zip yet, the workflow is still running or it failed: see [the runs of the workflow](https://github.com/Preckster/project-sisu/actions/workflows/release-build.yml).

## Using it

- **Address bar.** Type and press Enter. A full address with `http:`, `https:`, `file:`, `about:` or `data:` is used as typed. The absolute path of a file becomes a `file:` address. A host name (`example.org`, `localhost:8000`, `127.0.0.1:3000`) gets `https://` in front, or `http://` for `localhost` and numeric addresses. Anything else (`hello`, `javascript:…`) is refused with a message in the panel over the page, and nothing is loaded. An address of a kind that the browser cannot open (`ftp://…`, `mailto:…`, and the others of rule S5 of the address field) is refused with the sentence of the line under the toolbar, "This browser cannot open ftp addresses." **There is no search yet.** While the page loads, the address bar shows the address the engine reports, which is also what it shows after a link was followed. A page that fails to load, a certificate that cannot be checked, and an address of a kind that a link sent the tab to have pages and a line of their own: see [When a site does not work](#when-a-site-does-not-work-issue-291).
- **Back, Forward, Reload.** Back and Forward are greyed out when there is nowhere to go. Going back or forward may show the earlier page as it was left, without running it again: that is how the engine keeps its history. Reload runs the page again. Each button has a tooltip with its key.
- **The site button.** Between Reload and the address bar is the site button (issue #278, [`design/ux/site-button.md`](design/ux/site-button.md)). Its shape says one thing about the page: a shield when blocking is on (with the number of requests blocked on this page beside it, from 1 to 99, then 99+), a shield with a bar across it when blocking is off for this site or for all sites, a triangle with the words "Not secure" when the connection is not encrypted or its certificate could not be checked, and a page for a page that is not from a site (the browser's own pages, a file, a `data:` address). Pressing it, or Enter or Space when it has the keyboard, opens its panel, [described below](#the-site-button-and-its-panel). The words "Not secure" are the button's, not a label of the address bar. The window cannot yet tell an `https:` page whose certificate could not be checked from one that could (the engine says nothing of it, section 12 of the specification), so it treats every `https:` page as checked.
- **The address-field specification.** [`design/ux/address-field.md`](design/ux/address-field.md) (issue #74) says what the address field should do, and names this window. The address bar here was built before that document was merged and follows an earlier, shorter set of rules, so the two differ. **Where this first slice differs from it:**
  - *D3 (a user name and password are never shown, and are removed before the address is loaded):* here an address with `name:secret@` in it is shown and loaded as typed.
  - *D4 and D13 (no `https://` at rest; the words "Not secure" stand in front of the address, inside the field's frame):* here the address is always shown in full, `https://` included, and the words "Not secure" are the site button's, which stands before the field (since issue #278), not inside its frame.
  - *D5 to D12 (the address is shown as the parser gives it, the site name strong and the rest dim, a port only if unusual, decoding, left-to-right layout, cut with care, look-alike letters in `xn--` form):* none of it. The text is shown as the engine reports it, in one weight and colour, and a long address is cut by the text field, not by D12.
  - *D15 (unsubmitted text is not drawn as an address):* the bar shows what was typed, and Escape puts the page's address back, but the text looks the same whether or not it was submitted.
  - *Section 4 (suggestions):* none. The window offers nothing while the person types, and sends nothing.
  - *Section 5 (search):* none. Text that is not an address is refused with a message. The reader also takes some text that S7 and S8 would search for (a bare number such as `2026`, a word ending `.html`, an e-mail address); the specification's section 5.2 says so.
  - *Section 7 (keyboard and focus):* the keys of [the commands table](design/ux/commands.md) and select-all on focus are there; nothing else of that section was built.

  Bringing the address bar up to the specification is follow-up 8 below. It was not done here.
- **The tab row.** Above the toolbar is the row where tabs will go. It shows the one tab there is, with the page's title.
- **The page.** Moving, clicking (left, middle, right, and the side buttons) and the wheel are passed to the page, so links work and pages scroll. **The keyboard is not passed on yet** (see below), so a form on a page cannot be typed into.
- **The window's title** is the page's title, then the application's name. The window has the system's own title bar.

### Keys

Every button and key sends one of the window's commands (`preck/shell/src/commands.rs`), so they cannot differ. The commands, their keys on Windows and on Linux, and the keys that Firefox and Chrome publish for the same actions are in one table, [`design/ux/commands.md`](design/ux/commands.md) (issue #73), which has the notes and the description of F6 and the order of Tab. A unit test reads that page and fails if it differs from the code, and no two commands share a key (the same test file checks that, for the code and for the page). In short: Back is Alt+Left and Forward is Alt+Right; Reload is F5 or Ctrl+R; Ctrl+L or Alt+D goes to the address bar and selects all of it; Enter goes to the typed address; Escape puts back the address of the page (**stopping a load is not there:** Servo's embedding API has no call for it); Tab and Shift+Tab and F6 move the keyboard ([Keyboard focus](#keyboard-focus)); Space, or Enter, presses the button that has the keyboard (in the address bar, Enter goes to the typed address and Space is a space).

The keys work while the cursor is in the address bar as well as outside it. Alt+Left in the address bar also moves the cursor, which is Iced's text field's own doing. A key is taken only with the modifiers it is listed with: Ctrl+Shift+L is not Ctrl+L.

### Keyboard focus

Every control of the window can hold the keyboard, and a ring shows which one does (issue #117, piece 3 of section 5.3 of [`design/accessibility-route.md`](design/accessibility-route.md); the order is that of [`design/ux-direction.md`](design/ux-direction.md), section 8, item 6).

- **The order.** Tab goes through the tabs, then Back, Forward and Reload, then the site button, then the address bar, then the buttons of the line under the toolbar when one is shown ([below](#when-a-site-does-not-work-issue-291)), then the page (on the window's own pages, [its stops](#the-new-tab-page-and-the-welcome-page)), and from the page comes round to the first tab. Shift+Tab goes the other way. **A button that cannot be pressed is skipped** (Back and Forward when there is nowhere to go), as browsers skip a disabled button; if a button loses the keyboard because it has just been disabled, the keyboard moves to the address bar. A window opens with the keyboard on the page. While the site button's panel is open, Tab stays inside it: it goes to the panel's controls in the order they are drawn and from the last to the first (the panel's heading, where the keyboard is when it opens, is not in that round); Escape, F6, Ctrl+L or a click outside lets the person out.
- **F6** jumps between the two halves: from any control of the interface to the page, and from the page to the address bar (as in Firefox and Chrome), where it selects all of the text, as Ctrl+L does. When the line under the toolbar is shown, F6 goes from the toolbar to the line and from the line to the page.
- **The ring** is two pixels wide, drawn in the colour that `palette.toml` gives the `ring` role (in the light variant a dark blue, about 5.8 to 1 against the window's background; [the palette](design/ux/palette.md) says how every colour is checked), with two pixels of clear space between it and the control, so that it stands out from a coloured button. It is drawn on the control that has the keyboard: a tab, a button, the address bar, the page. The room for it is round every control all the time, so nothing moves when it moves. The address bar also keeps Iced's own look for a field that has the cursor.
- **Pressing.** Space or Enter presses the button that has the keyboard. Clicking a button puts the keyboard on it; clicking the page, or anywhere that is not a control, takes it out of the address bar (to the page); clicking the address bar puts it there.
- **Why the window keeps its own idea of it.** Iced 0.14 can give the keyboard to a text field and to nothing else (`design/accessibility-route.md`, section 5.2), so `preck/shell/src/focus.rs` says where the keyboard is, `app.rs` draws the ring there and hands it to Iced's field when it is the address bar, and Iced is not patched. `focus.rs` knows nothing of Iced, so its tests press the keys themselves.
- **The accessibility tree follows.** The node of the control that has the keyboard is the one the tree reports as focused (`State::focus`, `access::node_of`), so UI Automation says the same as the ring shows. Every control that Tab stops at says it can take the keyboard (the action `Focus`), and an assistive tool that asks for the keyboard to be put on one gets it.
- **Not there:** the keys do not reach the page, because the window passes no keyboard to the engine yet (see [What is there and what is not](#what-is-there-and-what-is-not)). Tab from the page therefore always leaves it, and a page with its own links and fields cannot be tabbed through. The row of tabs stops at every tab; one stop for the whole row, with the arrow keys inside it, is for when there are tabs to choose between.

The ring on each control, as the self-check saw it (one picture for each stop of Tab, taken in a virtual display on Linux; the picture of the address bar has all of its text selected, as F6 and Ctrl+L leave it):

| Tab | Back | Forward |
| --- | --- | --- |
| ![The tab has a blue ring round it.](images/shell-focus-tab.png) | ![Back has a blue ring round it.](images/shell-focus-back.png) | ![Forward has a blue ring round it.](images/shell-focus-forward.png) |

| Reload | Address bar | Page |
| --- | --- | --- |
| ![Reload has a blue ring round it.](images/shell-focus-reload.png) | ![The address bar has a blue ring round it.](images/shell-focus-address.png) | ![The page has a blue ring round it.](images/shell-focus-page.png) |

### The new tab page and the welcome page

Two pages are drawn by the window itself, in Iced, and not by the engine (issue #78; sections 5.5 and 5.13 of [the UX direction](design/ux-direction.md) and section 9 of [the first-run specification](design/first-run.md)). **Opening either one causes no network request**, because nothing is asked of the engine: no address is loaded, and the pages have no pictures, icons or fonts of their own to fetch. The engine's own blank page stands behind them, as it always did. **How that is tested.** `opening_either_page_loads_nothing` in `preck/shell/src/start_page.rs` only says that the rule for opening a page names no address; it cannot see the window, which the unit tests do not build. The test of the window is `preck-shell --check-start-pages`, and it runs in the Linux and Windows checks (`build-linux.yml`, `build-windows.yml`): it opens the real window on the welcome page, presses Tab three times and Space to reach and press Continue (which opens the new tab page), and fails if the engine was asked to load anything but `about:blank` (every address the window gives the engine is recorded, the first one included) or reports any other address, at any moment of the run. In the Linux check a second step runs the program under `strace -f -e trace=network` on the new tab page, on the welcome page and on that whole run, and fails on any `AF_INET` or `AF_INET6` call; that asks the kernel, so it also finds a request that the engine's own code makes. Each was shown to fail when a page is made to load `http://127.0.0.1:18093/` (see the table at the end). All the words are in `preck/shell/src/strings.rs`.

![The new tab page: the heading "Your sites" and the line "Nothing is here until you pin a site.", with the cursor in the address field.](images/shell-new-tab.png)

*The new tab page, in a virtual display on Linux.*

- **The new tab page** is what a tab with no address shows, so it is what `preck-shell` with no address shows, and what Back returns to from the first page. The cursor is in the address field when it opens. It shows the person's pinned sites and nothing else: **none are preset**, and pinning does not exist yet, so the list is empty and the page says so. There is no search box in the page (the address field is that) and no sidebar. The line that counts what was blocked is **not there**, because there is no blocker to count; a line that said "0" would claim a protection that does not exist.
- **The welcome page** is `preck-shell --welcome`. The first-run screen of #129 is not built, so this option stands in for its hand-over (rules FH1 and FH2 of the specification): when the screen exists, it opens the window with this page in the first tab, once. The screen is not part of this change and nothing of it is stubbed beyond that option. The window has one tab, so FH3 (an address the browser was started with opens in a second tab, in front) cannot be done, and `--welcome` with an address is refused.

  ![The welcome page: four sentences, two choices that are not ticked, and a Continue button.](images/shell-welcome.png)

  *The welcome page, in a virtual display on Linux.*

  ![The welcome page after Tab, Space, Tab and Tab from the keyboard: the first choice ticked, and a ring round Continue.](images/shell-welcome-keyboard.png)

  *The same page after Tab, Space, Tab and Tab. Nothing was clicked.*

  It has the four sentences of section 5.13, two choices, **neither ticked in advance** (bring in bookmarks from a file; make this the default browser), and "Continue". It has no choice of search engine (Qwant is the default) and does not mention donations. **Neither choice can be carried out yet:** bookmarks as a file are #83, and nothing sets the system's default browser. "Continue" with a choice ticked says so in the panel over the page ("… is not possible yet."), and the window goes on to the new tab page. The first sentence (the browser blocks ads and trackers) and the last (the button at the left of the address says how to report a site that does not work) describe what #76/#75/#77 and the blocker will build; they are the specification's words and are not true of this window yet.
- **From the keyboard alone.** These two pages take the place of the page in the order of [Keyboard focus](#keyboard-focus): Tab goes from the address field to the first stop of the page, on to the next, and from the last round to the first tab; Shift+Tab goes the other way, and F6 goes between the interface and the first stop. The new tab page has a stop for each pinned site (none, until there are some, and then the page itself is the last stop, as for a page of the web), and the welcome page for each of its two choices and for "Continue". Space or Enter ticks or clears a choice and presses a button. The stop that has the keyboard has the same ring as every other control. The welcome page opens with the keyboard on the page, so the first Tab goes to its first choice; the new tab page opens with it in the address field. Iced's buttons and boxes cannot take the focus themselves (see [What is there and what is not](#what-is-there-and-what-is-not)), so `focus.rs` keeps it, as `Focus::Stop` for these two pages.
- **Not done:** the two pages are not described to a screen reader (the tree still says "Page", see [What a screen reader is given](#what-a-screen-reader-is-given)), and the welcome page does not name the protection mode that is on (FH4 allows it; the modes do not exist yet).

### The licences and the address of the source

```sh
target/debug/preck-shell --licences                       # opens the window on the page of licences
target/debug/preck-shell --write-licences FILE            # writes that page to FILE and exits (no window); `-` prints it
```

A published build has to carry the licences of its parts and say where its source is (issue #190, from the licence review, #173; rule FN7 of [the first-run screen](design/first-run.md#52-the-rules) expects them in a file beside the program). `--licences` opens the window on the page of third-party licences: the packages this program is built from (Iced, Servo and what they use), each with its licence and copyright notice, and the tag or commit that the source of the build is at. **The page is inside the program.** The window writes it to a new folder with a random name in the system's temporary files (made only if it does not exist, for the user alone), opens that `file:` address, and removes the folder when it closes, so nothing is fetched and no other file is needed. `--write-licences` writes the same page without opening a window, which also works on a machine with no display. `--help` ends with the address of the source (`https://github.com/Preckster/project-sisu`) and names both options.

- **From the window.** Settings → About has the button "Licences and notices" (issue #179, row `licences` of `settings/data.rs`, in `SHOWN` of `settings/window.rs`). Pressing it, by click or by keyboard, opens the same page in the window: it is written to the same kind of folder as for `--licences` (kept until the window closes), and the tab loads its `file:` address, so nothing is fetched. If the page cannot be written, the settings stay and a line says so.
- **A plain file beside the program.** A package holds the same page as the file `LICENCES.html` next to `preck-shell.exe` (in a package with several programs, `LICENCES-preck-shell.html`). `etc/ci/collect-windows-build.ps1` copies it, for the Windows download and for the zip of a release, and fails if it is missing or still holds the word PLACEHOLDER. A release build also puts its tag into the page before it compiles (`python3 etc/ci/licence_pages.py fill <tag>`), so the page inside the program and the file beside it name the tag.
- **How the page is made and kept true** is in [building.md](building.md#how-the-licence-pages-are-made): `preck/shell/LICENCES.html` is written by `cargo-about` from this program's own packages and features, and the `Dependencies` check fails when it is out of date.
- **Tests.** In `cargo test -p preck-shell --no-default-features`: the page lists the packages `servo`, `iced` and `preck-shell` (each as a package entry with a version, not as a word, which the template and other packages' addresses also hold; a test shows that a word does not pass), has Iced's copyright notice, the folder that `--licences` writes has a name that cannot be guessed, is new and is for the user alone, the command line reads `--licences` and `--write-licences` and refuses them with other options, `--help` names the address of the source (`preck/shell/src/licences.rs`, `cli.rs`), and in the settings About shows the button and pressing it asks the window to open the page (`settings/window.rs`; the address is a `file:` address of the written page). On Linux, `Linux build and test` also opens the window on the page (`--licences --screenshot`) under `strace` and fails on any network call, like the window's other own pages.

### The self-check and the screenshot

```sh
target/debug/preck-shell --check --screenshot shell.png
```

`--check` opens the window and does what a person would: it waits for the first of two test pages (`preck/shell/tests/pages/`), puts the address of the second in the address bar and submits it, goes back, goes forward and reloads. It then types the address of the first page again, so that the history has three pages and the second one has both Back and Forward, and goes back to it. Then it presses **Tab** through every control, from the page round to the page, then Shift+Tab once and F6 twice. Then it does what an assistive tool does to the address field (issue #118): it presses F6 once more, so that the keyboard is on the page, and asks the window, through the function that a request from UI Automation reaches, to put in a new text (the keyboard stays on the page), to select characters 8 to 15 (which brings the keyboard to the field), then 15 to 8, to put the caret after character 20, and to put in a text with an accented letter, and presses Escape. After each it reads the caret back out of Iced's field, and fails if it is not where it was put, or the keyboard not where it should be. Finally it does what Ctrl+L does, so that the address bar has the keyboard. After each step it compares what the engine reports, or where the window says the keyboard is, with what the step should have caused (the address, that Back and Forward are possible, that a reload ran the page again: each test page puts a new random number in its title every time it runs; that Tab went to the control it should). It prints one line per step, and the exit code is 0 when every step did what it should, 1 otherwise (also after 120 seconds).

`--screenshot FILE` saves a PNG of the window when the check has finished (with the keyboard in the address bar, and the panel over the page, because the check asks for both just before), and without `--check` it saves one once the page given has loaded. With `--check` it also saves **one PNG for each control that Tab stops at**, named for it, so that the ring is on record on every control: `shell.png` gives `shell-tab.png`, `shell-back.png`, `shell-forward.png`, `shell-reload.png`, `shell-address.png` and `shell-page.png`. They are the pictures under [Keyboard focus](#keyboard-focus).

On a machine with no screen, use a virtual display:

```sh
xvfb-run -a -s "-screen 0 1280x1024x24" target/debug/preck-shell --check --screenshot shell.png
```

```console
$ xvfb-run -a -s "-screen 0 1280x1024x24" target/debug/preck-shell --check --screenshot shell.png
ok: the first page loaded: Page one 0.100476
ok: the typed address loaded: Page two 0.032207
ok: back returned to the first page
ok: forward returned to the second page
ok: reload ran the page again: Page two 0.511560
ok: the first page's address, typed again, loaded
ok: back from the third page: both Back and Forward are possible
ok: Tab moved the keyboard to the tab
ok: a screenshot of the window, 1100x800 pixels, is in shell-tab.png
ok: Tab moved the keyboard to the Back button
ok: a screenshot of the window, 1100x800 pixels, is in shell-back.png
ok: Tab moved the keyboard to the Forward button
ok: a screenshot of the window, 1100x800 pixels, is in shell-forward.png
ok: Tab moved the keyboard to the Reload button
ok: a screenshot of the window, 1100x800 pixels, is in shell-reload.png
ok: Tab moved the keyboard to the address field
ok: a screenshot of the window, 1100x800 pixels, is in shell-address.png
ok: Tab moved the keyboard to the page
ok: a screenshot of the window, 1100x800 pixels, is in shell-page.png
ok: Shift+Tab moved the keyboard to the address field
ok: F6 moved the keyboard to the page
ok: F6 moved the keyboard to the address field
ok: F6 moved the keyboard to the page, away from the address field
ok: an assistive tool put a text of 36 characters in the address field, the caret went to its end, and the keyboard stayed on the page
ok: an assistive tool selected characters 8 to 15 of the address field ("example"), and the field reported it
ok: an assistive tool selected characters 15 to 8 of the address field ("example"), and the field reported it
ok: an assistive tool put the caret of the address field after character 20
ok: an assistive tool put in a text with an accented letter, and the caret at its end is after character 11 (the letter and its accent are one)
ok: Escape put the page's own address back in the field
ok: a screenshot of the window, 1100x800 pixels, is in shell.png
ok: the accessibility tree has a node for each of the 7 controls
preck-shell: the check passed
```

The check sends the same commands that the address bar's Enter key, the three buttons and the keys send, and presses Tab, Shift+Tab and F6 in the window's own handling of keys. It does not click. A real mouse and keyboard were also tried, once, in the virtual display with `xdotool`: see [Where it was tested](#where-it-was-tested).

The automated checks run it, in the Linux job in a virtual display.

### The content blocker (issue #248)

```sh
target/debug/preck-shell --lists lists.gz example.org
```

`--lists FILE` starts the content blocker (`preck/blocker`, the specification is [`design/blocker-lists.md`](design/blocker-lists.md)) with the lists file `FILE`. The blocker reads and checks the file in a thread of its own; the engine is started at once, and every request that a page causes waits until the blocker can answer (BQ1), so a page that the window opens at its start is not a way round it. The window waits for that on the thread that handles its events, so on the first page after a start it does not answer for as long as the rules take to build: about 76 ms in a release build and about 1 s in a debug build, measured with 6.7 MB of made-up lists (decision record 0005). The page of a request is its referrer, or, when a referrer policy such as `no-referrer` left that empty, the tab's address. Each request is then put to the blocker before anything is sent: if the lists stop it, the load is cancelled, and no connection is made and no host name looked up. Without `--lists` nothing is blocked, because **no lists file is shipped with the program yet** (BL5: the answers of the legal counsel come first, and the file's notices part is issue #252); the site button says so (blocking is off for all sites, rule SE5). A file that cannot be read, or that fails one of the checks of section 7 of the specification, is reported on the standard error, and the window goes on without blocking; the site button says that blocking is not working (rule SE6).

The engine tells the window what the blocker needs to know about each request (issue #249): whether it is reading ahead or a refresh in the background (a stop of either is not counted), the address a redirect points to (the blocker is asked about that address), a connection kept open, and a request that the engine has already refused (the blocker is not asked). Which document of the tab a request belongs to, and a service worker's requests, it does not tell yet. The page test that loads a page with a tracker, an icon and a redirect is `cargo test -p preck-shell --test blocker_page` ([checks](checks.md#tests-of-each-crate)).

### The site button and its panel (issue #278)

```sh
target/debug/preck-shell --lists lists.gz --profile profile-folder example.org
```

The site button ([`design/ux/site-button.md`](design/ux/site-button.md), rules SB, SP, SN, SW, SL, SA and SK) is the part of the window that says what the blocker did on this page and lets the person turn it off for this site. The code is in `preck/shell/src`: `site.rs` (the site of a page and the ten kinds of connection), `site_button.rs` (the four shapes and what the button says), `shapes.rs` (the shapes, drawn as lines, in the colour that `palette.toml` gives the role `shape`), `counter.rs` (what was stopped on the page, and the list), `switch.rs` (the switch and the list of sites where blocking is off), `panel.rs` (what the panel holds, as data), `site_state.rs` (the window's own state for all of these) and `site_view.rs` (Iced's drawing of the button and the panel). The tables of the specification, ported from its model, are the unit tests of these files.

- **The count.** The engine tells the window, in order, when a new document starts and what the blocker answered to each request of the page (`Engine::take_seen`). A stop is counted only if the request was made for the page and not to read ahead or to refresh (BQ3, BQ6). A new document starts the count again; turning blocking off clears it.
- **The panel** hangs below the toolbar. It says what the connection is, whether blocking is on (with the switch, and "Show", which opens the list of what was blocked, grouped by the site the requests were going to), and "Site not working?" with the first step (turning blocking off for this site). Its words are in `strings.rs`. It closes with Escape, F6, Ctrl+L or a click outside it, and by itself when the page is replaced by a page of another site (rule SP3).
- **The switch** turns blocking off for the site of the page (its name by the Public Suffix List, as the address field's rule D7). The page is loaded again, unless it is the answer to a form (the engine does not say so yet, so this case is not met) or asks before it is left. The sites are kept in one file of the profile folder named by `--profile` (`blocking-off-for-sites.txt`, one site to a line); without `--profile` they are forgotten when the window closes. For a page of such a site the blocker is not asked at all (`Hook::with_exception`, rule SE4).
- **Keys.** The button has no key of its own ([`design/ux/commands.md`](design/ux/commands.md), note 8): Tab reaches it, and Enter or Space opens the panel.
- **What is left as the specification's plain shape.** The questions of permission prompts (#76), the certificate view (follow-up 9), "Clear this site's cookies and data" (the engine cannot yet clear every kind of storage a site has, rule SD2), the engine's report of what protects an `https:` connection (section 12), and, in the list of what was blocked, the keys Down, Up, Home, End, Left, Right and Ctrl+C of section 9.1 (Tab, Enter and Space do the same: each row of the list is a button, and a row opens and closes with Enter or Space). The self-check does not open the panel; the page test and the UI Automation step do (see [checks](checks.md)).

### Settings (issue #285)

```sh
target/debug/preck-shell --profile profile-folder about:settings
```

The page of settings ([`design/ux/settings.md`](design/ux/settings.md), issue #79) is one of the window's own pages, as the new tab page is: Iced draws it, the engine is asked for nothing, and its address is `about:settings`. It is opened by the command "Settings" (Ctrl+, until the person gives it other keys, [`design/ux/commands.md`](design/ux/commands.md), note 9), by typing `about:settings` in the address bar, or as an address on the command line. The panel of the site button has no "Open settings" row yet (follow-up).

The code is in `preck/shell/src/settings/` and needs neither Iced nor the engine, so `cargo test -p preck-shell --no-default-features` runs its tests:

- **`data.rs`, `tree.rs`**: the forty things of the specification (section 3.3) with their words, the seven categories (General, Privacy and protection, Search, Appearance, Keyboard, Accessibility, About) and the two modes. `window.rs` says which of them this build carries out (rule EE10): the start (`startup.open`), the protection mode, blocking on and off, the list of sites where blocking is off, the lists switch (`blocking.update_lists`), the search engine, the text size, the keys, the zoom, the version, the updates switch (`updates.automatic`) and the button "Licences and notices" (`licences`, which opens the page of licences in the window). **Everything else is left out until the browser does what it says** (rule EE10 and section 5.8 of the specification): the folder for downloads (nothing is downloaded yet), the three settings of the modes, fingerprinting, the sites to keep, "Clear data", the permissions and the answers to sites, search suggestions, the colours, the bookmarks bar, motion, the stronger focus outline, contrast, "Check now", the default browser, "What is new", the two legal texts and "Report a problem".
- **`search.rs`** finds a setting by the beginning of any word of its name, its sentence or its words (rules EF1 to EF12); nothing is sent and nothing is kept. **`reset.rs`** is "Put all settings back" with its question, its box and "Undo" (rules ER1 to ER9), and "Put back" beside a setting that differs from its usual value, which carries the mark "Changed by you" (rule EE9).
- **`keys.rs`** gives a command a key or takes one away (rules EK2 to EK7). The commands are those of the commands table (`window.rs` reads them from `Command::ALL`): a key needs Ctrl or Alt, or is a function key; Tab, Shift+Tab, Space and Escape are fixed; the keys that the system keeps are refused. A command whose keys were changed answers to the new ones and not to its own (`app.rs`, `key` and `chord`).
- **`store.rs`** keeps the settings in `settings.json` in the folder of `--profile`, written when a setting changes (rule EN3), through a file beside it and a rename, so that it is never half written. The sites where blocking is off stay in `blocking-off-for-sites.txt`, where the site button put them: one list, one file. **Without `--profile` nothing is kept**, and the page says so. **A file that cannot be read** (follow-up 18 of the specification) is left exactly as it is; the browser starts with the usual values, writes nothing to it in that run, and the page says so at its top.
- **`fixed.rs`** reads `fixed-settings.json` beside the program (rules EA1 to EA9). It can fix two switches, `updates.automatic` and `blocking.update_lists`, to `off` or `on`; a fixed switch cannot be changed and says why. An entry that is not read is listed under the version. Where a check is off by default, a file's `on` is not in force (rule EA9) until the lawyer's answer exists. The option of the installer that writes the file (#221) is not built.
- **`page.rs`** is the page as a machine that takes one key or one click at a time (section 10 of the specification), and **`describe.rs`** makes from it the list of items that `settings_view.rs` draws and that `access.rs` makes the tree from, so that what is drawn and what is said cannot differ.

**What a setting does today.** The protection mode and the lists switch are kept and shown; nothing yet changes with them. Blocking on or off for all sites (`blocking.enabled`) and the list of sites where it is off take effect at once, but only where the window was started with `--lists`: without it nothing is blocked, and the page says so. The text size makes the browser's own windows larger (Iced's scale factor), the zoom is given to the engine, and the tabs of last time are brought back at the start when the person chose that (one tab, for now; the address is written to `last-tabs.txt` only while that is chosen, and the file is taken away when it is not). The line of the specification that says tabs come back after an update or a crash (rule EG2) is left out, because this build neither updates nor brings a tab back after a crash (rule EE10); it comes with the crash restore. Under the switch for updates, while it is off, the line is "This copy does not check for updates." (rule EA4), since "Check now" is not on the page. The search engine has no choice yet: the default is the owner's decision, and the setting says "No search engine is chosen yet." Neither check (updates, lists) sends anything yet, and both are off.

The accessibility tree holds the page from the Group `Page` down: a Document named "Settings" with a text field "Search settings", a List "Categories" with its seven entries (each says its place from zero, as AccessKit counts it, and the list says the size of the set, so that a screen reader says "1 of 7"), every item with a place on the screen (the survey of `app.rs` asks Iced for each item that is drawn as a widget, and moves it by how far the part that scrolls has scrolled; what is not drawn has the place of what is in it), and the controls of the category shown (a Switch never has its state in its name; the two modes are a group of two radio buttons; a list that opens is a ComboBox). The check of the Windows run reads it ([`checks.md`](checks.md)).

### When a site does not work (issue #291)

```sh
target/debug/preck-shell http://127.0.0.1:25/           # a port that browsers do not connect to: the page "This address cannot be opened"
target/debug/preck-shell ftp://files.example/a.zip      # the new tab page, and the line "This browser cannot open ftp addresses."
```

The specification is [`design/ux/broken-site.md`](design/ux/broken-site.md) (sections 4 to 7, 12 and 13). Its rules (NM, NP, NC, NH, NK and NA) are plain data and unit tests in `preck/shell/src/broken/`; `preck/shell/src/notice.rs` puts them to use for the one tab (which page, what is on it, in what order Tab visits it, what a press does, which line is shown) and has no window in it; `notice_view.rs` draws it in Iced; `access.rs` describes it; `focus.rs` moves the keyboard through it. All the words are in `strings/broken.rs`.

- **How a page of ours is recognised.** The engine does not say that a load failed: it shows a page of its own and reports that the load completed. `engine.rs` reads that page, as `preck-headless` does: its title is `Error loading page` or `Certificate error`, and it has the shape of `neterror.html` or of `badcert.html`; it is then read, a moment later, for the engine's own words (`PageState::failure`, with the address that failed). The window shows a page of its own **in the place of the engine's picture** when `failure` is set and its address is the address of the page on screen. The engine's page stays behind it, as its blank page stays behind the new tab page: it is not in the window's tree of widgets, so no pointer reaches it, the window passes no keyboard to the page, and the window's accessibility tree hides it. Its button "Allow certificate temporarily" cannot be pressed from anywhere. The address field keeps the address that failed, the tab's title and the window's title are the page's heading (rule NA5), and the site button says "This page could not be loaded." (rule NP8).
- **The three pages.** A page for a load that failed has the heading, what happened, what to try, and the buttons "Try again" and, where the engine said something, "Details". The certificate warning (the engine's other page) has "Go back", "Try again" and "More". The page that asks, "{host} could not be reached with encryption", has "Go back", "Try again" and "Open http://{host} without encryption"; it is shown instead of the first, for a name that was typed with no scheme (the window added `https://`) when the load failed and the host is not one of this computer or the local network and was not agreed to before (rules NH2 and NH6). Pressing its third button remembers the host for this run of the browser, in memory only (`broken::memory::Memory`, rule NH4), and loads `http://{host}` with the path; a name typed later for that host is loaded with `http:` at once. A certificate that cannot be checked after a bare name stays the certificate warning.
- **What the buttons do.** "Try again" asks the engine for the address again, as Reload does. "Go back" goes back if there is a page to go back to, and shows the new tab page where there is not. "Details" and "More" open and close, in place, the engine's own words as plain text under the buttons, and the keyboard stays on the button (rule NK3). The words are not selectable: Iced 0.14 has no selectable text but its text editor, which is not used here.
- **The keyboard.** The buttons are stops of the page in the order of Tab, as the stops of the new tab page and the welcome page are (`Focus::Stop`, `State::page_stops`); the first has the keyboard when the page appears (rule NK2), and the page itself has it on the one page that has no button. Escape does nothing there (rule NK5).
- **The line under the toolbar** (section 4) is a row of its own between the toolbar and the page, one row high and wrapping if the sentence is long, with no icon, no animation and no timer. It is shown for an address of a kind that the browser cannot open when a page sends the tab to one (`Engine::take_refused`: the engine refuses the navigation, so the tab stays where it is), and when the address given on the command line is of such a kind (the window then opens on the new tab page, rule NM8). It has "Copy the address" (the address as the page wrote it, put on the clipboard; the line then says "Copied.") and "Close", which closes the line for that site until the browser is closed (rule NM6, in memory only) and shows the next line, if there is one. It does not take the keyboard when it appears (rule NK6). Tab reaches its buttons after the address field and before the page (`Focus::Line`), F6 goes toolbar, line, page when a line is shown (and as before when none is), and Escape closes the line and puts the keyboard on the page when the keyboard is in the line. What the engine said of a document is forgotten when the tab shows another document, and when an address is typed.
- **The tree.** The line is a `Status` named `Message` (a polite live region), holding its sentence as text and its buttons, between the toolbar and the page; "Close" is named `Close this message` (rule NA1). A page of ours is a `Document` named by its heading, next to the group `Page` (whose own tree is hidden while it is shown), with its sentences as its description and as text, and its buttons as `Button`s; "Details" and "More" say whether they are open. The tests of `access.rs` read each back with AccessKit's reader.
- **Tested.** Unit tests (`notice.rs`, `focus.rs`, `access.rs`, `address.rs`); `preck-shell http://127.0.0.1:25/ --screenshot FILE` and `preck-shell ftp://files.example/a.zip --screenshot FILE` in a virtual display; on Windows, two runs of `uia-dump` ([checks.md](checks.md#the-windows-tree-of-the-browser-window)) and the two pictures kept with those of the self-check.

**What is not there (the gaps of issue #291's first pull request):**

1. **Only the kinds that the engine's words tell.** The engine reports an unresolvable host, a refused connection and an expired certificate all as `client error (Connect)`, so the page for them is "This page could not be loaded" (kind "unknown"). Only "redirect", "unreadable", "port" and "file" are told from the engine's words (`broken::failure::kind_from_words`); "name", "offline", "connect", "cut", "empty" (no number of the answer) and "crash" wait for the engine (section 16 of the specification). A certificate warning always gives the reason "Its certificate was refused." and has no certificate's fields to show, because the engine says neither.
2. **No way past a certificate warning.** There is no "Open {host} anyway" and no sentence that introduces it: Servo's embedding API gives the window no way to accept the certificate of one host for the length of a run (`notice::GO_ON_POSSIBLE` is false). The engine's own button for it is hidden behind the window's page.
3. **The report page is the second pull request, below.** The buttons "Report this site" and the sentence that introduces them are on the pages for a failed load, the certificate warning and the page that asks; they open the report page ([The report page and a slow page](#the-report-page-and-a-slow-page-issue-291-second-part)). The sentences of "what to try" on the pages for a failed load say "report the site", as the specification has them.
4. **No https-first setting and no ten-second timer.** `connections.https_only` and the ten seconds of rule NH2 do not exist. The page that asks is therefore shown only for a name typed with no scheme, after the engine's page for a failed load; an `http:` address is always loaded as written, and what the engine takes more than ten seconds over is not turned into a page.
5. **Lines for protected video, calls, screen sharing and PDF files are not wired.** They need signals that the engine does not give (`broken::line::Event::Used` is never sent). There is no copy of the public list (`LIST_COPY` is empty), so there is no line for a site that refuses the browser.
6. **A site could make a page that looks like the engine's.** The engine's page is recognised from inside, by its title and its shape, which a site's page may copy; the window would then show a page of its own for it. The page it shows says only what the page said, in the specification's words, and its buttons do what they say, so the harm is a misleading page that says the load failed; a page of the web still cannot press the window's buttons. "Details" shows the text that page holds, verbatim, so for such a page it shows the site's own words, which are not the engine's (`failure::ENGINE_TEXTS` lists the engine's, and only the kind of failure is read from them); they are shown as plain text and nothing in them is run.
7. **One tab only,** and no private window: the line, the answers and "Details" belong to the one tab, and everything remembered is for ordinary windows.
8. **Not tried:** the pages and the line on Windows by hand, with a screen reader, at a scale above 1, and with a contrast theme; and the wrapping of a line that is longer than the window.

### The report page and a slow page (issue #291, second part)

```sh
target/debug/preck-shell about:report                   # the report page, about the browser
```

The specification is sections 8.1, 9, 12 to 14 of [`design/ux/broken-site.md`](design/ux/broken-site.md). The report page is a page of the window's own, like the welcome page: its address is `about:report`, the engine is asked for nothing, and the page that was on screen stays behind it. It opens from "Report this site" on a page for a failed load, on the certificate warning and on the page that asks (a report about the site), from the step "Tell us about it" of the site button's panel (a report about the site, rule SP11), and from the address field (a report about the browser). Back closes it and the report is gone (rule NR13).

- **What is on it.** The choices of "What goes wrong?" (a group; the arrow keys choose, and nothing is chosen in advance, rule NR8), the description (a field of at most 1000 characters), the ticks that the report may add, each of them offered only where there is something to add (the list of what was blocked, the date of the lists, what the page asked, the engine's own words), the report itself as a field that can be read and selected and not written (rule NR5), and the buttons "Copy the report" and "Open the public form". "Copy the report" puts the text of the field, and nothing else, on the clipboard; the page then says "Copied. Nothing was sent." once. Nothing on the page is sent anywhere. The text is made by `broken::report::build`.
- **The code.** `report_page.rs` is the page's model with no window in it (what is chosen, what the text is, which stops there are and in what order Tab visits them, what a press does); `report_view.rs` draws it in Iced; `access.rs` describes it (a `Document` named by its heading, a group of radio buttons, a field, check boxes in a group, a multi-line field that is read-only, buttons, and a status for "Copied."); `app.rs` runs it (`open_report`, `close_report`, `report_press`, `report_arrow`). All the words are in `strings/broken.rs`; the report's own text is made by `broken/report.rs`, whose tables are the unit tests.
- **One tab.** The window has one tab, so "Open the public form" cannot open a new tab: it opens the form in this tab, in the place of the report, which is then gone. The sentences above the buttons say so in the words of `strings::broken::HERE` ("This opens a page of {form_host} in this tab…"), because a sentence is shipped only while it is true (rule NV3); they change back to the specification's words when there are tabs. The public list of sites does not exist (`LIST_EXISTS` is false), so its button and sentence are not offered. The private form is offered, with its sentence, in a report about the browser.
- **The moving line (section 8.1).** While a page of the web loads, a thin line of the colour of the keyboard ring moves along the lower edge of the toolbar (`loading.rs`, `notice_view::loading_bar`). It shows that something is happening and not how much is left: it does not fill up (NG2). With less motion it is shown and stands still; for now that is read from the system only, on Windows (`appearance::reduced_motion`, `SPI_GETCLIENTAREAANIMATION`), because the setting `accessibility.motion` does not exist yet (#79). A screen reader is told "Loading example.org" once when a load starts and "Page loaded" once when it ends, as a status that the window says for three seconds, and nothing in between (NG3); no words are added for a slow page.
- **What is not there for a slow page.** The reload button is not a "Stop" button while a page loads, and "Loading stopped" is not said (NG1): the engine has no call that stops a load, and a button of that name that stopped nothing would be a promise that is not kept. A page that is busy after it has loaded (NG4) needs a signal from the engine that it does not give, so a page that hangs shows nothing, as the specification says. The line is not drawn for the page of ours that stands in the place of a failed load.
- **A frame's `mailto:` link (rule NM8).** A part of a page that asks for an address of a kind that the browser cannot open is the page's matter and shows nothing. `tests/failure_pages.rs` loads a page with a frame whose link is a `mailto:` address, clicks it and checks that the window is told nothing.
- **Tested.** `report_page.rs` and `loading.rs` unit tests; `access.rs` reads the page back with AccessKit's reader; `check.rs` has the stage that opens the report page by its address, works it with the keyboard (an arrow key, Tab, the description put in as an assistive tool puts it in, Tab, Tab, Space on "Copy the report") and leaves it with Back, with the engine asked for `about:blank` and nothing else at every step (`preck-shell --check-start-pages`); the same run, and `preck-shell about:report --screenshot FILE`, are under `strace` in the Linux build, where any internet socket fails the step. On Windows the run `report` reads the page through UI Automation against `uia-expected-tree-report.txt`, chooses with `select`, writes with `set-value` and copies with `invoke`.

**What is not there (the gaps of issue #291's second pull request):**

1. **The report page cannot open in a new tab**, and there is no public list (see above).
2. **No "Stop" and no signal for a busy page** (section 8.1, NG1 and NG4; see above).
3. **`accessibility.motion` does not exist** (#79), so less motion follows the system's setting on Windows only; elsewhere the line always moves.
4. **The report's text field cannot be edited**, by design (NR5); its text is the page's, and a person who wants to change the report changes the choices.
5. **The pictures made with `--screenshot` do not show the text in the report's field.** The field is empty in the picture and full in the window: the picture is made from what Iced drew, and the text of an editor is held there by a weak reference (the cause was not traced further). It was found by reading the virtual display's frame buffer, Xvfb's `-fbdir`, while the window ran. The self-check reads the text from the tree and the model, not from the picture.
6. **Not tried:** the report page on Windows by hand with a screen reader, at a scale above 1 and with a contrast theme; the focus of the group, which is the group and not one of its radio buttons, as a screen reader reads it.

## The interface over the page

The address bar's list of suggestions, the site panel, permission prompts and menus all cover part of the page, so the way the page's picture gets into the window must not put the page above the interface. Here it does not: the page is an image inside Iced's own drawing (see below), so any Iced element can be drawn over it.

The window shows one such element, a panel in the bottom left corner of the page. It says "Loading example.org" while a page loads and "Page loaded" for three seconds after it, and the message when an address is refused or when the engine could not start. In the self-check's screenshot it is shown on purpose, with a line saying what it is, so that the screenshot is a record that the interface can draw over a live page. The page under it is the second test page, which the engine drew.

## What a screen reader is given

Iced tells the system nothing about what is in its window, so a screen reader would find a title bar and nothing else. The route chosen for this ([`design/accessibility-route.md`](design/accessibility-route.md), issue #72) leaves Iced as it is, unpatched, and puts AccessKit beside it: the window describes itself as a tree, and AccessKit's adapter for Windows hands that tree to UI Automation, the interface that NVDA and Narrator read applications through. This is pieces 1 and 2 of section 5.3 of that document (issue #116).

**What can be said of pages today.** The statement is the one of [section 8 of the study of what a page gives a screen reader](design/accessibility-page-content.md#8-how-honest-a-claim-can-be); it is word for word the same in the README and in the route document, and a step of the `Style` check fails if one of them changes alone ([`checks.md`](checks.md)).

> With a preference switched on, the headings, links and named regions of a page are offered to assistive tools on Windows. The text of pages, lists, images, tables and forms are not yet. This comes from Servo's accessibility support, which is in development. Nobody has tested it with a screen reader.

- **The join** is `preck/shell/src/bridge.rs`. On Windows it attaches AccessKit's `SubclassingAdapter` to the window that Iced opened. The adapter must be attached before the window is first shown, so the window is opened hidden and shown once the adapter is there (`bridge::HIDE_UNTIL_INSTALLED`; on other systems the window is shown at once). Requests from a screen reader come back as ordinary messages of the window, the path a mouse click takes. On other systems there is no adapter yet, and nothing reads the window.
- **The tree** is `preck/shell/src/access.rs`. It knows nothing of Iced or of Windows: the window's state and the places of its parts go in, and AccessKit's tree comes out, so its tests need neither the window nor the engine. Names and roles are not read from Iced, which has none. They come from the words the window draws (`Command::label`, `strings`) and from the roles in `strings::CONTROLS`.
- **One state.** The window is drawn from the same `access::State` that the tree is made from (`App::access_state` in `app.rs`), so that the tree cannot say a button can be pressed while the window draws it greyed out.
- **The places** come from asking Iced where the parts of the window are (an `Operation`, Iced's way of asking all widgets a question; `Survey` in `app.rs`), after each change. Iced's buttons and text pass no identifier to such a question, so each is wrapped in a container that has one.

What the tree holds, for the window as it opens (the control types are those of UI Automation, which is what `uia-dump` prints):

| Part | Name | Role in the tree | UI Automation type | Notes |
| --- | --- | --- | --- | --- |
| The window | the window's title | Window | Window | |
| The row of tabs | Tabs | TabList | Tab | |
| A tab | the words on it (`New tab`, or the page's title) | Tab | TabItem | selected when it is the active one |
| The toolbar | Navigation | Toolbar | ToolBar | holds the controls below |
| Back, Forward, Reload | their labels | Button | Button | can be pressed (the Invoke pattern); disabled while Back or Forward has nowhere to go |
| The site button | Site information | Button | Button | its description is what it says of the page: the sentence about the connection if it is not secure, and the sentence about blocking ("Blocking is on. 11 requests blocked on this page."); says whether its panel is open (issue #278). The number and the words "Not secure" beside its shape are not elements of their own |
| The address bar | Address | TextInput | Edit | holds the address as its value, and as text; says where its caret is and what is selected; can have its value replaced and its caret and selection moved from outside (issue #118) |
| The site button's panel | Site information | Dialog | Window | only while it is open, with the connection and the blocking as its description; holds the heading (the site's name), and the groups Connection, Blocking, What this site may do and Site not working?; the switch has the type Switch, the name `Block ads and trackers on this site` and a state; the list of what was blocked is a List of buttons and ListItems (issue #278) |
| The page | Page | Group | Group | with no tool asking, it holds nothing; when one asks, Servo's tree of the page hangs below it (issue #119, [below](#the-page-in-the-tree)) |
| The page of settings | Settings | Document | Document | only while a tab shows it, below the group `Page`: a text field `Search settings`, a List `Categories` of seven ListItems (each says its place among the seven and whether it is the one shown), the controls of the category shown (a Switch never has its state in its name, the two modes are a group of two radio buttons, a list that opens is a ComboBox), and a Dialog for a question (issue #285) |
| The panel over the page | Status | Status | StatusBar | a polite live region; its text is a child, and is there only while the panel is shown |
| The line under the toolbar | Message | Status | StatusBar | issue #291; only while a line is shown, between the toolbar and the page; its sentence is a Text child, then its buttons (`Copy the address` and `Close this message`), then `Copied.` after the address was copied |
| A page for a load that failed, a certificate warning, the page that asks | the page's heading | Document | Document | issue #291; only while one is shown, after the group Page; its sentences are its description and Text children, its buttons are Buttons (`Try again`, `Go back`, `Details`, `More`, `Open http://… without encryption`), and `Details` and `More` say whether they are open |
| The report page | the heading ("Report a problem with this browser" or "Report a site that does not work") | Document | Document | issue #291; only while it is shown, after the group Page; its sentences are its description and Text children; the choices are RadioButtons in a Group named "What goes wrong?", the description is an Edit, the ticks are CheckBoxes in a Group "Add to the report", the report is an Edit that is read-only, and "Copied. Nothing was sent." is a StatusBar that appears after Copy |

**What is checked.** The tests of `access.rs` and `page_tree.rs` read the tree back with AccessKit's own reader, the library every adapter reads a tree with. They fail when a control of `strings::CONTROLS` has no node with its role (and, except for a tab, its name), when a button has no node, when a node that a person meets has no name, or when a command has neither a button nor a note that it has none. The tests of `focus.rs` press Tab, Shift+Tab, F6 and Ctrl+L as the window receives them and follow where the keyboard goes, and those of `access.rs` read the tree back to see that the node it calls focused is the control that has the keyboard, and that every control Tab stops at offers the focus action. `preck-shell --check` makes the tree from the live window at its end and fails if a control has no node, and, before that, presses Tab through every control of the live window and fails if the keyboard is not where it should be (see [the self-check](#the-self-check-and-the-screenshot)). On Windows, `uia-dump` (the UI Automation client, `preck/uia-check`, which began as the trial's `design/accessibility-route/probe/src/bin/uia-dump.rs`) reads what UI Automation sees, in every pull request: the step "Read the window through UI Automation" of the Windows check compares the names and types of the window's controls with `preck/shell/uia-expected-tree.txt` and fails, naming the control, if one lost its name or its type (issue #120, [`checks.md`](checks.md#the-windows-tree-of-the-browser-window)). Since issue #117 it also moves the keyboard from outside and fails if the tree does not say it is where the window put it. If you change a name or a role on purpose, change that file in the same pull request. See also [the dump](#the-dump-from-the-windows-runner).

**What is not there yet,** because each is another piece of work in `design/accessibility-route.md` (section 5.3). (Piece 3, keyboard focus, is done: [Keyboard focus](#keyboard-focus).)

- The address bar's caret and selection, and typing into it from outside (piece 4) are done ([below](#the-address-fields-text-caret-and-selection)), except where each character is drawn: a magnifier that follows the caret would need it, and Iced does not say (the field's own scrolling of a long address is private). The tree gives the whole field's place for every run of text, which is true and coarse.
- The page (piece 5) is done ([below](#the-page-in-the-tree)), for what Servo's own tree holds: headings, links and regions; not text, lists, buttons or forms (`design/accessibility-page-content.md`).
- The check that the tree stays right is a step of the Windows check now (piece 6, issue #120), and since issue #119 it also finds the page's headings and link in the window's tree and runs the census rule (no password characters, no hidden text) on what the window shows. The dump below is the one from the trial run on a branch.
- Nobody has listened to a screen reader read this. What the dump shows is what UI Automation offers, not what NVDA or Narrator say ([section 8 of the route](design/accessibility-route.md#8-what-a-person-has-to-try-by-hand)).

### The page in the tree

The engine describes each page with a tree of its own (AccessKit's form, the same one the window uses), and the window hangs it inside its own. This is piece 5 of section 5.3 of the route document (issue #119).

- **Off until a tool asks.** The window starts the engine with accessibility off, and the engine builds no tree of the page. When UI Automation first asks for the window's tree, AccessKit's adapter tells the window (`FromPlatform::Activated`). Only then does the window switch the engine's preference `accessibility_enabled` on and ask for the tree of the page (`Engine::start_page_tree`), which gives the id the tree will have. The preference is switched on while the engine runs, which works because the page runs in the window's own process. If pages ever run in processes of their own in this window, the preference has to be passed to them as they start.
- **The window's tree makes room first.** The node named `Page` has the node `PAGE_HOLDER` below it, and that has `PAGE_GRAFT`, which names the id of the page's tree (AccessKit calls it a graft). The window's tree is made again with them in it and given to the adapter, and only then are the trees of the page given to it, in the order the engine sent them (`bridge::publish_page`). A tree of a page that no node of the window holds would stop AccessKit. While the window shows one of its own pages (the new tab page, the welcome page), the holder is hidden, so that the engine's blank page behind it is not offered to anyone.
- **The keyboard.** When the page has the keyboard and the engine has sent its first tree, the window says the keyboard is on the graft, and the adapter then reports the element of the page that has it. A request from a screen reader for the keyboard on an element of the page, or to press it, is passed on to the engine (`Servo::forward_accessibility_action`), and a request for the keyboard also makes the window's own idea of the keyboard the page's.
- **What it holds.** What the engine puts in its tree, which is headings, links and regions with their names, and groups with no words. Not the words of a paragraph, nor lists, buttons or form fields (`design/accessibility-page-content.md`, section 3). Nothing in the window adds to it or takes from it, and the rule of issue #72 (no password characters and no hidden text) is checked on what the window shows ([`checks.md`](checks.md#the-windows-tree-of-the-browser-window)).
- **Not done.** Nothing switches the page's tree off again when a tool stops reading (AccessKit's Windows adapter does not say so). Only the one page of the one tab is joined. Zoom and scrolling have not been tried.
- **Checked.** `preck-shell --check` runs it on every system, with AccessKit's own reader in the place of an adapter: before any tool asks, the engine has sent no tree (0 updates); then a tool asks, and the window's tree holds the headings and the link of the second test page and none of its forbidden words; the keyboard is put on the link and the link is pressed, as an adapter does it, and the window and the reader agree where the keyboard is, and the address changes. On Windows, `uia-dump` finds the same through UI Automation on the census page (the step "Read the window through UI Automation", [`checks.md`](checks.md#the-windows-tree-of-the-browser-window)).

### The address field's text, caret and selection

Issue #118, piece 4 of section 5.3 of the route. A screen reader reads a text field by character and by word, says the character the caret has moved to, says what is selected, and can put in a new text or move the caret. The address field offers all of that to UI Automation as a text field: its value is the address, its text is in runs of at most 200 characters that carry the length of each character and where each word starts, and the field reports where the caret is and what is selected (`State::caret`, made into AccessKit's text selection by `access::build`). What is built, and where:

- **Characters are counted as Iced counts them** (`field.rs`). Iced's text field counts grapheme clusters (a letter and the accent after it are one), with the `unicode-segmentation` crate, and the caret is a count of them. The tree is cut into the same characters, with the same crate (a direct dependency of `preck-shell`, already in `Cargo.lock`). The self-check puts in a text with an accented letter and checks that the caret at its end is after character 11 of 12 code points.
- **The caret is read out of Iced's field** (`watch.rs`, about 200 lines, most of them forwarding calls to the field). Iced lets an `Operation` move the caret of its text field (`TextInput::move_cursor_to`, `select_range`) and does not let it read the caret. `Watched` wraps the field: it is the field's widget in every respect, and after the field has answered an operation it reads the caret from the field's state, whose type and `cursor()` method are public, and offers it to the operation as a `Caret`. `Survey` in `app.rs` collects it with the places of the parts. **This is what Iced does not give and how it is worked around; Iced is unpatched.** It depends on the type `text_input::State` and on how Iced counts, so it has to be looked at again at each Iced release; the self-check moves the caret from outside and reads it back, so a release that changes either fails it.
- **The window looks again when the caret may have moved.** Iced does not say when its caret moves. The window looks after every press or release of a key or of a mouse button (`Message::Input`), after the keyboard moves to or from the field, and after each change that an assistive tool asks for. It does so only when an adapter is attached or the self-check runs.
- **What an assistive tool can do.** `SetValue` replaces the whole text, as a person does by selecting everything and typing: the text is in the field, the caret is at its end, the window does not move the keyboard, and nothing is loaded (Enter does that, as for typed text; the field counts as edited, so Escape puts the page's address back). On Windows the client of the check asks to move the keyboard to the field first, and the log shows that request ("moved the keyboard to Address") before the one that puts the text in; the window does not add it. A line break in the text is left out. `SetTextSelection` puts the caret, or a selection, between two characters, in either direction (the end that stays is the anchor, as in Iced), and gives the field the keyboard, which Iced needs to show a caret; the keyboard is given first, because Iced puts the caret at the end of the text when a field takes the keyboard. A selection that asks for more than the text has is cut to the text. `ReplaceSelectedText` is not offered: AccessKit's Windows adapter never sends it (it sends `SetValue` and `SetTextSelection` for text).
- **What is not done.** Where each character is drawn (a magnifier needs it; see above), and a character that is longer than 255 bytes (a letter with hundreds of accents), which AccessKit cannot describe and which is cut into several characters in the tree, so that the caret's number after it is off by the number of pieces.

**How it is checked.** The tests of `field.rs` and `access.rs` read the tree back with AccessKit's own reader: the caret and the selection are found in a short address, in an empty one, in one that is cut into three runs, with an accented letter, going backwards (the end that moves before the end that stays) and further than the text. The self-check (`--check`) asks the window, through the same function that the adapter's requests reach (`App::access_action`), to put in a text, to select characters 8 to 15, 15 to 8 and 20 to 20, to put in a text with an accent, and then presses Escape; after each it reads the caret back from Iced's field and fails if it is not where it was put (see [the self-check](#the-self-check-and-the-screenshot)). On Windows, `uia-dump` does the same through UI Automation: `set-value`, `select-text`, and `expect-value`, `expect-caret` and `expect-selection`, which read the Value and Text patterns and fail, saying what the field said, if they differ ([`checks.md`](checks.md#the-windows-tree-of-the-browser-window)). The expected-tree file also says what the address field holds as the window opens (`value="about:blank"`).

### The dump from the Windows runner

Since issue #118 the step also sets and selects text in the address field from outside and reads each back; that output is in [`design/accessibility-route/results/shell-uia-address.txt`](design/accessibility-route/results/shell-uia-address.txt) (run [48734895498](https://github.com/Preckster/project-sisu/actions/runs/48734895498), the pull request's own Windows check). On that run UI Automation reported a Value of 36 characters after `SetValue`, the caret after character 36, characters 8 to 15 selected, the caret after character 20, characters 0 to 36 selected, and, after the value was set back, the caret after character 11.

The trial of the route has a UI Automation client, `uia-dump`, that reads a window as a screen reader would. This is what it found in the window of `preck-shell` on GitHub's `windows-2022` runner (run [48702288840](https://github.com/Preckster/project-sisu/actions/runs/48702288840), a throwaway branch that is the code of the change for issue #117 plus one step that reads the window; the whole output is [`design/accessibility-route/results/shell-uia.txt`](design/accessibility-route/results/shell-uia.txt), which replaces the dump of issue #116). The system's own title bar is left out; the window opened on `about:blank`, so Back and Forward have nowhere to go. Positions and sizes are cut from the lines.

```text
Window "Preck" said-as="region" aria-role="region"
  Tab "Tabs" said-as="tab" aria-role="tablist"
    TabItem "New tab" said-as="tab item" aria-role="tab" focusable patterns=[SelectionItem=true]
  ToolBar "Navigation" said-as="tool bar" aria-role="toolbar"
    Button "Back" said-as="button" aria-role="button" disabled
    Button "Forward" said-as="button" aria-role="button" disabled
    Button "Reload" said-as="button" aria-role="button" focusable patterns=[Invoke]
    Edit "Address" said-as="edit" aria-role="textbox" focusable patterns=[Value="about:blank", Text text="about:blank"]
  Image "Page" said-as="image" aria-role="img" focusable HAS-KEYBOARD
  StatusBar "Status" said-as="status" aria-role="status" live=polite
```

The client then checked nine things, and all passed: a `Tab` named "Tabs", a `TabItem` named "New tab", a `ToolBar` named "Navigation", a `Button` named "Back", "Forward" and "Reload", an `Edit` named "Address", an `Image` named "Page" (a `Group` since issue #119: the page's own tree hangs below it) and a `StatusBar` named "Status". Each is a name and a type as a screen reader pairs them: "Back, button", "Address, edit". Iced is Iced 0.14.0 from crates.io, as in `Cargo.lock`, with no `[patch]` entry.

**Where the keyboard is** (issue #117). `HAS-KEYBOARD` is on the page, because a window opens with the keyboard there. Every control that Tab stops at is `focusable`; the two buttons that cannot be pressed on a blank page are not, and Tab skips them. The client then moved the keyboard and asked UI Automation where it was each time, in two ways:

| What moved the keyboard | Where UI Automation said it was |
| --- | --- |
| `uia-dump focus` (UI Automation's `SetFocus`, which AccessKit turns into the action `Focus`, and the window logged `an assistive tool moved the keyboard to …`) | Reload, then Address, then the tab "New tab", then Page |
| Real key presses sent to the runner's desktop (`SendKeys`), starting with the keyboard on Reload | Tab: Address. Tab: Page (the end, and Back and Forward are skipped). Shift+Tab: Address. F6: Page |

So the node that the tree calls focused followed the keyboard every time, with real keys as well as with the request of an assistive tool. A screen reader's own announcement of the move is not tested: nobody has listened to one.

Two things in the dump are not the window's doing. The window itself comes out as a "region", as it did for the trial's probe and for servoshell: AccessKit's Windows adapter gives a window that role. And the page is an image because nothing is joined on yet (piece 5).

## How the page gets into the window

Servo draws a page with OpenGL (through WebRender and the `surfman` library). Iced draws the window with `wgpu`, which uses Vulkan, Metal or Direct3D, or with `tiny-skia`, on the processor. The page's picture has to get from the one to the other. There are three ways.

**1. A shared texture.** Servo draws into a texture, and Iced shows that same texture, without the pixels ever leaving the graphics card. This is the fastest way, and what a finished browser should do. It was not done here, for these reasons:

- Servo's GL and Iced's `wgpu` do not share a graphics API, so there is no portable way to hand a texture from one to the other. Each system needs its own: on Linux a DMA-BUF exported from GL and imported into Vulkan; on Windows a DXGI shared handle from the Direct3D device behind ANGLE, imported into Direct3D 12 or Vulkan; on macOS an IOSurface. `wgpu` exposes the import only through its low-level `wgpu-hal` layer, which is `unsafe` and ties the code to one graphics API at a time. Each of the three needs its own code and its own tests on real graphics hardware, of which this project's build machines have none.
- It needs Iced's GPU renderer, `wgpu`. That adds `wgpu`, `naga` and the rest of the graphics stack to the build (the lock file already lists them, because Iced's own manifest does), and the build machines can only run it in software. It was left out of the first slice and is a feature that can be turned on later (`iced/wgpu`).
- Servo's side of the hand-over exists: `RenderingContext::create_texture` gives a `surfman` surface texture. The work is on Iced's side, and has to be done once for each system.

**2. A child surface.** The engine draws straight into a native window (an X11 child window, a Win32 child, an `NSView`, a Wayland subsurface) that is placed over the page area. It costs no copying, but the toolkit cannot draw over it: a menu, a tooltip or a dialog of Iced's that overlaps the page would be hidden behind it (the "airspace" problem), it moves and resizes out of step with the rest of the window, and each system does it differently. A browser's interface is made of things that overlap the page. Rejected for that reason first.

**3. A copy.** What this program does. The engine draws into a software rendering context that has no window (`SoftwareRenderingContext`, which the engine's own headless mode uses), the finished picture is read back as RGBA pixels (`RenderingContext::read_to_image`), and the pixels become an Iced image (`Handle::from_rgba`) that the page widget draws. Reasons:

- It uses only things the engine already offers and that already work on Linux and Windows (the headless smoke test of [headless.md](headless.md) runs the same rendering context on both), and nothing in Servo had to change.
- It needs no graphics card. The checks, the build machines and a virtual display have none.
- It is the same code on every system, so Windows is covered by the same unit tests.
- **The interface can draw over the page**, which is what a child surface would have made impossible. A shared texture would keep that, because the texture would be drawn by Iced too.
- It keeps the engine and the toolkit apart: only `engine.rs` knows the engine, only `page_view.rs` knows how a picture is shown. Replacing the copy by a shared texture later changes those two places.

### What the copy costs

Measured with `preck-shell --check --stats`, which prints how long each part of getting the pictures into the window took, on a Debian 13 machine (8 cores, no graphics card, so the engine draws in software; **a debug build**; a virtual display). Each size was run three times, on 10 December 2026, with the tab row in the window. With the window at 1100x800 logical pixels the page is 1088x718 physical pixels, 3.12 MB (3,124,736 bytes) of RGBA per picture:

| Window (logical pixels) | The page's picture | The engine draws it | Reading it back, flipping it | Making the Iced image | The whole window drawn again, with the picture in it |
| --- | --- | --- | --- | --- | --- |
| 1100x800, three runs | 1088x718, 3.1 MB | 6.5 to 11.5 ms | 2.1 to 2.3 ms | 0.02 to 0.03 ms | 15.2 to 17.3 ms |
| 1920x1080, three runs | 1908x998, 7.6 MB | 6.7 to 8.0 ms | 5.4 to 6.6 ms | 0.05 to 0.06 ms | 34.2 to 41.1 ms |
| 3840x2160, three runs | 3828x2078, 31.8 MB | 8.7 to 11.9 ms | 23.3 to 27.3 ms | 0.2 to 0.3 ms | 152.3 to 153.2 ms |

Each figure is the average over the 6 to 9 pictures that the check makes (30 redraws for the last column); the table gives the lowest and highest of the three averages. The largest single value of a picture was 44 to 76 ms for the engine's drawing (the first pictures, which build the page's layers), 4.5 to 5.2 ms for the read-back at 1100x800 and 41 to 42 ms at 4K.

How to read it:

- **The engine drawing the page** is Servo, in software, in a debug build. It is not the cost of the copy and is not a guide to a release build on a graphics card. It is shown to tell the parts apart.
- **Reading the pixels back and flipping them** is the copy out of the engine: `glReadPixels` of the whole picture, and flipping it, because GL's rows run upwards. It is done in the engine's code (`RenderingContext::read_to_image`), on the thread that draws.
- **Making the Iced image** is wrapping the finished pixels in a handle, which moves them and copies nothing.
- **The whole window drawn, and read back** is what Iced does to show the picture: a screenshot of the window makes it draw everything again, with the latest picture in it, and read the result back. This is Iced's software renderer, **with `tiny-skia` built with optimisations** (see [Changes outside `preck/shell`](#changes-outside-preckshell)); the same number in an entirely unoptimised debug build was about 590 ms, which is why the optimisation is turned on.

What follows from it.

- **The copy out of the engine is small beside Iced's own software drawing.** At 1100x800 the read-back is 2 ms and drawing the window is 15 to 17 ms; at 1080p, 5 to 7 ms against 34 to 41 ms. Those 15 to 41 ms are what Iced's `tiny-skia` renderer needs to draw an image of that size on the processor, and they are the larger part of the cost of showing a picture. That points at the renderer (turn on the GPU renderer) before it points at the copy.
- **The copy grows with the number of pixels.** At 4K the read-back alone is 23 to 27 ms, more than a 16 ms frame, and drawing the window 152 ms. In a debug build, in software, on a machine with no graphics card: a release build on a graphics card would be faster in all the columns, and has not been measured.
- **It is paid only when the engine has a new picture.** The copy and the image are made when the engine says a new frame is ready (`notify_new_frame_ready`). A page that does not change costs nothing: in the same container the window on a still page used no processor time over five seconds (0 clock ticks), and the process held 324 MB of memory in 72 threads.
- **So the first slice is fine for ordinary pages at ordinary sizes, and the two parts to replace are the renderer and the copy.** Both belong to follow-up 4 below.

On a machine with a graphics card the engine's side of the copy would be a GPU read-back (which waits for the card) instead of a read of memory that the processor drew, so the figures above do not carry over to one.

## What is there and what is not

| | |
| --- | --- |
| **There** | A window with an address bar, Back, Forward and Reload. Loading an address typed in the bar. The page's title in the window's title bar. The address bar follows links and redirects. Pointer movement, clicks and the wheel on the page. The page is resized with the window. The window's scale factor (HiDPI) is passed to the engine. A self-check and a screenshot (`--check`, `--screenshot`), a report of the copy's cost (`--stats`). Commands with the keys of [the commands table](design/ux/commands.md). A list of tabs, one long, with the page, address and title in the tab. A panel drawn over the page. The site button and its panel (issue #278), with the words "Not secure" for a connection that is not encrypted. Pages of the window's own for a load that failed, for a certificate that could not be checked and for a name that nobody answered with encryption, and the line under the toolbar (issue #291). |
| **Not there: input** | The keyboard on the page (typing into forms, shortcuts), IME and composition, the clipboard, drag and drop, touch, gamepads (the engine has them; the window does not pass them on). Tab and F6 move the keyboard between the controls of the window and the page (see [Keyboard focus](#keyboard-focus)), but no key reaches the page itself. |
| **Not there: windows and parts** | More than one tab (the list is there, and holds one), more than one window, and pages that ask for a new window (`target="_blank"`, `window.open`; they are ignored). Dialogs (`alert`, `confirm`, file pickers, colour pickers, the `<select>` drop-down, context menus, permission prompts, sign-in prompts). Downloads, bookmarks, history list, settings, find in page, zoom, fullscreen. |
| **Not there: feedback** | A stop button (the engine has no call for it). The moving line under the toolbar is there ([The report page and a slow page](#the-report-page-and-a-slow-page-issue-291-second-part)). The pointer's shape over links and text. The page's icon. A message for a page that failed to load is there only in part: see [When a site does not work](#when-a-site-does-not-work-issue-291) (most kinds of failure cannot be told apart yet, and there is no way past a certificate warning). |
| **Not there: search** | A word that is not an address is refused. There is no search engine, and choosing one is the owner's decision. |
| **Not there: looks** | A setting for the colours (`--colours` on the command line is the only way to choose; the window follows the system's light or dark, and, on Windows, a contrast theme: see [the palette](design/ux/palette.md)). The sizes and colours are in `preck/shell/palette.toml`, in logical pixels, and buttons are 32 high, but the window has been looked at only at a scale factor of 1. Tabs in the title bar: the system's title bar is kept. Accessibility: see below. |
| **Not there: rendering** | The GPU: Iced draws in software and so does the engine, and the picture is copied. See [How the page gets into the window](#how-the-page-gets-into-the-window). |
| **Not there: systems** | macOS and Android (not built, not tried). Wayland (it is built in; it was not run). A display with a scale factor other than 1 (it is passed on; it was not run). |
| **Not there: engine settings** | The window starts the engine with its default settings (`ServoBuilder::default()` in `engine.rs`) and sets no configuration or storage directory. Servo's web storage then opens an in-memory database (`components/storage/webstorage/engines/sqlite.rs`), so that store keeps nothing between runs; the other stores (cookies, cache) were not looked at. There is no private-window setting yet. Multiprocess mode and the sandbox, which the engine supports, are not turned on. |

## What the window respects, for what comes next

Some small things were done now so that the interface that follows does not have to take this one apart.

- **One name.** The application's name is one constant (`strings::APP_NAME`). Every word the window shows is in `preck/shell/src/strings.rs`, so that it can be translated.
- **Commands.** The keys above, and the self-check, send commands from one list (`commands.rs`), with a name, a label and keys for each.
- **Tabs.** The window holds a list of tabs (`tab.rs`), always one long. The page, address, whether the address was edited, and the message about it belong to the tab. The engine shows one page, so a second tab would need a second page in the engine.
- **Names and roles.** Every control has a name and a role in `strings::CONTROLS` (Back, button; Address, text field; and so on), and the buttons have tooltips. The window's accessibility tree is made from that table and from the commands' labels: see [What a screen reader is given](#what-a-screen-reader-is-given).
- **Sizes and colours in one place** (`preck/shell/palette.toml`, read by `build.rs` into `look.rs`, and by `etc/ci/check_palette.py`, which fails if a text is under 4.5 to 1 or an edge under 3 to 1 in the light, dark or high-contrast variant): see [the palette](design/ux/palette.md).
- **The interface sends nothing.** The only network requests the program makes are those the engine makes for the page that was asked for: the address typed, the one given on the command line, and what that page loads. The window has no icon service, no suggestions, no search and no check for updates; the package has no HTTP client of its own (its dependencies are Iced, the engine, and image, url, dpi and tempfile). `preck-shell` with no address shows the new tab page, which the window draws itself and which asks the engine for nothing (see [The new tab page and the welcome page](#the-new-tab-page-and-the-welcome-page)).
- **The address bar** selects all of its text when it gets the focus from a command and refuses a word that is not an address with a message (no search).
- **Not done:** the input method (IME) in the address bar was not tried, and Iced's support for it is new; keys on the page (so Tab cannot go through a page's own links); a custom title bar was left out on purpose.

## Where it was tested

| What | Where | Result |
| --- | --- | --- |
| Builds | A Debian 13 x86-64 machine, debug build | Builds, with warnings as errors for the new package. |
| 29 unit tests (`cargo test -p preck-shell --no-default-features`: the address reader, the commands and their keys, the tabs, the words, the self-check script, the command line, the report) | The same Debian 13 machine | Pass. |
| The self-check (`--check`, with a screenshot) | The same Debian 13 machine, in a virtual display (`xvfb-run`, Xvfb 21.1) | Passes, five steps, in a few seconds. It failed once, at its last step, because of a mistake in the script itself (it waited for pictures that a page which does not change never makes); that was fixed, and it has passed in every run since, including after the commands, tabs and panel were added. |
| A real mouse and keyboard (`xdotool`): click the address bar, type the path of the second page, Enter, click Back, Forward and Reload, click a link on the page | The same Debian 13 machine, in a virtual display | Each step did what it should: the window's title (read with `xdotool getwindowname`) was the second page after typing, the first after Back, the second after Forward, a new number in the second page's title after Reload, and the first page again after the link. This was run before the commands were added, with the same buttons. |
| The keys, with `xdotool`: Ctrl+L then the path of the second page then Enter; Alt+Left; Alt+Right; F5; Ctrl+R; Alt+D then text then Escape; F6 then a word then Enter then Escape | The same Debian 13 machine, in a virtual display | The title was the second page, the first, the second, a new number, a new number. Escape put the page's address back in the bar. The word was refused with the panel over the page ("That is not an address…"), the page stayed, and Escape put the address back and closed the panel. Not run: the keys on Windows, and Ctrl+L with an input method. |
| Builds and unit tests | GitHub's `ubuntu-24.04` and `windows-2022` runners, in the checks of this pull request (on every commit of the pull request; the last one before the merge with `dev` of 10 December 2026 was run 48535463032 for Linux and 48535462987 for Windows, and each later commit has its own runs) | All six checks passed. `preck-shell` built on both (without `--use-crown`, see [Building](#linux)), and its unit tests passed on both. |
| The new tab page and the welcome page (issue #78): no network request | The same Debian 13 machine, in a virtual display, with `strace -f -e trace=network` round the program, each page opened and a screenshot taken | **Neither page made any network call that names an internet address**: 0 lines with `AF_INET` or `AF_INET6` for each, and the only sockets were seven `AF_UNIX` ones (the display and the engine's own processes). As a control, the same trace of a page loaded from `127.0.0.1` shows its `connect`. The unit test `opening_either_page_loads_nothing` only reads the rule for opening a page; the trace is what shows that nothing else in the window reaches out. |
| The test that the window makes no network request (issue #78): `preck-shell --check-start-pages`, and `strace -f -e trace=network` round `preck-shell`, `preck-shell --welcome` and `preck-shell --check-start-pages`, as in the Linux check | The same Debian 13 machine, in a virtual display, three runs of the program with a mistake put in on purpose, then the program as it is | **Unmodified: the check passes** (it prints that the welcome page opened and Continue opened the new tab page, with the engine asked for `about:blank` only), and the three traces have 0 `AF_INET` lines. **Mutation 1** (opening a page loads `http://127.0.0.1:18093/`): `--check-start-pages` exits 1 ("the engine was asked to load http://127.0.0.1:18093/"), and the traces of the new tab page and of the welcome page each show `socket(AF_INET` and `connect(... sin_port=htons(18093) ...)`. All 70 unit tests still pass with this mistake, which is why the unit test is not the check. **Mutation 2** (Continue loads that address): `--check-start-pages` exits 1 at that step, after the welcome page passed. **Mutation 3** (a TCP connection to that address made by the window behind the engine's back): the engine-level check cannot see it and passes, and every trace shows the `connect`, so the strace step fails; the two layers cover each other. |
| The same two pages from the keyboard alone (`xdotool`, in a virtual display) | The same Debian 13 machine | On the welcome page, Tab put the ring on the first choice, Space ticked it, Tab Tab moved to Continue (before the keyboard focus of #117 was merged: the stops are now in `focus.rs`), and Enter went on to the new tab page with the panel "Bringing in bookmarks from a file is not possible yet." and the cursor in the address field; Tab then Shift+Tab on the new tab page (no stops) left it there. Nothing was clicked. |
| The self-check | The Linux check (in `xvfb-run`) and the Windows check (on the runner's own desktop session, with no virtual display) | Passed on both: the five steps and the screenshot, 1100x800. **So the window opened, loaded pages and went back, forward and reloaded on Windows, with the engine drawing in software.** What the Windows run does not show is a person's mouse and keyboard, and a real graphics card. |
| The Windows download (issue #122) | Two trial runs of the Windows check on a branch (run 48628292808, and run 48647563265 for the licence files), with the upload switched on for that branch | Both programs ran from the collected copy, with a bare `PATH`: `servoshell.exe` exited with code 0 on the self-closing page and `preck-shell.exe --check` passed. The first artefact was 223,196,299 bytes (123 files); the one with the licence files is 223,353,720 bytes, and 699,941,136 bytes unpacked in 147 files. A push to `dev` itself could not be tried before the merge. |
| The accessibility tree (issue #116): the window's controls as UI Automation sees them | A Windows run (48668227152) of a throwaway branch: the code of this change plus a step that starts `preck-shell.exe` and reads its window with `uia-dump` | Every control was found by name and type, and pressing Reload from outside reached the window. On Linux, the self-check makes the tree from the live window and finds a node for each control. **Not tested:** what NVDA or Narrator say, and anything that needs the address bar's caret or the page (pieces 4 and 5). |
| Keyboard focus (issue #117): Tab, Shift+Tab and F6 through every control, a ring on each, and the tree's focused node | 21 more unit tests of `cargo test -p preck-shell --no-default-features` (68 in all), which press the keys and read the tree back; the self-check in a virtual display on Debian 13, which presses Tab through the live window and takes a picture at each stop ([Keyboard focus](#keyboard-focus)); a real mouse and keyboard (`xdotool`) on the window in the same virtual display, with a picture after each step; a Windows run (48702288840) of a throwaway branch, which moved the keyboard with UI Automation and with real key presses ([the dump](#the-dump-from-the-windows-runner)) | The unit tests pass, and fail when the order is changed, when F6 does nothing or when the tree always names the page (each tried once). The self-check passed on Linux and on Windows, with the ring on all six controls in the Linux pictures. With `xdotool`: a click on the address bar put the ring and the cursor there, and typing (a space too) went into it; Tab left it for the page and typed nothing; a click on Reload put the ring on Reload; a click on the page, and a click on an empty part of the window while the address bar had the keyboard, put the ring on the page; Shift+Tab then went to the address bar (all its text selected) and F6 to the page. On Windows, UI Automation reported the keyboard on the control the ring is on after each move, from outside and with Tab, Shift+Tab and F6. **Not tested:** what a screen reader says when the keyboard moves, the ring on a high-contrast theme, at a scale above 1 or on Wayland, and Windows with a mouse. |
| The address field's text, caret and selection (issue #118) | 85 unit tests of `cargo test -p preck-shell --no-default-features` (17 more than before) and 15 of `cargo test -p preck-uia-check` (4 more); the self-check in a virtual display on Debian 13, which asks the live window for each change an assistive tool can ask for and reads the caret back out of Iced's field; a real keyboard and mouse (`xdotool`) on a build that printed the caret it found after every look, in the same virtual display; the Windows check's UI Automation step ([the dump](#the-dump-from-the-windows-runner)) | The unit tests pass. The self-check passed, with the caret after the end of a text put in from outside (36), on characters 8 to 15 and 15 to 8, after character 20, and after character 11 of a text with an accent (12 code points). With `xdotool`, the caret the window found followed the real keys: Ctrl+L selected all 11 characters of `about:blank`, typing moved it one character at a time to 11, three Left presses took it to 8, Shift+Left twice selected 8 to 6, Home and End moved it to 0 and 11, Shift+Home selected 11 to 0, Ctrl+A selected all, Backspace emptied the field, an `e` with a combining accent and an `x` made it 2, and a double click selected the two characters. **Not tested:** what a screen reader says as the caret moves, an input method (IME), selecting with the mouse by dragging, and where each character is drawn (not offered). |
| **Not tested** | A real screen, a graphics card, Wayland, a HiDPI display, macOS, Windows by hand, and the download on a real Windows machine (SmartScreen, an unpacked folder double-clicked). | |

## Changes outside `preck/shell`

No file of Servo's own components (`components/`, `ports/`, `ffi/`, `tests/`) was changed. These shared files were:

| File | Change | Why |
| --- | --- | --- |
| `Cargo.lock` | New entries: `preck-shell`, Iced 0.14 and what it needs (about 50 packages, listed under `iced*` and its dependencies). Since issue #116, three more names in the entry of `preck-shell`: `accesskit`, `accesskit_consumer` and `accesskit_windows`. | A new package and its dependencies. Iced's `wgpu` renderer is not built, but its packages are in the lock file because Iced's manifest names them. The three AccessKit packages were already in the lock file, at the versions Servo uses, so no package was added for #116. |
| `Cargo.toml` (root) | Three entries in `[profile.dev.package]`: `tiny-skia`, `tiny-skia-path`, `iced_tiny_skia` with `opt-level = 3`. Since issue #116, one line in `[workspace.dependencies]`: `accesskit_windows = "0.35"`. | Without the first three, drawing one window took about 590 ms in a debug build, which makes the window unusable. The same block Servo has for `crypto-bigint`, `sha1` and `sha2`. They also make Servo's own use of `tiny-skia` (SVG) faster in debug builds. The last is the version the lock file already holds, named once for the workspace as `accesskit` and `accesskit_consumer` are. |
| `deny.toml` | Five names added to the duplicate-crate allow-list: `ctor`, `font-types`, `fontdb`, `harfrust`, `kurbo`. | Iced's text and drawing crates use other versions of them than Servo does (`fontdb`, `harfrust` and `font-types` through `cosmic-text`; `kurbo` through `iced_tiny_skia`; `ctor` through `softbuffer`). Without the entries the dependency check fails. Each can go when the two sides use the same version. |
| `.github/workflows/build-linux.yml`, `build-windows.yml` | Three steps in each: build `preck-shell`, run the self-check, run its unit tests. Since #78, a step that runs `preck-shell --check-start-pages` in each, and in the Linux one a step that runs the new tab page, the welcome page and that check under `strace` and fails on any internet socket. | The acceptance criterion that it builds in the Linux and Windows checks. |
| `docs/checks.md` | The same steps, listed. | The page says what each job does. |

## Proposed follow-up issues

None has been opened. They are in the order that I would do them.

1. **The keyboard on the page**, with the clipboard and text input methods. Without it, no form can be used.
2. **Tabs**, and pages that ask for a new window (`WebViewDelegate::request_create_new`).
3. **Dialogs and the engine's controls** (`show_embedder_control`: `<select>`, pickers, context menus, authentication, permissions) drawn by Iced.
4. **The GPU path.** Turn on Iced's `wgpu` renderer, and measure a shared texture (DMA-BUF on Linux, a DXGI shared handle on Windows, IOSurface on macOS) against the copy, on real graphics hardware.
5. **Measure the copy in a release build, on real hardware**, at 1080p and 4K, and put the figures in this page.
6. **HiDPI, zoom and the pointer's shape**, tested on a screen with a scale factor above 1.
7. **Loading feedback**: stop, a progress indicator, the page's icon, a message for failed loads.
8. **The address bar up to the address-field specification** ([`design/ux/address-field.md`](design/ux/address-field.md), issue #74): the differences are listed under [Using it](#using-it). (Focus handling, which was listed here, is done: [Keyboard focus](#keyboard-focus).)
9. **Run the self-check on Wayland and macOS.** (It runs on X11 and on Windows in the checks.)
10. **Remove the five `deny.toml` entries** as Iced and Servo come to the same versions (the HarfBuzz to HarfRust swap, issue #53, touches `harfrust` and `font-types`).

## Questions for the owner

- **What does the address bar do with a word that is not an address?** Today it refuses it. A search engine is a product decision (which, and whether the browser sends the text anywhere without being asked).
- **Is the software-rendered first slice acceptable until the GPU path is measured?** It works everywhere and needs no graphics card; it is the part that a user would feel on a large screen.
