<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# How large an SVG picture may be

A small SVG file can need very much memory. Its document type can hold a long entity that the file then uses thousands of times, and the parser writes it out each time. Drawing programs write short entities, so a file cannot be refused for having some. This page says what limits there are for the SVG pictures of `<img>`, of CSS and of an inline `<svg>` (issue #804), and why they have these sizes.

## The limits

Both are asked before the picture is parsed (`svg_source` in `components/net/image_cache.rs`). A picture beyond one of them is broken like a file that cannot be read: `<img>` fires `error`. The page's console says why. A third limit is on [what a picture grows to](#what-a-picture-grows-to) by using its own parts, and a fourth on [the work of drawing it](#drawing-a-picture).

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
- **A long path that many `<use>` repeat is not bounded by this.** The parser makes a copy of the path for each of them. It needs no entities and the source is small, so neither limit sees it. The next section is about the limit for this.

## What a picture grows to

A small file can use a part of itself thousands of times, and `usvg` writes the part out each time. So the work that a picture is for the parser is counted before `usvg` gets it (issue #897, `components/net/svg_work.rs`). The count goes through the picture in the order in which `usvg` does, without making anything, and stops as soon as it is beyond the limit. A drawing with circles of `<use>` elements is counted without them, as `usvg` gets it ([`inline-svg-css.md`](inline-svg-css.md)).

**The limit is 96 × 1024 × 1024 units**, about 101 million. One unit is about one byte of path data: some 20 ns, and at most about 8 bytes of memory. A picture just below the limit takes one to four seconds, the count included. The largest memory use that was measured below it is 615 MB. A picture beyond it is broken like a file that cannot be read, and the page's console says why.

| Part | What is counted |
| --- | --- |
| `<use>` | Its content each time, also inside of another `<use>`. |
| Clip paths, masks, patterns, filters | Once, if `usvg` can share them: their coordinates are those of the picture, and something in them is surely drawn. Otherwise for each shape that has them. |
| Visits | At its end `usvg` goes through the whole picture several times, and through a shared resource again for each element that has it, with all the resources inside of it. Each element counts 4 units for each such visit. |
| Markers | For each corner of each line. |
| Gradients | The stops for each shape. |
| Text | Each character, again for each style in the same piece of text, and the square of its length. Spaces count one by one if `xml:space` keeps them. |
| Paint of a text | Once for each path that the text becomes: one for each character with an `x` or `y` of its own, one more for each emoji, and as many again for each line of `text-decoration`, with the paint of the element that asks for the line. `usvg` keeps a text in three forms, so a pattern or a gradient that cannot be shared counts three times for each path. Only one of the three is looked for in the lists at the end. |
| `pathLength` | 40 units more for each byte of the path. `usvg` measures the path and halves a curve until the result is good. Ordinary lines and curves take one or two units for that, and the slowest that was found, curves with a cusp and coordinates near the largest number, takes 34. |
| Style sheets | The matching of each selector, the copies of the declarations for a list of selectors, and the search for the line at the end of each value. |
| SVG pictures inside | All their own work, each time they are used. |
| Depth | 500 levels of elements, together with the SVG pictures inside. A mask, pattern, marker, filter or clip path inside of another one counts for ten more, and an SVG picture inside for twenty more. A shared resource counts as deep as each place where it is used. |

Where the count cannot know what `usvg` does, it takes the larger number. So it can refuse a picture that the parser would manage.

Before the XML is read, a file with more than 500 attributes on one element, or more than 500 names of namespaces, is refused: `roxmltree` compares each with all the others.

**This bounds reading a picture, not drawing it.** [Drawing](#drawing-a-picture) has a limit of its own.

### Beyond the limit

A process that only reads one file, `usvg` 0.50, release build, on shared build machines, 23 and 24 December 2026. The times are of the clock, so they are rough: on a busy machine some were twice as long, and the slowest picture below the limit (200,000 `<rect>` and 500 classes) took 7 s, the count included. "Count" is the time until the picture is refused.

| File | Source | Units | Parser: memory | Parser: time | Count |
| --- | --- | --- | --- | --- | --- |
| Path with 40,000 lines, used 5,000 times | 234 kB | 801 M | 1.8 GB | 11.0 s | 0.1 s |
| Clip paths in clip paths, twice each, 17 levels | 2 kB | 1,792 M | 381 MB | 12.9 s | 0.1 s |
| Masks in masks, twice each, 17 levels | 2 kB | 1,792 M | 381 MB | 13.3 s | 0.1 s |
| Shared clip paths that use each other, 24 levels | 3 kB | 290 M | 4 MB | 2.1 s | under 0.1 s |
| The same, 40 levels | 6 kB | - | - | over 40 s | under 0.1 s |
| Clip path of 20,000 shapes that 5,000 shapes share | 781 kB | 404 M | 17 MB | 3.0 s | under 0.1 s |
| Masks in masks, 5,000 levels | 344 kB | too deep | **uses up the stack; the process ends** | - | under 0.1 s |
| 10,000 gradients, each with the stops of the next | 866 kB | 3,206 M | 14 MB | 36.8 s | 0.2 s |
| Text of 120,000 characters | 117 kB | 731 M | 141 MB | 12.8 s | under 0.1 s |
| Text of 5,000 letters, each with its place, painted with a pattern of 1,000 shapes | 42 kB | 1,395 M | 2.8 GB | 3.3 s | under 0.1 s |
| 5,000 selectors with 5,000 declarations | 29 kB | 132 M | 962 MB | 0.8 s | under 0.1 s |
| Selector with 12 ancestors, for a shape 60 levels deep | under 1 kB | - | - | over 40 s | 2.5 s |
| Element with 50,000 attributes | 477 kB | - | 10 MB | 3.5 s | under 0.1 s |

### Below the limit

| File | Of the limit | Memory | Count | Parser |
| --- | --- | --- | --- | --- |
| 900,000 `<rect>` | 0.8 | 451 MB | 0.4 s | 2.0 s |
| 500 shapes with a mask of 40,000 lines that cannot be shared | 0.8 | 180 MB | 0.1 s | 1.3 s |
| Marker with 40,000 lines at 500 corners | 0.8 | 181 MB | under 0.1 s | 1.5 s |
| 200,000 `<rect>` and 500 classes | 0.9 | 133 MB | 1.7 s | 1.9 s |
| 4,000 selectors with 4,000 declarations | 0.8 | 615 MB | 0.4 s | 0.4 s |
| Clip path of 20,000 shapes that 1,000 shapes share | 0.8 | 13 MB | under 0.1 s | 0.6 s |
| 5,000 labels of ten letters, each letter with its place, painted with a gradient | 0.9 | 158 MB | under 0.1 s | 0.9 s |
| Text of 300 letters, each with its place, painted with a pattern of 1,000 shapes | 0.8 | 171 MB | under 0.1 s | 0.2 s |

### Real files

The count went over 1,962 SVG files of this repository. (`France.svg` is not among them: it is not UTF-8, so `usvg` cannot read it.) The largest is `SierpinskiCarpet.svg`, symbols that use symbols: 77 million units, 0.8 of the limit. The map `MtSaintHelens.svg` has 2.8 million, the map `WorldIso.svg` (2.4 MB) 2.4 million, and the icons of Font Awesome 0.8 million. `Worldcup.svg` of Illustrator holds whole fonts in its style sheet. The content of such `data:` addresses is left out of the count of values, or that file would be refused. The tests load files of drawing programs, maps and an icon sheet.

## Drawing a picture

A picture that is quick to read can take minutes to draw. `resvg` makes a layer for each group with an opacity, a filter, a mask or a clip path, and draws a pattern, a mask or a clip path again for each shape that has it. It has no limit and no way to stop. So the work is counted before it begins, for each size that a page asks for (issue #978, `components/net/svg_drawing.rs`). A page gets at most 5,000 x 5,000 pixels.

**The limit is 40,000,000,000 units.** One unit is about a tenth of a nanosecond in a release build, so that is about four seconds. The count goes through the picture as `resvg` does, without drawing, and stops as soon as it is beyond the limit. Where it cannot know what `resvg` does, it takes the larger number.

| Part | What is counted |
| --- | --- |
| Layers | All their pixels, for each group that needs one. A layer with a filter can be five times as wide and as high as the picture, any other is not larger than what it is drawn on. |
| Clip paths, masks | A layer more, and their content, for each element that has them. A clip path that has a clip path itself counts more, because its layer is kept until the other one is drawn. |
| Patterns | The pixels of the tile, and its content, for each shape. A very large tile could otherwise ask for more memory than the machine has. |
| Shapes | Their lines, their rows and columns, the rows that each line crosses, the lines that may cross each other, and the pixels inside. Gradients count their stops too, with those that `resvg` adds between linear colours: up to 255 for each two. |
| Lines | Their outline, which is made for the count, and their dashes. The list of dashes counts once for each shape and again for each contour, and a curve with dashes counts the pieces that it is cut into, at most 2,097,152. Lines of one pixel or less count by their length. |
| Filters | The pixels of the region for each part and each input, and what the values of a part ask for: the size of a matrix, the tables of `feComponentTransfer`, the octaves of `feTurbulence` (at most 24), and the rows that `feConvolveMatrix` keeps. How far a blur or `feMorphology` goes does not matter since `resvg` 0.51. |
| Images inside | Their pixels, their bytes and the scans of a JPEG, each time they are used. SVG pictures inside count with all their own work. |

**The count is work too.** It makes the outlines and the dashes, and keeps some numbers for each row and column of a shape. So each of these is charged before it is made. A shape with more than 1,000,000 rows or columns is refused: only the tile of a pattern, or a layer inside of many others, can be that large, and a tile that is one pixel wide would otherwise need gigabytes for the count alone.

### What the page shows

A picture beyond the limit is right, only too much work at this size. So it is not broken: `load` fires, the element keeps its size, and the place of the picture stays empty (transparent). The page's console says why, once for each picture. Each size is counted for itself, so the same picture is shown when the page asks for a smaller one that is below the limit.

The other choices were worse. `load` has fired before the size is known, and another size may be fine, so the picture cannot be called broken. A smaller drawing that is stretched would need a second count, and a picture can be too much work at any size.

### How good the count is

Measured with `resvg` 0.50 on a shared build machine (release build, 24 December 2026), in processor time, because other jobs ran beside it. "Counted" is the units as seconds. "Time" is the count and the drawing together, the middle of three passes, or of nine for the cases marked with a star. "Memory" is the highest use of a process that does only this. The pictures are 1,000 x 1,000 pixels large if nothing else is said, and each case was made to need one kind of work only. A picture that counts more than 4.00 is not drawn by the browser; the probe drew it all the same.

| Case | Counted | Time | Memory |
| --- | --- | --- | --- |
| 200 half-transparent squares over the whole picture | 0.89 | 0.93 | 8 MB |
| 30 groups with an opacity | 0.39 | 0.29 | 11 MB |
| 12 groups with an opacity inside of each other, 5,000 x 5,000 pixels | 3.66 | 3.54 | 195 MB |
| 3 squares with a mask, 5,000 x 5,000 pixels | 2.51 | 2.18 | 313 MB |
| Clip paths in clip paths, twice each, 5 levels | 1.56 | 1.41 | 51 MB |
| 30 squares with a pattern that is not scaled | 2.99 | 0.25 | 11 MB |
| 30 squares with a pattern that is scaled | 2.63 | 2.41 | 7 MB |
| 20 images of 50 x 50 pixels over the whole picture | 1.00 | 1.16 | 7 MB |
| 3 lossless WebP pictures of 2,560 x 1,920 pixels * | 0.41 | 0.51 | 60 MB |
| 12 full groups with an opacity inside of each other, 5,000 x 5,000 pixels * | 3.79 | 3.25 | 1.15 GB |
| 12 clip paths, each with the next one, 5,000 x 5,000 pixels * | 3.91 | 2.93 | 1.27 GB |
| 13 masks, each with the next one, 5,000 x 5,000 pixels * | 6.87 | 7.35 | 1.36 GB |
| Pattern with a tile of 17,000 x 17,000 pixels * | 3.60 | 0.72 | 1.11 GB |
| PNG picture of 17,000 x 17,000 pixels | 3.48 | 1.64 | 1.11 GB |
| 100,000 round dashes on one line | 79 | 4.28 | 218 MB |

- **Filters, gradients and linear colours** were measured again with `resvg` 0.51 and are [below](#filters-gradients-and-linear-colours).
- **Too little** by more than 1.5 times is counted for none of the 151 cases. The lowest is a drawing of very long curves, at 0.77 of its time. Masks and lossless WebP pictures counted 0.56 to 0.58 of their time over nine passes, so their weights were raised afterwards. The figures above have the new weights, calculated from what was counted in the measurement.
- **Too much** is counted where the count takes an upper bound: lines that lie on top of each other (up to two thousand times, for 20,000 short lines in one place), the box round a shape instead of the shape, and a pattern that is not scaled (about twelve times: a scaled one takes that long). No real drawing was found that this refuses.
- **More than the time, on purpose:** the tile of a pattern and a chain of clip paths. `resvg` keeps the whole tile, and a layer for each clip path of the chain. That is quick but takes much memory, so the limit on the work has to bound the memory too.
- **Memory just below the limit:** the most that was measured is 1.27 GB, for the 12 clip paths. A chain of 13 is refused.
- The count itself takes under 1% of the time of most heavy cases, and at most 0.2 s for the largest file, `SierpinskiCarpet.svg`.

### Filters, gradients and linear colours

`resvg` 0.51 draws filters with other code (`filtra`), and works out the stops of a gradient between linear colours. So these were measured again on 25 December 2026, in the same way and with the settings of a released build (issue #1346). `filtra` has faster code for processors with AVX2. The table is for that one.

| Case | Counted | Time | Memory |
| --- | --- | --- | --- |
| 30 squares with a gradient | 0.43 | 0.33 | 8 MB |
| The same between linear colours | 0.81 | 0.67 | 8 MB |
| 10 squares with a gradient of 100 stops between linear colours | 13.3 | 12.9 | 8 MB |
| 30 squares with a mask in linear colours | 1.46 | 0.97 | 15 MB |
| 7 such masks, each with the next one, 5,000 x 5,000 pixels | 6.49 | 4.96 | 790 MB |
| A blur, 5,000 x 5,000 pixels | 1.14 | 0.69 | 339 MB |
| `feDropShadow`, 5,000 x 5,000 pixels | 1.29 | 0.91 | 385 MB |
| `feTurbulence`, 5,000 x 5,000 pixels | 1.14 | 0.77 | 194 MB |
| `feConvolveMatrix` of 20 x 20 | 0.23 | 0.19 | 19 MB |
| `feConvolveMatrix` with 20,000 rows, on one row of 1,000 pixels | 1.24 | 0.26 | 316 MB |
| The same with 100,000 rows | 6.22 | 1.33 | 1.55 GB |
| 1,000 squares of one pixel with four functions of the type `gamma` | 0.03 | 0.02 | 10 MB |
| 5 `feFlood` in one filter, 5,000 x 5,000 pixels | 2.92 | 0.75 | 575 MB |
| 10 `feFlood` in one filter, 5,000 x 5,000 pixels | 5.04 | 1.06 | 1.05 GB |
| 5 `feFlood`, each needed in both kinds of colours, 5,000 x 5,000 pixels | 4.89 | 1.38 | 1.15 GB |

- **Each part alone.** The time of a filter without a part was taken from the time with it, for 61 parts on regions of 1,000 x 1,000, 5,000 x 5,000, 1 x 1,000, 1,000 x 1, 1 x 1, 30 x 30 and 9 x 1,000 pixels. Most parts take 3 to 120 units for each pixel of a large region, where the weights from before were 400 to 3,600. None of the 61 counts less than 0.8 of its time. One case outside of these shapes is lower: `feMerge` with 400 inputs whose regions lie inside of each other splits each row into up to 800 pieces. The whole picture counts 0.84 of its time, the merges alone about 0.73 (calculated, not measured). With the code for processors without AVX2 the lowest is 0.6, a wide blur on a single row of pixels.
- **Narrow regions.** `filtra` works on eight pixels of a row at a time, so a region that is one pixel wide costs as much as one of eight. A blur has a cost for each row and each column too, and one for its size.
- **More than the time, on purpose.** `filtra` keeps the result of a part as long as another part needs it, 4 bytes for each pixel, and a second one if it is needed in both kinds of colours. That is quick, so most of what a part and its inputs count is for this memory.
- **The rows of `feConvolveMatrix`** are kept too: as many as the matrix has, with 16 bytes for each pixel. That is new in 0.51 and had no weight. A matrix with very many rows on a region of a single row could take several gigabytes. Now it is refused at about 1.1 GB.
- **Stops of a gradient** counted too little, about a fifth of the time for 100 of them. `tiny_skia` compares each pixel with each stop. A stop counts 50 for each eight pixels now, not 10.
- **Masks** in linear colours needed no change.

### Real drawings

The 1,952 SVG files of this repository that `usvg` reads were counted and drawn with `resvg` 0.51 on 25 December 2026 at their own size, with 1,000 pixels on the longer side and with 5,000. No file is refused at its own size. At 1,000 pixels it is two, both tests with tiles far larger than the picture, and at 5,000 pixels four, all tests of filters, patterns and pictures inside. With `resvg` 0.50 and its weights it was eleven at 5,000 pixels, and these four are among them: nothing is refused now that was drawn before. No real drawing is refused at any of the three sizes.

These are the slowest of the real drawings, in seconds. The first figure is counted, the second is the time of the count and the drawing, the shorter of two passes. With `resvg` 0.50 none of them took more than 240 MB:

| File | Own size | 1,000 pixels | 5,000 pixels |
| --- | --- | --- | --- |
| `CrawFishGanson.svg` | 0.04 / 0.02 | 0.11 / 0.12 | 2.47 / 2.50 |
| `SierpinskiCarpet.svg` (symbols that use symbols) | 0.49 / 0.62 | 0.53 / 0.68 | 2.70 / 2.34 |
| `DropsOnABlade.svg` | 0.18 / 0.16 | 0.12 / 0.10 | 2.51 / 2.26 |
| `MtSaintHelens.svg` (a map) | 0.14 / 0.12 | 0.22 / 0.22 | 2.17 / 1.98 |
| `UnderTheSee.svg` | 0.23 / 0.14 | 0.15 / 0.09 | 3.10 / 1.70 |
| `Worldcup.svg` | 0.05 / 0.07 | 0.05 / 0.06 | 0.32 / 0.32 |
| `WorldIso.svg` (a map) | 0.06 / 0.07 | 0.02 / 0.03 | 0.06 / 0.09 |

The limit is four seconds so that all of these stay below it. `UnderTheSee.svg`, with its many gradients, is the nearest. A test counts two maps, a drawing and a sheet of the 935 icons of Font Awesome at 16, 200 and 2,000 pixels, and each has to stay below half of the limit.
