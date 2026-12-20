<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# HarfRust against HarfBuzz on the Web Platform Tests and the target sites

- **Date:** 10 December 2026
- **Issue:** [#67](https://github.com/Preckster/project-sisu/issues/67)
- **Plan:** [`docs/design/shaping-harfrust.md`](../shaping-harfrust.md), section 5, step 1
- **Scripts:** [`measure/`](measure/), next to this document

Servo shapes text with HarfRust by default, and kept HarfBuzz as an opt-in back end (`--features harfbuzz`) so that the two could be compared. This document is that comparison, made before HarfBuzz was taken out of the tree (issue #70, 11 December 2026; the commands in it that name `--features harfbuzz` or `fonts_shaping_backend=harfbuzz` or `compare` need a commit before that). Nothing in Servo's files was changed to make it.

## Result

| Acceptance criterion of #67 | Result |
| --- | --- |
| No web platform test that passes with HarfBuzz fails with HarfRust, or each one is listed and explained | **Met.** 4,216 test ids in the five directories: 2,465 pass completely under each back end. None passes under one and fails under the other. One subtest differed in one run (a pass under HarfRust, a fail under HarfBuzz); in ten more runs of that test it passed under both ([3.3](#33-the-one-test-that-differed)). |
| Every `compare` difference on the target sites is explained | **Met.** 3 of the 200 sites have any (`yandex.ru`, `dzen.ru`, `mail.ru`), 124 blocks in all. In every block, only glyph advances differ, and only those of the space glyph and of the no-break space glyph, and HarfBuzz's is always the smaller. The cause is HarfBuzz 8.4.0 against HarfBuzz 15.2.0, not HarfRust: HarfBuzz 15.2.0, built from its release, gives HarfRust's answer ([4.3](#43-the-three-sites-with-differences)). 115 of the 124 blocks were reproduced outside Servo, with the fonts the pages serve; the other 9 are printouts that two threads mixed together. |
| The commands and run times are in the document | [2](#2-what-was-run-and-how-long-it-took), [3](#3-the-web-platform-tests) and [4](#4-the-target-sites) |
| No Servo file changes | Met. The pull request adds files under `docs/design/shaping-harfrust/` and one line to the plan. |

Besides what the plan asked for, running `compare` over the tests found two more differences, both small and both in extreme cases ([3.4](#34-the-two-differences-that-compare-found-in-the-tests)); and the work found limits of the method that matter for the next steps ([6](#6-what-this-does-not-show)).

**Pass condition of step 1.** "No WPT test that passes with HarfBuzz fails with HarfRust, and every `compare` difference is explained": met on both counts.

## 1. What was compared

| | |
| --- | --- |
| Our tree | branch `dev` at `6f13bada86` (the merge of #61), with no change |
| Build | `./mach build --features harfbuzz`: the debug build, with HarfRust 0.15.0 and the HarfBuzz that `harfbuzz-sys` 0.8.0 carries, which is **8.4.0** (the plan, section 6, says how that was found) |
| Choosing the back end | the preference `fonts_shaping_backend`: `harfrust`, `harfbuzz` or `compare` (`compare` shapes every text with both, prints `SHAPING DATA DIFFERENT` and the two results when they differ, and uses HarfRust's result) |
| Where | a Linux machine with no display, one build and one test run at a time |

The reference is old: HarfRust matches HarfBuzz 15.2.0, and 8.4.0 is more than two years older. That is why a difference can be a difference of versions, and why this document builds 15.2.0 to check one ([4.3](#43-the-three-sites-with-differences)).

## 2. What was run, and how long it took

Times are those of the command itself. Every run also spent about a minute copying the checkout to the build machine, and some waited for other jobs; neither is counted.

| Step | Command | Time |
| --- | --- | --- |
| Build | `./mach build --features harfbuzz`, then `./mach build -p preck-headless` | 1 min 41 s (the crates of `fonts`, `servo` and `servoshell`); 29 s to link again after another job had built the tree without the feature |
| Keep the binary | `measure/keep_binary.sh DIR` copies `target/debug/servoshell` out of the shared tree | seconds |
| Web Platform Tests | `measure/wpt_slice.sh DIR BACKEND NAME DIRECTORY…`, which runs `./mach test-wpt --processes 8 --binary DIR/target/debug/servoshell --pref fonts_shaping_backend=BACKEND --log-raw LOG DIRECTORY…` | [3.1](#31-the-run) |
| Target sites | `measure/run_sites.py DIR docs/measurements/compatibility-target-sites.csv FIRST LAST --jobs 4 --modes harfrust,harfbuzz,compare,harfrust2` | [4.1](#41-the-run) |

Two things about the method, which cost time to find.

- **Keep a copy of the binary.** The build machine builds several checkouts in one tree. Any other build in it replaces `target/debug/servoshell` with one that has no HarfBuzz back end, and then `--pref fonts_shaping_backend=harfbuzz` is silently ignored (there is only one back end to choose). The first try of the site run was done that way and showed `compare` doing nothing. `keep_binary.sh` copies the binary, with a link to the `resources` directory next to it; `wpt_slice.sh` refuses to run on a binary that has no `SHAPING DATA DIFFERENT` string in it; the log of each run names the binary it started.
- **`preck-headless` has no option for preferences.** `run_sites.py` therefore starts it with `PRECK_SERVOSHELL` pointing at a two-line script that runs the real servoshell with `--pref fonts_shaping_backend=…` and appends what it prints to a log. No change to `preck-headless` was needed.

## 3. The web platform tests

### 3.1 The run

Five directories, in two slices, each under three back ends: `harfrust`, `harfbuzz` and `compare`.

| Slice | Directories | Tests | `harfrust` | `harfbuzz` | `compare` |
| --- | --- | --- | --- | --- | --- |
| A | `css/css-text` (with `css/css-text/shaping`), `css/css-counter-styles` | 2,363 | 207 s | 210 s | 229 s |
| B | `css/css-fonts`, `css/css-writing-modes` | 1,853 | 150 s | 152 s | 144 s |

Each `./mach test-wpt` run was 8 processes, the debug build. Two things make the counts larger than the default selection's: naming a directory runs the tests in it that `tests/wpt/include.ini` skips, and wptrunner also runs the files in `reference/` directories as tests of their own (each passes on its own, so they count as passes). "Tests" below are the test ids of the logs. The logs are `--log-raw` logs; `measure/wpt_diff.py` compares two of them test by test and subtest by subtest, `measure/wpt_by_directory.py` counts them by directory.

```sh
./mach test-wpt --processes 8 --binary "$BIN" --pref fonts_shaping_backend=harfrust --log-raw wpt-harfrust-A.log css/css-text css/css-counter-styles
./mach test-wpt --processes 8 --binary "$BIN" --pref fonts_shaping_backend=harfbuzz --log-raw wpt-harfbuzz-A.log css/css-text css/css-counter-styles
./mach test-wpt --processes 8 --binary "$BIN" --pref fonts_shaping_backend=harfrust --log-raw wpt-harfrust-B.log css/css-fonts css/css-writing-modes
./mach test-wpt --processes 8 --binary "$BIN" --pref fonts_shaping_backend=harfbuzz --log-raw wpt-harfbuzz-B.log css/css-fonts css/css-writing-modes
python3 docs/design/shaping-harfrust/measure/wpt_diff.py --a harfrust wpt-harfrust-A.log wpt-harfrust-B.log --b harfbuzz wpt-harfbuzz-A.log wpt-harfbuzz-B.log
python3 docs/design/shaping-harfrust/measure/wpt_by_directory.py --a harfrust wpt-harfrust-A.log wpt-harfrust-B.log --b harfbuzz wpt-harfbuzz-A.log wpt-harfbuzz-B.log
```

### 3.2 The results

"Passes completely" is the meaning of the Boa baseline (`docs/design/boa-swap/measure/wpt_summary.py`): the harness status is `PASS` or `OK` and every subtest is `PASS`. It is not compared with `tests/wpt/meta`, so a test that Servo is known to fail counts as a failure here, under both back ends.

```console
$ python3 docs/design/shaping-harfrust/measure/wpt_by_directory.py --a harfrust … --b harfbuzz …
directory               tests  pass_harfrust  pass_harfbuzz  differ
css/css-text/shaping       47        39             39          0
css/css-text             2042      1417           1417          1
css/css-fonts             579       363            363          0
css/css-writing-modes    1274       600            600          0
css/css-counter-styles    274        46             46          0
total                    4216      2465           2465          1
```

`css/css-text/shaping` has 47 ids: the 30 tests that the plan counted, and 17 files in its `reference/` directory. 8 of the 30 fail under both back ends (`shaping-002`, `-003`, `-008`, `-017`, `-018`, `-021`, `-024` and `shaping-arabic-diacritics-002`), which are the 8 that `tests/wpt/meta/css/css-text/shaping/` expects to fail.

### 3.3 The one test that differed

```console
$ python3 docs/design/shaping-harfrust/measure/wpt_diff.py --a harfrust … --b harfbuzz …
test    subtest harfrust        harfbuzz
/css/css-text/overflow-wrap/overflow-wrap-break-word-nowrap-span-001.html   .test 3: the boundaries are not soft wrap opportunities for min-content    PASS    FAIL
tests in both: 4216; pass completely: harfrust 2465, harfbuzz 2465; only in harfrust: 0, only in harfbuzz: 0; tests that differ: 1 (pass completely only in harfrust: 0, only in harfbuzz: 0)
```

That subtest passes under HarfRust and failed once under HarfBuzz. The test uses the Ahem test font and checks layout when the page loads. It was run again ten times under each back end (`--repeat 10`, 56 s and 26 s): subtest 3 passed ten times under each, subtests 1 and 2 failed ten times under each (the expectation file says they fail). So the difference was one run, not the back end. Because only one run was made of each back end, how often this subtest fails by chance is not known.

### 3.4 The two differences that compare found in the tests

The `harfrust` and `harfbuzz` runs compare the results of the tests. `compare` looks at every text that a test shaped, whether or not the test notices. It was run over the two slices as well (229 s and 144 s). It printed 37,255 shaping calls (the "Cumulative timings" lines: 27,690 and 9,565) and `SHAPING DATA DIFFERENT` **twice**. Both tests that were running pass under all three back ends.

1. **A letter with a combining dot above, probably in the Ahem font: 1/60 px.** The text is `i` followed by U+0307 (what `text-transform: lowercase` makes of `İ`). The test that shaped it is not known: the engine's output is not tied to a test, and eight ran at once. The glyphs (75 for the `i`, then glyph 0, the missing-glyph box, for the mark) and the advance of 1,200 units (20 px) are what Ahem gives, which is the font that the text tests use. HarfBuzz gives the mark a vertical offset of 1,035 and HarfRust 1,034, in Servo's units (1/60 of a pixel). Shaped at the same scale (20 px as a 16.16 number) by HarfBuzz built from its release tarballs (`measure/hbtest`), the same text and font give 17.25 px (1,035) in all six versions tried: 8.4.0, 9.0.0, 10.0.0, 12.0.0, 14.0.0 and 15.2.0. So HarfRust differs from HarfBuzz here, and it is not a difference between two HarfBuzz versions. The exact offset is half a font unit (862.5 of 1,000), and HarfRust's is 0.0167 px less; that is consistent with HarfRust rounding the position to whole font units before it scales, but I did not read its code to confirm. The effect is a sixtieth of a pixel on a mark that is a missing glyph: it cannot show on a page.
2. **35,000 combining marks on one letter.** `css/css-fonts/crash-large-grapheme-cluster.html` is a crash test: `'e' + '\u0301'.repeat(35000) + 'X'`. Both back ends return 35,001 glyphs with the same clusters. The vertical offsets of the stacked marks add up, each mark 214 units above the one before it, until the offset no longer fits the 16.16 fixed-point number that the shapers use (±32,768 px). From the 9,200th mark on, HarfRust holds the offset at the limit (−1,966,080 in Servo's units) and HarfBuzz carries on with a number that has wrapped round. 25,800 glyphs differ, in that one offset. Both results are meaningless, marks thousands of pixels away. The test only checks that Servo does not crash, and it does not, under either. This was reproduced outside the test run with `measure/pages/large-cluster.html`, because the printout inside the run was cut off. It was not tried against HarfBuzz 15.2.0, so whether HarfBuzz still wraps is not known.

Neither says that HarfRust is worse: the second is a different way of ending an overflow.

## 4. The target sites

### 4.1 The run

The 200 sites of `docs/measurements/compatibility-target-sites.csv`, loaded over the network from the build machine with `preck-headless load https://SITE/ --window-size 1280x800 --timeout 60`, each in a new engine process with an empty profile, four loads at a time. Each site was loaded **four** times: under `harfrust`, `harfbuzz`, `compare`, and `harfrust2` (HarfRust again, to find out how much a page changes by itself between two loads). The page text goes to `/dev/null`; only the screenshot, the exit code and what the engine printed (the `compare` lines) were kept.

| Batch | Sites | Time |
| --- | --- | --- |
| 1 | 1 to 49 | about 9 minutes (this run was stopped at its time limit; site 50 on were run again) |
| 2 | 50 to 100 | 750 s |
| 3 | 101 to 150 | 986 s |
| 4 | 151 to 200 | 519 s |

Loads were 800 in all. The median load took 6.6 s, the slowest 10 per cent 19.3 s or more, the slowest 69 s. Summed over the loads: `harfrust` 2,708 s, `harfbuzz` 2,481 s, `compare` 2,425 s, `harfrust2` 2,505 s, which says nothing about speed (the pages change, the network varies, four loads shared the machine).

**Loads that failed.** 94 of the 800 failed, and they failed alike under every back end (`harfrust` 23, `harfbuzz` 25, `compare` 21, `harfrust2` 25): 58 timed out taking the screenshot, 28 timed out loading, 8 could not connect. That is the debug build drawing in software: heavy pages do not finish in the time. 166 sites loaded in all four; 15 did not load in any, and 19 loaded in some:

- not loaded in any of the four: `microsoftonline.com`, `mail.ru`, `stripchat.com`, `bet.br`, `aliexpress.com`, `dailymail.co.uk`, `qq.com`, `aol.com`, `flashscore.com`, `premierleague.com`, `timesofindia.indiatimes.com`, `ndtv.com`, `aajtak.in`, `moneycontrol.com`, `bhaskar.com` (`bet.br` and `microsoftonline.com` could not be connected to in any of the four);
- three sites loaded but printed no shaping call at all (`imdb.com`, `stackoverflow.com`, `onlyfans.com`): their screenshots are small (22 to 36 KB) and the page had nothing to shape. I did not look at what they showed.

For the 15 sites that did not load, the `compare` output is still there: the engine shaped what it had before the time ran out. `mail.ru` is one of them and is one of the three with differences.

### 4.2 Screenshots say little; the `compare` lines say what is needed

A screenshot is the wrong instrument for shaping: pages change from one load to the next (clocks, adverts, carousels, cookie banners).

- Of the 167 sites that loaded under `harfrust`, `harfrust2` and `harfbuzz`, **88** have a different screenshot under `harfrust` and `harfbuzz`, and **88** have a different screenshot under `harfrust` and `harfrust2`. HarfRust differs from HarfBuzz about as often as HarfRust from itself.
- 10 sites were stable under HarfRust (two loads, the same picture) and differed under HarfBuzz. They were loaded three more times (twice under `harfbuzz`, once under `harfrust`). For 8 of them a picture taken under HarfBuzz was also taken under HarfRust, which settles it. For the other 2 (`paramountplus.com`, `agoda.com`) no two loads were the same under either back end: the page itself is not stable.
- A pixel comparison (`measure/png_diff.py`) of the same 167 sites agrees. The median number of pixels that differ is 52 for HarfRust against itself and 21 for HarfRust against HarfBuzz; where both pairs differ, the HarfBuzz pair has no more differing pixels than the HarfRust pair in 52 of 78 sites.

So the screenshots show no sign of a shaping difference, and could not show a small one. What `compare` prints does: it checks every text that the page shaped, with both back ends, on the page as it really loaded.

```console
$ python3 docs/design/shaping-harfrust/measure/site_summary.py DIR > sites.tsv
$ python3 docs/design/shaping-harfrust/measure/classify_differences.py DIR/differences.txt
```

### 4.3 The three sites with differences

`compare` printed `SHAPING DATA DIFFERENT` for three sites and for no other: `yandex.ru` (43 blocks), `dzen.ru` (45) and `mail.ru` (36). The other 194 sites that shaped any text printed none. They include pages in Hindi (`jagran.com`, `livehindustan.com`, `hindustantimes.com`), Chinese (`baidu.com`, `bilibili.com`, `weibo.com`), Japanese (`yahoo.co.jp`, `rakuten.co.jp`), Korean (`naver.com`) and Russian (`vk.com`, `ok.ru`); I did not check which script each page showed.

**What the blocks have in common.** `measure/classify_differences.py` and a count of the glyphs in the 120 blocks that can be read show that:

- the glyph ids, the clusters and the offsets are equal in both back ends;
- only the **advance of a space** differs: 448 glyphs, of which 426 are glyph 3 (the space) and 22 are glyph 4 (the no-break space);
- HarfBuzz's advance is the smaller, in all 448. The pairs (HarfBuzz, HarfRust) in Servo's units: 230 against 240 (193 times), 221 against 240 (109), 202 against 240 (49), 164 against 180 (47), 222 against 240 (37), 172 against 180 (8), 163 against 180 (3), 149 against 180 (2). The difference is 8 to 38 units, 0.13 to 0.63 px; the 240 and 180 are the font's own space at two text sizes;
- the text is Russian, in fonts that the three sites serve: **Stella Sans**, a variable font (`yandex.ru`, `dzen.ru` and `mail.ru`), and **VK Sans Display**, five static weights (`mail.ru`).

The other 4 blocks cannot be read: two layout threads printed at the same moment and the lines of two blocks are mixed (`compare` prints a block with many `println!` calls). The two that were read by hand show the same difference (a space of 164 against 180).

**The cause, reproduced outside Servo.**

1. The same difference appears in a page of our own. `measure/pages/stella-default.html` has a few Russian lines in Stella Sans, loaded from the site that serves it. Under `compare` it prints 3 differences; with `font-kerning: none` (`stella-nokern.html`) it prints none; with `lang="ru"` (`stella-lang-ru.html`) and with `font-variation-settings: "wght" 400` (`stella-wght.html`) it prints 3 again. So it is kerning, not language or variation. The same Russian text in DejaVu Sans, DejaVu Serif, Liberation Sans, Liberation Serif, Nimbus Sans, Lato, Noto Sans Mono, Droid Sans Fallback and the generic families, and in the other variable font the sites use (YS Text, from `mail.ru`), printed none (`measure/probe_fonts.sh`, `probe_page.py`).
2. Without Servo, with the font's own units, the same text with HarfBuzz and with HarfRust (`font_probe.rs.txt`, a scratch example of `preck-shaping-check`, not committed): HarfBuzz 8.4.0 and HarfRust 0.15.0 differ in four of eight texts, all at a space, and agree with `-kern`. In `а с а`, HarfBuzz gives the first space an advance of 220 and HarfRust 230 (the font's space advance); the kerned glyph next to it is 493 in both.
3. HarfBuzz built from its release tarballs (`measure/hbtest`, the amalgamated source, `-O1`, nothing installed), the same texts and font:

   | HarfBuzz | space advance in `а с а` | Result |
   | --- | --- | --- |
   | 8.4.0 | 220 | the kerning is applied to the space |
   | 9.0.0 | 220 | as 8.4.0 |
   | 10.0.0 | 230 | no kerning on the space |
   | 12.0.0, 14.0.0 | 230 | as 10.0.0 |
   | **15.2.0** | **230** | **HarfRust's answer** |
   | HarfRust 0.15.0 | 230 | |

   The change is between 9.0.0 and 10.0.0. The NEWS of 10.0.0 has one entry about pair positioning ("Drop an optimization that would cause HarfBuzz not apply pair positioning lookup subtables under certain circumstances…"); I did not read the code, so I cannot say that it is that entry.
4. For the whole set: for each of the 120 readable blocks, `measure/check_blocks.py` shapes the printed text with HarfBuzz 8.4.0 and 15.2.0 in the fonts that the pages serve (not kept in the repository) and asks whether the glyphs where the two versions differ are exactly the glyphs where Servo's `compare` found a difference. **115 of 120 match exactly** (94 in Stella Sans, 21 in VK Sans Display Regular). Also tried, without finding more: Stella Sans at each weight from 100 to 900, its italic, YS Text, and the other four weights of VK Sans Display. The other 5 blocks have 2 or 3 line breaks in their text (the 115 have none or one), which come from other threads' output: they are mixed printouts too, although they could be read. They show the same difference, a space that is smaller in HarfBuzz.

**Verdict: HarfBuzz 8.4.0 against 15.2.0.** HarfBuzz 8.4.0 applies the kerning pairs whose first glyph is a space (a space before `с` or `о`, and others), and HarfBuzz 15.2.0 and HarfRust do not. It is not a bug of HarfRust, and not a bug of Servo's adapter: both back ends get the same advance callback and the same font, and without Servo the libraries give the same answers. If HarfBuzz 15.2.0 is the standard, HarfRust's output is the right one and HarfBuzz 8.4.0's the old one. It follows that **the golden file of `preck-shaping-check`, recorded with 8.4.0, would call this a failure** if a case with such a pair were added ([7](#7-follow-ups)).

### 4.4 Cost, for step 4

`compare` also prints the time each back end spent: the last "Cumulative timings" line of each site, summed over 197 sites, is 2,796 ms for HarfBuzz and 5,177 ms for HarfRust (1.85 times, median 2.68 times per site, 0.62 to 62.6 times). **Do not read this as the speed of HarfRust.** It is a debug build, and the figure is cumulative over a whole page, with the cost of building each font's caches in it. Step 4 has to measure a release build.

## 5. Files

Under [`measure/`](measure/) (MPL 2.0; the Python is formatted and linted with the rest of the repository):

| File | What |
| --- | --- |
| `keep_binary.sh` | builds with both back ends and keeps a copy of `servoshell` |
| `wpt_slice.sh`, `wpt_diff.py`, `wpt_by_directory.py` | the test runs and their comparison |
| `run_sites.py`, `site_summary.py`, `classify_differences.py`, `png_diff.py` | the site runs, the table, the classes of difference, the pixel comparison |
| `probe_fonts.sh`, `probe_page.py`, `probe_variable.py`, `find_fonts.py`, `pages/` | probes: which font a page used, small pages with and without kerning |
| `check_blocks.py`, `hbtest/` | the check of the blocks against HarfBuzz 8.4.0 and 15.2.0 built from release tarballs |
| `font_probe.rs.txt` | the scratch example that shapes a font with both libraries at the font's units; it needs a `fontsan` dev-dependency in `preck/shaping-check`, so it is kept as text |

**Not in the repository.** The screenshots (third-party pages), the page text in the `compare` blocks, the font files, the raw logs. The screenshots of the sites discussed, the table `sites.tsv`, `results.jsonl` (exit codes and times only) and the differences of the tests are kept with the work on issue #67, outside the repository.

## 6. What this does not show

- **Debug build, software drawing, one machine, one day.** 15 sites did not load in any of the four runs and 19 in only some. The 166 that loaded every time were loaded as the build machine's network saw them on 10 December 2026: no login, no cookies.
- **The golden file tests HarfBuzz 8.4.0, and so does Servo's HarfBuzz back end.** "HarfRust matches HarfBuzz" needs a modern HarfBuzz as the reference. This work built 15.2.0 for the three sites and for the two differences found in the tests, not for the whole run.
- **Variations are not tested.** Servo's HarfBuzz shaper gives the variations of a variable font to HarfBuzz (`hb_font_set_variations`, `harfbuzz.rs` line 209); the HarfRust shaper never gives them to HarfRust (`harfrust.rs`; plan, 2.1: `Font::variations()` exists only with the `harfbuzz` feature). On small pages with YS Text at weights 400 and 700 the two back ends agreed with Servo's variations on and off (`measure/probe_variable.py`), and with Stella Sans the one difference of 4.3 was the same either way, so the target sites showed no effect. But a font whose `GPOS` or `GSUB` changes with the variation (device tables, `FeatureVariations`) would be shaped at its default instance by HarfRust. Step 2 should test that.
- **Fonts that break the shaper** (a risk in the plan) were not tried: no malformed fonts were used.
- **Arabic, Hebrew and Indic pages on the sites.** `aajtak.in`, `bhaskar.com`, `ndtv.com`, `timesofindia.indiatimes.com`, `moneycontrol.com` and others did not load, so their `compare` lines say little. The Hindi pages that did load (`jagran.com`, `livehindustan.com`, `hindustantimes.com`) printed no difference. No Arabic or Hebrew site is on the list that I know of. The 21 cases of `preck-shaping-check` and the WPT directories are what covers those scripts, as far as they go.
- **The `compare` back end is not a precise instrument.** It prints a block in many calls, so output from two threads mixes (9 blocks of 124 here); its timing is cumulative; the text of its blocks is page text.

## 7. Follow-ups

These are suggestions for the orchestrator. Nothing here was filed.

1. **Record the golden file again with HarfBuzz 15.2.0** (`measure/hbtest` builds it from the release tarball), and add a case with a kerning pair that has a space first. It needs a font with a free licence that has such a pair; Stella Sans is the sites' font and is not ours to put in the tree.
2. **Step 2 (the adapter test) should cover variable fonts**: a font with a variation store in `GPOS`, shaped at a weight other than the default.
3. **Two small differences of HarfRust from HarfBuzz** ([3.4](#34-the-two-differences-that-compare-found-in-the-tests)): a fallback mark position that is 1/60 px less than HarfBuzz's at a half unit, and an offset that saturates where HarfBuzz's wraps in a 35,000-mark cluster. Neither affects a page. Whether to report them to HarfRust is for the orchestrator; nothing was opened on `harfbuzz/*`.
4. **Step 4 (speed) in a release build**, with the 15 sites that did not load here: with a release build and a longer time limit they may load, and `compare` on them is worth having.
5. **Nothing found here blocks step 5** (removing HarfBuzz from the tree). It leaves `preck-shaping-check` with its own `harfbuzz-sys`.
