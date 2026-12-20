<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Exact glyph advances on Linux: before, after, and the tests that move

- **Date:** 11 December 2026
- **Issue:** [#107](https://github.com/Preckster/project-sisu/issues/107)
- **Builds on:** [the plan for replacing FreeType with Skrifa](../../fonts-skrifa.md), step 5 and section 9 question 3, and [the Skrifa rasteriser's measurements](../webrender/README.md), whose pages, scripts and way of counting this directory reuses

This directory holds what was measured before the rounding of glyph advances was dropped on Linux, and the list of reference tests that the change moves. The orchestrator's decision was: measure first; land only if the result looks at least as good; otherwise keep the rounding and close the issue with the evidence.

**In short.** The result looks at least as good, so the rounding is gone. A glyph's advance is now the one the font states, to 1/64 of a pixel, instead of a whole number of pixels. On the page of section 5 the lines of text come out up to 24 pixels shorter and up to 11 pixels longer than before (the monospaced face changes the most), and nothing looks worse at any size from 10 to 48 pixels. On the 15 target sites that held still between two loads, text has moved by fractions of a pixel per letter, and here and there a line breaks elsewhere; no page is broken. Of the web platform tests, run before and after (all of `css` with its 36,212 test ids; Servo's own tests, `/_mozilla/`; and every other directory that holds reference tests or measures text), **15 tests change from pass to fail every time, and none changes from fail to pass**; they are listed below with the reason for each, and each now has an expectation file. All the others are the same before and after, or change from run to run with one build as well.

## What was measured

Two debug builds of servoshell made in the team's build system, one after the other, from `dev` at `e8f8ead5527` (the tip when the work began, with the Skrifa backend and the Skrifa rasteriser both on):

| Build | What it is | servoshell SHA-256 |
| --- | --- | --- |
| Before | `dev` as it is: the backend rounds each advance to a whole pixel while the hinting is on | `157847720dad22f5fb2333105e93e59d8acd2f1d68402eba326b9bd2ce33702e` |
| After | the same, with the rounding removed from `components/fonts/platform/skrifa/font.rs` | `58a1e524f48914f2726149b2dbb3e0fd61f9835745ff41c643c9feb5f871d1d9` |

The before build reproduces the figures of the previous pull request: `text.html` renders to the file with SHA-256 `ef44748e…` (233,506 bytes) and `bitmaps.html` to `112abfd6…`, the files that [the Skrifa rasteriser's README](../webrender/README.md) records. Each build gave the same file, byte for byte, when it rendered `text.html` twice. A copy of each binary was kept and given to every command below, because other jobs of the team's build system replace `target/debug/servoshell` in the shared tree.

## The unit test (level 1)

`cargo test -p preck-fonts-check` compared the two backends advance by advance, and required them to be equal. That is what step 5 changes on purpose, so the test now says three things instead (`preck/fonts-check/tests/freetype_vs_skrifa_backend.rs`, which step 6 (#108) renamed `freetype_figures.rs` and changed to compare with recorded FreeType figures, as the FreeType backend it set beside Skrifa is gone):

1. FreeType's advance is the Skrifa backend's advance rounded to a whole pixel (halves up), **to the last bit**, for all 9,330 glyph and size pairs of the five DejaVu faces and all 6,876 of the variable font at nine settings, also with synthetic bold, whose strength is the same in both and is added after the rounding. So the two backends still agree exactly on everything but the rounding, which shows that nothing else about an advance was lost.
2. The two are never more than half a pixel apart (measured: 0.5000 at most).
3. For the five faces, the backend's advance is the font's own figure scaled to the size, with no rounding of any kind, to 1/64 of a pixel (measured: 0.0078 at most, which is 1/128: the backend keeps whole 1/64 of a pixel). The variable font is checked against FreeType only, because the reader that the test uses for the font's own figure has no variations.

And a guard that the change is real: at least half of all advances must not be whole pixels (measured: 9,000 of 9,330 for the five faces and 6,727 of 6,876 for the variable font), so a backend that went back to rounding would fail the test. The font-wide measurements that are the advance of a glyph (the space, the zero, the ideograph) now differ from FreeType's by at most 0.4833 pixel (the limit is half a pixel and what `Au`, which holds 1/60 of a pixel, takes from each: 0.5333). The fonts of bitmaps are compared as before, advance for advance, with a limit of 0: their advances come from the strikes and were never rounded. The five tests of `preck-fonts-check` pass, and so do those of `servo-fonts`.

## The page of section 5

`text.html`, rendered by `preck/fonts-check/render-text-page.py` with each build and compared by [`compare-pages.py`](../../../../preck/fonts-check/compare-pages.py) ([`text-page-compare.txt`](text-page-compare.txt)): **74,292 of 512,000 pixels differ** (the largest difference in a channel is 255, which text that moves by a pixel gives). The ink on the page is 37,600 pixel-equivalents before and 37,543 after (0.998), and the colour fringing 18,765 and 18,748: the drawing is the same, the glyphs sit elsewhere.

How the width of each line changed ([`text-line-widths.txt`](text-line-widths.txt), made by [`line-widths.py`](line-widths.py) from the first and last column that has ink; the line numbers are those of `compare-pages.py`):

| Line | What it is | Change in width, pixels |
| --- | --- | --- |
| 1 | 10 px sans | **+11** (371 to 382 at the right edge) |
| 2 | 12 px sans | −6 |
| 3 | 16 px sans | +6 |
| 4 | 24 px sans | −1 |
| 5 | 48 px sans, which runs off the window | not meaningful |
| 6 | bold and oblique, 16 px | +6 |
| 7 | Latin-1, Greek and Cyrillic, 16 px | +6 |
| 8 | serif, 16 px | +6 |
| 9 | **monospaced, 16 px** | **−24** (666 to 642) |
| 10 | synthetic bold and oblique, 16 px | +10 |
| 11 to 15 | underline, strike-through, small capitals, the two lines of fractional size | −2 to +4 |
| 16 to 19 | the justified paragraph, 400 px wide | 0 or −1 (they are justified to the same width) |
| 20 | its last line | +71, because it is another piece of text (below) |

The monospaced face changes the most because every glyph in it has the same advance and was rounded the same way: 9.63 pixels at 16 px (DejaVu Sans Mono, 0.602 em) became 10, and is now 9.63, which over the 66 characters of the line was 24 pixels too wide. In the proportional faces the rounding goes up for some letters and down for others, so the changes are smaller and of either sign.

The justified paragraph shows what the plan said it would. Before, its third line ended with "The"; now that word begins the fourth line, and the last two lines are reflowed ("The quick brown fox jumps over the lazy dog," and "and the lazy dog does not mind at all."). That is the point of the paragraph in the test page: a change of a fraction of a pixel in a glyph's width moves a line break.

**What the text looks like, looked at.** Both screenshots were looked at whole, and the 10 px and 12 px lines were enlarged four times next to each other. Both are legible and evenly spaced; the new lines are tighter or looser by a few pixels in total, as the table says, and no glyph is shaped differently (the hinting of the shapes is the same in both: only where each glyph sits has changed). At 16 px and above the two look the same except for the monospaced line, where the new one is visibly tighter. This is a judgement made by eye, and nothing in the after page looks worse than the before page.

## The page of bitmaps

`bitmaps.html`: **21,483 of 512,000 pixels differ** (4.20%), in every band of 40 rows down to row 400, and 10 pixels below. The advances of the colour emoji, taken from their strikes, are unchanged (the unit test checks the fonts of bitmaps advance for advance); what moved is the text in the serif fallback face and the glyphs of the `sbix` test font (an outline font, so its advances are exact now), and so where the glyphs that come after them begin, by up to about a pixel. Looked at before and after, the two pages show the same things in the same places.

## Real sites

Every seventh of the 200 target sites of `docs/measurements/compatibility-target-sites.csv` (29 sites), loaded in a window of 1280 by 800 by [`compare-sites.py`](compare-sites.py), each with the before build, the after build and the before build again, one after the other for each site so that the pages are as alike in time as they can be. A live page changes by itself (an advertisement, a banner that is slow to load, a carousel): the difference between two loads with the **same** build is the noise, and the difference between before and after has to be read against it. Three sites did not load in every build (`espn.com`, after: a timeout waiting for the screenshot; `primevideo.com` and `timesofindia.indiatimes.com` with every build, the same timeout); 26 loaded in all three. [`sites.txt`](sites.txt) has them all.

| Share of pixels that differ | Sites | Median | Mean | Largest |
| --- | --- | --- | --- | --- |
| Two loads of the before build (noise; 27 sites) | 10 are the same to the pixel | 0.04% | 7.7% | 40.3% |
| Before and after (26 sites) | 1 is the same to the pixel | 5.4% | 14.4% | 74.2% |

The noise is large on 11 of the 26 sites, so for those the difference between the builds cannot be read. On the 15 whose two loads of one build differ by less than 0.1% of the pixels, the difference between before and after is, in order: 0 (`amazon.fr`), 0.17%, 0.43%, 0.61%, 0.67%, 0.99%, 1.25%, 1.29%, 1.37%, 5.30%, 5.45%, 5.70%, 7.29%, 7.29% and 13.56% (`sofascore.com`), a median of 1.3%. So on a page that holds still, the text has moved, as it should.

The two largest differences are not this change: on `rakuten.co.jp` (74%) the big banner is in one screenshot and white in the other, and on `wordpress.com` (73%) the two have a different hero section and pop-up; the same page differs 17% between two loads of the same build. Looked at side by side, `google.com`, `wordpress.com`, `rakuten.co.jp` and `sofascore.com`: on `google.com` the heading and the text of the consent dialogue are a few pixels shorter and the layout is the same; on `sofascore.com` the paragraph on the left breaks its lines elsewhere and is one line longer, and what is under it moves down by that line. Nothing looks broken, and neither build's pages look worse than the other's.

## The web platform tests

The 36,212 test ids of **all of `css`** (the seven directories of the baseline, `css/CSS2`, and every other directory of `css`, in five slices of `./mach test-wpt --processes 8`), run once with each build ([`wpt-css-before.tsv`](wpt-css-before.tsv), [`wpt-css-after.tsv`](wpt-css-after.tsv), one line per directory). Counted as in the baseline:

| | Tests | Pass completely | Subtests that pass | Timeouts | Crashes |
| --- | --- | --- | --- | --- | --- |
| Before | 36,212 | 21,067 | 114,401 of 182,531 | 424 | 11 |
| After | 36,212 | 21,059 | 114,399 of 182,531 | 421 | 11 |

[`wpt_diff.py`](../../shaping-harfrust/measure/wpt_diff.py) finds 25 tests whose result differs between the two runs ([`wpt-css-differences.tsv`](wpt-css-differences.tsv)). Each was then run ten times with each build, in one `./mach test-wpt --repeat 10` ([`wpt-repeats.txt`](wpt-repeats.txt)), because the baseline had found tests that change from run to run:

- **11 do not change.** They give the same results, or vary in the same way, in the ten runs of both builds: `css-borders/border-image-repeat-space-9.html`, `css-contain/content-visibility/content-visibility-025.html`, the three `.xhtml` tests of `css-flexbox` (`flexbox-align-self-baseline-horiz-001a`, `flexbox-align-self-horiz-001-block`, `flexbox-mbp-horiz-003`) and `filter-effects/kernel-unit-length-002.html` pass ten of ten with both; `css-fonts/font-feature-settings-descriptor-01.html` (which moved between runs of one build in the baseline too), `css-text/overflow-wrap/overflow-wrap-break-word-nowrap-span-001.html` (the same subtests fail with both), `css-view-transitions/navigation/pageswap-history-change-during-traverse.html` (seven times `OK` and three times a timeout, with both) and `selectors/invalidation/has-complexity.html` (the same with both) are the same, `css-text-decor/text-underline-position-from-font-variable.html` is flaky with both builds: in the first set of ten it passed 8 times with the old build and 9 with the new, in the second set (the one in [`wpt-repeats.txt`](wpt-repeats.txt)) 7 and 0, and it passed in the one run of the sweep above. Its result depends on the load of the machine; it is not counted as a change.
- **14 change, ten of ten each way, all from pass to fail.** **No test changes from fail to pass.** (A fifteenth, in Servo's own directory, is below: it was found by the review.)

### The tests that change

Each of the 15 passed ten times of ten with the old build and fails ten times of ten with the new one. The cause is the same in all of them: the same text sits at an origin that differs by a fraction of a pixel in the test and in the reference (a flex item, a table cell, a transformed box, a different container), and now that the glyphs of a run sit at fractions of a pixel, the two are snapped to the pixel differently, so that a glyph or a box edge is a pixel away in one. With whole-pixel advances every origin was a whole pixel and the two agreed. None is a case of text drawn wrongly.

| Test | What differs, looked at |
| --- | --- |
| `css/css-transforms/transform-input-002.html` (`type=file`), `-004` (`tel`), `-005` (`url`), `-006` (`email`), `-007` (`password`), `-008` (`datetime`), `-010` (`month`), `-012` (`time`), `-013` (`datetime-local`), `-014` (`number`) | Ten tests, each with one input type drawn with a transform and the reference without one. The text of the control is placed a pixel differently in the two. They have a tolerance (`fuzzy`) of 222 to 2,506 pixels; for `-002`, 494 pixels differ. Servo already expects `transform-input-016.html` (the next one, `range`) to fail. |
| `css/css-writing-modes/wm-propagation-body-049.html` | The writing mode is set on `html` and on `body`, and the test must draw like the reference. 54 pixels differ, at four words of the vertical text, a fraction of a pixel apart in the two. No tolerance is set. |
| `css/css-flexbox/flex-lines/multi-line-wrap-with-column-reverse.html` | Two pixels differ in the text of one item ("3-1": the hyphen is a pixel away in the test). |
| `css/css-position/sticky/position-sticky-table-pixel-rounding.html` | A table whose last cell holds the word "Content": the test's cell is a pixel wider than the reference's (45 pixels differ). The test is about the snapping of cells of fractional width, which this change makes the text's width. |
| `css/css-properties-values-api/unit-cycles.html` (three subtests: "Font-dependent unregistered variables can be used in font-size", "Font-dependent unregistered variables referencing env() can be used in font-size", "Inherited lengths with ch units may be used") | The `ch` unit is the advance of the zero, which is no longer a whole pixel, so `4ch` is `40.7333px`. The tests compare it with the string of the same length from another path and get `"40.7333333333333px"` against `"40.7333px"`: one length, serialised with two precisions. The unit is now right (it was a whole number of pixels before) and an old fault of Servo's serialisation shows. |
| `/_mozilla/css/pixel-snapping-glyphs.html` (`tests/wpt/mozilla/tests/css/`, Servo's own) | The test is `font: 13px 'Helvetica Neue'; padding: 0.5px` against a reference with `padding: 1px`, with the text "illisible", and asks that text a half pixel to the left of the reference's origin is drawn like it. The machine has no Helvetica Neue, so the text is in Servo's fallback face (it looks like a serif face). Rendered with both builds at 200 by 60 ([`pixel-snapping-glyphs.txt`](pixel-snapping-glyphs.txt)): with the old build the two pages are the same to the pixel; with the new one 159 of 12,000 pixels differ, with the same ink (140 pixel-equivalents). WebRender puts each glyph on a whole pixel. With whole-pixel advances every glyph was a whole pixel from the origin, so 0.5 and 1 both put it on the same pixel (halves round up). Now a glyph is at the origin plus a fraction, and `0.5 + fraction` and `1 + fraction` round to different pixels for some glyphs: in the test the first *i*, the *s*, the second *l* and the *e* (four of the nine letters) stand one column to the left of where they stand in the reference, and the other five are in the same columns; in the reference itself some letters are a column away from where the old build put them. The test checks the property that this change gives up, that a half pixel more or less in a run's origin cannot be seen; it is the same cause as the 14 above, and it is the test of the cause. |

Each of the 15 now has an expectation file that says `expected: FAIL` (for `unit-cycles.html`, for the three subtests): 14 in `tests/wpt/meta` and `pixel-snapping-glyphs.html.ini` in `tests/wpt/mozilla/meta/css`; the tests themselves are untouched.

### The rest of the suite

The first version of this pull request ran `css` only. The review found one more test in Servo's own directory and asked for the rest of the directories that hold reference tests or measure text. All of them were run with the same two kept binaries, one run each (`./mach test-wpt --processes 8`), and compared with `wpt_diff.py`:

| Run by | What | Tests in both builds | Pass completely, before and after | Differ |
| --- | --- | --- | --- | --- |
| the review | `/_mozilla/` (Servo's own tests) | 1,255 | not recorded | 1: `pixel-snapping-glyphs.html`, pass to fail ten of ten, in the table above |
| the review | `mathml`, `svg`, `html/rendering`, `html/semantics/forms` | 3,532 | not recorded | 2, both noise (`show-picker-does-not-focus` and `multiple-pickers-crash`, both fail to pass; one gave `ERROR` in 1 of 10 runs before and 2 of 10 after, the other passed ten of ten with both) |
| here, slice C1 | `html/semantics` except `forms` | 2,469 | 1,688 and 1,688 | 3 |
| here, slice C2 | the rest of `html` except `rendering` (`canvas`, `dom`, `editing`, `browsers`, `syntax` and the others) | 7,297 | 4,496 and 4,495 | 9 |
| here, slice D1 | `webvtt`, `html-ruby-extensions`, `infrastructure`, `png`, `jpegxl`, `forced-colors-mode`, `scroll-animations`, `quirks`, `compat`, `shadow-dom`, `selection`, `density-size-correction`, `web-animations`, `animation-worklet` (every directory outside `css`, `html` and `svg` that holds reference tests, and the text ones among them) | 2,122 | 764 and 764 | 0 |
| here, slice D2 | `fetch`, `content-security-policy`, `fullscreen`, `dom`, `content-dpr`, `encoding`, `custom-elements`, `xml`, `resize-observer`, `webgl`, `focus`, `editing`, `avif`, `acid`, `trusted-types`, `tools`, `intersection-observer`, `pointerevents`, `uievents`, `visual-viewport`, `scroll-to-text-fragment`, `largest-contentful-paint`, `layout-instability`, `input-events`, `inert`, `element-timing`, `touch-events`, `contenteditable`, `fonts` (the other directories with reference tests, and those whose tests measure text with `getBoundingClientRect`, `offsetWidth` and the like) | 6,672 | 4,486 and 4,484 | 9 |

The four slices of this run: 18,560 tests, 11,434 passing completely before and 11,431 after. The 21 differing tests ([`wpt-other-differences.tsv`](wpt-other-differences.tsv)) were run ten times with each build, and the six that crashed in some runs twenty times, the after build first, and one of them forty times ([`wpt-other-repeats.txt`](wpt-other-repeats.txt)). **None of them goes from pass to fail ten of ten, and none is a reference test.** What they are:

- **Tests of timing and of other things than text, which change from run to run with both builds:** `NodeList-static-length-getter-tampered-1` and `-2`, `redirect-keepalive`, `stale-while-revalidate/stale-image` and `stale-script`, `service-worker-src-child-fallback` and `-self-fallback` (ten of ten with both), `trailing-linebreak-of-inline-editing-host` (the same ten of ten with both), `history/the-history-interface/001`, `animated-opacity`.
- **`html/canvas/element/text/2d.text.draw.fill.maxWidth.fontface.html`,** the one test among them about the width of text, differed once in the sweep (an `OK` before and a crash after) and passes ten of ten with both builds.
- **Tests that open windows or go fullscreen, which sometimes lose the browser** ("Browser not responding", from the web driver) with both builds, in the sweep or in the repeats: `BarProp.window.html`, `execution-timing/077.html`, `fullscreen-behavior.tentative.html`, `resource-popup.https.html`, `about-blank-popup-navigated-by-non-opener.window.html`, `iframe_sandbox_popups_nonescaping-3.html`, `session-storage.tentative.https.window.html`, `window-open-multi-global.html`, `length-attribute.window.html`. Counting the crashes over the 21 tests, apart from `trailing-linebreak-of-inline-editing-host?linebreak=br`, which crashes ten of ten with both: 4 before and 13 after (the ten-run set: 1 and 7; the twenty-run set: 3 and 6), so the after build lost the browser more often. A focused run of `BarProp.window.html`, which had crashed in 5 of 30 runs of the after build and 0 of 30 of the before build, gave 0 of 40 with both builds. Not one of these tests draws text that is compared, and the cause was not found; this is the one result of the measurement that is not explained, and it is recorded as such.

So **no reference test outside `css` changes, but `pixel-snapping-glyphs.html` in `/_mozilla/`.**

### What was not run

Directories with neither reference tests nor a test that measures the width of text were not run: about eighty directories of the suite (`accelerometer`, `webaudio`, `webrtc`, `IndexedDB`, `streams`, `wasm`, `service-workers`, `workers`, `xhr`, `url`, `webgpu`, `webxr` and the like). Also not run, though a file or two of each measures a width: `conformance-checkers` (pages for a validity checker, not run as tests by Servo), `permissions-policy`, `event-timing`, `webdriver` and the support directories `common` and `resources`. A reference test in one of those would be a change of the same kind as the 15 above; none was found by looking for reference files (`rel="match"`) and for the calls that measure text.

## What was not measured

- **Other platforms.** Android and OpenHarmony already ask for no hinting and so already return exact advances (the plan says so; not measured). Windows and macOS do not use this backend.
- **Fonts other than the DejaVu fonts, the Open Sans subset and the test fonts of bitmaps.** On the 26 sites the text is in the machine's fonts, mostly DejaVu.
- **Speed.** No timing was made.
- **How glyphs are placed.** WebRender's placing of glyphs at fractions of a pixel was not changed. The page shows the letters of the 10 px line at fractions of a pixel (the spacing differs from letter to letter by less than a pixel), which is why the exact advances show.
- **Noise beyond what was run.** Each build ran once over the 36,212 test ids and ten times over the 25 that differed; a test that fails one run in a hundred, and failed in neither, is not in the list.

## Recommendation

Keep exact advances (this pull request). The text looks at least as good everywhere it was looked at, and better in the monospaced face; the layout follows the font; the 15 tests that move all move because a fractional width exposes a place where a test and its reference put the same text at origins a fraction of a pixel apart, and each has an expectation of its own. No other reference test of the suite changes (the directories that were run are named above).

**Does failing `pixel-snapping-glyphs.html`, a test about glyph snapping, change that?** The recommendation stays, on this reasoning: the test asks that a run's origin a half pixel off be invisible, and that holds only while every glyph sits a whole pixel from the origin, so it is a test of whole-pixel advances rather than of snapping as such; with exact advances a glyph can land a pixel to either side of where a neighbouring run puts it, which is the cost the other 14 show too, and on 26 real sites and the test page that cost has not shown as worse text. If the team wants text at a fractional origin to look the same as at a whole one, the way to it is in WebRender's placing of glyphs (to snap the origin of a run, or to place glyphs at fractions of a pixel), a change to the engine's drawing that this pull request does not make and that was not measured. The change in the backend is the removal of one function and its call, in `components/fonts/platform/skrifa/font.rs`; undoing it is putting them back, and the 15 expectation files with it.

## How to repeat it

From the root of the checkout of this pull request, with the before build made from `dev` and the after build from the checkout, the servoshell of each kept somewhere safe as in [the baseline](../baseline/README.md):

```sh
# the page of section 5, with each build (PRECK_SERVOSHELL names the one that draws)
PRECK_SERVOSHELL=before/target/debug/servoshell preck/fonts-check/render-text-page.py text-before.png
PRECK_SERVOSHELL=after/target/debug/servoshell  preck/fonts-check/render-text-page.py text-after.png
python3 preck/fonts-check/compare-pages.py text-before.png text-after.png diff.png
python3 docs/design/fonts-skrifa/advances/line-widths.py text-before.png text-after.png

# the sites: every seventh of the 200, three loads each; then the comparison
docs/design/fonts-skrifa/advances/compare-sites.py load out docs/measurements/compatibility-target-sites.csv 1-200/7 \
    before=before/target/debug/servoshell after=after/target/debug/servoshell before2=before/target/debug/servoshell
docs/design/fonts-skrifa/advances/compare-sites.py diff out before before2 before after before2 after

# the tests, as in ../baseline/README.md, and the comparison of two runs
./mach test-wpt --processes 8 --binary before/target/debug/servoshell --log-raw before.log css
./mach test-wpt --processes 8 --binary after/target/debug/servoshell --log-raw after.log css
python3 docs/design/shaping-harfrust/measure/wpt_diff.py --a before before.log --b after after.log
# Servo's own tests (the path is /_mozilla/; a path under tests/wpt/mozilla selects nothing) and the other directories
./mach test-wpt --processes 8 --binary after/target/debug/servoshell --log-raw after-m.log /_mozilla/
./mach test-wpt --processes 8 --binary after/target/debug/servoshell --log-raw after-d2.log tests/wpt/tests/fetch tests/wpt/tests/editing  # and so on, as in the table
./mach test-wpt --repeat 10 --binary after/target/debug/servoshell css/css-transforms/transform-input-002.html
```

## Files

| File | What it is |
| --- | --- |
| [`compare-sites.py`](compare-sites.py) | Loads sites with several builds and compares the screenshots |
| [`line-widths.py`](line-widths.py) | Where each line of the text page begins and ends, in two screenshots |
| [`text-page-compare.txt`](text-page-compare.txt), [`text-line-widths.txt`](text-line-widths.txt) | The page of section 5, before and after |
| [`sites.txt`](sites.txt) | The sites, site by site |
| [`wpt-css-before.tsv`](wpt-css-before.tsv), [`wpt-css-after.tsv`](wpt-css-after.tsv), [`wpt-css-differences.tsv`](wpt-css-differences.tsv), [`wpt-repeats.txt`](wpt-repeats.txt) | The tests: one line per directory, the 25 that differed, and their ten repeats |
| [`wpt-other-differences.tsv`](wpt-other-differences.tsv), [`wpt-other-repeats.txt`](wpt-other-repeats.txt) | The tests outside `css` (all but the directories of the review's runs): the ones that differed in one run each, and their repeats |
| [`pixel-snapping-glyphs.txt`](pixel-snapping-glyphs.txt) | `/_mozilla/css/pixel-snapping-glyphs.html` and its reference, before and after |
