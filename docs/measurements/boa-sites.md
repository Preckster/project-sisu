<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# 50 target sites on SpiderMonkey and on Boa

- **Date:** 26 December 2026
- **Issue:** [#1830](https://github.com/preck-dev/project-sisu/issues/1830), the first run; milestone 10 of [the plan for Boa](../design/boa-swap.md)
- **Commit:** `fbfedb339` of `dev`, built twice with `--release`: as it is (SpiderMonkey) and with `--features boa`
- **Sites:** positions 1 to 50 of [`compatibility-target-sites.csv`](compatibility-target-sites.csv). Sites are named by their position.
- **Scripts:** [`boa-sites/`](boa-sites/)

**In short.** On Boa, 14 of the 50 sites show what they show on SpiderMonkey, and 4 show the same block page, error page or human check in both. 14 show the page with something missing, 12 show nothing of it (blank or placeholders), 4 end in a crash page, and for 2 there is no picture to judge. Of the 32 that are held up, the console names structured cloning on 23 and module scripts on 11. Where a page does look the same, the median time until it can be used is the same.

## 1. How it was done

| | |
| --- | --- |
| Browser | `servoshell`, started by `preck-headless` with content processes and the window's settings, driven over WebDriver; 1280x800 |
| Machine | Linux without a graphics card, with an address in the European Union (so sites ask for consent) |
| Visits | Three for each site in each build, the two builds one after the other, the first one changing with each round. Three sites at a time |
| First visit | A picture 12 s after the page is usable; then the consent dialogue, the menu, the search field and a link |
| Usable | The first time from which the page has text or controls and answers within a second three times in a row, at most 60 s. A visit in which a script thread panicked never counts as usable |

To repeat it, from the root of a checkout on Linux (it builds both and visits; the output holds other people's pages and names, so it stays out of the repository):

```sh
bash docs/measurements/boa-sites/run.sh OUT
```

**What this cannot say.**

- Pages change from visit to visit. "What a person sees" was judged from one picture of each build.
- A cause is what the console names. It is not proven to be the only thing in the way: the next fault may show once it is mended.
- A page of placeholders with links counts as usable (22, 25, 26), so read the times beside the verdicts.
- The machine was also building other things, so single times are rough.
- Signing in, sound and playing films were not tried. On positions 9, 11, 19, 30 and 48 photographs and films were hidden.

## 2. Time until usable

On the 14 sites that show the same page in both builds, the median is **4.5 s on SpiderMonkey and 4.5 s on Boa**. Boa was more than a second sooner on 1 and more than a second later on 3. Nothing here says that Boa's speed holds up any of these page loads; script-heavy work after the load was not measured.

Never usable within 60 s: positions 20 and 46 on SpiderMonkey; on Boa also 2, 3, 4, 8, 14, 23, 28, 33, 36, 37, 38, 39 and 49.

## 3. Causes

Counted over the 32 sites that are held up (in part, nothing, crash or no picture). A site can have several causes. "Alone" means no other cause of this table is named in its console. The last column counts all 50 sites, also those that look right.

| | Cause | Open issue | Held-up sites | Alone | All sites |
| --- | --- | --- | --- | ---: | ---: |
| A | writing a structured clone is not written | [#916](https://github.com/preck-dev/project-sisu/issues/916) (6d) | **23**: 2, 3, 4, 12, 15, 16, 18, 21, 22, 23, 24, 26, 27, 29, 33, 35, 36, 37, 38, 40, 44, 48, 49 | 12 | 33 |
| B | module scripts and `import()` are not written | [#1820](https://github.com/preck-dev/project-sisu/issues/1820) (6c) | **11**: 5, 16, 18, 23, 25, 32, 34, 39, 44, 45, 49 | 4 | 14 |
| C | panic: `unwrap` on `None` in `Document::asap_script_loaded` | [#1866](https://github.com/preck-dev/project-sisu/issues/1866) | **2**: 8, 49 | 1 | 2 |
| D | panic: `unwrap` on `None` in `PendingInOrderScriptVec::loaded` | [#1866](https://github.com/preck-dev/project-sisu/issues/1866) | **2**: 28, 33 | 1 | 2 |
| E | `TypeError: cannot redefine property` (of `fetch` and of names the site's scripts share) | [#1867](https://github.com/preck-dev/project-sisu/issues/1867) | **4**: 14, 24, 29, 40 | 1 | 4 |
| F | `TypeError: not a callable function`, not looked into | [#1867](https://github.com/preck-dev/project-sisu/issues/1867) | **5**: 18, 22, 24, 29, 40 | 0 | 6 |
| G | workers are not written | [#1827](https://github.com/preck-dev/project-sisu/issues/1827) (7) | **3**: 26, 34, 44 | 0 | 3 |
| H | `SecurityError` on a window of another origin | [#1821](https://github.com/preck-dev/project-sisu/issues/1821) (6e) | **2**: 32, 40 | 0 | 4 |

- **A first.** It is alone on 12 held-up sites, among them the two that show a blank page in place of a human check (37, 38).
- **C and D** are crashes that SpiderMonkey's build did not have in any visit. Both are in the engine's bookkeeping of scripts that have arrived. 8, 28 and 33 crashed in all three visits, 49 in two. What leads to them was not looked into. [#1816](https://github.com/preck-dev/project-sisu/issues/1816) is about how a panicking script thread ends, not about these two.
- **E** is all that the console says on 14, which stays blank.
- Once each and not looked into: `class constructor cannot be invoked without 'new'` (2), `Maximum call stack size exceeded` (18), `invalid scope analysis: duplicate lexical declaration` (28), `cyclic object value` (30), `requestIdleCallback is not defined` (50). They are listed in [#1867](https://github.com/preck-dev/project-sisu/issues/1867) too.
- **WebAssembly:** no console message of the 50 front pages names it. That does not show that none of them needs it.
- `indexedDB is not defined` appears in both builds and is no difference between them.

## 4. The 50 sites

"SM" is SpiderMonkey. Times are the median of three visits in seconds; `-` is never. Errors are the distinct console errors of all three visits, SM / Boa; a message that the browser both printed and logged counts once. The letters are the causes of section 3 that the Boa build's console names.

| Site | Shows on Boa | What a person notices | SM s | Boa s | Errors | Causes |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 1 | yes |  | 4.8 | 3.1 | 0 / 3 | A H |
| 2 | no | only grey placeholders | 3.1 | - | 0 / 2 | A |
| 3 | no | blank | 4.2 | - | 1 / 1 | A |
| 4 | no | stays on the start-up logo | 3.5 | - | 2 / 1 | A |
| 5 | part | the cookie banner is missing | 3.2 | 3.1 | 1 / 2 | B |
| 6 | as SM | a block page in both | 1.6 | 1.5 | 0 / 0 |  |
| 7 | yes |  | 2.5 | 2.5 | 0 / 0 |  |
| 8 | crash | crash page | 3.2 | - | 1 / 1 | C |
| 9 | yes |  | 5.0 | 4.9 | 2 / 4 | A B |
| 10 | yes |  | 3.2 | 2.8 | 0 / 2 | A |
| 11 | yes |  | 4.1 | 4.4 | 5 / 5 | A |
| 12 | part | no consent dialogue, much less text | 4.4 | 4.0 | 1 / 1 | A |
| 13 | yes |  | 5.0 | 6.7 | 0 / 1 | A |
| 14 | no | blank | 6.4 | - | 5 / 1 | E |
| 15 | part | first screen alike, a tenth of the text | 2.9 | 2.5 | 0 / 2 | A |
| 16 | part | widgets are missing | 0.5 | 2.7 | 3 / 3 | A B |
| 17 | yes |  | 5.5 | 4.8 | 0 / 0 |  |
| 18 | part | one sign-in button is missing | 2.7 | 3.1 | 2 / 5 | A B F |
| 19 | yes |  | 3.9 | 4.2 | 0 / 3 | A B |
| 20 | as SM | error page in both | - | - | 0 / 0 |  |
| 21 | part | the sign-up button is below the e-mail field, not beside it | 3.6 | 3.0 | 0 / 1 | A |
| 22 | no | mostly placeholders | 2.9 | 3.0 | 4 / 4 | A F |
| 23 | no | blank | 5.1 | - | 0 / 4 | A B |
| 24 | part | black boxes for the news pictures; a notice and a button are missing | 8.3 | 5.6 | 0 / 7 | A E F |
| 25 | no | only the search field | 5.1 | 3.2 | 0 / 1 | B |
| 26 | no | header and placeholders | 5.3 | 5.0 | 0 / 6 | A G |
| 27 | ? | no picture: the screenshot timed out | 3.3 | 3.2 | 1 / 1 | A |
| 28 | crash | crash page | 25.5 | - | 4 / 1 | D |
| 29 | part | black boxes for the news pictures; a notice and a button are missing | 8.3 | 5.9 | 0 / 7 | A E F |
| 30 | yes |  | 3.9 | 5.3 | 4 / 5 | A |
| 31 | yes |  | 4.5 | 4.5 | 1 / 2 | A F |
| 32 | part | a pop-up and part of the text are missing | 7.0 | 5.9 | 3 / 2 | B H |
| 33 | crash | crash page | 6.8 | - | 2 / 2 | A D |
| 34 | part | first screen alike, less text | 15.6 | 16.0 | 0 / 3 | B G |
| 35 | part | the human check's box is missing | 2.0 | 0.6 | 6 / 3 | A |
| 36 | no | blank | 12.2 | - | 4 / 2 | A |
| 37 | no | a human check in SM, blank on Boa | 0.7 | - | 4 / 1 | A |
| 38 | no | a human check in SM, blank on Boa | 0.8 | - | 4 / 1 | A |
| 39 | no | blank | 9.1 | - | 2 / 1 | B |
| 40 | ? | did not answer in 1 visit of 3, so no picture | 23.1 | 10.0 | 4 / 7 | A E F H |
| 41 | yes |  | 4.4 | 4.4 | 0 / 0 |  |
| 42 | yes |  | 2.6 | 2.9 | 0 / 0 |  |
| 43 | yes |  | 6.3 | 7.9 | 2 / 5 | A B H |
| 44 | part | another consent notice, far fewer elements | 11.4 | 10.9 | 18 / 21 | A B G |
| 45 | part | the body under the header looks empty (no SM picture: screenshot timed out) | 2.9 | 2.2 | 0 / 1 | B |
| 46 | as SM | a human check in both | - | - | 0 / 0 |  |
| 47 | as SM | error page in both | 2.4 | 5.1 | 0 / 0 |  |
| 48 | part | first screen alike, less text | 12.2 | 4.5 | 0 / 2 | A |
| 49 | crash | crash page in 2 visits of 3; else the first screen is half empty | 17.4 | - | 0 / 5 | A B C |
| 50 | yes | offers the Windows download, the Linux one on SM | 6.6 | 7.0 | 1 / 3 | A |
