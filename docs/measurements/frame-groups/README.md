<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Frames that do not blend with the page around them: what it costs

Measured on 25 December 2026 for issue #1568. Pull request 1412 gave the group of the root element
a WebRender stacking context when a child of the root element has `mix-blend-mode`, so a page in a
frame no longer blends with the page around it.

## Result

- **No public page measured gets a new group.** 14 of the 15 had frames (1 to 8 `iframe` elements
  in the document, not counting frames in frames; three had 5 or more). On all 15, no display list
  got a stacking context that it did not get before.
- **Where 100 frames each get a group, no cost shows.** Processor time changes by -2 % and +1 %.
- **One page is more than 5 % above in processor time: `globo`, +8 %.** It got no new group, so it
  is drawn from the same display list, and its runs spread from 26 to 65 ms. This is noise, and
  nothing is done about it. No change to the code follows from these numbers.

## How

`probe.rs` opens a page in a 1280×800 window with **software drawing**, waits for the load and 8
more seconds, then scrolls 340 steps of 16 pixels, down and up. Of the last 300 steps it records
the time to paint and read back one pixel (the median), and the processor time of the whole process
for each step. `job.sh` builds it twice, with `components/layout/display_list` as it is and as it
was before pull request 1412, and `run.py` runs the two in turns, five times on each page. The
build with the change also reports each document that got a new group (`count.diff`). `pages.txt`
has the public pages; the made ones are in `run.py`. What was measured is commit ac571f3e119 (pull
request 1412) plus this folder; on a later `dev`, `job.sh` would also measure every later change to
`display_list`.

**Not measured:** drawing with a graphics card. No test machine has one, and the probe would need a
window's rendering context for it.

## All pages

Medians of five runs, before → after. From `results.txt` with `table.py results.txt`.

The machine ran other work at the same time. **Do not read anything from the time of a picture in
this table**: single runs of one build on one page differ by up to several times, and pages with
the same display list before and after differ by -52 % to +57 %. Processor time is the steadier
measure here.

| Page | Frames | New groups | Processor time, ms | Change | Time of a picture, ms | Change |
| --- | --- | --- | --- | --- | --- | --- |
| 100-frames-plain | 100 | 0 | 21.1 → 21.1 | -0 % | 3.2 → 5.0 | +55 % |
| 100-frames-blend | 100 | 100 | 21.5 → 21.1 | -2 % | 3.5 → 2.6 | -26 % |
| 100-frames-plain-moving | 100 | 0 | 91.6 → 89.3 | -3 % | 7.5 → 5.7 | -24 % |
| 100-frames-blend-moving | 100 | 100 | 137.9 → 139.3 | +1 % | 19.1 → 7.4 | -61 % |
| no-frames-blend | 0 | 1 | 31.6 → 31.4 | -1 % | 5.1 → 4.6 | -10 % |
| mdn-mix-blend-mode | 4 | 0 | 65.6 → 63.8 | -3 % | 7.3 → 7.4 | +2 % |
| mdn-blend-mode-values | 4 | 0 | 68.3 → 68.6 | +0 % | 8.6 → 11.1 | +30 % |
| mdn-background-blend | 1 | 0 | 67.7 → 67.2 | -1 % | 11.6 → 9.0 | -23 % |
| mdn-filter | 2 | 0 | 62.9 → 63.4 | +1 % | 9.5 → 9.9 | +5 % |
| mdn-transform-function | 0 | 0 | 65.7 → 66.2 | +1 % | 9.7 → 10.5 | +8 % |
| mdn-gradient | 4 | 0 | 65.8 → 65.3 | -1 % | 9.7 → 10.2 | +5 % |
| mdn-iframe | 2 | 0 | 71.3 → 72.9 | +2 % | 12.9 → 13.7 | +7 % |
| w3schools-iframe | 5 | 0 | 49.6 → 49.0 | -1 % | 5.4 → 8.4 | +57 % |
| w3schools-blend | 4 | 0 | 38.1 → 36.5 | -4 % | 9.3 → 5.2 | -44 % |
| weather | 3 | 0 | 20.4 → 20.7 | +2 % | 3.5 → 3.3 | -5 % |
| dailymail | 3 | 0 | 75.4 → 73.6 | -2 % | 6.0 → 7.1 | +19 % |
| cnn | 7 | 0 | 46.1 → 42.4 | -8 % | 8.7 → 4.2 | -52 % |
| speed-of-ads | 3 | 0 | 48.5 → 46.8 | -3 % | 3.5 → 3.3 | -6 % |
| globo | 5 or 8 | 0 | 36.3 → 39.2 | +8 % | 2.1 → 2.2 | +5 % |
| foxnews | 3 | 0 | 97.5 → 99.5 | +2 % | 17.1 → 26.1 | +52 % |

`weather` and `speed-of-ads` did not draw a new frame for every step in some runs.

## Time of a picture without other work

One further run of each build on three made pages, on a GitHub Actions Linux runner:

| Page | Time of a picture, ms | Processor time, ms |
| --- | --- | --- |
| 100-frames-plain | 3.47 → 3.55 | 12.9 → 13.0 |
| 100-frames-blend | 3.42 → 3.43 | 12.7 → 12.7 |
| no-frames-blend | 3.75 → 3.78 | 13.3 → 13.3 |

## A limit of the made pages

On the three made pages that do not move (`100-frames-plain`, `100-frames-blend`,
`no-frames-blend`), the pictures of the two builds are the same byte for byte, before the first
scroll and after the last, and the blending box in each frame shows its own colour. The two moving
pages cannot be compared like that. So on a page like these three, which can be scrolled, the build
from before pull request 1412 did not visibly blend the frames with the page around them either. The
two builds do differ: only the later one reports the new groups. A likely reason is that WebRender
keeps the background of a page that can be scrolled apart from its contents; this was not checked.
The numbers say what the new groups cost, not what it costs to make a visible blend go away.
