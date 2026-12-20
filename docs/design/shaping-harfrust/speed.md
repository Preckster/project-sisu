<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# HarfRust's speed against HarfBuzz

- **Date:** 10 December 2026
- **Issue:** [#69](https://github.com/Preckster/project-sisu/issues/69)
- **Plan:** [`docs/design/shaping-harfrust.md`](../shaping-harfrust.md), section 5, step 4
- **Follows:** [`comparison.md`](comparison.md) (#67), which found that the `compare` timings of a debug build are not the speed of HarfRust, and that step 4 has to measure a release build
- **Scripts and sources:** [`measure/`](measure/), next to this document, and the crate `preck/shaping-check` (the program `preck-shaping-bench`)

Servo shapes text with HarfRust by default and kept HarfBuzz as an opt-in back end. Before HarfBuzz was taken out of the tree (issue #70, 11 December 2026), this document said whether HarfRust is fast enough. The commands below that name `--features harfbuzz` or `fonts_shaping_backend=compare` need a commit before #70; `preck-shaping-bench` is now in `measure/harfbuzz-side/`. No file of Servo's is changed by this work. Two variants of the `compare` back end that explain a figure are kept as patches in `measure/` and are not applied ([3.2](#32-three-ways-of-timing-the-same-thing)).

## Result

| Acceptance criterion of #69 | Result |
| --- | --- |
| HarfRust is no more than 10% slower than HarfBuzz in total on the sample, or the reason is understood and written down | **Met.** Every measure that is fair to both libraries puts HarfRust below the bar against HarfBuzz 8.4.0, the version that is in our tree and that HarfRust would replace, and at 4% above HarfBuzz 15.2.0, the version HarfRust follows. See the table below. The one figure that says otherwise, the "Cumulative timings" of the `compare` back end as it stands (HarfRust 1.75 to 1.90 times slower), is explained in [4](#4-why-compare-as-it-stands-says-18-times): it times HarfBuzz after a warm-up of its own and HarfRust without, and the work of a first use is most of the cost of shaping on a page. |
| Commands and machine are stated so that the run can be repeated | [1](#1-what-was-measured-and-on-what) and [5](#5-repeat-it) |

**The figures, plainly.** HarfRust's time as a fraction of HarfBuzz's (below 1 is faster; the bar is 1.10). Release builds throughout.

| Measure | HarfRust ÷ HarfBuzz 8.4.0 | HarfRust ÷ HarfBuzz 15.2.0 | Where |
| --- | --- | --- | --- |
| Steady state, outside Servo: 21 short texts and 3 paragraphs, 5 passes | **0.72** (0.72 to 0.73 over the passes) | **1.04** (0.99 to 1.07) | [2.2](#22-warm-the-figure-for-the-bar) |
| First use of a font, outside Servo: face, shape plan and one shaping | 1.02 over all 24 texts; **1.72** on the 21 short ones, 0.79 on the paragraphs | 1.05 over all 24; 1.09 on the short ones | [2.3](#23-cold-and-plan-the-first-use-of-a-font) |
| Steady state in Servo, 200 sites, `compare` with both shapers warmed | **0.74** | not possible in Servo | [3.3](#33-the-target-sites) |
| Long page in English, Arabic and Hindi, both warmed | **0.82** | not possible in Servo | [3.4](#34-a-long-page-in-english-arabic-and-hindi) |
| Cold start in Servo, each shaper on its own first call: long page | **0.79** | not possible in Servo | [3.4](#34-a-long-page-in-english-arabic-and-hindi) |
| Cold start in Servo, each shaper on its own first call: 200 sites | **0.86 and 0.95** by the totals (0.92 and 1.00 for a text), two pairs of runs | not possible in Servo | [3.3](#33-the-target-sites) |
| `compare` as it stands, 200 sites, 3 loads of each | 1.75, 1.78, 1.90 (not a fair figure) | not possible in Servo | [3.3](#33-the-target-sites), [4](#4-why-compare-as-it-stands-says-18-times) |

The worst single case is the Arabic paragraph against HarfBuzz 15.2.0: 16% slower. Texts 5% to 16% slower than 15.2.0: six of 24. HarfRust's cost for a first use of a font is higher than HarfBuzz 8.4.0's on short texts (a few microseconds, 3.5 µs a shape plan); on a page it does not show, because HarfBuzz 8.4.0's own first use in Servo is the larger of the two ([4](#4-why-compare-as-it-stands-says-18-times)).

**The 10%.** It is the plan's proposal, and the owner confirms or changes it. The figures above are what to compare it with.

**Should speed also be compared with HarfBuzz 15.2.0, as #67 did for correctness?** Yes, and it matters: HarfBuzz 15.2.0 takes 29% less time than 8.4.0 on the same texts, so "no more than 10% slower than HarfBuzz" is easier to meet against the old version and fairer against the new. It cannot be done inside Servo, where the only HarfBuzz is the 8.4.0 that `harfbuzz-sys` carries; it was done outside, with the same texts, on HarfBuzz built from its release tarball ([2](#2-outside-servo-the-same-texts-in-three-harfbuzz-builds-and-harfrust)). The correctness check of #67 found that 15.2.0's answers are HarfRust's, so 15.2.0 is the one whose speed HarfRust has to match.

## 1. What was measured, and on what

| | |
| --- | --- |
| Our tree | `dev` at `bda538c816`, and the files of this pull request. The pull request is rebased on a later `dev` (`42aab56afb`), which adds a font platform based on Skrifa (`components/fonts/platform/skrifa`); the shapers are unchanged by it, and the figures were not taken again on it (section 6) |
| HarfRust | 0.15.0 (`Cargo.lock`), the version Servo uses |
| HarfBuzz | **8.4.0**, the copy in `harfbuzz-sys` 0.8.0 (what Servo's `--features harfbuzz` back end and `preck-shaping-bench` use); **8.4.0** and **15.2.0** built from the release tarballs ([`measure/hbtest/build_hbbench.sh`](measure/hbtest/build_hbbench.sh)). SHA-256 of the tarballs: 15.2.0 `e2ec49090744383cdbe7df808c1cedaafba06a97be8dc4211fe546ba585f12cb`, 8.4.0 `af4ea73e25ab748c8c063b78c2f88e48833db9b2ac369e29bd115702e789755e` |
| Machine | a Linux virtual machine on an AMD Ryzen 7 5800X host: 8 cores and 12 GB for the machine, Debian 13, kernel 7.0.14, Rust 1.99.1, gcc 14.2.0. One build or measure ran in it at a time; other virtual machines on the host were not controlled. The load average (one minute) at the start of the five benchmark passes was 2.1 to 4.7. |
| Builds | all `--release`. Servoshell: `./mach build --release --features harfbuzz` (7 minutes). The HarfBuzz tarballs: `c++ -std=c++17 -O3 -DNDEBUG -fno-exceptions -fno-rtti -DHAVE_OT -DHAVE_PTHREAD=1` on the amalgamated `harfbuzz.cc`. |
| Not measured | a debug build (#67's comparison used one, and it says nothing about speed), macOS, Windows, Android |

## 2. Outside Servo: the same texts in three HarfBuzz builds and HarfRust

### 2.1 The method

`preck-shaping-bench` (`preck/shaping-check/src/bin/bench.rs`; it needs `--features harfbuzz` and a `--release` build) times HarfRust and the `harfbuzz-sys` HarfBuzz on the same texts. `measure/hbtest/hbbench.c` does the same for a HarfBuzz built from a tarball: same texts, same loop, same output lines. The texts are:

- the 21 short cases of the golden check (`CASES` in `preck/shaping-check/src/lib.rs`: Latin, Arabic, Hebrew and Devanagari, 9 to 28 characters each), and
- three paragraphs of about 2,000 characters in English, Arabic and Hindi, written for this measure (`preck/shaping-check/src/bench.rs`; nothing from a web page), in DejaVu Sans (757 kB) and Noto Sans Devanagari (145 kB), both already in the repository.

Each call does what Servo's adapter does for one text: it makes a buffer, sets the direction, script and language, shapes at a size of 16 px (a 16.16 fixed-point scale), and reads the glyphs and advances. In the **warm** measure the font is made once, and so is HarfRust's shape plan (HarfBuzz keeps its plan with the face). A *sample* is the mean of about 100 ms of calls. A *pass* is 7 samples of every text for each library, one library after the other in each round. The figure of a pass is the median of its 7 samples, and the figure in the tables is the median of the passes. Five passes were made, each as a separate run, in the order: HarfRust and `harfbuzz-sys`, then HarfBuzz 15.2.0, then HarfBuzz 8.4.0. A *total* is the sum of the figures of the texts of a group. The ratio of a total is HarfRust's time over the other's (above 1 is slower), and its spread is the smallest and the largest ratio of a single pass. The glyph counts are equal in all four builds for every text. `measure/bench_summary.py` makes the tables.

What the method leaves out: Servo's callbacks into its own `Font` and caches (section 3 has them), and everything above the shaper.

### 2.2 Warm: the figure for the bar

Nanoseconds for one call (median of 5 passes). "sys" is the HarfBuzz of `harfbuzz-sys`, "tar" the same version built from its tarball. The last two columns are HarfRust's time over HarfBuzz's.

| text | chars | HarfRust | 8.4.0 sys | 8.4.0 tar | 15.2.0 tar | ÷ 8.4.0 sys | ÷ 15.2.0 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| latin-ligatures | 26 | 1,231 | 1,408 | 1,378 | 1,139 | 0.87 | 1.08 |
| latin-ligatures-off | 26 | 953 | 1,342 | 1,316 | 942 | 0.71 | 1.01 |
| latin-kerning | 18 | 671 | 956 | 938 | 680 | 0.70 | 0.99 |
| latin-kerning-off | 18 | 465 | 505 | 500 | 480 | 0.92 | 0.97 |
| latin-fractions | 11 | 347 | 529 | 532 | 410 | 0.66 | 0.85 |
| arabic-greeting | 23 | 1,587 | 1,990 | 1,891 | 1,428 | 0.80 | 1.11 |
| arabic-joining | 9 | 628 | 795 | 778 | 625 | 0.79 | 1.00 |
| arabic-lam-alef | 11 | 1,061 | 1,116 | 1,090 | 954 | 0.95 | 1.11 |
| arabic-lam-alef-ligatures-off | 11 | 675 | 773 | 762 | 668 | 0.87 | 1.01 |
| arabic-marks | 26 | 2,942 | 3,603 | 3,530 | 2,937 | 0.82 | 1.00 |
| arabic-persian | 10 | 696 | 815 | 801 | 695 | 0.85 | 1.00 |
| hebrew-plain | 9 | 366 | 554 | 540 | 423 | 0.66 | 0.87 |
| hebrew-points | 14 | 967 | 1,182 | 1,178 | 1,059 | 0.82 | 0.91 |
| devanagari-hindi | 11 | 2,597 | 2,896 | 2,859 | 2,547 | 0.90 | 1.02 |
| devanagari-conjuncts | 28 | 4,653 | 5,476 | 5,401 | 4,593 | 0.85 | 1.01 |
| devanagari-conjuncts-off | 28 | 4,517 | 5,729 | 5,751 | 4,492 | 0.79 | 1.01 |
| devanagari-reph | 17 | 2,970 | 3,560 | 3,580 | 3,035 | 0.83 | 0.98 |
| devanagari-vowel-signs | 22 | 3,927 | 4,643 | 4,610 | 3,878 | 0.85 | 1.01 |
| devanagari-nukta | 23 | 4,675 | 5,143 | 5,109 | 4,391 | 0.91 | 1.06 |
| devanagari-sanskrit | 19 | 3,404 | 4,164 | 4,128 | 3,461 | 0.82 | 0.98 |
| devanagari-marathi | 12 | 1,583 | 2,557 | 2,527 | 1,677 | 0.62 | 0.94 |
| long-english | 2,114 | 51,735 | 78,373 | 76,371 | 48,838 | 0.66 | 1.06 |
| long-arabic | 2,087 | 128,436 | 179,581 | 168,974 | 110,939 | 0.72 | 1.16 |
| long-hindi | 2,183 | 320,910 | 443,471 | 434,632 | 318,820 | 0.72 | 1.01 |

Totals (one round of the 21 short texts is 41 µs in HarfRust; one round of the three paragraphs is 501 µs):

| group | HarfRust, ns | against 8.4.0 (`harfbuzz-sys`) | against 8.4.0 (tarball) | against 15.2.0 (tarball) |
| --- | ---: | --- | --- | --- |
| 21 short texts | 40,914 | 0.823 (−17.7%; passes 0.817 to 0.830) | 0.832 (−16.8%; 0.821 to 0.836) | **1.010 (+1.0%;** 1.005 to 1.015) |
| 3 paragraphs | 501,081 | 0.714 (−28.6%; 0.713 to 0.723) | 0.737 (−26.3%; 0.722 to 0.744) | **1.047 (+4.7%;** 0.985 to 1.076) |
| all 24 | 541,995 | 0.722 (−27.8%; 0.721 to 0.729) | 0.743 (−25.7%; 0.730 to 0.750) | **1.044 (+4.4%;** 0.986 to 1.071) |

Reading it:

- **Against the HarfBuzz in our tree (8.4.0), HarfRust is faster on every text**, by 5% to 38% (0.62 to 0.95). The two builds of 8.4.0 (`harfbuzz-sys` and the tarball) agree to 3% in total (the tarball is the quicker), so the compiler flags are not what is being measured.
- **Against HarfBuzz 15.2.0, HarfRust is within 1% on the short texts and 4.7% slower on the paragraphs**, and the worst single text is **16% slower** (the Arabic paragraph, 128 µs against 111 µs). Six of the 24 texts are more than 5% slower (`latin-ligatures` 8%, `arabic-greeting` 11%, `arabic-lam-alef` 11%, `devanagari-nukta` 6%, `long-english` 6%, `long-arabic` 16%); four are more than 5% faster (`latin-fractions`, `hebrew-plain`, `hebrew-points`, `devanagari-marathi`).
- **The spread of the 15.2.0 column comes from HarfBuzz, not from HarfRust.** In the third pass HarfBuzz 15.2.0's total was 549.6 µs, against 511 to 527 µs in the other four; HarfRust's totals were 540 to 549 µs in all five (1.6%), and the two builds of 8.4.0 moved by 2% to 4%. That pass gives the −1.4%. Without it the total is +2.6% to +7.1%.
- **HarfBuzz 15.2.0 takes 29% less time than the 8.4.0 tarball** in total (0.712; the 21 short texts 0.82, the paragraphs 0.70; single texts 0.64 to 0.96). Why was not looked into. #67 found one difference between the two versions: 8.4.0 applies kerning to pairs that start with a space, and 15.2.0 does not; that is more work, and may be part of it.

### 2.3 Cold and plan: the first use of a font

The same loop, but each call makes the font as well ("cold": the face, the font, the shape plan and one shaping) or only the shape plan ("plan"). That is what the first text in a font costs, and what each new script, language or set of features in it costs again. Nanoseconds; totals as above (5 passes for cold, 3 for plan).

| | HarfRust, ns | against 8.4.0 (`harfbuzz-sys`) | against 15.2.0 (tarball) |
| --- | ---: | --- | --- |
| cold, 21 short texts | 427,835 (20 µs a text) | 1.719 (**+72%**; passes 1.707 to 1.756) | 1.092 (+9.2%; 1.081 to 1.105) |
| cold, 3 paragraphs | 584,890 | 0.786 (−21%; 0.780 to 0.791) | 1.027 (+2.7%; 1.010 to 1.051) |
| cold, all 24 | 1,012,725 | 1.020 (+2.0%; 1.014 to 1.026) | 1.053 (+5.3%; 1.041 to 1.063) |
| plan only, 21 short texts | 73,262 (3.5 µs a plan) | 1.695 (+70%; 1.662 to 1.702) | 1.556 (+56%; 1.543 to 1.562) |

Against 15.2.0, HarfRust's first use costs 6% to 11% less in Latin, between 6% less and 4% more in Arabic, 11% to 14% less in Hebrew and 17% to 22% more in Devanagari. Against 8.4.0 it costs more, because 8.4.0 is quick to make a face and a plan (a plan for HarfRust is 3.5 µs and for 8.4.0 about 2 µs). The difference is a few microseconds for a plan and 7 to 37 µs for a first text in a font, on fonts of 0.1 to 0.8 MB. Web fonts are larger, and the in-Servo measures of section 3 are the ones that have them.

## 3. Inside Servo

### 3.1 What `compare` times, and what it leaves out

The `compare` back end (`components/fonts/shapers/compare.rs`) shapes every text with both libraries through Servo's own adapters, so the callbacks into `Font` and its caches are in both. For each text it:

1. shapes it with HarfBuzz once, without timing ("to warm the glyph cache"),
2. times HarfBuzz shaping the same text again,
3. times HarfRust shaping it, once,

adds the times up in two global counters, and prints them after each text ("Cumulative timings"). The largest figures in the log of a page are that page's totals; `measure/site_speed.py` takes them.

So HarfBuzz is timed on its second call for the text, right after the first, with its code, its data and Servo's caches (glyph indices, glyph advances, font tables) all warm. HarfRust is timed on its first call: Servo's caches are warm (HarfBuzz filled them), but its own code and data are as the layout code left them, and everything that it does the first time it sees a font or a text is counted. The two columns of "Cumulative timings" are therefore not measured under the same conditions.

### 3.2 Three ways of timing the same thing

All use the same release build of servoshell with `--features harfbuzz`, and load the same pages with `--pref fonts_shaping_backend=compare`.

| Variant | What it does | Source |
| --- | --- | --- |
| **as it stands** | HarfBuzz untimed, HarfBuzz timed, HarfRust timed. | the tree |
| **both warm** | HarfBuzz and HarfRust each shape the text once untimed, then both are timed. The steady state: what a text costs when the engine has met the font and the text before. | [`measure/compare-warm.patch`](measure/compare-warm.patch) (2 lines) |
| **solo** | No warm-up for either. In a run with `COMPARE_RUST_FIRST` set HarfRust goes first and its time is the one to read; in a run without it HarfBuzz goes first and its time is the one to read. The shaper that goes first meets the engine as a back end on its own would: Servo's caches empty, its own first use, the processor's caches cold. Needs two runs, so two loads of the same page. | [`measure/compare-first.patch`](measure/compare-first.patch) |

The patches change `compare.rs`, which is Servo's file, so they are not applied to the tree; they are kept so that the figures can be repeated (`git apply` one, build, run the same commands, `git checkout` the file).

### 3.3 The target sites

The 200 sites of `docs/measurements/compatibility-target-sites.csv`, loaded over the network from the machine with `preck-headless load https://SITE/ --window-size 1280x800 --timeout 60`, each in a new engine process with an empty profile, four loads at a time, in two batches of 100. A load that did not finish (a timeout, a failed connection; 10% to 15% of the loads, as in #67) still counts for the text it shaped before it stopped. 11 to 13 of the 200 shaped nothing in a run (the page did not get as far as text). Pages change between loads, so the same site is not the same load in two runs; the totals of runs of one variant differ by a few per cent (the first row).

| Variant (200 sites) | Loads that shaped | Shaping calls | HarfBuzz ms | HarfRust ms | HarfRust ÷ HarfBuzz |
| --- | ---: | ---: | ---: | ---: | ---: |
| as it stands, load 1 | 189 | 53,812 | 225 | 427 | 1.895 |
| as it stands, load 2 | 187 | 52,645 | 236 | 420 | 1.780 |
| as it stands, load 3 | 189 | 53,241 | 231 | 405 | 1.751 |
| both warm, load 1 | 189 | 53,933 | 242.4 | 178.9 | **0.738** |
| solo, pair 1 (the HarfBuzz run; the HarfRust run) | 186; 187 | 53,773; 50,339 | 1,930.8 | 1,667.6 | **0.864** (0.923 for a text) |
| solo, pair 2 | 189; 189 | 54,414; 51,178 | 1,802.0 | 1,702.7 | **0.945** (1.005 for a text) |

A solo row is two loads of the sites, one in each run, so the number of texts differs (by 6%): both ratios are given. The long page is the same in every load.

"Both warm": per site (the 36 sites with at least 2 ms of HarfBuzz) the ratio's median is 0.69 and its quartiles 0.64 and 0.75. HarfBuzz takes 3.4 to 5.0 µs a call and HarfRust 2.5 to 3.5 µs, in loads of every size.

### 3.4 A long page in English, Arabic and Hindi

`measure/make_long_page.py` writes a page of 120 paragraphs (40 of each of the three texts of section 2, cut into pieces of 30 words and numbered, so that no two are the same: Servo keeps a shaped text in a cache, and a repeated one would not be shaped again), with DejaVu Sans and Noto Sans Devanagari given by `file://` URLs. `measure/run_page.sh` loads it 5 times in each variant. A load shapes 173 to 194 texts. Totals over the 5 loads, in milliseconds:

| Variant | Shaping calls | HarfBuzz ms | HarfRust ms | HarfRust ÷ HarfBuzz |
| --- | ---: | ---: | ---: | ---: |
| as it stands | 877 | 6.7 | 15.7 | 2.35 |
| both warm | 907 | 7.6 | 6.2 | **0.82** |
| solo (HarfBuzz in its run; HarfRust in its run) | 903; 876 | 21.9 | 17.3 | **0.79** |

In the solo runs the shaper that goes second is timed too, and its figure is not used: HarfRust, second in the run where HarfBuzz goes first, takes 14.6 ms; HarfBuzz, second in the run where HarfRust goes first, takes 9.7 ms.

## 4. Why `compare` as it stands says 1.8 times

The solo runs are the one place where each library is timed doing everything that it has to do to shape a page, in the same engine. Per site (the 200 sites, loads that shaped something) the three variants cost:

| Variant | HarfBuzz 8.4.0, ms a site | HarfRust, ms a site | Long page, ms a load (HarfBuzz; HarfRust) |
| --- | ---: | ---: | ---: |
| as it stands | 1.2 | 2.2 | 1.3; 3.1 |
| both warm | 1.3 | 0.9 | 1.5; 1.2 |
| solo | 9.5 to 10.4 | 8.9 to 9.0 | 4.4; 3.5 |

What that says:

1. **Most of what shaping costs on a page is one-time work, and `compare` as it stands leaves out most of HarfBuzz's.** Solo, a site costs HarfBuzz 9.5 to 10.4 ms and HarfRust 8.9 to 9.0 ms; warm, 1.3 and 0.9 ms. About 86% to 88% of HarfBuzz's cost and 90% of HarfRust's is therefore work that is done once for a font or a text and not again: Servo fills its caches (which glyph a character is, how wide a glyph is), HarfBuzz asks Servo for each font table that it needs (`Font::table_for_tag`, through the adapter's callback), and each library builds its own state for the font. The measures here do not separate that work further. In `compare` as it stands HarfBuzz's untimed warm-up call pays for it, so HarfBuzz costs 1.2 ms a site: 11% to 13% of what it costs solo. HarfRust costs 2.2 ms: 24% to 25% of what it costs solo, which is what is left for it after HarfBuzz's call has filled Servo's caches.
2. **HarfBuzz's timed call is hot and HarfRust's is cold.** The timed HarfBuzz call comes right after the same call on the same text. The timed HarfRust call is the first on that text, so it runs with the processor's caches as the layout code left them. The benchmark of section 2 shows the size of that kind of effect: a call of 0.5 to 4 µs when hot, 7 to 37 µs the first time in a font.
3. **In the same conditions HarfRust is not slower.** Hot against hot ("both warm"), HarfRust takes 0.74 of HarfBuzz's time on the sites and 0.82 on the long page. Cold against cold ("solo"), it takes 0.86 and 0.95 on the sites (0.92 and 1.00 for a text) and 0.79 on the long page.

So the 1.75 to 1.90 of `compare` as it stands is a property of the instrument, not of HarfRust, and step 4 of the plan ("read the Cumulative timings line it prints") should not be read from the back end as it stands. The 1.85 of #67's section 4.4, on a debug build, is the same effect. The time that the shaper costs a page is small in either case: 1 to 11 ms of a load that takes seconds.

## 5. Repeat it

On a Linux machine with the tools for `./mach build`, with a checkout of this branch, in its root. `$OUT` is a scratch directory.

```sh
# 1. The release program, the texts, and HarfBuzz 15.2.0 and 8.4.0 from their tarballs
cargo build --release --locked -p preck-shaping-check --features harfbuzz --bin preck-shaping-bench
target/release/preck-shaping-bench --write-cases "$OUT/cases"
docs/design/shaping-harfrust/measure/hbtest/build_hbbench.sh "$OUT/hb" 15.2.0   # prints the SHA-256 of the tarball
docs/design/shaping-harfrust/measure/hbtest/build_hbbench.sh "$OUT/hb" 8.4.0

# 2. A pass (about two and a half minutes); five were made
target/release/preck-shaping-bench --label rust-bin >> pass1.tsv        # warm and cold; --mode all adds plan
"$OUT/hb/hbbench-15.2.0" "$OUT/cases" --label tarball >> pass1.tsv
"$OUT/hb/hbbench-8.4.0"  "$OUT/cases" --label tarball >> pass1.tsv
python3 docs/design/shaping-harfrust/measure/bench_summary.py pass1.tsv pass2.tsv …

# 3. Servoshell, the long page and the sites (as it stands)
./mach build --release --features harfbuzz && ./mach build -p preck-headless
python3 docs/design/shaping-harfrust/measure/make_long_page.py "$OUT/cases" "$OUT/page.html" \
    file:///…/DejaVuSans.ttf file:///…/NotoSansDevanagari-Regular.ttf
docs/design/shaping-harfrust/measure/run_page.sh "$OUT/page" target/release/servoshell target/debug/preck-headless file://$OUT/page.html 5
SERVOSHELL=target/release/servoshell python3 docs/design/shaping-harfrust/measure/run_sites.py \
    "$OUT/sites" docs/measurements/compatibility-target-sites.csv 1 100 --jobs 4 --modes compare     # then 101 200
python3 docs/design/shaping-harfrust/measure/site_speed.py "$OUT/page" "$OUT/sites"

# 4. The variants of 3.2: git apply docs/design/shaping-harfrust/measure/compare-warm.patch, rebuild, repeat step 3.
#    For the solo variant, apply compare-first.patch, rebuild, and run step 3 twice: once as it is, and once
#    with COMPARE_RUST_FIRST=1 in the environment. Then:
python3 docs/design/shaping-harfrust/measure/site_speed.py --solo BUZZ_FIRST_DIR RUST_FIRST_DIR
git checkout components/fonts/shapers/compare.rs
```

Keep each run short (100 sites took 2.5 to 3 minutes) and do not build at the same time: a second build disturbs a pass. `run_sites.py` keeps a servoshell's helper processes alive when it kills a load that has timed out; end them (`pkill -f target/release/servoshell`) after a run.

## 6. What this does not show

- **One machine, one day.** The five benchmark passes were taken between 16:13 and 16:43 CET and the loads of the sites between 17:00 and 23:20 on the same day, with the host's other virtual machines doing what they do. The spread of the passes is in the tables.
- **The sites change between loads**, so every in-Servo ratio of two runs carries the page's own variation (the three loads "as it stands" differ by 8%); only the long page is the same each time, and it is a local file.
- **Servo's callbacks are not in section 2**, and the cold measure of section 2 has neither Servo's caches nor a real web font.
- **Servo's own cost of glyph lookup and advances may have changed** with the Skrifa font platform that `dev` gained after the measures (section 1). Both libraries call it, so the ratios should move little, but the figures of section 3 were not repeated on it.
- **The texts are 21 short ones and three paragraphs in two fonts.** CJK, emoji, vertical text and variable fonts are not in them.
- **HarfBuzz 15.2.0 appears only outside Servo.** Its figure moves by a few per cent between sessions: the review's rerun of the benchmark (3 warm passes, every part built afresh) gave 1.068 against 15.2.0 (the five passes here give 1.044, with 0.986 to 1.071 for a single pass) and 1.18 for the Arabic paragraph (1.16 here), and 0.718 against 8.4.0 (0.722 here).
- **HarfRust 0.16**, the next version (plan, step 3), is not measured.
- **Windows and macOS** are not measured. HarfRust is the same Rust everywhere; the compiler's output is not.
- **Why HarfRust is quicker than 8.4.0, and slower than 15.2.0 on some texts, was not investigated.** No profile was taken.

## 7. Files

| File | What |
| --- | --- |
| `preck/shaping-check/src/bin/bench.rs`, `src/bench.rs`, `src/harfbuzz.rs` | the program `preck-shaping-bench`, its texts, and the HarfBuzz side of it (new `unsafe` code, with the reasons in the comments, as in the golden check) |
| `measure/hbtest/hbbench.c`, `build_hbbench.sh` | the same loop for a HarfBuzz built from a tarball |
| `measure/bench_summary.py` | the tables of section 2 from the passes |
| `measure/make_long_page.py`, `run_page.sh` | the long page |
| `measure/site_speed.py` | the sums of the "Cumulative timings" lines of sites or pages, and the solo comparison |
| `measure/run_sites.py` | (from #67) it now takes the headless program from `PRECK_HEADLESS` too |
| `measure/compare-warm.patch`, `compare-first.patch` | the two variants of `compare.rs` of 3.2 |

**Not in the repository:** the logs of the loads (they hold the text of third-party pages and the names of fonts that the sites serve), the screenshots, and the raw passes (`pass*.tsv`, 1,344 lines each).
