<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The Skrifa rasteriser in WebRender: parity, and what it measured

- **Date:** 11 December 2026
- **Issue:** [#106](https://github.com/Preckster/project-sisu/issues/106), second of two pull requests
- **Builds on:** [the plan for replacing FreeType with Skrifa](../../fonts-skrifa.md), step 4 and section 5, and [the text web platform tests of step 3](../baseline/README.md), whose selection, counting and scripts this directory reuses

This directory holds what the second pull request of step 4 measured: the browser with WebRender's glyph rasteriser drawing with Skrifa and `vello_cpu` (the feature `fontations` of `webrender`, on), against the browser with FreeType drawing. The first pull request put Servo's rasteriser into our carried WebRender, off. This one adds what it lacked to match FreeType (three topics in `Preckster/webrender`, and an edit of its `PRECK.md`), turns it on, and measures.

**In short.** On the page of section 5, 68,369 of its 512,000 pixels differ from FreeType's, by at most 59 of 255 in a channel, with 99.2% of FreeType's ink and 99.4% of its colour fringing. The rasteriser as the first pull request left it differed in 61,076 pixels, by up to 255, with no fringing at all. On the second page, of bitmap glyphs, 13,159 pixels differ; the one place that differs by more than 60 is synthetic bold on colour emoji, where FreeType moves the glyph up and the new rasteriser does not (below). In the text web platform tests (two full runs, and a rerun of one slice on the final tree) no test fails with the new rasteriser that does not also fail, in some run, with FreeType. **The recommendation is to ship on our branch**; the reasons and what is not measured are at the end.

## What was measured

Two debug builds of servoshell on the tree of the second pull request (`dev` at `a37f3ab5`, the merge of the first), made one after the other in the team's build container, differing only in the word `"fontations"` in the features of the `webrender` line of the root `Cargo.toml`. `Preckster/webrender` is at `7b71dadd7d86b71679df035be6dedb2f79c84a09` in both.

| Build | servoshell SHA-256 |
| --- | --- |
| FreeType draws (`features = ["serde"]`) | `abb691f4672270dd4163a7babfe2edbfd84573d484ae4bf7d7baa1adf0c72d2e` |
| The Skrifa rasteriser draws (`features = ["serde", "fontations"]`) | `e230630b6b0d51e2188fcf4dca09532a9e27f678da056835231a98a4daa96447` |

The Skrifa build contains the path `fontations/font.rs`; the FreeType build does not. The two pages are those of `preck/fonts-check/pages` (`text.html`, from step 0, and `bitmaps.html`, new here), rendered by `preck/fonts-check/render-text-page.py` and compared by `preck-fonts-check diff` (how many pixels differ, and by how much) and `preck/fonts-check/compare-pages.py` (which says where, and what kind of difference it is: the ink of each line, and the colour fringing).

| Page | FreeType, SHA-256 | Skrifa rasteriser, SHA-256 |
| --- | --- | --- |
| `text.html` | `229dae80f8a38a3b5bda8021a60328b12cd38f417e2d528a47effe54c94a243b` (220,160 bytes, the same file as before step 4) | `ef44748e325318438f5ae917ab872d366f374bd77386979f212ead540fd649eb` (233,506 bytes) |
| `bitmaps.html` | `ebf9261d60434fcdf5c536d4fa25e3abcc5c2b82f8a110b36f81d8b92b02414d` | `112abfd6dda30dd04194b0921868d341085566f035ba587cc1288ca382194ec5` |

The same pixels came out of a first build and measurement made on the first pull request's tree, so the rebase on `dev` changed nothing here.

## The page of section 5

`preck-fonts-check diff`: **68,369 of 512,000 pixels differ; the largest difference in a channel is 59; the sum of the differences is 950,664** (0.62 of 255 per channel, on average, over the page). Line by line (`compare-pages.py`; "ink" is the sum of how dark the pixels are, "fringing" the sum of |red − blue|, which is what subpixel rendering gives and grey scale does not):

| Line | Rows | Pixels that differ | Ink, FreeType | Ink, Skrifa | Ratio | Fringing, FreeType | Fringing, Skrifa |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 10–20 | 2,130 | 770 | 765 | 0.995 | 620 | 600 |
| 2 | 28–41 | 2,726 | 1,077 | 1,073 | 0.997 | 809 | 788 |
| 3 | 51–66 | 3,502 | 1,622 | 1,602 | 0.988 | 1,007 | 998 |
| 4 | 78–102 | 4,412 | 2,515 | 2,497 | 0.993 | 1,125 | 1,139 |
| 5 | 119–166 | 7,235 | 7,396 | 7,382 | 0.998 | 1,751 | 1,775 |
| 6 | 179–194 | 3,867 | 2,217 | 2,200 | 0.993 | 1,052 | 1,046 |
| 7 | 202–220 | 4,988 | 2,329 | 2,304 | 0.989 | 1,434 | 1,418 |
| 8 | 230–247 | 3,976 | 1,771 | 1,747 | 0.986 | 1,137 | 1,119 |
| 9 | 257–272 | 3,674 | 1,733 | 1,713 | 0.989 | 1,093 | 1,076 |
| 10 | 281–299 | 5,340 | 2,498 | 2,485 | 0.995 | 1,473 | 1,462 |
| 11 | 310–334 | 3,559 | 2,456 | 2,438 | 0.993 | 899 | 911 |
| 12 | 346–370 | 3,825 | 2,687 | 2,668 | 0.993 | 961 | 973 |
| 13 | 381–395 | 1,669 | 749 | 740 | 0.989 | 487 | 479 |
| 14 | 408–423 | 2,816 | 1,364 | 1,350 | 0.989 | 811 | 803 |
| 15 | 434–449 | 2,796 | 1,346 | 1,331 | 0.990 | 805 | 796 |
| 16 | 460–475 | 2,516 | 1,155 | 1,143 | 0.989 | 712 | 704 |
| 17 | 480–495 | 2,473 | 1,128 | 1,112 | 0.986 | 701 | 695 |
| 18 | 500–515 | 2,629 | 1,182 | 1,170 | 0.989 | 767 | 759 |
| 19 | 520–535 | 2,665 | 1,195 | 1,179 | 0.987 | 780 | 773 |
| 20 | 540–555 | 1,571 | 710 | 699 | 0.985 | 456 | 452 |
| All | | 68,369 | 37,900 | 37,600 | 0.992 | 18,879 | 18,765 |

The same words are on the same lines (the layout does not depend on the rasteriser, and the lines break where they did). Every line has between 98.5% and 99.8% of FreeType's ink: the new rasteriser draws very slightly lighter everywhere, with none of the lines far off. The fringing is the same to within 2%, so the subpixel rendering is the same kind, in the same order of the channels. The differences are small and spread over the edges of the glyphs: no line has more than 7,235 pixels different, and none differs by more than 59.

Where this came from, in the order it was worked out (all on this page):

| State | Pixels that differ | Largest difference | Sum of the differences |
| --- | --- | --- | --- |
| Servo's rasteriser as the first pull request left it (grey scale, no fringing) | 61,076 | 255 | about 7.58 million |
| With subpixel rendering (`fontations-lcd`) and bold, and the font's own hinting still chosen by Skrifa's fallback rule | not recorded | 255 | about 3.93 million |
| With light hinting by the automatic hinter (`fontations-light-hinting`): this pull request | 68,369 | 59 | 950,664 |

(The first row is the screenshot of the first pull request; the second was read from the log of a build in between and is not kept. Both are for the story, not for the comparison.) The number of pixels that differ went **up** while the sum of the differences went down by a factor of eight, so the count alone is a poor measure of how close the two are; it is why the sum and the largest difference are given too.

What the hinting needed: FreeType hints with its automatic hinter whenever the target is light, whatever instructions the font has. Skrifa's fallback rule, which the branch used, picks the font's instructions when it has them. For DejaVu at 24 px that moved the x-height by a pixel, which was most of the differences left after the subpixel rendering. `fontations-light-hinting` makes the rasteriser choose the automatic hinter for TrueType outlines, as FreeType does.

## The page of bitmap glyphs

`bitmaps.html` uses the three fonts of `components/fonts/tests/support/bitmap-strikes` as web fonts (colour emoji, a `CBDT` font with four strikes, an `sbix` font with four strikes), at sizes below, at and above their strikes, under a scale and a rotation, and in synthetic bold. **Only one of the three loads**: the browser's web font reader does not accept the two `CBDT` fonts (the title of the page says which: `Bitmap glyphs: 1 of 3 font families loaded (not loaded: Check CBDT, Check Emoji)`; the same with both builds; why was not looked into). So the line of the `CBDT` test font is drawn with a serif fallback face and not with strikes, and the colour emoji come from the system's own emoji font (Noto Color Emoji, which the build container has; it is a `CBDT` font too). The page therefore tests `sbix` strikes (the test font) and `CBDT` strikes (the system's), both through the real browser; it does not test the four-strike `CBDT` font at all (`cargo test -p preck-fonts-check` still does, for the font reader).

`preck-fonts-check diff`: **13,159 of 512,000 pixels differ; the largest difference is 251; the sum is 282,450.** Ink 37,617 against FreeType's 37,654 (0.999), fringing 24,400 against 24,357. Of those pixels, 407 differ by more than 60, and all 407 are in one place: the colour emoji of the fourth line of the page (emoji at 32 px, turned, scaled and bold), in the bold group. Everything else, which includes the emoji at 12, 16, 24, 48 and 109 pixels, the `sbix` glyphs at seven sizes, and the emoji under a scale of 1.5 and a rotation of 12 degrees, differs by less than that.

The difference in bold, from FreeType's source (`ftsynth.c` and `ftbitmap.c` of `freetype-sys` 0.23.0, which is what WebRender links): WebRender calls `FT_GlyphSlot_Embolden` for a bitmap glyph. For a colour bitmap (`BGRA`) `FT_Bitmap_Embolden` does nothing ("We don't embolden color glyphs"), but the function still raises the glyph's top by `y_ppem × 0x0AAA / 1024`, rounded down to whole pixels of the strike, which is 4 pixels at the emoji's 109-pixel strike (about 1.2 pixels at 32 px after scaling) and 0 at the strikes of the `sbix` test font. The Skrifa rasteriser does not move it. This is the only difference of the two on this page that is large. It was **not copied**: it is a side effect of FreeType's code for a case that it chose not to draw, not something a page asks for, and the glyph is drawn as the font draws it, where FreeType's is a little high. **Not covered:** monochrome bitmap glyphs (`EBDT`) in synthetic bold, which FreeType widens by `y_ppem / 24` pixels and which the test fonts do not have.

## The web platform tests

The seven directories of [the baseline](../baseline/README.md) (4,847 tests in the default selection; 5,127 with `css/css-inline` as named on the command line), run as there with the Skrifa rasteriser on, twice, on the tree of the first pull request with the revision and the feature of the second (`wpt-raster-run1.tsv`, `wpt-raster-run2.tsv`), and slice B once more on the tree of the second pull request.

The totals of the 4,847 tests of the default selection (the rows `TOTAL` of the `.tsv` files; the tests of step 3 are those of `../baseline/`, which had FreeType draw in all of them):

| | Tests that pass completely | Subtests that pass | Time out | Crash |
| --- | --- | --- | --- | --- |
| Step 3, FreeType as the font backend (fall-back), run 1 | 3,013 | 11,231 | 6 | 1 |
| Step 3, Skrifa as the font backend (default), run 1 | 3,011 | 11,230 | 6 | 2 |
| Step 3, the same, run 2 | 3,013 | 11,231 | 6 | 1 |
| **Skrifa rasteriser, run 1** | 3,013 | 11,231 | 6 | 1 |
| **Skrifa rasteriser, run 2** | 3,012 | 11,230 | 6 | 1 |

[`wpt_diff.py`](../../shaping-harfrust/measure/wpt_diff.py), over all 5,127 ids that were run (the 4,847 and 280 more in `css/css-inline`):

| Compared | Tests that differ |
| --- | --- |
| Step 3's fall-back run 1 with the rasteriser's run 1 | **0** |
| Step 3's default run 2 with the rasteriser's run 2 | 3: `css/css-inline/text-box-trim/text-box-trim-initial-letter-start-001.html` and `css/css-text-decor/text-underline-position-from-font-variable.html` (both `PASS` before, `FAIL` now), and the subtest `.test 3` of `css/css-text/overflow-wrap/overflow-wrap-break-word-nowrap-span-001.html` (the same three as between the rasteriser's own two runs) |
| Slice B once more, on the tree of the second pull request, with the rasteriser's run 1 and with step 3's fall-back run 1 and default run 2 | 1: `css/css-fonts/font-feature-settings-descriptor-01.html`, `FAIL` now and `PASS` in those; the baseline found it to follow the run and not the backend (`FAIL` in run 1 of both backends there, `PASS` in run 2 of both) |

**The three tests of run 2 are noise**, as the baseline found for its three: each was run ten times in one `./mach test-wpt --repeat 10` with each build ([`wpt-raster-repeats.txt`](wpt-raster-repeats.txt)). `text-box-trim-initial-letter-start-001.html` passed 7 of 10 with the rasteriser and 8 of 10 with FreeType; `text-underline-position-from-font-variable.html` passed 4 of 10 and 6 of 10; in the third, `.test 1` and `.test 2` fail 10 of 10 with both builds, as they do in the baseline's runs, and `.test 3` did not fail in either set of ten. So no test has been seen to fail with the new rasteriser that does not also fail, in some run, with FreeType. **Not shown:** that the chances of failing are the same for both; ten runs cannot tell one in ten from none.

The tests are reference tests that compare two pages drawn by the same rasteriser, so they say little about how a glyph looks (that is the job of the two pages above), and a lot about what could break: a glyph that is not drawn, a size that is wrong, a layout that moves.

## What was not measured

- **Speed.** The builds are debug builds, where the rasteriser's inner loops (three times the resolution along the stripes, with `vello_cpu`) are not representative. A release build on the pages of the browser's own speed tests is the way to find out; it was not done.
- **Platforms.** The rasteriser is used on Linux (not OpenHarmony) only; Android, OpenHarmony, FreeBSD, macOS and Windows are as they were. Nothing here was built for them.
- **Fonts other than DejaVu and the test fonts:** CFF outlines (hinted by their own engine in both), variable fonts (the rasteriser applies the variations of the instance, as before; the page does not use one) and fonts with `EBDT` bitmaps.
- **A screen with another subpixel order or a vertical one:** the code takes `SUBPIXEL_BGR` and `LCD_VERTICAL`, and nothing here draws them.

## Recommendation: ship on our branch

For: the new rasteriser is at the measured parity above; it passes the text web platform tests as FreeType does, apart from tests that move by themselves; its code is one file in `Preckster/webrender` (`wr_glyph_rasterizer/src/platform/fontations/font.rs`, 1,094 lines, of which the three parity topics added 232 and removed 25 of Servo's), and the first pull request showed that bringing it to Skrifa 0.49 and `vello_cpu` 0.2 needed no change of its calls. The branch is ours, pinned by a full revision, so it cannot vanish, and turning it off again is one word (`"fontations"` in the features of the `webrender` line of the root `Cargo.toml`), which makes the decision cheap to undo. Waiting has no date: Servo's branch has not moved since 6 August 2026, and the tracking issue shows no date.

Against: every WebRender release we move to needs the topics of `PRECK.md` applied again to a new branch (WebRender 0.71 has been out since 16 November 2026; it was not looked at); if Servo merges a different rasteriser, ours is dropped and the parity work is lost; and the speed of the rasteriser in a release build is not known. None of those is a reason to wait: the first was small this time (three small changes in the first pull request, one file in the second), the second loses only the parity work and leaves FreeType a word away, and the third can be measured after the merge.

## How to repeat it

From the root of a checkout of the second pull request, with the debug builds made as above (the Skrifa one with `"fontations"` in the `webrender` line of the root `Cargo.toml`, the FreeType one without) and `PRECK_SERVOSHELL` naming the binary of each:

```sh
cargo build -p preck-headless -p preck-fonts-check

# the pages, with each build
preck/fonts-check/render-text-page.py text-skrifa.png
preck/fonts-check/render-text-page.py --page bitmaps bitmaps-skrifa.png
# (the same with the FreeType build, to text-freetype.png and bitmaps-freetype.png)

# how many pixels differ, and by how much; then where, and of what kind
target/debug/preck-fonts-check diff text-freetype.png text-skrifa.png
python3 preck/fonts-check/compare-pages.py text-freetype.png text-skrifa.png difference.png

# the web platform tests, as in ../baseline/README.md
./mach test-wpt --processes 8 --binary target/debug/servoshell --log-raw A.log \
    css/css-text css/css-text-decor css/css-font-loading css/WOFF2 css/css-inline
./mach test-wpt --processes 8 --binary target/debug/servoshell --log-raw B.log \
    css/css-fonts css/css-writing-modes
python3 docs/design/shaping-harfrust/measure/wpt_diff.py --a freetype ft-A.log ft-B.log --b skrifa A.log B.log
```

`render-text-page.py` exits with 1 for the bitmaps page if its title is not the one in the script (the two `CBDT` fonts not loaded and the `sbix` font loaded); the screenshot is written either way.

## Files

| File | What it is |
| --- | --- |
| [`wpt-raster-run1.tsv`](wpt-raster-run1.tsv), [`wpt-raster-run2.tsv`](wpt-raster-run2.tsv) | The two runs, one line per directory, as in the baseline |
| [`wpt-raster-repeats.txt`](wpt-raster-repeats.txt) | The three tests that moved, ten runs of each with each build |
