<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The page's CSS in an inline SVG: the first step

The engine draws an `<svg>` in a page from a picture of its own. Until issue #660 that picture knew nothing of the page's style sheets, so icons were black or missing on 11 of 40 target sites (issue #622, [`site-looks.md`](site-looks.md)). This page says what the first step does, what it costs, and what is still missing.

## What it does

After each layout in which something in an inline SVG was styled anew, the computed `fill`, `stroke`, `stroke-width`, `color`, `display`, `visibility` and `opacity` of its elements are read and written into the copy that the picture is made from (`components/script/dom/svg/picture_style.rs`). If they are what they were, the picture stays. If not, a new one is made, and the old one is shown until the new one is ready.

- A value is written as an attribute. Only a property that the element's `style` attribute declares is written there, and custom properties are left out of that attribute: the parser of the picture stops reading at the first one.
- An inherited property is written only where it differs from the parent's. For what a `<use>` shows, the `<use>` is the parent.
- `display`, `visibility` and `opacity` of the outermost `<svg>` are not written. Layout applies them to its box.
- Inline SVGs with the same source share one picture. It is now removed when the last of them lets go of it; before, one that changed took the picture away from the others.
- A picture that is removed while it is still being drawn now says so to the elements that wait for it. Before, they waited for ever.

**Changes by a script.** The picture is also made again when the content of the `<svg>` changes, or that of an element elsewhere that it uses: a sprite that is added, replaced or given its `id` later, another `href` on a `<use>`, a new shape, or an attribute that is no style, such as `points`. The engine counts the changes of each part of the page already. After a layout, the counts and the elements are compared with those that the picture was made from (`has_outdated_picture` in `svgsvgelement.rs`). Only an SVG in which something has changed, or that uses an element which has, is looked at for that: each id that a `<use>` refers to is looked up once for all the icons that share it (`inline_svg_pictures.rs`, issue #714). If a symbol has an animation, or if there is another style sheet, the SVGs that use symbols are looked at too.

**The copies for a picture run nothing.** They are made in a document of their own that is not shown, like the content of a `<template>`. So the `onload` of an `<img>` in a `<foreignObject>` is called once and not again for each picture, and a custom element there is made once (`picture-runs-nothing.html`).

**`<use>`** takes `href`, or `xlink:href` where there is none (issue #662). What it shows is put into `<defs>`, so that a shape is not drawn a second time where it is written.

**The styles of what a `<use>` shows** are those of a copy, as SVG 2 says (issue #863, `components/script/dom/svg/used_copies.rs`). The engine makes a tree of the element that is in no document, and computes the styles of that tree as if the `<use>` were around it.

- **It inherits from the `<use>`**: custom properties, `color`, `fill`, `stroke` and the font. So `fill: var(--icon-color)` in a symbol follows the `<svg>` that uses it. Two `<use>` elements that pass different styles on show two copies.
- **Selectors see the copy alone.** `.dark .icon` with the `.dark` outside of the symbol does not match, and a rule that begins at the `<symbol>` does. This holds for a symbol of the same SVG too. A symbol in something with `display: none` has its styles now.
- **`:hover`**: neither `use:hover` nor `.icon:hover` in a symbol matches. The engine finds only the `<svg>` under the pointer and never something in it (see [what is still missing](#what-is-still-missing)), and only that `<svg>` and the elements around it get the state. SVG 2 matches both when the pointer is over that part of the copy, and so does Firefox 162.0.2. What works is `svg:hover`, or `:hover` on an element around it, with a color or a custom property that the icon inherits.
- **Animations** of the original, from CSS or a script, show in the copies at the same time. A copy has no transitions of its own, because it is made anew for each picture. A transition of the original shows in it only if it ends at the value that the copy has too, as with a change of the theme. A transition of the `<use>`, or of an element around it, is passed on. An original in something with `display: none` has neither animations nor transitions, so its copies have none.
- **Another file**: its elements inherit from the `<use>` and keep the `style` attributes of the file, with `var()`. The rules of the page do not reach them.
- **In a shadow tree**, an id is first looked for in the SVG itself, and its symbols get the rules of that shadow tree.
- **Limits**: in one picture, 4,000 copies with different styles, 100,000 elements and 16 MB of source in all copies, and 500 `<use>` elements that lead to one another. A `<use>` beyond them shows nothing, and the log of the engine says so. No styles are computed for a copy that does not fit.
- **Clip paths and the like**: a `<use>` in a `<clipPath>`, `<mask>`, `<pattern>` or `<marker>` works also where nothing is shown: in a `<symbol>`, or in something with `display: none`. There it inherits from the nearest element that has a style, which is the one with `display: none`.
- **Ids in a symbol**: only the first copy of a symbol in a picture keeps them. So a gradient in a symbol with `stop-color="currentColor"` has the color of the first `<use>` in all copies of that picture. If the symbol is in another file, it does not have the color of the `<use>` at all: gradients, masks and the like of a file are taken over without the page's styles.

**Circles.** Of symbols that use themselves or each other, only the `<use>` that closes the circle shows nothing (issue #714; Firefox differs in one case, see [beside Firefox](#beside-firefox)). For an inline SVG the copies are already made that way: a `<use>` that refers to an element which it is in, or whose copy it is in, gets none. The same holds for an SVG file in an `<img>`, and for clip paths and the like that a symbol of another file needs. There the parser of the picture finds only the shortest circles and gives up the whole drawing in others, so it gets a source without them (`components/net/svg_circles.rs`): each `<use>` in a circle has a copy of what it refers to, made for the way that led there. A drawing without circles is only looked through once.

There is an end at 16 MB for the whole source without circles, and at a million elements around the `<use>` elements of circles. Beyond that the drawing is taken as it is, and one with a longer circle is missing, because the count of its work goes round in the circle until it is too deep. A drawing below these limits is missing too if its symbols use each other in so many ways that the source without circles is more work than a picture may be ([`svg-image-limits.md`](svg-image-limits.md#what-a-picture-grows-to)).

**Other files.** `<use href="icons.svg#home">` takes an element of another file (issue #662, `components/script/dom/svg/svg_file.rs`). The file is fetched like an image of the page: under `img-src` of its Content Security Policy, from the page's own origin or where the server allows it with CORS, and the `load` event of the page waits for it. `data:` addresses are refused, as in the specification. A file is fetched once for each page, whatever the number of icons.

- The file never becomes a document. Its SVG elements are kept as text, without scripts, event handlers, `<style>`, `<foreignObject>` and everything that is not SVG, so nothing in it can run or load something in the name of the page. For its styles, elements are made of them in a document that is not shown and runs nothing.
- A picture gets a copy of the elements that it needs: the one that is named, and what this one refers to with `href` or `url(#…)`, also in a third file. Each gets a new id, so the ids of several files cannot meet, and those of the page only if it has an id such as `svg-file-0` itself.
- An address is resolved once, when the `<use>` comes into the page or gets its `href`. `history.pushState` or another `<base>` later does not make a drawn icon disappear.
- There are limits: 8 files that follow from one another, a million nodes in a file, and 100,000 elements and 16 MB of source from files in one picture. A file is refused before it is parsed when its entities could add more than 16 MB to it: a file of 160 kB can otherwise become 500 MB. The short entities that drawing programs write are far below that (`components/pixels/svg_entities.rs`). The picture as a whole has the limits of every SVG picture ([`svg-image-limits.md`](svg-image-limits.md)).

**What `display: none` did on the side.** To read the styles, the engine must no longer give everything inside an `<svg>` `display: none` in its own style sheet. Three things relied on that rule and now ask for themselves: nothing in `<defs>`, `<symbol>`, `<title>` and the like can get the focus; `innerText` has only the text of `<text>`; and the parts of a drawing stay out of the tree for assistive technology. A shape in the drawing itself with a `tabindex` can now get the focus, as the web platform tests ask.

**Visited links.** The values are read from the ordinary computed style and never from the separate one for visited links. Today the engine has no such second style and `:visited` matches nothing, so the test `page-css-visited.html` does not depend on this rule yet. It is there for the day when `:visited` is supported.

## What it costs

[`inline-svg-css/icons.html`](inline-svg-css/icons.html) draws 500 icons of 24 × 24 pixels, each with a group, a path and two circles. CPU seconds (user and system) of the whole browser from start to the finished screenshot, release build, headless, median of ten runs in turn, lowest and highest in brackets, 22 December 2026:

| Page | Before | After |
| --- | --- | --- |
| 500 empty boxes | 0.37 (0.32 to 0.38) | 0.35 (0.33 to 0.39) |
| 500 icons, 20 kinds | 0.51 (0.43 to 0.52) | 0.53 (0.44 to 0.56) |
| 500 icons, all different | 0.67 (0.62 to 0.84) | 0.71 (0.65 to 1.07) |
| 500 icons, 20 kinds, then all change color once | 0.51 (0.46 to 0.53) | 0.62 (0.59 to 0.67) |

The first drawing costs about 0.03 s more for 500 icons, which is within the spread of the runs. Changing the color of all 500 costs about 0.1 s. Before, that was free because nothing happened: the icons kept their old color. Other work ran on the same machine, so only CPU time is given.

**Many icons with few symbols.** [`inline-svg-css/uses.html`](inline-svg-css/uses.html) has 1,000 icons that use 5 symbols, and measures how long the page is busy with styles and layout after a change. Milliseconds, release build, headless, five runs in turn, lowest and highest of their medians, 24 December 2026. "Before" is the state before issue #662, when an icon did not follow its symbol:

| What changes | Before | After |
| --- | --- | --- |
| The color of a paragraph | 0.09 to 0.11 | 0.09 to 0.14 |
| The color of an SVG that no icon uses | 0.51 to 0.72 | 0.53 to 0.78 |
| The color of the 5 symbols | 0.71 to 0.93 | 29 to 44 |

A change that has nothing to do with the icons costs about what it did: the ranges overlap, and the highest values, 0.14 and 0.78, are both from the first run. If the symbols change, all 1,000 icons get a new source, and that takes 29 to 44 ms. Before, it was free because the icons kept their old color. Other work ran on the same machine here too.

**With copies of their own** (issue #863). The page has two more kinds of change since then, and `uses.html?colors` gives each icon a color of its own, so that all 1,000 need a copy with different styles. Release build, headless, five runs in turn, median of the runs, lowest and highest in brackets, 24 December 2026. "Before" is the state just before issue #863. The first five rows are the milliseconds that the page is busy after a change. The last two are for the whole run of the page:

| | 5 different copies: before | after | 1,000 different copies: before | after |
| --- | --- | --- | --- | --- |
| The color of a paragraph | 0.19 (0.15 to 0.21) | 0.16 (0.12 to 0.22) | 0.16 (0.13 to 0.22) | 0.18 (0.12 to 0.21) |
| The color of an SVG that no icon uses | 0.90 (0.67 to 0.97) | 0.87 (0.69 to 1.00) | 0.94 (0.75 to 1.04) | 0.89 (0.68 to 1.06) |
| The color that the icons pass on | 41 (35 to 52) | 37 (35 to 54) | 54 (47 to 62) | 63 (56 to 89) |
| The color of the 5 symbols where they are written | 45 (34 to 63) | 7 (7 to 17) | 53 (45 to 59) | 27 (24 to 40) |
| A new rule for what the icons show | 7 (6 to 9) | 48 (33 to 76) | 11 (10 to 15) | 77 (58 to 86) |
| CPU seconds, user and system | 12.7 (12.4 to 13.0) | 13.8 (13.4 to 13.9) | 38.1 (33.5 to 39.6) | 41.1 (36.8 to 45.9) |
| Largest memory of the process, MiB | 518 (423 to 529) | 559 (449 to 568) | 539 (454 to 545) | 651 (611 to 677) |

- **The rows of the symbols and of the new rule belong together.** The rule for the symbols begins at an element outside of them (`#symbols.changed .line`). It no longer reaches the copies, so the icons are now only compared and not drawn again. The new rule does reach them, so all icons are drawn again. Before, it was the other way round: the first rule reached the icons, and because it was still in force and is the stronger one, the new rule changed nothing. So to draw all icons again took 45 ms before and takes 48 ms now with 5 different copies, and 53 ms before and 77 ms now with 1,000.
- **Another style sheet or rule** makes the engine compare all icons that use a symbol, also if the rule has nothing to do with them. The row of the symbols shows about what such a comparison costs.
- **Memory**: about 40 MiB more with 5 different copies, where the ranges overlap, and about 110 MiB more with 1,000. With empty boxes in place of the icons, the median was 372 MiB before and 353 MiB after, so the runs differ by some 20 MiB by themselves.

Other work ran on the same machine, and the milliseconds are wall time, so their ranges are wide. The CPU time is the surer figure: 9 % more with 5 different copies and 8 % more with 1,000.

## Beside Firefox

The page [`site-looks/pages/svg-page-css.html`](site-looks/pages/svg-page-css.html) shows four green squares, as in Firefox 162.0.2. Before, it showed four black ones and a red one that should be hidden.

Thirteen test pages for the copies (`use-*.html` in `tests/wpt/mozilla/tests/mozilla/svg`, issue #863) were compared with Firefox 162.0.2 too. `use-many-styles.html` was left out, because its 2^40 copies are there only for a limit of ours. Nine look the same in Firefox. In three, Firefox differs from SVG 2 in one point each, and we follow SVG 2:

- **Another file** (`use-file-styles.html`): in Firefox the rules of the page reach the elements of another file. SVG 2 gives them only the style sheets of that file. Chrome does as SVG 2 says; this was read in its source (`ScopedResolverFor` in `core/css/resolver/style_resolver.cc`, at 55021596d79c) and not tried.
- **Animations of a script** (`use-script-animations.html`): Firefox does not show them in the copies. SVG 2 wants all animations of the original there.
- **Circles** (`use-circle-styles.html`): where two symbols use each other and pass other styles on, Firefox shows one copy more before it stops. In SVG 2 the `<use>` that would close the circle shows nothing.

The fourth, `use-too-large.html`, is about a limit that Firefox does not have.

With the pointer over the squares of [`inline-svg-css/hover.html`](inline-svg-css/hover.html), Firefox turns the first four green, one at a time. Here only the third turns green, the one with `svg:hover`.

## What is still missing

For a second step, in which the engine lays out and paints an SVG itself instead of making a picture of it. [`inline-svg-css/missing.html`](inline-svg-css/missing.html) has a box for each of these unless it says otherwise. The boxes were seen to differ from Firefox 162.0.2.

- **Other properties** from the page's CSS: `fill-opacity`, `stroke-opacity`, `stroke-linecap`, `stroke-linejoin`, `stroke-dasharray`, `fill-rule`, `stop-color`, `font-size`, `transform`, and sizes such as `r`. As attributes in the SVG they are not affected.
- **`vector-effect: non-scaling-stroke`** (no box). The width of a stroke now arrives, but not the wish that it is not scaled. So a stroke from the page's CSS can be too thick where it was missing before. The web platform tests `non-scaling-stroke-006.html` and `non-scaling-stroke-outer-svg-transform.html` passed before only because neither they nor their references had a stroke, and fail now.
- **A `<style>` inside the SVG** is read by the picture's parser alone. It does not know `:not()` or custom properties, and such a `<style>` does not reach other SVGs of the page.
- **`<use>`**: the `<style>` of another file is not read, `var()` in an attribute such as `fill="var(--icon)"` is not understood (in a `style` attribute or a rule it is), and a `<use>` fires no `load` or `error` event. `use:hover`, and `.icon:hover` in a symbol, do not work (see above).
- **Transitions** (no box) are drawn in steps, one picture after another, as fast as pictures are made.
- **No boxes inside**: `elementFromPoint()` finds the `<svg>` and never a shape in it, and there is no `getBBox()`.
