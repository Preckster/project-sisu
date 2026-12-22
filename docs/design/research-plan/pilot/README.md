<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A walk through the tasks by machine

Part of [the research plan](../../research-plan.md) (issue #81). Before a person is asked to do a task, somebody has to know that the task can be done. The script here does the seven tasks of [the test script](../test-script.md) in the built browser window, with a real pointer and real keys, and keeps a record. [Section 7.4 of the plan](../../research-plan.md#74-what-a-walk-through-the-window-showed) says what it showed.

It is not a usability test. It shows that a way through each task exists, and what the window says on that way. It cannot show whether a person finds the way.

## What is here

| File | What it is |
| --- | --- |
| `walk.py` | Starts the window, carries out the steps of a steps file one by one, and prints each step with the title the window had after it. It can keep pictures of the screen. |
| `round-1.txt` | The steps for the seven tasks of the first round, in the way that works. |
| `tabs.txt` | Four clicks on two tabs, for W10 of the plan. |
| `tabs-drag.txt` | Three clicks with a wobble of two pixels, a drag of the first tab to the second place, and two clicks that show the order the tabs are in then. It shows that the mending of W10 (issue #471) took nothing from the drag. |
| `results/tabs.log` | What `walk.py` printed for `tabs.txt` after issue #471 was mended, on 19 December 2026. The titles after the four clicks are Example Domain, Settings, Example Domain, Settings, as they should be. |
| `results/tabs-before-fix.log` | What it printed before: the record of W10. The titles were Example Domain, Example Domain, Settings, Settings. |
| `results/tabs-drag.log` | What `walk.py` printed for `tabs-drag.txt`, after the same mending. The titles of the last four steps are Example Domain (the first tab, dragged to the second place and in front), Settings, Example Domain. |
| `results/round-1.log` | What `walk.py` printed for `round-1.txt` on 20 December 2026, after issue #472 (W1 and W2): the record. Its steps for tasks 1 and 5 press no key, and task 1 presses "Choose a file" before it types the place; since W5/W6 the place of task 4 is chosen with two clicks as well. The development branch was at `462d218bd9`, with the pull request of W1 on top. |
| `results/round-1-before-w1.log` | The record of 19 December 2026, at commit `5a52e5988c`, which has the keys that tasks 1 and 5 needed before the three buttons existed (Return after the path, Ctrl+comma, six presses of Backspace). The titles after the two runs are the same. |
| `results/round-1-first-run.log` | What it printed for the first form of the steps, at commit `5f42eca16e`, which went wrong in two places (see below). |
| `narrow.txt` | The toolbar in windows of 1100, 1000, 680 and 600 pixels (issue #472, W1, review): the address field keeps its width, no button is cut off, and the three buttons of the second row are pressed with the pointer. |
| `results/narrow.log` | What `walk.py` printed for `narrow.txt` on 20 December 2026. The titles after the clicks on "Settings", "Bookmarks" and "History" are Settings, Bookmarks, History, at 680 and at 600 pixels. |
| `text-size.txt` | A text size chosen while the window runs (issue #472, W1, review round 2): at 1100 pixels and 100% the toolbar is one row; after 150% is chosen in the settings, by pointer, the three buttons stand in a row of their own and the address field keeps its width; after 100% is chosen again, it is one row. Iced sends no resize when only the text size changes, so the width is worked out again where the setting is taken (`width_after_rescale` in `toolbar.rs`, with unit tests). |
| `results/text-size.log` | What `walk.py` printed for `text-size.txt` on 20 December 2026. |
| `words.txt` | Words typed into the address field and refused (issue #472, W5): the message stands under the field, and Escape takes it away; and in a window of 680 pixels, where the message wraps. |
| `results/words.log` | What `walk.py` printed for `words.txt` on 20 December 2026. |
| `place-other-tab.txt` | The label "No place chosen" when the settings are open in another tab already (issue #472, W6): the tab is brought forward with the row for the place in view, and the form opens under it with the town in the list. |
| `results/place-other-tab.log` | What `walk.py` printed for `place-other-tab.txt` on 20 December 2026. The title after the click on the label is Settings. |
| `site-resets.sh` | Not a walk: opens secure connections to a site with `curl` and counts how each ended (issue #472, W4). For `expired.badssl.com` about a third of them are reset before the certificate arrives, which is why the site does not always get the same page. Needs `curl` only. |
| `results/w4-resets.log` | What `site-resets.sh` printed on 21 December 2026, on two computers: 8 to 11 of 30 connections to `expired.badssl.com` reset, none of 30 to `example.org`. |
| `small.txt` | The small things (issue #472, W8, W9): About shows the version of the release; a switch of the mode, answered with the pointer, says its two lines once; a long title does not run under the button that closes the tab; the hint of the new-tab button stands to its left; and a page whose box has a `mask-image` shows what the engine does with it: a red circle since issue #501, and in the picture in `results/`, which is older, a red square. |
| `results/small.log` | What `walk.py` printed for `small.txt` on 21 December 2026. |
| `results/*.png` | Twenty-one pictures of the screen from the walks, named in the table below and, for the three named `narrow-…`, the toolbar at 680 pixels (the field from x=325 to x=670, the three buttons in a row under it) and at 600 (the field typed into; the page of the settings after a click on "Settings" in the second row). Another, `text-size-150`, is the window at 1100 pixels after 150% was chosen: the second row, and the field 600 pixels wide. `words-refused` is the message under the address field, `words-narrow` the same in a window of 680 pixels (the message wraps, under the second row of the toolbar), and `place-other-tab` the settings brought forward by the label, with the row for the place in view. The screen is larger than the window, so each has a black margin. The five `small-…` pictures are `small-about` ("Version 0.2.0"), `small-mode-switched` (the two lines under the row of the mode, once; the stray tick of issue #500 is to be seen near the lower edge of this one), `small-long-title`, `small-new-tab-hint` and `small-mask`. |

## Running it

On Linux, in the root of a clone in which the window has been built (`./mach build -p preck-shell`). It needs `xvfb-run`, `xdotool`, `scrot` and Python 3, and a connection to the internet, because the tasks open four sites.

```sh
out=$(mktemp -d)
timeout 600 xvfb-run -a -s "-screen 0 1280x1024x24" \
    env WALK_SECONDS=420 python3 docs/design/research-plan/pilot/walk.py \
    docs/design/research-plan/pilot/round-1.txt "$out"
ls "$out"        # the pictures, one for each "shot" step
```

The walk ends the window itself, after `WALK_SECONDS` seconds at the latest (240 if it is not set). This walk took a little under four minutes when it was recorded, so the line above gives it seven. It uses a profile in a temporary folder and removes it.

`tabs.txt` and `tabs-drag.txt` are run in the same way and take half a minute each. Two steps of `walk.py` are for them: `wobble X Y` (as `click`, but the pointer moves two pixels while the button is down, all within a few thousandths of a second) and `drag X Y X2 Y2` (press there, move to the second place in ten steps, let go). A third, `hover X Y SECONDS`, leaves the pointer in one place for that long, for a tooltip to show; `small.txt` uses it.

**What to compare.** The printed lines, against `results/round-1.log`. A line is a step and, in square brackets, the title of the window after it, which is the title of the page that is shown. The titles of the window's own pages must be the same. The titles of the four sites are theirs and may change. One title may differ without anything being wrong with the steps: the page for the site that fails, near the end, was not the same in every walk (W4 of the plan). A title in the line straight after Enter was pressed can also differ: it is what the window showed in passing. The last line of the record, "walk exit 0", was added by the command that ran the walk.

**What to look at.** The pictures. The log shows that the right page was reached; only a picture shows what the page said. These carry the "done when" of each task; the ones in bold are kept in `results/`.

| Picture | Shows, when the task was done |
| --- | --- |
| **`00-welcome`** | The welcome page of a new profile, neither box ticked. The first sentence says "This browser does not block ads and trackers yet.", because the walk starts the window without lists (W3) |
| **`01-import-form`** | The form of import: the field, and the buttons "Choose a file", "Import file" and "Cancel" (W2) |
| **`01-choose-file`** | After the click on "Choose a file". On the machine of the walk no window opens (it has no desktop portal, and no `zenity`), and the form is as it was, with the keyboard on the button; on a desktop, the system's file window is over the browser's, and the file chosen there is put in the field |
| `01-imported` | The line "Imported 9 bookmarks into the folder Imported from bookmarks.html." |
| `02-map` | Two tabs, the second with the map |
| `03-panel` | The panel of the site button, with "Blocking is turned off for all sites." |
| **`04-question`** | The question with its three answers, and the sentence that no place has been chosen |
| `04-allowed-no-place` | The label "No place chosen" beside the address field, and the page's button in red |
| **`04-settings-at-place`** | What the label "No place chosen" opens: the page scrolled to the row for the place, with its button "Choose a place" in view (W6) |
| **`04-town-typed`** | The town typed into the field, and the list of towns under it, the row, the field and the list all in view (W6) |
| `04-green` | The page's "Location" button in green |
| `05a-search-update` | The settings that match "update" |
| `05b-switched` | "Privacy first" ticked |
| **`06-question-names-place`** | The question, naming the town chosen in task 4 |
| **`07-failed`** | The page for the site that fails; in this run, the page that offers to open it without encryption |
| `07-report` | The page "Report a site that does not work" |

The eighth picture in `results/`, **`w4-other-page`**, is from another walk on the same day: the other page that the same site got, the warning about the certificate (W4). Which of the two a walk gets is decided by the site: it resets about one secure connection in three before the certificate arrives. `site-resets.sh` counts that with `curl`, with no browser.

## The first run

The first form of `round-1.txt` went from tab to tab by three clicks, and emptied the settings' search field with Ctrl+A and Backspace. `results/round-1-first-run.log` is its record. Two things went wrong:

- **The tabs changed places** (W10, mended by issue #471; see `results/tabs.log`). After `click 340 27`, a click on the second tab, the title is still Wikipedia's, and after the next click on the first tab it is the map's. The picture taken then showed the map's tab in the first place. This is W10 of the plan. The steps now use a click for the first change of tab and keys for the next two.
- **The mode was not switched.** Ctrl+A did not select the text of the search field, so Backspace took one letter away and the page stayed a list of matches, in which the two modes stand lower. The click meant for "Privacy first" fell between them. This was a mistake of the steps. They now press Backspace six times. That Ctrl+A did not select the text was seen this once and has not been looked into.

## When the window has changed

The steps click at fixed places of a window of 1100 by 800 pixels, which is the size the window opens in. When a button has moved, a step clicks beside it, and the titles that follow in the log are no longer those of `results/round-1.log`. To mend the steps: run the walk, open the last picture before the first title that differs, read off the place of the button in the picture, and put it into the step. A picture's pixels are the screen's, so a place in the picture is the place to click.

The steps use the pointer wherever a person would, and keys only where the window offers nothing to click or where a click went wrong: the Ctrl+Tab keys between tabs, and Tab to the button "Report this site", whose place differs between the two pages. Both are among the things that [section 7.4 of the plan](../../research-plan.md#74-what-a-walk-through-the-window-showed) lists. **Task 4 presses no key but the text** (issue #472, W6): the label opens the settings at the row for the place, so the button "Choose a place" (429, 662) and then the town in the list (456, 693) are clicked. **Tasks 1 and 5 press no key** (issue #472, W1): the settings are opened by the button "Settings" at the right end of the toolbar (the place 1047, 72), the settings are left by the button "Bookmarks" (844, 72) and entered again by "Settings" to start with an empty search field, and the file of bookmarks is imported with the button "Import file" (234, 384) after its place was typed (the typing is text, not a key). The button "Choose a file" (107, 384) is pressed first (W2); here it opens nothing, and the click on the field (500, 336) takes the keyboard back to it. The window prints "the file window gave no file" for each press, and the walk does not show it; `walk.py` throws the window's messages away. The pictures in `results/` were taken before the three buttons were added and show the toolbar without them.
