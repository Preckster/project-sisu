<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Web Animations: what the target sites use, and what replaced animations cost

- **Date:** 24 December 2026
- **Issue:** [#849](https://github.com/preck-dev/project-sisu/issues/849)

## What the 40 target sites use

The sites are the 40 of [`site-looks.md`](site-looks.md), named by their position. The scripts that they loaded on their front page on 23 December 2026 were searched for the calls. The scripts themselves are other people's and are not in the repository.

**What this cannot say.** There are scripts of 35 of the 40 sites: of 6, 13, 17, 31 and 45 none were recorded. Scripts that a site loads later, and pages behind the front page, were not seen. Style sheets were not recorded, and no site was watched while it ran. "None" means none in these scripts.

| What | Sites | Now |
| --- | --- | --- |
| `getAnimations` | 1, 2, 10, 12, 14, 15, 21, 22, 23, 26, 27, 33, 34, 40 | There since #663 |
| `persist()` or a `remove` handler of an animation | None. The calls of `persist()` are those of React's events | Both work: without the event a page is not told |
| Effects on pseudo-elements (`pseudoElement` in the options) | 10, 12, 21, 22, 27, 42, all only for `::view-transition` and its parts. The engine has no view transitions, so this code does not run | **Left for later** |
| `localTime`, `progress`, `currentIteration` of `getComputedTiming()` | None. 15 and 26 ask `getComputedTiming()` for the `duration` alone, which is there | **Left for later** |
| Pausing a CSS transition | None. 15 and 26 cancel or finish transitions | **Left for later** |
| Keyframes of CSS animations (`getKeyframes()`) | None. 10, 12, 21, 22 and 27 read the keyframes of view transitions, and 33 those of animations that a script starts | **Left for later** |

Whether the sites animate the elements of an inline SVG with CSS, or make animations while a frame is rendered, was not looked up: both are done.

## Replaced animations and memory

A page made 5000 animations that fill on one element, 50 in each of 100 frames, then allocated memory so that the garbage collector ran. The resident size of `servoshell` (`VmRSS`, median of three runs) was read 5 seconds later. Debug build of 24 December 2026, headless, Linux x86-64.

| The page | Animations listed at the end | Resident size |
| --- | --- | --- |
| Makes none | 0 | 318,360 kB (317,572 to 319,292) |
| Keeps all with `persist()` | 5000 | 336,408 kB (332,272 to 336,972) |
| Leaves them to be replaced | 1 | 336,936 kB (336,868 to 337,500) |

- **What keeping them costs:** about 18 MB for 5000, so about 3.6 kB each. This is what a page collected before replaced animations were removed (#663).
- **The size of the process does not go down** where they are replaced. The figure does not say whether the removed animations were freed and the memory was kept for later use, or not freed yet.
- **That they can be freed** is checked by the page test `preck/shell/tests/animating_page.rs`: of 1000 such animations, all but a few must be collected.
