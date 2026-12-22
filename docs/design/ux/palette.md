<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Palette and sizes: one file, checked by a script

Issue [#82](https://github.com/Preckster/project-sisu/issues/82), follow-up 11 of [`ux-direction.md`](../ux-direction.md) (section 10), item 10 of its section 8. The window's colours and sizes are in one file, with a light, a dark and a high-contrast variant, and a script in the checks fails if any text is under 4.5 to 1 against its background or any edge of a control is under 3 to 1 against what is next to it. The direction is [familiar and quiet](../ux-direction.md#in-brief): the palette is plain greys, white or black, and one blue.

## Contents

1. [Where the colours and sizes are, and who reads them](#1-where-the-colours-and-sizes-are-and-who-reads-them)
2. [What each colour is for](#2-what-each-colour-is-for)
3. [The three variants](#3-the-three-variants)
4. [How the window learns which variant is on](#4-how-the-window-learns-which-variant-is-on)
5. [What the script checks](#5-what-the-script-checks)
6. [What this does not do](#6-what-this-does-not-do)
7. [Adding or changing a colour or a size](#7-adding-or-changing-a-colour-or-a-size)
8. [Sources](#8-sources)

## 1. Where the colours and sizes are, and who reads them

- **One file:** [`preck/shell/palette.toml`](../../../preck/shell/palette.toml). It has the sizes (`[sizes]`), the colours of each variant (`[light]`, `[dark]` and `[high-contrast]`, one line for each colour, the same names in all three), which of Windows' own colours the high-contrast variant takes while a contrast theme is on (`[system-colours]`), and the pairs that are measured (`[text-pairs]` and `[edge-pairs]`). It is a small part of TOML: its first lines say which.
- **The window reads it at build time.** `preck/shell/build.rs` writes the file out as Rust, and `preck/shell/src/look.rs` includes the result: the sizes become constants (`look::TARGET`, `look::GAP` and the others), each colour becomes a `look::Role`, and each variant becomes a table indexed by the role. A colour that the code names and the file does not have, or the other way round, does not build. No colour or size of the window is written anywhere else in the code; every control is given its colours by `preck/shell/src/paint.rs`, which takes them from the roles. Iced's own theme is made from the same colours, only so that what has no style of its own, the background of the window and plain text, is also one of them.
- **The script reads the same file.** `etc/ci/check_palette.py` is a step of the `Style` check ([`docs/checks.md`](../../checks.md)). It reads `palette.toml` and nothing else, so what it measures is what the window is built from, and the two cannot drift apart: this is the way the table of commands and its page are held together ([`commands.md`](commands.md)), with the file as the source this time and no page to keep in step with it.

## 2. What each colour is for

The names are the lines of `palette.toml`. The values are not repeated here, so that this page cannot disagree with the file; `python3 etc/ci/check_palette.py` prints every pair with its colours and its ratio.

| Colour | What it is drawn on, or for | Measured against |
| --- | --- | --- |
| `background` | The window behind everything | `text` (4.5), `edge` (3), `ring` (3) |
| `text` | Text on the window, on a panel, on a field and on a button | `background`, `panel`, `field`, `button`, `selection` (4.5) |
| `panel` | A tab, the status over the page, a tooltip | `text` (4.5), `edge` (3) |
| `edge` | The line round a panel, a field, a button and a check box | `background`, `panel`, `field`, `button` (3) |
| `button`, `button_hover`, `button_pressed` | The face of a button that is at rest, under the pointer, and pressed | `text` on `button`; `button_active_text` on the other two (4.5) |
| `button_active_text` | Text on a button under the pointer or pressed | `button_hover`, `button_pressed` (4.5) |
| `disabled`, `disabled_text` | The face and the text of a button that cannot be pressed | `disabled_text` on `disabled` (4.5; WCAG does not ask it of what is disabled, and this asks it anyway) |
| `field`, `placeholder` | The address field, and the words in it while it is empty | `text` and `placeholder` on `field` (4.5), `edge` (3) |
| `selection` | The part of the field's text that is selected. It is partly opaque: the text shows through it, in its own colour, which is why it is measured laid over `field` | `text` on the result (4.5) |
| `check`, `check_mark` | A ticked box on the welcome page, and its mark | `check_mark` on `check` (4.5) |
| `ring` | The ring that shows which control has the keyboard | `background` (3) |

Text is measured at 4.5 to 1 (WCAG 2.2, success criterion 1.4.3), and the marks that stand for text, the check mark and the disabled text, at the same. The edges and the ring are measured at 3 to 1 (1.4.11). Nothing here is said by colour alone: the ring is also a shape, a ticked box is also a mark, the words of "Not secure" are words ([section 5.11 of the UX direction](../ux-direction.md#511-keyboard-and-accessibility)).

The sizes are in `[sizes]`: the smallest control is 32 logical pixels high (WCAG 2.2 asks for 24, success criterion 2.5.8, and the UX direction prefers 32), the ring is 2 wide with 2 of clear space round the control, and the rest of what `look.rs` held before: gaps, the sizes of text, the width of the window's own pages.

## 3. The three variants

- **Light** is the window's usual look, in plain greys and white with one dark blue for the ring, the ticked box and the field's selection.
- **Dark** is a dark grey window with light text and a light blue where light has the dark one. It is not black, and its edges are lighter than the surfaces they border, so that a line is a line on the dark panel as well as on the window.
- **High contrast** is white on black, with a light cyan for a button under the pointer and green for what is disabled. These are the colours of Windows' classic black contrast theme, and they are what the window uses **where the system gives no colours of its own**: on Linux, and on Windows when the person has asked for high contrast with `--colours high-contrast` while no contrast theme is on. **Where Windows has a contrast theme on, the window does not use these colours:** it takes the theme's own, as section 4 says. A contrast theme is not a dark theme; Microsoft says to keep the two apart ([`settings.md`](settings.md), source 16).

## 4. How the window learns which variant is on

There are three sources, in this order of strength.

1. **The command line.** `--colours light`, `dark` or `high-contrast` draws the window in that variant whatever the system says. This is also the only way to see the high-contrast variant on Linux, and how the pictures of the checks are made. The window's setting for it (`accessibility.contrast` in [the settings specification](settings.md), rule EY3) comes with the settings; until then there is no setting.
2. **Windows' contrast theme.** While a theme is on, the window draws in the high-contrast variant, in the theme's colours. It asks Windows two things (`preck/shell/src/appearance.rs`): `SystemParametersInfo` with `SPI_GETHIGHCONTRAST` says whether a theme is on, and `GetSysColor` gives the theme's colours: `COLOR_WINDOW`, `COLOR_WINDOWTEXT`, `COLOR_GRAYTEXT`, `COLOR_HIGHLIGHT` and `COLOR_HIGHLIGHTTEXT`. It reads them when the window starts and **once a second afterwards**, and draws again when they differ. The title-bar trial ([`title-bar.md`](title-bar.md), section 3.3) read the same two things when Windows sent `WM_SETTINGCHANGE`, `WM_SYSCOLORCHANGE` or `WM_THEMECHANGED`, and saw the colours change when a theme was switched; waiting for those messages would mean putting a handler into Iced's window, and Iced stays unpatched, so the window asks instead, which costs one call a second and shows a change within a second. Each colour of the window that has an entry in `[system-colours]` takes the value of the Windows colour named there; there is an entry for every colour.
3. **Light or dark.** Iced asks the system which of the two it is set to when the window starts, and tells the window when it changes (`iced::system::theme` and `theme_changes`). With none of the above, the window is light.

A contrast theme beats light and dark. `look::variant` is the whole rule, and a test of it is in `look.rs`.

**Why the system's colours are safe to take without measuring them.** The script cannot measure a theme that a person makes or chooses, and Windows has several. What it checks instead is that every pair in `[text-pairs]` and `[edge-pairs]` is, in `[system-colours]`, a pair that Microsoft names as one to use together: `WindowText` on `Window` (which Microsoft also says to use for borders), `GrayText` on `Window` for what is disabled, `HighlightText` on `Highlight` for what is selected, hovered or pressed.[2] The themes are made to have contrast of 7 to 1 or more between each of those pairs ("typically at or above 7:1").[2] The two things that Microsoft says not to do are not done: `GrayText` is used only for disabled text, and `Hotlight` (for links only) is not used at all. The selection is `WindowText` at 30% opaque laid over `Window`, and the script measures it in three themes that are spelled out in it: black on white, white on black, and the one that the trial read on Windows 11 (`#202020` and white). That is a rule and three examples, and not a measurement of every theme.

## 5. What the script checks

`python3 etc/ci/check_palette.py`, from the root of any checkout, in a fraction of a second, with only the `python3` that the runner has. It prints one line for every pair in every variant, with the ratio, and exits with 1 if any of these is wrong:

- a pair of `[text-pairs]` is under 4.5 to 1, or a pair of `[edge-pairs]` is under 3 to 1, in any of the three variants. The ratio is WCAG 2.2's relative luminance, not rounded: 4.499 fails. A colour that is partly opaque is laid over the colour under it first (the third name of its pair);
- a sizes check fails: the control is under 24 logical pixels high (2.5.8), or the ring is under 2 wide (the UX direction, and WCAG 2.2, 2.4.13 for the measure). A control under the preferred 32 is noted and not failed;
- the file itself is wrong: a colour that is not `#RRGGBB` or `#RRGGBBAA`, a variant that lacks a colour the others have, a pair that names a colour that does not exist, or **a colour that no pair measures**, which is the way an unchecked colour would slip in;
- `[system-colours]` does not give every colour a Windows colour, names one that is not on the list, or makes a pair of two Windows colours that Microsoft does not name as a pair.

`python3 etc/ci/check_palette.py --self-test` changes the file in memory in fifteen ways (a text made grey, an edge made faint, a ring as dark as the window, a missing colour, a colour nobody measures, a control too small, a Windows colour out of its pair and others) and fails unless the check fails each time. The `Style` check runs it first. To see it for yourself, change one colour in `palette.toml` to something faint and run the script: it names the pair, the variant and the ratio.

Two tests of `preck-shell` (`cargo test -p preck-shell --no-default-features`, in `look.rs`) cover what the script cannot, because they are the code's side: that the roles are the names of the file and in its order, that each variant is its own table, that a contrast theme's colours reach the roles that name them and the other variants are not touched by them, that every colour has a Windows colour, and which variant wins when.

## 6. What this does not do

- **Nothing was run in a Windows contrast theme.** The reading of the theme (`appearance.rs`) is the calls that the title-bar trial made on Windows Server 2022 and Windows 11, and is compiled by the Windows job of the checks. No contrast theme has been switched on while the browser window ran, and so no picture of the window in one exists. The pictures of the high-contrast variant are of the fallback colours, made with `--colours high-contrast` on Linux.
- **The ring of a stronger outline (rule EY2 of [the settings](settings.md)) is not here.** It needs the setting, and a second colour for the ring; a colour added to the file is measured like the others.
- **The four steps of text size (EV2) are not here.** Text is 16 and 13 logical pixels, as before; the steps come with the setting, and a size added to `[sizes]` can be given a floor in the script.
- **Other parts of the specifications that name a colour** (the mark and labels of the permission prompt, the strong and dim parts of the address) have no colour in the file yet, because the parts do not exist. Each adds its colours to the three variants, and to the pairs, when it is built; the script then measures them. The window's icons, the site button's four shapes among them, have no colour of their own: each is drawn in the colour of the text where it stands ([icons](icons.md)).
- **Pages are not changed.** The palette is for the browser's own window. A page draws itself, and a page that has not painted yet is shown on white, as before (`page_view.rs`); pages are not told which variant is on (rule EY1 of the settings specification).
- **Scaling.** The sizes are in logical pixels, and the window has been looked at only at a scale factor of 1, as `docs/shell.md` says.
- **The look of the dark and high-contrast variants was judged from pictures** of the window made with `--colours` (below), by the author, and by nobody who relies on them. The pictures are of the welcome page in each variant, 900 by 560 pixels, made by the Linux build in a virtual display: [light](palette/welcome-light.png), [dark](palette/welcome-dark.png) and [high contrast](palette/welcome-high-contrast.png). Back, Forward and Reload are disabled there, which shows the colour of what is disabled in each.

## 7. Adding or changing a colour or a size

1. Add the line to `[light]`, `[dark]` and `[high-contrast]` (the same name in each), and to `[system-colours]`.
2. Add the pair, or the pairs, that say what it is drawn on to `[text-pairs]` or `[edge-pairs]`. A colour that no pair names fails the check.
3. Use it as `look::Role::TheName` in `paint.rs` (or in the widget that draws it). The enum is made from the file, so a name that is not in the file does not compile.
4. Run `python3 etc/ci/check_palette.py`. A size is a line of `[sizes]`; a name with a decimal point is a number of pixels (`f32`) and one without is a whole number (`u32`).

## 8. Sources

- [1] https://www.w3.org/TR/WCAG22/ — W3C: Web Content Accessibility Guidelines (WCAG) 2.2. Success criteria 1.4.3 (contrast, minimum: 4.5 to 1 for text), 1.4.11 (non-text contrast: 3 to 1 for the parts of a control that identify it and its states), 2.4.13 (focus appearance) and 2.5.8 (target size, minimum: 24 by 24 pixels)
- [2] https://learn.microsoft.com/en-us/windows/apps/design/accessibility/high-contrast-themes — Microsoft Learn: Contrast themes. Read on 11 December 2026: the system colours and which to pair with which ("Pair with"); `WindowText` for "app and window borders"; "Do not use `SystemColorGrayTextColor` for secondary body text or hint text. Reserve it for disabled content"; "Do not use `SystemColorHotlightColor` for anything other than hyperlinks"; contrast ratios "typically at or above 7:1"
- [3] [`title-bar.md`](title-bar.md), section 3.3 and its [results](title-bar/results): what `GetSysColor` and `SystemParametersInfo(SPI_GETHIGHCONTRAST)` returned on Windows Server 2022 and Windows 11 when a contrast theme was switched on and off
