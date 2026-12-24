<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# How large an SVG picture may be

A small SVG file can need very much memory. Its document type can hold a long entity that the file then uses thousands of times, and the parser writes it out each time. Drawing programs write short entities, so a file cannot be refused for having some. This page says what limits there are for the SVG pictures of `<img>`, of CSS and of an inline `<svg>` (issue #804), and why they have these sizes.

## The limits

Both are asked before the picture is parsed (`svg_source` in `components/net/image_cache.rs`). A picture beyond one of them is broken like a file that cannot be read: `<img>` fires `error`.

| Limit | Size | What counts |
| --- | --- | --- |
| Entities | 16 MB | What the entities of one file could add to it. The same function as for the files of `<use>` ([`inline-svg-css.md`](inline-svg-css.md)), in `components/pixels/svg_entities.rs`. |
| Whole source | 32 MB | The file, unpacked if it is compressed, with what its entities could add, and with every SVG in a `data:` address inside of it. |

**Why two.** The parser unpacks a compressed SVG by itself, without a limit, and it parses an SVG in a `data:` address inside of the picture again for each `<use>` of it. Either would go round a limit on the entities of the file alone. So each such source goes through the same check, and all of them share the 32 MB. If one inside is refused, the whole picture is broken. A file that is compressed twice is refused too, because the parser would unpack it a second time.

**Why 16 MB.** An old drawing with 50,000 shapes that each take their style from an entity of 300 bytes stays below it. The file of Adobe Illustrator 16 in the tests has eight entities that are far shorter.

**Why 32 MB.** It leaves room for the 16 MB of the entities and as much again. The largest drawing in our tests has 2.4 MB. The memory follows the size of the source, so a larger limit would cost more than it is worth: 32 MB of the smallest elements take 643 MB until they are refused, 64 MB take 1.2 GB.

## An ordinary `<img>`, before and after

A page with one `<img>` in a debug build of `servoshell`, headless, in a control group that may use 2 GB and no swap, 23 December 2026. The figure is the highest memory use of the group.

| File | With its entities | Before | After |
| --- | --- | --- | --- |
| 80 bytes, used 50 times | 4 kB more | 243 MB, shown | 245 MB, shown |
| 80 kB, used 5,000 times (160 kB) | 400 MB | 717 MB | 247 MB, broken |
| 200 kB, used 12,000 times (392 kB) | 2.4 GB | over 2 GB: **the browser is killed** | 248 MB, broken |

## Elements and path data

The highest memory use of a process that only parses one file with `usvg` 0.50, release build. The process holds the source itself too.

| File | Source | Memory | Time |
| --- | --- | --- | --- |
| Entity of 80 kB, used 200 times | 83 kB | 18 MB | under 0.1 s |
| Entity of 80 kB, used 5,000 times | 160 kB | 385 MB | 1.1 s |
| Entity of 200 kB, used 12,000 times | 392 kB | 2.3 GB | 6.8 s |
| 250,000 `<g/>` | 1.0 MB | 63 MB | 0.1 s |
| 900,000 `<g/>` | 3.6 MB | 221 MB | 0.4 s |
| 900,000 `<rect>` | 25 MB | 448 MB | 1.2 s |
| 1,200,000 `<rect>` | 34 MB | 382 MB, refused by the parser | 0.4 s |
| 8,000,000 `<g/>` | 32 MB | 643 MB, refused by the parser | 0.7 s |
| 16,000,000 `<g/>` | 64 MB | 1.2 GB, refused by the parser | 1.5 s |
| Path with 2,000,000 lines | 4.0 MB | 32 MB | 0.1 s |
| Path with 8,000,000 lines | 16 MB | 113 MB | 0.4 s |
| Path with 16,000,000 lines | 32 MB | 189 MB | 0.7 s |
| Path with 32,000,000 lines | 64 MB | 339 MB | 1.5 s |
| Path with 40,000 lines, used 5,000 times | 190 kB | **1.8 GB** | 9.3 s |

- **Elements** need no limit of their own. `usvg` refuses a drawing with more than a million, but only after the whole file has been read, so the memory until then follows the source. The 32 MB bound that at about 650 MB.
- **Path data** needs none either: 189 MB for the longest path that the limit allows.
- **A long path that many `<use>` repeat is not bounded by this.** The parser makes a copy of the path for each of them. It needs no entities and the source is small, so neither limit sees it. It needs a limit of its own, on what the `<use>` of a picture add up to.
