<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The window as the processor and as `wgpu` draw it

The browser window is drawn by `wgpu` (on a graphics card, or on the system's stand-in adapter
with `ICED_BACKEND=wgpu`) or by the processor (`--software`). `compare.ps1` puts the two side by
side on Windows (issue #1615): tabs, menus, a panel, the four pages with the sidebar and a page
with text, at the text sizes 100, 150 and 200 per cent. Of each it takes a picture from the
screen and reads the tree through UI Automation; `tables.py` writes what differs.

Run it as a job (`docs/checks.md`, "Jobs by hand"), with `system` `windows`.

What it does not cover: a real graphics card, and the scale of the display (the text size scales
the window by the same factor, but Windows stays at 96 dots per inch).
