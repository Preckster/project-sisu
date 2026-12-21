<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Setting up the computer for the usability test

Part of [the research plan](../../research-plan.md) (issue #81). This is done once, the day before the first session, on the Windows computer the sessions are held on. It needs a browser to download with, and nothing to install.

## What is in this folder

| File | What it is for |
| --- | --- |
| `bookmarks.html` | The bookmarks "from the old browser" of task 1: two folders and nine pages, made up for the test. It is in the form in which Firefox saves bookmarks. |
| `start-test.cmd` | Starts the browser for one person: on the welcome page, with a new, empty profile folder named after the person's number. |

To take a file from this folder of the repository: click its name, and on the page that opens press the button with the arrow that points down, at the right above the file's text.

## The steps

1. **Get the browser.** It has to be a build **newer than release 0.2.0**. That release has no question for the location, no history and no search in the page, as its own notes say, so tasks 4 and 6 cannot be done in it. There are two places to look:
   - [The list of releases](https://github.com/Preckster/project-sisu/releases): if a release or pre-release newer than 0.2.0 is there, take its file `shell-<version>-windows-x64.zip`. This is the better build for the test.
   - Otherwise, the test download that is made of every change: [the page about the window](../../../shell.md#download-a-windows-build) says where it is. It needs an account with GitHub, it is much larger, it is slower, and it is deleted 30 days after it was made.

   The same page says what is in the zip, that it is not signed, and what Windows says when it is first started.
2. **Unpack it.** Right-click the zip and choose "Extract All". Put the folder on the desktop and call it `browser-test`. Do not start the program from inside the zip.
3. **Put the two files of this folder in place.** `start-test.cmd` goes into `browser-test`, beside `preck-shell.exe`. `bookmarks.html` goes on the desktop itself.
4. **Start it once.** Double-click `start-test.cmd`. A black window asks for the number of the person: type `0` and press Enter. Windows may first show "Windows protected your PC"; click "More info" and then "Run anyway". The browser opens on a page headed "Welcome", with two boxes, neither ticked.
5. **Do the tasks yourself,** as [the test script](../test-script.md#the-day-before) says, with the cards in your hand.
6. **Close the browser.** The folder `browser-test\test-profiles\P0` now holds what your try left behind. Leave it; for each person you type a new number, and each number gets a folder of its own.

## The location service of the test computer

The browser can take a site's location from a place the person chooses, which is how it is set at first, or from the computer's own location service, if the person turns that on in the browser's settings. A person may do so in task 4. Decide before the first session, and keep it the same for everyone:

- **Windows' location service on** (Windows settings, Privacy and security, Location). A person who chooses the computer's service then gets the task done that way. Windows then finds where the computer is, and the browser's own text says what Microsoft says is sent for that. It is your computer, so this is yours to decide.
- **Windows' location service off.** A person who chooses the computer's service is told by the browser that Windows does not let the program use the location, and has to come back to choosing a place.

Write on each notes form which of the two it was. Neither has been tried. The choice was added to the browser on the day this page was written; the people who wrote the page have read its words in the browser's source and have not seen it in the window.

## If the start file does not work

`start-test.cmd` has not been run on Windows by the people who wrote it; they had no Windows computer. Step 4 is its first try. If the black window closes at once, or the browser does not open on the welcome page, start the browser by hand, and tell the team what you saw:

1. Open the folder `browser-test`.
2. Click into the line at the top of the file manager's window that shows where you are, type `cmd` and press Enter. A black window opens.
3. Type this line, with the person's number in the place of `1`, and press Enter:

   ```text
   preck-shell.exe --welcome --profile test-profiles\P1
   ```

## What the start file does not do

- **It does not turn blocking on.** The browser blocks advertising and tracking only when it is given lists of what to block, and no lists are published with it yet. In the test the browser therefore blocks nothing, and says so in its panel, at the top of its settings and on its welcome page. Task 3 is written for that.
- **It does not record anything,** and neither does the browser: nothing about a session leaves the computer except what the pages that were opened ask for.
- **It does not delete anything.** When the round is over, delete the folder `browser-test`, with the profile folders in it.

## Checking the set-up without Windows

The people who review this plan cannot use a Windows computer either. For them, [the folder `pilot`](../pilot/README.md) has a script that walks through the same tasks in the browser window on Linux, in a virtual display, with the same `bookmarks.html`.
