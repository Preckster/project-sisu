<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tabs in the title bar on Windows: what Iced can do, and what to do

- **Status:** built by issue [#546](https://github.com/Preckster/project-sisu/issues/546) ([section 9](#9-what-was-built-issue-546)); sections 1 to 8 are the trial of 11 December 2026, as it was written. The hand trial of [section 6](#6-what-a-person-must-try-by-hand) is a condition of the first release
- **Date:** 11 December 2026
- **Issue:** [#80](https://github.com/Preckster/project-sisu/issues/80), follow-up 9 of [the UX direction](../ux-direction.md) (section 10)
- **Builds on:** [the UX direction](../ux-direction.md), section 8 item 11 (keep the system's title bar for now, and keep the row where tabs will go as its own part of the layout) and the owner's decision 1 (familiar and quiet); [the accessibility route](../accessibility-route.md)
- **Evidence:** the probe in [`title-bar/probe`](title-bar/probe), the driver and the record of the workflow in [`title-bar/trial`](title-bar/trial), and what they printed in [`title-bar/results`](title-bar/results)

## In brief

| Question | Answer |
| --- | --- |
| Can Iced, as published, put the row of tabs in the title bar on Windows and keep what Windows gives a title bar? | **Yes, with one addition that is not Iced's:** about 150 lines of Windows code that answer the question `WM_NCHITTEST` for the window (`SetWindowSubclass`, called from `window::run`, with Iced left as it is). With that, dragging, double click, the maximise button, the edges, minimise, close and the snap layouts' hit test all work on the Windows runner. Without it, Iced alone does everything but the snap layouts. |
| What does not come free, even then? | Three things. (1) A right click on the bar does not show the system menu by itself; the code must show it. (2) Windows' screen-reader interface (UI Automation) is given no title bar, no system menu and no Minimize, Maximize or Close button, because there is no system title bar to describe them; the browser must describe them itself. (3) In a high-contrast theme the window has no border, and the bar is only as readable as the browser makes it. |
| What was tried on Windows 11? | The hit tests, the colour reading and the UI Automation tree, on a Windows 11 runner (build 26200, Arm). Its screen sat at the first-run set-up of Windows, so no mouse press reached any window, the system's own title bar included; those steps say nothing. The mouse-driven steps ran on Windows Server 2022 (build 20348), where the snap layouts menu does not exist. **Nobody has yet seen Windows 11's snap layouts menu over this window.** [Section 6](#6-what-a-person-must-try-by-hand) says what to try. |
| What is the answer? | **Keep the system's title bar for now** (as the UX direction already says), and move the tabs into the title bar when there are tabs, with the recipe here and the conditions in [section 5](#5-what-to-do). It is the way Chrome, Edge and Firefox look, so it fits "familiar", and it can be done without a patch to Iced. It is not worth doing before there are tabs, and not before a person has tried it on Windows 11. |

## 1. What was asked

The UX direction says that on Windows the tabs sit in the title bar, as in every browser it saw that draws its own window frame, and that Windows warns that a customised title bar can stop the snap layouts menu from appearing.[1][2] It left it until it could be tried. Issue #80 asks: can Iced put the tab row in the title bar and keep dragging, double click to maximise, the snap layouts menu on the maximise button, the system menu and high-contrast themes? Or, if it cannot be done well with Iced as published, a written reason to keep the system's title bar. Iced is not patched in this project, so the trial uses Iced 0.14.0 from crates.io.

## 2. What was built

A small program, `title-bar-probe` ([`probe/`](title-bar/probe)), with a window of Iced and one row at the top: one tab (a button that counts its presses), and Minimise, Maximise and Close drawn as text, 46 pixels wide as Windows 11 draws them. It has five modes, which are the answers that are possible without changing Iced:

| Mode | The title bar | What tells Windows what the parts of the row are |
| --- | --- | --- |
| `system` | Windows' own, with the row of tabs below it | Windows. This is what the browser has today (#55), and the baseline: "for free" means this. |
| `iced` | None (`decorations: false`) | Nothing. Iced's own tasks do the drag (`window::drag`), the double click (`toggle_maximize`), the system menu (`show_system_menu`), the three buttons and the resize (`drag_resize`, from strips at the edges). |
| `frame` | None | A subclass of the window, [`frame.rs`](title-bar/probe/src/frame.rs), which answers `WM_NCHITTEST` for each position: the empty part of the row is `HTCAPTION`, the three buttons are `HTMINBUTTON`, `HTMAXBUTTON` and `HTCLOSE`, the edges are `HTLEFT`, `HTTOP` and the rest, and a tab or the page is `HTCLIENT`. It also asks Windows' window manager for a one-pixel frame (`DwmExtendFrameIntoClientArea`), which gives a window with no title bar its shadow. |
| `bare` | None | As `frame`, without the call to the window manager. |
| `full` | None | As `frame`, and a right click on the empty part of the row shows the system menu from the code (`GetSystemMenu` and `TrackPopupMenu`). |

The subclass is attached from inside Iced's own `window::run`, which gives the program the window's handle. It is what AccessKit's adapter does to the same window. Iced is unchanged and does not know. It needs the `windows` crate and `unsafe`, and Windows only; on other systems the probe attaches nothing.

The driver ([`trial/drive.ps1`](title-bar/trial/drive.ps1)) is a PowerShell script that starts the probe in each mode and does to its window what a person does to a title bar: moves the mouse and presses with `SetCursorPos` and `mouse_event`, double clicks, drags, presses Alt+Space, and switches a high-contrast theme on and off (`SystemParametersInfo`). It asks Windows, by message, what each position answers (`WM_NCHITTEST`), takes a picture after each step, and reads the window's UI Automation tree with `uia-dump`, the program of `preck-uia-check` that issue #120 made. The workflow that ran it on GitHub's Windows machines is kept as a record in [`trial/title-bar-trial.yml`](title-bar/trial/title-bar-trial.yml); it ran from a branch that was never merged, so no workflow was added.

## 3. What was found

The run is [48824076799](https://github.com/Preckster/project-sisu/actions/runs/48824076799) of the workflow "Title bar trial (throwaway)". Its output is in [`results/windows-2022`](title-bar/results/windows-2022) (one `-drive.txt` file for each mode, with every line the driver printed, and `-probe.log` for what the probe printed). "Pass" is the driver's own verdict, which looks at what happened to the window.

### 3.1 On Windows Server 2022 (build 20348), with the mouse

| What a person does or Windows does | `system` | `iced` | `frame` | `bare` | `full` |
| --- | --- | --- | --- | --- | --- |
| Drag the empty part of the bar: the window moves | pass | pass | pass | pass | pass |
| Double click on the empty part: maximises; again: restores | pass | pass | pass | pass | pass |
| Press the maximise button: maximises; again: restores | pass | pass | pass | pass | pass |
| Press the minimise button | pass | pass | pass | pass | pass |
| Press the close button: the program ends | pass | pass | pass | pass | pass |
| Drag the corner: the window is resized | pass | pass | pass | pass | pass |
| Alt+Space shows the system menu | pass | pass | pass | pass | pass |
| Right click on the bar shows the system menu | pass | pass | **fail** | **fail** | pass |
| The maximise button answers `HTMAXBUTTON` (what snap layouts needs) | pass | **fail** (it answers `HTCLIENT`) | pass | pass | pass |
| A press on the tab reaches the program | not tested | pass | pass | pass | pass |
| The program is told that a high-contrast theme is on, and draws in its colours | pass | pass | pass | pass | pass |

What this says:

- **Iced alone gets very close.** Without any Windows code, a window with no title bar can be dragged, maximised by a double click, resized, minimised and closed, and can show the system menu, all from Iced's own tasks. Only the snap layouts are missing: Windows asks the window what is under the mouse (`WM_NCHITTEST`),[3] and Iced always answers "the client area", so Windows never sees a maximise button. Iced 0.14 has no way to answer another thing.
- **A subclass of the window fixes the one missing thing, and more.** Once the window answers `WM_NCHITTEST`, Windows itself does the drag, the double click and the resize, as it does for a window with a title bar, and not Iced's tasks; the driver sees the same results. The same answer is what Microsoft documents as the condition for Windows 11 to show the snap layouts menu: the maximise button returns `HTMAXBUTTON`.[2]
- **The system menu on a right click is not kept.** With a subclass the right click on the caption does nothing visible, although Alt+Space works. In `full` the subclass shows the menu itself, and the driver sees it open. The menu then comes from the code, not from Windows' own handling, which is a small risk for what it contains and where it is placed.
- **Nothing here has been seen to differ between `frame` and `bare`.** The call to the window manager is meant to give the shadow; look at it by hand ([section 6](#6-what-a-person-must-try-by-hand)).

### 3.2 What a screen reader is given

`uia-dump` prints the tree that Windows' UI Automation gives a screen reader ([`results/windows-2022/system-drive.txt`](title-bar/results/windows-2022/system-drive.txt) and the others):

| Mode | What is in the tree |
| --- | --- |
| `system` | The window; a title bar (with the title as its value); the system menu (a menu bar with one item); and three buttons, "Minimize", "Maximize" and "Close", each with the Invoke action. |
| `iced`, `frame`, `bare`, `full` | The window, and nothing else. No title bar, no system menu, no Minimize, Maximize or Close. (The probe itself describes nothing to UI Automation; the browser's own interface does, through [`access.rs`](../../../preck/shell/src/access.rs), and its tree would hold the tab and the buttons, but not a title bar or the three buttons unless it is made to.) |

So with a drawn title bar the three buttons are not in the tree **unless the browser puts them there**. A person who uses a screen reader, a voice control program or a switch device finds Minimize, Maximize and Close by name in other programs, and would not find them here. That is the largest cost of the whole change, and the decision in section 5 depends on it. It is paid once, in the browser's own accessibility tree, and checked by the same program (`preck-uia-check`, from issue #120) that checks the rest of the window ([the accessibility route](../accessibility-route.md)).

### 3.3 High-contrast themes

The probe reads the colours with `GetSysColor` and `SystemParametersInfo(SPI_GETHIGHCONTRAST)` when Windows sends `WM_SETTINGCHANGE`, `WM_SYSCOLORCHANGE` or `WM_THEMECHANGED`, and draws the row in them. The driver switched a theme on and off, and the log shows the colours changing (on Windows Server 2022, window and button black, text white and highlight cyan while the theme is on, and the usual white and grey after). The pictures ([`results/pictures`](title-bar/results/pictures)) show what a person would see:

- In `system` the title bar, its border and the buttons are Windows' own, in the theme's colours, with no work of ours.
- In `iced`, `frame`, `bare` and `full` the row is drawn in the theme's colours because the probe reads them, but **the window has no border**: against a black desktop a black window has no edge. Windows draws a border for a window with a title bar, in the theme's colour; for a window without one, the browser would have to draw it. The probe does not.

This is not a problem with Iced; it is what "draw your own title bar" means. The colours would come from the one palette that the UX direction's section 8 asks for (follow-up 10), which has a variant for high-contrast themes.

### 3.4 What was seen on Windows 11

The same workflow ran on GitHub's Windows 11 machine (build 26200, version 25H2, Arm; the probe and `uia-dump` compiled for Arm without a change). Output: [`results/windows-11-arm`](title-bar/results/windows-11-arm).

- **The hit tests were the same as on Windows Server 2022:** in `frame`, `bare` and `full` the empty part of the row answers `HTCAPTION`, the maximise button `HTMAXBUTTON`, the edges the edge codes; in `iced` everything answers `HTCLIENT`. For the system's title bar the maximise button answers `HTMAXBUTTON` and the caption `HTCAPTION` too.
- **UI Automation gave the same trees,** with the same difference: the system title bar has a title bar and three buttons, the others do not.
- **The high-contrast reading worked** (the log shows the theme's colours).
- **No mouse press reached any window,** in any mode, the system's title bar included. The picture [`windows-11-arm-system-start.png`](title-bar/results/pictures/windows-11-arm-system-start.png) shows why: the machine sits at the first screen of Windows' set-up ("Choose privacy settings for your device"), in front of everything. Every step of the driver that needs the mouse therefore failed in every mode, and the failures say nothing about Iced. The Windows 11 snap layouts menu, which appears only when a person's mouse rests on the maximise button, was not seen: it is not shown on Windows Server 2022, and could not be tried on the Windows 11 machine for this reason.

So the claim that snap layouts work is: the window answers `HTMAXBUTTON` at the maximise button on Windows 11, which is what Microsoft documents as the condition,[2] **and nobody has seen the menu appear.**

### 3.5 What the driver found about itself

For the record, because it is easy to repeat: asked by message, the system's own title bar says that its minimise, maximise and close buttons are about 33 pixels wide (the scan in [`system-drive.txt`](title-bar/results/windows-2022/system-drive.txt)), and UI Automation says they are 46 or 47 pixels wide, as they are drawn. A press must be aimed where the button is drawn, not at what the message says. The probe's own bar does not have this: the subclass gives one answer for what it draws.

## 4. What it costs

| What | Cost |
| --- | --- |
| The code | `frame.rs` is 349 lines, of which about 150 are the subclass; the rest is the colours and the constants. Windows only, `unsafe` (calls into Windows), with the `windows` crate that the accessibility probe and `preck-uia-check` already use. It needs a small test on Windows in each pull request, which the Windows check of the repository can run with `uia-dump` and the driver. |
| Iced | None. It is Iced 0.14.0 from crates.io, without a patch, in a workspace of its own so that nothing in the browser depends on it. The subclass is attached through `window::run`, which Iced offers. A future version of Iced that answers `WM_NCHITTEST` itself would make the subclass unnecessary, and one that answers it differently could conflict with it: the probe pins `=0.14.0` and the subclass would be re-tried at each upgrade. |
| The screen reader | The three buttons and the title bar must be described in the browser's own tree and checked by `preck-uia-check` ([section 3.2](#32-what-a-screen-reader-is-given)). |
| High contrast | A border, and the row's colours, from the palette ([section 3.3](#33-high-contrast-themes)). |
| The system menu | Shown from the code ([section 3.1](#31-on-windows-server-2022-build-20348-with-the-mouse)). |
| What nobody has tried | Section 6. |

## 5. What to do

1. **Keep the system's title bar,** with the row of tabs below it, as the UX direction asks. Nothing in the browser changes for #80. This is the answer for now, because there are no tabs yet, the cost in section 3.2 is real, and nothing has been tried on a Windows 11 machine with a person at it.
2. **When tabs exist,** move the row into the title bar with the `full` recipe of this page (the subclass of `frame.rs`, `DwmExtendFrameIntoClientArea`, the menu from the code), in one pull request that also does these three things, and fails its checks without them:
   - the browser's accessibility tree has the title bar, the system menu and the three buttons, by the names Windows gives them (Minimize, Maximize, Close), and `preck-uia-check` finds them;
   - a high-contrast theme gives the row, the three buttons and a border the theme's colours (a picture in the check, as in the pictures here);
   - the items of [section 6](#6-what-a-person-must-try-by-hand) have been tried on a Windows 11 machine by a person, who says so in the pull request.
3. **Keep the row as its own part of the layout** (the UX direction, section 8 item 11), so that the change is one contained piece of code, as the probe shows: the bar is one `container` and the subclass is one file.
4. **If a condition cannot be met,** the system's title bar stays. That is a good outcome, not a failure: it is quiet, familiar and entirely Windows' work, and it is how many programs people use every day look.

## 6. What a person must try by hand

The runner cannot show these. Use a Windows 11 machine, at 100% and at 150% scaling, and with a second screen of another scale if there is one. Start `title-bar-probe --mode full` (build it with `cargo build --manifest-path docs/design/ux/title-bar/probe/Cargo.toml` on Windows) and, for comparison, `--mode system`.

1. **Snap layouts.** Rest the mouse on the maximise button for about a second. The snap layouts menu should appear, as it does for Notepad. Choose a layout; the window snaps. Press Win+Z and choose one with the keyboard. Make the window narrower than 500 pixels and see that it still fits the zones.[2]
2. **Dragging.** Drag the empty part of the bar; drag it to the top of the screen (it maximises) and to the left and right edges (it snaps). Drag a maximised window down (it restores under the mouse). Shake it (the other windows minimise). Drag with a finger or a pen if there is a touch screen.
3. **Double click** on the empty part of the bar maximises and restores. A double click on a tab must not.
4. **The system menu.** Right click on the empty part of the bar, and press Alt+Space. Both should show the same menu, with Restore, Move, Size, Minimize, Maximize and Close, and the choices should work.
5. **A maximised window** must not have the first pixels of the bar cut off by the top of the screen, and must not leave a gap at the sides; look at it on each screen.
6. **High contrast.** Turn on each theme (Settings, Accessibility, Contrast themes; or Left Alt + Left Shift + Print Screen). The row, the buttons and the page should be readable, the window should have a visible edge, and the button under the mouse should be told apart from the others. Compare with `--mode system`.
7. **A screen reader.** With Narrator on, move through the window with Tab and with the Narrator keys. Does it find Minimize, Maximize and Close, and say what they are? (With the probe, it will not; that is [section 3.2](#32-what-a-screen-reader-is-given). With the browser, it must.)
8. **Appearance.** Rounded corners and a shadow, in `frame` and in `bare`. A light and a dark Windows theme. The window next to the same window with the system's title bar.
9. **Keyboard.** Win+Up, Win+Down, Win+Left and Win+Right; Alt+F4; Alt+Tab and back, and that the bar looks "inactive" when the window is not in front (the probe does not draw that).
10. **Scaling.** Move the window from one screen to another of a different scale: the bar's height, the buttons' 46 pixels and the places where Windows says "caption" and "button" should follow.

## 7. How to run the trial again

On Windows: build the probe (above) and, with the UI Automation program, run the driver:

```console
cargo build --manifest-path docs/design/ux/title-bar/probe/Cargo.toml
cargo build --locked -p preck-uia-check
pwsh docs/design/ux/title-bar/trial/drive.ps1 -Probe docs/design/ux/title-bar/probe/target/debug/title-bar-probe.exe -Mode full -Out results -Uia target/debug/uia-dump.exe
```

The driver needs a desktop that somebody is logged in to, because it moves the real mouse, and nothing else in front of the window (the Windows 11 runner failed for that reason, [section 3.4](#34-what-was-seen-on-windows-11)). It places the window at 20, 20, and a screen as small as the runner's (1024 by 768) is enough. On GitHub: copy [`trial/title-bar-trial.yml`](title-bar/trial/title-bar-trial.yml) to `.github/workflows/` on a throwaway branch called `trial/80-title-bar` (the workflow starts on a push to that branch, and by hand), look at the run, and delete the branch. The pictures and the logs are kept with the run as the artifact `title-bar-trial-<system>` for 90 days. The branch `trial/80-title-bar` of this repository holds the commits of the trial itself, and the runs that led to this one.

## 8. Assumptions and limits

- Windows Server 2022 is not Windows 11. It has the same window manager commands, and the hit tests were the same on a Windows 11 machine, but the snap layouts menu and Windows 11's rounded corners are not there.
- The mouse was moved by the driver with `mouse_event`. That is what Windows itself treats as a person's mouse, but it is not a pen, a finger or a keyboard.
- The probe's row has one tab and three buttons drawn as text. It says nothing about the cost of a real row with many tabs, a "new tab" button, and a tab that is being dragged out of the window; that is what the title bar's "drag area" must leave to the tabs, and tab dragging is its own piece of work.
- Everything here is Windows 10 and 11. Linux and macOS are not tried; on Linux the window manager draws the title bar, or the browser must (a different question).
- The code in `probe/` is evidence, not a part of the browser: it is its own workspace with its own `Cargo.lock` created on first build, and is not built by the checks of this repository.

## Sources

1. Microsoft Learn, "Title bar customization", https://learn.microsoft.com/en-us/windows/apps/develop/title-bar; the UX direction's source [65], on which its statement that Windows lets an application draw in the title bar while the system keeps the three buttons rests.
2. Microsoft Learn, "Support snap layouts for desktop apps on Windows 11", https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu; the UX direction's source [66]. Read again on 11 December 2026. It says that the system shows snap layouts when the mouse rests on a window's maximise button, that a customised title bar can prevent it, and that a Win32 program with its own title bar must answer `WM_NCHITTEST` with `HTMAXBUTTON` over that button. It also asks for a minimum window width of at most 500 effective pixels, so that a window fits the zones.
3. Microsoft Learn, "WM_NCHITTEST message", https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-nchittest, for the codes `HTCAPTION`, `HTMINBUTTON`, `HTMAXBUTTON`, `HTCLOSE` and the edge codes.

## 9. What was built (issue #546)

The owner chose this layout on 21 December 2026. It may be merged when the Windows checks pass; the hand trial of [section 6](#6-what-a-person-must-try-by-hand), which [section 5](#5-what-to-do) asked for before a merge, is a condition of the first release instead. **Nobody has tried it on Windows 11 by hand yet.**

- **The row is the title bar** (rule TB1 of [tabs](tabs.md)). The window has no system title bar, and draws Minimise, Maximise and Close itself, 32 pixels square, at the right end of the row. `--system-title-bar` brings the system's title bar back.
- **On Windows** this is the `full` recipe: `preck/shell/src/frame.rs` subclasses the window, answers `WM_NCHITTEST` (the empty part of the row is `HTCAPTION`, the buttons `HTMINBUTTON`, `HTMAXBUTTON` and `HTCLOSE`, the edges the edge codes, a tab and the button that opens one `HTCLIENT`), asks for the shadow with `DwmExtendFrameIntoClientArea`, and shows the system menu on a right click. It holds all of the `unsafe` code of the title bar. What is at each point is `title_bar.rs`, which the unit tests read on every system.
- **On Linux** the same row is drawn, and Iced's own means do the rest (the `iced` mode of section 2): a press on the empty part drags, a double click maximises, a right press asks for the system menu, and thin strips at the edges resize. There is no snap layout, and what a window manager does with these requests is its own.
- **To a screen reader** the window describes a title bar with a menu bar "System Menu Bar" that holds "System", and the buttons "Minimize", "Maximize" ("Restore" while maximised) and "Close", as Windows names its own (section 3.2). "System" opens the system menu. UI Automation reports the title bar itself as a pane, not as a title bar: AccessKit has no other type for it. While the window is maximised, UI Automation also holds a title bar, a system menu and three buttons that Windows adds itself, of no size; a screen reader that walks the tree probably meets both sets (not tried by ear).
- **By key** the three buttons come after the button that opens a tab in the order of Tab, with the ring. Alt+Space shows the system menu as before.
- **In high contrast** the window draws a border round itself, unless it is maximised. The border is drawn over the window's outermost pixels and takes no room, so that a page has the same size as in any other theme and is not told of it (issue #1310).
- **The check** is `etc/ci/check-title-bar.ps1`, run by the Windows check ([checks](../../checks.md)): it finds the three buttons by name, asks Windows what is at the parts of the row, and drags, maximises, restores, minimises and closes the window with the mouse.

Not built: the row does not look different while the window is not in front (section 6, item 9), and the button that maximises keeps its square while the window is maximised.

