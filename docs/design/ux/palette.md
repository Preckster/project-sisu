<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Palette and sizes: one file, checked by a script

Issue [#82](https://github.com/Preckster/project-sisu/issues/82), follow-up 11 of [`ux-direction.md`](../ux-direction.md) (section 10), item 10 of its section 8; the four palettes, the typeface and the shapes are issue [#544](https://github.com/Preckster/project-sisu/issues/544). The window's colours and sizes are in one file, with four palettes and a high-contrast variant, and a script in the checks fails if a text, an outline or a ring has too little contrast.

## Contents

1. [Where the colours and sizes are, and who reads them](#1-where-the-colours-and-sizes-are-and-who-reads-them)
2. [What each colour is for](#2-what-each-colour-is-for)
3. [The palettes and the variants](#3-the-palettes-and-the-variants)
4. [How the window learns which variant is on](#4-how-the-window-learns-which-variant-is-on)
5. [What the script checks](#5-what-the-script-checks)
6. [What this does not do](#6-what-this-does-not-do)
7. [Adding or changing a colour or a size](#7-adding-or-changing-a-colour-or-a-size)
8. [The typeface and the shapes](#8-the-typeface-and-the-shapes)
9. [Sources](#9-sources)

## 1. Where the colours and sizes are, and who reads them

- **One file:** [`preck/shell/palette.toml`](../../../preck/shell/palette.toml). It has the sizes (`[sizes]`), the twelve colours of each palette and variant (`[fjord-light]` to `[kaamos-dark]`), which of the twelve each part of the window takes (`[roles]`), the high-contrast variant (`[high-contrast]`), which of Windows' own colours it takes while a contrast theme is on (`[system-colours]`), the six colours of tab groups (`[groups-light]`, `[groups-dark]`), two colours that nothing is read against (`[fixed]`: the white of a page that has not painted, and the shadow under the shown tab), and the pairs that are measured (`[text-pairs]`, `[edge-pairs]`, `[line-pairs]`). It is a small part of TOML: its first lines say which.
- **The window reads it at build time.** `preck/shell/build.rs` writes the file out as Rust, and `preck/shell/src/look.rs` includes the result: the sizes become constants (`look::TARGET`, `look::GAP` and the others), each role becomes a `look::Role`, and each palette and variant becomes a table indexed by the role. A colour that the code names and the file does not have does not build. No colour or size of the window is written anywhere else in the code; every control is given its colours by `preck/shell/src/paint.rs`, which takes them from the roles. Iced's own theme is made from the same colours, only so that what has no style of its own, the background of the window and plain text, is also one of them.
- **The script reads the same file.** `etc/ci/check_palette.py` is a step of the `Style` check ([`docs/checks.md`](../../checks.md)). It reads `palette.toml` and nothing else, so what it measures is what the window is built from, and the two cannot drift apart: this is the way the table of commands and its page are held together ([`commands.md`](commands.md)), with the file as the source this time and no page to keep in step with it.

## 2. What each colour is for

The twelve colours of a palette are **background, surface, raised, border, text, muted text, accent, on accent, success, warning, danger and info**. The values are not repeated here, so that this page cannot disagree with the file; `python3 etc/ci/check_palette.py` prints every pair with its colours and its ratio. `[roles]` gives each part of the window one of the twelve:

| Colour | Roles of the code | What it is drawn on, or for |
| --- | --- | --- |
| background | `background`, `button`, `disabled` | The toolbar and the pages, the tab that is shown, a button |
| surface | `panel`, `field` | Cards, menus, tooltips, the address field |
| raised | `strip`, `button_hover` | The band of the tabs, the open category of Settings, a button under the pointer (on the band itself, see TB3 of [the tabs](tabs.md)) |
| border | `edge`, `button_pressed` | Dividing lines and the line round a card, a field or a button; a button that is pressed |
| text | `text`, `button_active_text` | Text, and the icons, which take the colour of the text where they stand |
| muted text | `outline`, `disabled_text`, `placeholder` | The outline of a check box and of a radio circle; what cannot be pressed; the words in an empty field |
| accent | `check`, `ring`, `selection` (25% opaque) | A ticked box, the ring of the keyboard, the selected part of a field |
| on accent | `check_mark` | The mark in a ticked box |
| success, warning, danger, info | the same names | Text that says how something went, on background and surface only: on raised some fall just under 4.5 to 1. No part of the window uses them yet |

**The border is exempt from 3 to 1.** It is about 1.5 to 1 against its background, and is used only where what is inside is recognised by its own words or icon: dividing lines, cards, fields and buttons. Whatever a person can only recognise by its outline (an empty radio circle, a check box, a switch that is off) has the muted text's colour, and the ring of the keyboard has the accent; both are measured at 3 to 1. The script lets only the role `edge` be exempt, and requires `edge`, `outline` and `ring` to be the border, the muted text and the accent.

**Tab groups** have six colours (blue, green, orange, purple, pink, teal), the same in all four palettes: a name in the strong colour on a pale band in light, and the reverse pair in dark and Kaamos. The tabs of a group stand on its band, so the palette's text and the ring of the keyboard are read on the band too.

The sizes are in `[sizes]`: the smallest control is 32 logical pixels high (WCAG 2.2 asks for 24, success criterion 2.5.8, and the UX direction prefers 32), and a control inside another one 24; the ring is 2 wide with 2 of clear space round the control.

## 3. The palettes and the variants

| Palette | Character | Variants |
| --- | --- | --- |
| **Fjord** (the default) | Cool slate greys with a clear blue | light, dark |
| **Birch** | Warm paper greys with a forest green | light, dark |
| **Aurora** | Neutral greys with a violet accent | light, dark |
| **Kaamos** | True black with an ice blue, for OLED screens | dark only: it is drawn also when light is asked for |

A new profile starts in Fjord and follows the system's light or dark. The person chooses the palette, and light, dark or the system's, in Settings, Appearance (`appearance.palette` and `appearance.theme` of [the settings specification](settings.md#54-appearance)); the window changes at once. While Kaamos is chosen, light or dark is greyed. `--palette fjord`, `birch`, `aurora` or `kaamos` takes the place of the setting for one run, for tests and pictures. Pages are not told which palette or which of light and dark the window has.

- **High contrast** is not a palette and wins over all four. It is white on black, with a light cyan for a button under the pointer and green for what is disabled: the colours of Windows' classic black contrast theme, used **where the system gives no colours of its own** (on Linux, and on Windows with `--colours high-contrast` while no contrast theme is on). **Where Windows has a contrast theme on,** the window takes the theme's own, as section 4 says. In high contrast every button and every tab keeps its line and face, and the shown tab has a bar along its top. A contrast theme is not a dark theme; Microsoft says to keep the two apart ([`settings.md`](settings.md), source 16).

## 4. How the window learns which variant is on

There are three sources of the variant, in this order of strength; the palette comes from `--palette`, or else from Settings.

1. **The command line.** `--colours light`, `dark` or `high-contrast` draws the window in that variant whatever the system and Settings say. This is also the only way to see the high-contrast variant on Linux, and how the pictures of the checks are made. The window's setting for it (`accessibility.contrast` in [the settings specification](settings.md), rule EY3) comes with the settings; until then there is no setting.
2. **Windows' contrast theme.** While a theme is on, the window draws in the high-contrast variant, in the theme's colours. It asks Windows two things (`preck/shell/src/appearance.rs`): `SystemParametersInfo` with `SPI_GETHIGHCONTRAST` says whether a theme is on, and `GetSysColor` gives the theme's colours: `COLOR_WINDOW`, `COLOR_WINDOWTEXT`, `COLOR_GRAYTEXT`, `COLOR_HIGHLIGHT` and `COLOR_HIGHLIGHTTEXT`. It reads them when the window starts and **once a second afterwards**, and draws again when they differ. The title-bar trial ([`title-bar.md`](title-bar.md), section 3.3) read the same two things when Windows sent `WM_SETTINGCHANGE`, `WM_SYSCOLORCHANGE` or `WM_THEMECHANGED`, and saw the colours change when a theme was switched; waiting for those messages would mean putting a handler into Iced's window, and Iced stays unpatched, so the window asks instead, which costs one call a second and shows a change within a second. Each colour of the window that has an entry in `[system-colours]` takes the value of the Windows colour named there; there is an entry for every colour.
3. **Light or dark.** The choice in Settings, if the person made one. Otherwise Iced asks the system which of the two it is set to when the window starts, and tells the window when it changes (`iced::system::theme` and `theme_changes`). With none of the above, the window is light.

A contrast theme beats light and dark. `look::variant` is the whole rule, and a test of it is in `look.rs`.

**Why the system's colours are safe to take without measuring them.** The script cannot measure a theme that a person makes or chooses, and Windows has several. What it checks instead is that every pair in `[text-pairs]` and `[edge-pairs]` is, in `[system-colours]`, a pair that Microsoft names as one to use together: `WindowText` on `Window` (which Microsoft also says to use for borders), `GrayText` on `Window` for what is disabled, `HighlightText` on `Highlight` for what is selected, hovered or pressed.[2] The themes are made to have contrast of 7 to 1 or more between each of those pairs ("typically at or above 7:1").[2] The two things that Microsoft says not to do are not done: `GrayText` is used only for disabled text, and `Hotlight` (for links only) is not used at all. The selection is `WindowText` at 30% opaque laid over `Window`, and the script measures it in three themes that are spelled out in it: black on white, white on black, and the one that the trial read on Windows 11 (`#202020` and white). That is a rule and three examples, and not a measurement of every theme.

## 5. What the script checks

`python3 etc/ci/check_palette.py`, from the root of any checkout, in a fraction of a second, with only the `python3` that the runner has. It prints one line for every pair in every palette, variant and group colour, with the ratio, and exits with 1 if any of these is wrong:

- a pair of `[text-pairs]` is under 4.5 to 1, or a pair of `[edge-pairs]` under 3 to 1, in any variant. The ratio is WCAG 2.2's relative luminance, not rounded: 4.499 fails. A colour that is partly opaque is laid over the colour under it first (the third name of its pair);
- a pair of `[line-pairs]` is under 3 to 1 in high contrast. In the palettes these pairs, the borders, are listed as exempt;
- in a palette, a text colour, muted text, success, warning, danger or info is under 4.5 to 1 on background or surface, or on accent on accent;
- a name of a tab group is under 4.5 to 1 on its band, or the two tables of groups do not have the same six;
- the text of a palette, which is what a tab in a group is written in, is under 4.5 to 1 on a group's band;
- the ring of the keyboard, which is the accent, is under 3 to 1 on a group's band;
- a size is wrong: a control under 24 logical pixels high (2.5.8), or the ring under 2 wide (the UX direction, and WCAG 2.2, 2.4.13 for the measure);
- the file itself is wrong: a colour that is not `#RRGGBB` or `#RRGGBBAA`, a palette without exactly the twelve, a role that takes none of them, a border, outline or ring tied to another colour, a status colour as text on anything but background and surface, a third colour in `[fixed]`, or **a role that no pair measures**;
- `[system-colours]` does not give every role a Windows colour, names one that is not on the list, or makes a pair of two Windows colours that Microsoft does not name as a pair.

`python3 etc/ci/check_palette.py --self-test` changes the file in memory in each of those ways and fails unless the check fails each time. The `Style` check runs it first.

The tests of `preck-shell` cover what the script cannot, because they are the code's side: in `look.rs`, which table each palette and variant gives and which variant wins when; in `paint.rs` (with the window built), the corners, the shown tab, the buttons of the toolbar and the outlines.

## 6. What this does not do

- **Nothing was run in a Windows contrast theme.** The reading of the theme (`appearance.rs`) is the calls that the title-bar trial made on Windows Server 2022 and Windows 11, and is compiled by the Windows job of the checks. No contrast theme has been switched on while the browser window ran, and so no picture of the window in one exists. The pictures of the high-contrast variant are of the fallback colours, made with `--colours high-contrast` on Linux.
- **The ring of a stronger outline (rule EY2 of [the settings](settings.md)) is not here.** It needs the setting, and a second colour for the ring; a colour added to the file is measured like the others.
- **The four steps of text size (EV2) are not here.** Text is 13 and 12 logical pixels; the steps come with the setting, and a size added to `[sizes]` can be given a floor in the script.
- **Other parts of the specifications that name a colour** (the mark and labels of the permission prompt, the strong and dim parts of the address) have no colour in the file yet, because the parts do not exist. Each adds its colours to the three variants, and to the pairs, when it is built; the script then measures them. The window's icons, the site button's four shapes among them, have no colour of their own: each is drawn in the colour of the text where it stands ([icons](icons.md)).
- **Pages are not changed.** The palette is for the browser's own window. A page draws itself, and a page that has not painted yet is shown on white, as before (`page_view.rs`); pages are not told which variant is on (rule EY1 of the settings specification).
- **Scaling.** The sizes are in logical pixels, and the window has been looked at only at a scale factor of 1, as `docs/shell.md` says.
- **The look of the variants was judged from pictures** of the window made with `--colours` and `--palette`, by the author, and by nobody who relies on them. The pictures below are older than the four palettes. The pictures are of the welcome page in each variant, 900 by 560 pixels, made by the Linux build in a virtual display: [light](palette/welcome-light.png), [dark](palette/welcome-dark.png) and [high contrast](palette/welcome-high-contrast.png). Back, Forward and Reload are disabled there, which shows the colour of what is disabled in each.

## 7. Adding or changing a colour or a size

1. A new use of one of the twelve colours is a new line of `[roles]`, with the same name in `[high-contrast]` and `[system-colours]`. The palettes keep their twelve.
2. Add the pair, or the pairs, that say what it is drawn on to `[text-pairs]` or `[edge-pairs]`. A role that no pair names fails the check.
3. Use it as `look::Role::TheName` in `paint.rs` (or in the widget that draws it). The enum is made from the file, so a name that is not in the file does not compile.
4. Run `python3 etc/ci/check_palette.py`. A size is a line of `[sizes]`; a name with a decimal point is a number of pixels (`f32`) and one without is a whole number (`u32`).

## 8. The typeface and the shapes

- **Inter** 4.1, under the SIL Open Font License 1.1, in the regular and semibold weights, is part of the program ([`preck/shell/data/fonts/`](../../../preck/shell/data/fonts/README.md)), and its licence is on the page of licences. The two files add 831 KB to the program. A character that Inter does not have is drawn from a font of the system. Pages are not changed.
- **Text** is 13 logical pixels, small text 12, a heading 20 and a heading within a page 14.
- **Corners** are round by 12 (cards, menus), 10 (the address field and other fields), 8 (buttons, tabs), 6 (the small buttons in or beside the field) and 4 (a check box).

## 9. Sources

- [1] https://www.w3.org/TR/WCAG22/ — W3C: Web Content Accessibility Guidelines (WCAG) 2.2. Success criteria 1.4.3 (contrast, minimum: 4.5 to 1 for text), 1.4.11 (non-text contrast: 3 to 1 for the parts of a control that identify it and its states), 2.4.13 (focus appearance) and 2.5.8 (target size, minimum: 24 by 24 pixels)
- [2] https://learn.microsoft.com/en-us/windows/apps/design/accessibility/high-contrast-themes — Microsoft Learn: Contrast themes. Read on 11 December 2026: the system colours and which to pair with which ("Pair with"); `WindowText` for "app and window borders"; "Do not use `SystemColorGrayTextColor` for secondary body text or hint text. Reserve it for disabled content"; "Do not use `SystemColorHotlightColor` for anything other than hyperlinks"; contrast ratios "typically at or above 7:1"
- [3] [`title-bar.md`](title-bar.md), section 3.3 and its [results](title-bar/results): what `GetSysColor` and `SystemParametersInfo(SPI_GETHIGHCONTRAST)` returned on Windows Server 2022 and Windows 11 when a contrast theme was switched on and off
