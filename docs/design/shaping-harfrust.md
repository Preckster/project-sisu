<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Replacing HarfBuzz with HarfRust: the plan

- **Status:** proposed; it becomes the plan when its pull request is merged
- **Date:** 10 December 2026
- **Issue:** [#53](https://github.com/Preckster/project-sisu/issues/53)
- **Builds on:** the roadmap's [Engine](../../ROADMAP.md#engine) section ("Rust swaps") and [decision record 0001](../decisions/0001-servo-fork-layout.md)

The roadmap lists text shaping as the first of the Rust swaps: HarfBuzz, a C++ library, to be replaced by HarfRust or rustybuzz, both Rust ports of it. This document says where HarfBuzz is used in our tree, how Servo's shaping code is layered, which of the two crates to take and why, the steps to finish the swap, how shaping is compared before and after, and what the first slice (this pull request) lands.

**The main finding.** The swap has been made upstream, and we already have it. Servo merged a HarfRust back end on 21 November 2026 ([servo/servo#38707](https://github.com/servo/servo/pull/38707)) and made it the default. In our tree a plain `./mach build` shapes with HarfRust, and HarfBuzz is an opt-in build (`--features harfbuzz`) kept for comparison. What is left is to check HarfRust's output on complex scripts, to take the C++ out of the tree, and to keep up with HarfRust's releases. The issue's goal, "Servo shapes text with HarfBuzz", was true until 21 November.

**What was looked at.** Everything below was measured on 10 December 2026 unless a source says otherwise.

| | Version | Commit |
| --- | --- | --- |
| This repository | branch `dev` | `775045d92d`. Its engine code is Servo's at the baseline `5118b4a`; of everything under `components/`, only `components/webdriver_server/lib.rs` differs, and nothing under `components/fonts/`. |
| Upstream Servo | `main` | `f8da2e9` (9 December 2026). Its `components/fonts/Cargo.toml`, `components/servo/Cargo.toml` and `components/fonts/shapers/` are as ours: the same features, the same four files. Nothing newer removes HarfBuzz. |
| HarfRust | 0.15.0 in `Cargo.lock`; 0.16.2 is the latest (27 November 2026) | [`harfbuzz/harfrust`](https://github.com/harfbuzz/harfrust), pushed to on 8 December 2026 |
| rustybuzz | 0.20.1, released 12 November 2024 | [`harfbuzz/rustybuzz`](https://github.com/harfbuzz/rustybuzz), archived |
| `harfbuzz-sys` | 0.8.0 | the crate that carries the C++ HarfBuzz |

Paths without a link are in this repository. [How the figures were measured](#9-how-the-figures-were-measured) gives the commands.

## In brief

| Question | Answer |
| --- | --- |
| Where is HarfBuzz used? | In 18 files outside the tests (section 2): one shaper, `components/fonts/shapers/harfbuzz.rs`, and the code that lets it be chosen; the build files that name `harfbuzz-sys`; one preference; three lists of system packages; comments. A default build does not compile it. |
| Which crate? | HarfRust. rustybuzz is archived and its own README says to use HarfRust. Servo already uses HarfRust. (Section 4.) |
| What does this pull request land? | A crate of ours, `preck-shaping-check`, that shapes 21 texts in Latin, Arabic, Hebrew and Devanagari with HarfRust and requires HarfBuzz's recorded output, glyph for glyph. It runs in the checks on Linux and on Windows. The plan, the crate and its CI steps are the whole change; no file of Servo's changes except `Cargo.lock`. |
| Did HarfRust pass? | Yes, on all 21 texts, against HarfBuzz 8.4.0 (the one `harfbuzz-sys` carries): the same glyphs, clusters, advances and offsets. Section 6 says what that does and does not show. |
| What is next? | Five steps, section 5: compare the two back ends on the Web Platform Tests and the target sites; test Servo's own shaper adapter; take HarfRust 0.16; measure speed; remove HarfBuzz. |

## 1. What issue #53 asks for, and where it is

| Issue #53 asks | Where |
| --- | --- |
| Where HarfBuzz is used, with paths, at a named commit | [2](#2-every-harfbuzz-use) |
| How Servo's shaping code is layered | [3](#3-how-the-shaping-code-is-layered) |
| The state of HarfRust and rustybuzz: API, versions, licence, maintenance, what they lack; upstream `main` | [4](#4-harfrust-or-rustybuzz) |
| The choice, with reasons | [4.4](#44-the-choice) |
| The steps, each buildable and testable | [5](#5-the-steps) |
| The risks | [7](#7-risks) |
| How shaping is compared before and after: reference tests, complex scripts | [6](#6-how-shaping-is-compared-before-and-after) |
| The first slice | [8](#8-the-first-slice-this-pull-request) |
| Proposed issues for the steps | [10](#10-proposed-issues) |

## 2. Every HarfBuzz use

Measured at `dev` `775045d92d`. The command that finds them is in section 9. The search is for the word `harfbuzz` in any case, outside `tests/wpt/`, `Cargo.lock`, the generated licence page, `docs/` and `preck/`; it found 18 files. They fall into five groups.

### 2.1 Code

| File | What |
| --- | --- |
| `components/fonts/shapers/harfbuzz.rs` (419 lines) | **The only code that calls HarfBuzz.** `unsafe` Rust over `harfbuzz_sys`: builds an `hb_face` from the font's tables, an `hb_font` with callbacks for glyph lookup and advances, an `hb_buffer`; calls `hb_shape`; reads back glyphs and positions. 18 lines name HarfBuzz. |
| `components/fonts/shapers/compare.rs` (138 lines) | The "compare" back end: runs HarfBuzz and HarfRust on every text, prints the two results if they differ, and adds up the time each took. Compiled only when both back ends are. |
| `components/fonts/shapers/mod.rs` (373 lines), lines 19 to 82 and 100 and 127 | Chooses the shaper at compile time (`Shaper` is `HarfRustShaper` or `HarfBuzzShaper`) and, if both are compiled in, at run time (`DynShaper`, from the preference). 19 lines name HarfBuzz; two are comments, one is a compile error if neither is enabled. |
| `components/fonts/lib.rs`, lines 98 and 103 | Two `cfg(any(feature = "harfbuzz", feature = "harfrust"))` gates. |
| `components/fonts/font.rs`, line 609 | `Font::variations()`, compiled only with `harfbuzz`, because only the HarfBuzz shaper calls it; the HarfRust shaper does not. |
| `components/config/prefs.rs`, lines 129 to 135 and 570 | The preference `fonts_shaping_backend` (`""`, `harfrust`, `harfbuzz` or `compare`). Empty means HarfRust. |

### 2.2 Build files

| File | What |
| --- | --- |
| `Cargo.toml`, line 121 | `harfbuzz-sys = { version = "0.8", default-features = false }`, a workspace dependency. |
| `components/fonts/Cargo.toml`, lines 19, 39, 76, 84 and 99 | The feature `harfbuzz = ["dep:harfbuzz-sys"]`; `harfbuzz-sys` as an optional dependency with `bundled` (builds the C++ from source), and with `coretext` on macOS, `freetype` on Linux, Android and FreeBSD, `directwrite` on Windows. |
| `components/servo/Cargo.toml`, line 55 | `harfbuzz = ["fonts/harfbuzz"]`. (The default features of `servo` name `harfrust`, not this.) |
| `ports/servoshell/Cargo.toml`, line 67 | `harfbuzz = ["servo/harfbuzz"]`. (`default_base` names `harfrust`.) |
| `Cargo.lock` | The package `harfbuzz-sys` 0.8.0. It is in the lock file because a feature could turn it on; section 2.5 says whether a default build builds it. |

### 2.3 System packages

`python/servo/platform/linux_packages/apt/apt_common.txt:30` (`libharfbuzz-dev`), `dnf/dnf_base.txt:22` and `xbps/xbps_base.txt:22` (`harfbuzz-devel`). `./mach bootstrap` installs them. `harfbuzz-sys` is built with `bundled`, which compiles its own copy, so the fonts crate does not need the system library. The history of these text files reaches back only to the move of the package lists into text files (Servo's #41775), and the reason for the lines was not looked for in the older Python. Whether something else on the list (GStreamer's plug-ins, for instance) needs the library is not known and is a question for step 5.

### 2.4 Comments and words

`components/fonts/glyph.rs` (six lines, 257 to 312; one is an error message, "HarfBuzz shaping results extended past character count"), `components/fonts/platform/macos/font.rs:270`, `components/layout/flow/inline/mod.rs:25` ("Each segment of text is shaped using HarfBuzz"), `python/servo/command_base.py:380` (about the library search path of a GStreamer distribution, nothing to do with shaping), and `ROADMAP.md:68`, which this pull request corrects. `deny.toml:36` names `rustybuzz` in a comment on another crate's licence; `resources/resource_protocol/license.html` is generated and lists `harfrust 0.15.0` and `ttf-parser`.

### 2.5 Does a default build compile HarfBuzz?

No. The default features of `servo` and of `servoshell` name `harfrust` only, and `harfbuzz-sys` is an optional dependency of `servo-fonts` behind the feature `harfbuzz`. The crates that ask `fonts` for a feature all ask for `harfrust`: `constellation`, `devtools`, `layout`, `net`, `shared/layout`, `tests/unit/script`, `ffi/capi` (through `servo`). `cargo tree` confirms it; its output is in [section 9](#9-how-the-figures-were-measured). So on Linux and Windows, the CI builds and tests never compile the C++ (and nor does the Windows build need a C++ compiler for shaping).

## 3. How the shaping code is layered

From the top:

1. **Layout** (`components/layout/flow/inline/`). `shaping_queue.rs` collects text that can be shaped together, and at line 374 calls `font.shape_text(text, &options)`. The options carry the script, the language, the direction, `letter-spacing` and `word-spacing`, the `font-variant-*` settings and `font-feature-settings`.
2. **`fonts::Font::shape_text`** (`components/fonts/font.rs:707`). Works out the OpenType features to use (`compute_used_font_features` in `shapers/mod.rs`, which follows the order of precedence in CSS Fonts 4), looks the text up in the font's shape cache, and on a miss calls the shaper. The cache key holds the text, spacing, script, language and features.
3. **`Shaper`** (`components/fonts/shapers/`). One per `Font`, made once. The back end is chosen here, as section 2.1 says. `harfrust.rs` (217 lines) fills a `harfrust::Buffer` (direction, script, language, cluster level `MonotoneCharacters`), gets a `ShapePlan` from the font's cache, passes two callbacks (nominal glyph and horizontal advance, so that Servo's own `Font` gives the answers), shapes at the point size in 16.16 fixed point, and wraps the result. The `GlyphShapingResult` trait (`mod.rs:129`) is the seam: both back ends return glyph, cluster, advance and offset in the same form.
4. **`ShapedText::with_shaped_glyph_data`** (`components/fonts/glyph.rs`). Turns the glyphs and clusters into a run that layout can measure and break: one entry for each character, with the glyphs that belong to it, and an RTL flag taken from the clusters, since the shaper may return left-to-right order even when asked for right-to-left.
5. **The font itself**: `skrifa::Font` (`components/shared/fonts/lib.rs`, `SkrifaFont`), shared by the shaper and by glyph metrics, with the cache of shape plans. HarfRust and Skrifa both read fonts through `read-fonts`, so Servo's own font code has one font parser. (With the HarfBuzz back end, the font's tables are read a second time, by HarfBuzz's own parser.)

What this means for the swap: everything above the `Shaper` is the same for both libraries, and it is where Servo's own logic lives (features, caching, clusters). The part that the swap changes is `harfrust.rs` against `harfbuzz.rs`, and that part exists.

## 4. HarfRust or rustybuzz

### 4.1 HarfRust

- **What it is.** "A Rust port of HarfBuzz text shaping engine". Started as a fork of rustybuzz, to move from `ttf-parser` to `read-fonts` and so share one font parser with `skrifa` ([README](https://github.com/harfbuzz/harfrust#readme)).
- **Maintenance.** In the `harfbuzz` organisation, next to HarfBuzz itself; crates.io shows 0.16.2 as published by the user `behdad`. Seven releases in the 14 weeks to 27 November 2026 (0.13.2 on 24 August, 0.13.3 on 25 August, 0.14.0 on 4 October, 0.15.0 on 22 October, 0.16.0 on 12 November, 0.16.1 on 19 November, 0.16.2 on 27 November). The last push was on 8 December. About 30 million downloads on crates.io. It tracks HarfBuzz release by release: 0.15.0 matches HarfBuzz 15.0.0, 0.16.0 matches 15.1.0, 0.16.1 and 0.16.2 match 15.2.0.
- **Licence.** MIT, which `deny.toml` allows. From 0.16.2 the crate carries the Unicode data licence text too (`Unicode-3.0` is on our allow list as well).
- **API.** `Buffer`, `ShaperFont` (a font, a scale and optional callbacks `FontFuncs`), `ShapePlan` and `ShapePlanKey` (a plan can be built once and shared), `ShapeOptions`, `Feature` (parses HarfBuzz's feature syntax), `Language`, `Script`, `Direction`. `#![forbid(unsafe_code)]`; `no_std` is supported. Rust 1.85 or later; our workspace says 1.88.
- **Conformance.** Its [`HARFBUZZ.md`](https://github.com/harfbuzz/harfrust/blob/main/HARFBUZZ.md) says that on HarfBuzz's own shaping test suites, run with HarfRust as the shaper, `shape+aots` passes 800 of 800, `shape+text-rendering-tests` 437 of 437, and `shape+in-house` 5,012 of 5,021 (24 August 2026). The nine failures are all in `arabic-fallback-shaping.tests`.
- **What it lacks.** From its README and `HARFBUZZ.md`: Arabic fallback shaping, for fonts that lack the OpenType substitutions Arabic needs (the nine failures); a fallback shaper for malformed fonts (HarfBuzz falls back, HarfRust returns an error); the experimental parts of HarfBuzz such as most of the boring-expansion spec; Graphite fonts; integration with FreeType, CoreText, DirectWrite or ICU (Servo does not use them for shaping); a font-size property (HarfRust shapes in font units unless the font is given a scale, which Servo does). Speed: Servo's own pull request recorded it as about 20% slower than HarfBuzz on 15 August 2025; HarfRust's README now says "similar performance on common Latin workloads, with HarfRust faster on some workloads and HarfBuzz faster on others". We measured it in step 4 ([`shaping-harfrust/speed.md`](shaping-harfrust/speed.md)): in release builds HarfRust 0.15.0 is faster than the HarfBuzz 8.4.0 that is in our tree and 4% slower than HarfBuzz 15.2.0 in total, up to 16% on one Arabic paragraph.

### 4.2 rustybuzz

- **What it is.** The earlier port, started by the author of `ttf-parser` (the old address, `RazrFalcon/rustybuzz`, now redirects to the `harfbuzz` organisation, where it is archived).
- **Maintenance.** The repository is archived; its README begins "This project is not developed further, unmaintained, and archived. We recommend that all users witch to HarfRust instead." The last release is 0.20.1 (12 November 2024), matching HarfBuzz 10.1.0. It passed 2,221 of 2,252 of HarfBuzz's tests when its README was written.
- **Licence.** MIT.
- **What it lacks** (its README): no Arabic fallback shaper, no `mort`, no `avar2` or other boring-expansion parts, no subsetting; and it reads fonts through `ttf-parser`, so Servo would run two font parsers.

### 4.3 Side by side

| | HarfRust | rustybuzz |
| --- | --- | --- |
| Status | Active; release every one to three weeks | Archived; last release 12 November 2024 |
| Matches HarfBuzz | 15.2.0 | 10.1.0 |
| Font parser | `read-fonts`, as `skrifa` (which Servo has) | `ttf-parser` (a second one) |
| Licence | MIT | MIT |
| Unsafe code | forbidden (`#![forbid(unsafe_code)]`) | not stated in its README; not checked |
| Servo | the default back end since 21 November 2026 | not used for Servo's text shaping |

### 4.4 The choice

**HarfRust.** The reasons, in order of weight:

1. rustybuzz is archived and its README says so. Taking it would mean taking on a port we would have to maintain, to avoid a port that is maintained.
2. HarfRust follows HarfBuzz within weeks, so every fix to Arabic, Indic and Universal Shaping Engine scripts that HarfBuzz makes reaches us by a version bump. The changelogs of 0.15 and 0.16 are mostly such fixes.
3. It reads fonts with `read-fonts`, like `skrifa`, so Servo has one font parser, and font fallback, metrics and shaping read the same tables.
4. Servo uses it, in its default build, and maintains `harfrust.rs`. Our cost of staying on HarfRust is a monthly merge; the cost of leaving it would be a back end of our own.

The costs, which section 7 repeats: HarfRust is young (0.x, with a breaking change in each of 0.15 and 0.16), it needs `read-fonts` and `skrifa` versions to move with it, and it lacks Arabic fallback shaping.

## 5. The steps

Each step can be built, tested and merged on its own. Steps 1 to 3 do not change Servo's files, or change very few. Steps 4 and 5 change Servo's files, as listed.

**Step 0: this pull request.** Plan, the `preck-shaping-check` crate, its CI steps, the roadmap row. Changes one file of Servo's: `Cargo.lock` (a new package, `preck-shaping-check`). Check: the six checks on the pull request; `cargo test -p preck-shaping-check` (section 8).

**Step 1: compare the two back ends on real pages.** Build servoshell with both back ends (`./mach build --features harfbuzz`; no file changes) and:

1. Run `css/css-text/shaping` (30 tests, 8 of them expected to fail, in `tests/wpt/meta/css/css-text/shaping/`), `css/css-text`, `css/css-fonts`, `css/css-writing-modes` and `css/css-counter-styles` with `--pref fonts_shaping_backend=harfrust` and again with `harfbuzz`, and list every test whose result differs.
2. Load the sites in `docs/measurements/compatibility-target-sites.csv` with `preck-headless` under `harfrust`, `harfbuzz` and `compare`; keep the screenshots and the "SHAPING DATA DIFFERENT" lines that `compare` prints.
3. Write the findings in a document under `docs/design/`.

Check: the report. Pass: no WPT test that passes with HarfBuzz fails with HarfRust, and every `compare` difference is explained (a HarfBuzz 8.4.0 against 15.2.0 difference, a bug in HarfRust, or a bug in Servo's adapter). No Servo file changes.

**Done:** the findings are in [`shaping-harfrust/comparison.md`](shaping-harfrust/comparison.md) (issue #67, 10 December 2026). The pass condition is met.

**Step 2: test Servo's adapter.** The golden check of step 0 tests the library. Servo's `harfrust.rs` adds the preferences, plan cache, fixed-point scaling, the callbacks for glyph and advance, RTL detection and the conversion to `ShapedText`. Add a test in `components/fonts/tests/` that makes a `Font` from the Noto Sans Devanagari and DejaVu Sans files, shapes the same 21 texts through `Font::shape_text`, and compares the glyph ids and clusters to the golden file. It needs a test font context like the one in `components/fonts/tests/font_context.rs`, which today works on Linux only (it builds local font identifiers from paths); making it work on Windows is part of the step. One new test file in Servo's tree.

*Done in issue #68:* `components/fonts/tests/shaping.rs`. It makes each `Font` from the bytes of its file with an `ArrayBuffer` identifier, as a web font is made, so it needs neither a `FontContext` nor a local font identifier, and runs on Windows as on Linux. `components/fonts/tests/font_context.rs` is not changed. It compares glyph ids and clusters (as the characters each glyph stands for, which is what a `ShapedText` keeps) with the golden file at two sizes, and the total advance loosely. The one change to a Servo file besides the test is one line in `components/fonts/lib.rs`, which exports `SkrifaFontCache` so that a test can call `Font::new`.

**Step 3: take HarfRust 0.16.** `Cargo.toml:123` says `harfrust = "0.15"`. 0.16.0 needs `read-fonts` 0.47, and so a matching `skrifa`; `Cargo.lock` has `read-fonts` 0.41 and 0.46, and `skrifa` 0.44 and 0.49. This is a change of Servo's files (`Cargo.toml`, `Cargo.lock`, perhaps `harfrust.rs`), so it is better done at a monthly merge, when Servo moves, than by us alone. If Servo has not moved by the next merge, we do it. Check: step 0's test, unchanged; step 1's WPT comparison again; the speed measure of step 4.

**Step 4: measure speed.** Run the `compare` back end on the target sites and on a long page in Arabic, Hindi and English, and read the "Cumulative timings" line it prints; add `cargo bench` of HarfRust's own suite if needed. Record the figures. Pass: HarfRust is no more than 10% slower in total on the sample, or the reason it is not is understood. (The 10% is a proposal, for the owner to confirm.)

**Done:** the figures are in [`shaping-harfrust/speed.md`](shaping-harfrust/speed.md) (issue #69, 10 December 2026). The pass condition is met: HarfRust takes 0.72 of the time of HarfBuzz 8.4.0 (the one in our tree) and 1.04 of the time of HarfBuzz 15.2.0 on the same texts outside Servo, and 0.74 to 0.95 of 8.4.0's inside Servo. The "Cumulative timings" line of `compare`, read as it stands, says 1.75 to 1.90, and should not be read: it times HarfBuzz after a warm-up call and HarfRust without ([section 4](shaping-harfrust/speed.md#4-why-compare-as-it-stands-says-18-times)).

**Step 5: remove HarfBuzz from the tree.** Delete `components/fonts/shapers/harfbuzz.rs` and `compare.rs`, the `DynShaper` and the `cfg` gates in `shapers/mod.rs`, `lib.rs` and `font.rs`, the `harfbuzz` features and the `harfbuzz-sys` lines in four `Cargo.toml` files, the preference's values `harfbuzz` and `compare`, the three system packages, the stale comments, and the `harfbuzz-sys` entry of `Cargo.lock` if the workspace dependency goes too. 17 of Servo's files change (the 18 of section 2, less `ROADMAP.md`, which is ours, and the root `Cargo.toml`, whose `harfbuzz-sys` line `preck-shaping-check` still uses, plus `Cargo.lock`), and perhaps code that only the HarfBuzz shaper used, such as `Font::table_for_tag`. That is a conflict risk at each monthly merge, so this step comes last, when steps 1 to 4 show parity, and only if Servo has not done it first. Check upstream before starting. Keep one way to record the golden file after the removal (`preck-shaping-check` keeps `harfbuzz-sys` as an optional dependency, so the step 0 test still builds and the golden file can be recorded again). Pass: `./mach build` and the checks on both systems; `libharfbuzz-dev` removed from the package lists without a build failing in the clean-environment run of `docs/building.md`.

**Done:** issue #70, 11 December 2026. Servo's `main` (`6099a35`, 10 December 2026) still has HarfBuzz, with the same four files in `shapers/`, so nothing was taken from upstream and the change is ours; it deletes and does not add, which keeps a later merge of Servo's own removal simple. What was removed: `shapers/harfbuzz.rs` and `shapers/compare.rs`; `DynShaper`, `HarfBuzzShaper`, `CompareShaper` and the `cfg` gates in `shapers/mod.rs`, `lib.rs` and `font.rs` (with `Font`'s `variations()`, which only the HarfBuzz shaper called); the `harfbuzz` feature of `servo-fonts`, `servo` and `servoshell`; `harfbuzz-sys` from `components/fonts/Cargo.toml` (three lines) and from the root `Cargo.toml`; the three system packages (`libharfbuzz-dev`, `harfbuzz-devel` twice); and the stale comments in `glyph.rs` and `layout/flow/inline/mod.rs`. The `harfrust` feature stays, since a dozen `Cargo.toml` files name it. **The preference** `fonts_shaping_backend` stays, and now has one working value: the empty default and `harfrust` both mean HarfRust (before, the empty default also meant HarfRust when both back ends were built, and HarfBuzz was reached only by naming it); `harfbuzz`, `compare` or any other value stops with a message that says so, as an unknown value did before. **The measuring tools were moved, not retired:** the HarfBuzz side of `preck-shaping-check` (`harfbuzz.rs`, `preck-shaping-compare`, `preck-shaping-bench` and the live-HarfBuzz test) is now the crate `docs/design/shaping-harfrust/measure/harfbuzz-side/`, with its own `[workspace]` table, so that it is not in the browser's workspace and the root `Cargo.lock` has no `harfbuzz-sys`. `cargo tree --workspace --all-features -i harfbuzz-sys` finds nothing. (`./mach test-tidy` asks every `Cargo.toml` to inherit its lints and to declare path dependencies in a workspace table, so the crate's manifest has two small workspace tables for that; and its `.cargo/config.toml` builds in the `target` directory at the root of the repository, which tidy ignores.) The `hbtest` and `hbbench` C programs are unchanged: they build HarfBuzz from tarballs and never touched the browser's build. `docs/building.md` named no HarfBuzz package (the lists are in `python/servo/platform/linux_packages/`), and the two build workflows named it only in a comment.

**Taken from Servo, 17 December 2026 (issue #406).** Servo removed its own HarfBuzz back end in the commits that the merge of `482d1b14` brought in (the same change as ours, with the `harfrust` feature and the preference `fonts_shaping_backend` gone as well). The merge took Servo's form of every file where the two were equivalent: `shapers/mod.rs`, `lib.rs`, `harfrust.rs`, the three `Cargo.toml` files that named the `harfrust` feature (`servo-fonts`, `servo`, `servoshell`) and the preference in `components/config/prefs.rs`. So the sentence above that says that the `harfrust` feature and the preference stay is no longer true: HarfRust is always built, and no preference chooses a shaper. Our own manifests (`preck/blocker`, `preck/shell`, `preck/fonts-check`) no longer name the feature.

**Later, and not a step on the way:** a case for fonts that lack Arabic substitutions (HarfRust has no fallback shaper). Needs a test font; see the risks.

## 6. How shaping is compared before and after

"Before" is HarfBuzz and "after" is HarfRust. Shaping is compared at four levels; each catches something the one below it cannot.

| Level | What it compares | Catches | State |
| --- | --- | --- | --- |
| 1. The golden check (`preck/shaping-check`) | Glyph ids, clusters, advances and offsets of 21 texts, HarfRust against HarfBuzz's recorded output | A shaping difference in a script, a feature or a mark position | Done in this pull request. It runs on every pull request, on Linux and Windows. |
| 2. Servo's adapter test | The same texts through `Font::shape_text` | A mistake in Servo's glue: scaling, RTL, features, clusters | Step 2; `components/fonts/tests/shaping.rs`, run by `./mach test-unit` on Linux and Windows (#68) |
| 3. Reference tests | Pages in both back ends: the Web Platform Tests' `css/css-text/shaping` (30 tests, 21 of them in Noto Naskh Arabic: joining across inline boxes, diacritics, ligatures) and related folders; the run-time `compare` back end; screenshots of the target sites | Layout-level effects, such as joining that breaks at a box boundary | Step 1 |
| 4. Speed | `compare`'s cumulative timings | A slow shaper | Step 4 |

**The test that covers complex scripts** is level 1, `harfrust_matches_the_recorded_harfbuzz_output` in `preck/shaping-check/tests/shaping.rs`. It names, by case:

- **Arabic** (DejaVu Sans): `arabic-greeting` (22 glyphs of joined letters in a sentence), `arabic-joining` (initial, medial and final forms, and tatweel), `arabic-lam-alef` (the four lam-alef ligatures) and the same with ligatures switched off, `arabic-marks` (vowel marks placed on letters by mark positioning), `arabic-persian` (letters outside Arabic proper: cheh, gaf, peh, jeh; language `fa`).
- **Devanagari** (Noto Sans Devanagari): `devanagari-hindi`, `devanagari-conjuncts` (kssa, tra, jnya, shra, dva), the same with the conjunct features off, `devanagari-reph`, `devanagari-vowel-signs` (the short i sign drawn before its consonant, and the u, uu and ri signs), `devanagari-nukta`, `devanagari-sanskrit` (anusvara, virama at the end of a word), `devanagari-marathi` (the letter lla, language `mr`).
- **Hebrew** (DejaVu Sans), with and without points: right to left, and mark positioning.
- **Latin** (DejaVu Sans), as the control: ligatures on and off, kerning on and off, `frac`.

Seven further tests say what each script's shaping has to do, so that a pass cannot come from both sides doing the same simple thing: Arabic letters take three different joining forms, none of them the isolated one; lam-alef is one glyph; a mark has no advance and is moved; the Devanagari short i sign comes before its consonant in one cluster; a conjunct is one glyph, and more than one with the conjunct features off; a reph stays in the cluster of its consonant; and the clusters run the right way for each direction. One more test checks that the font has a glyph for every character (a missing glyph gives glyph 0, and a pass would show nothing).

**What the result is.** All 21 cases give the same output in HarfRust 0.15.0 and in the HarfBuzz that `harfbuzz-sys` 0.8.0 carries. Run with `cargo run --bin preck-shaping-compare` in `docs/design/shaping-harfrust/measure/harfbuzz-side/` (the HarfBuzz side moved there in issue #70; it was `cargo run -p preck-shaping-check --features harfbuzz --bin preck-shaping-compare`), it prints `0 of 21 cases differ`. As a control, changing one number in the golden file makes the test fail and name the case.

**What it does not show.**

- The HarfBuzz in `harfbuzz-sys` 0.8.0 is **8.4.0** (March 2024): its `NEWS` file, `meson.build` and `hb_version_string()` all say so, although the crate's own history has a commit "Update bundled harfbuzz to 14.2.1" from July 2026. HarfRust matches HarfBuzz 15.2.0. A text on which HarfBuzz 8.4.0 is wrong and HarfRust right would show as a difference, and would have to be judged by hand; there was none among the 21. The golden file records the version it was made with, in its first line.
- 21 short texts in two fonts are not Arabic and Devanagari in general: no Arabic text at a font that lacks the substitutions, no Indic script other than Devanagari, no vertical text, no variable fonts, no emoji sequences. The cases are a net to catch big mistakes in a swap; step 1's pages are the wider net.
- It does not test Servo's `harfrust.rs` (step 2), the shape cache, scaling, or the layout above.
- Shaping is done at the font's own units per em, so the numbers are whole and the same on every machine. Servo shapes at a point size in 16.16 fixed point; that scaling is in step 2.

**Passing.** A change to shaping passes when level 1 shows no difference (or one that is explained and recorded in the test), level 3 shows no WPT test that passed with HarfBuzz now failing, and, when it matters, level 4 is within the limit.

## 7. Risks

| Risk | What would happen | What we do |
| --- | --- | --- |
| **HarfRust is 0.x** and has broken its API in each of 0.15 and 0.16 (a new `read-fonts` each time). | Each update needs a matching `skrifa`, so a bump is not one line. | Take updates at the monthly merge, with Servo; step 3 says what to check. |
| **No Arabic fallback shaping.** A font that lacks the OpenType substitutions for Arabic (HarfBuzz builds them on the fly) is shaped without joining. Nine tests of HarfBuzz's own suite fail for this reason. | Some web fonts or old system fonts show unjoined Arabic. | Check a real case (step 1: Arabic pages on the target sites). Watch HarfRust's changelog for it. Not a blocker for the swap, since Servo ships HarfRust already. |
| **Malformed fonts.** HarfBuzz falls back to a basic shaper; HarfRust, its README says, "will cause an error". | Servo's `harfrust.rs` calls `.expect("Error shaping text with HarfRust")`. In HarfRust 0.15 `ShapeError` has four values, all misuse of the API (a buffer already shaped, no direction, a plan that does not match), and none about a font, so a bad font is handled inside the shaper. We have not tried fonts made to break it. | Step 1 could include a few broken fonts from HarfBuzz's test fonts; ask whether the `expect` should become an empty result. |
| **Speed.** Servo measured HarfRust at 20% slower in August 2025; HarfRust says the gap is gone on common workloads. | Slower text layout on large pages. | Measured in step 4: not slower than HarfBuzz 8.4.0, 4% slower than 15.2.0 in total ([speed.md](shaping-harfrust/speed.md)). |
| **The reference is old.** HarfBuzz 8.4.0 is the one in `harfbuzz-sys`, 15.2.0 is what HarfRust matches. | A difference may come from HarfBuzz being old. | Name the version in the golden file (done); if a difference shows up, record a newer HarfBuzz (the `hb-shape` of a package, or a newer `harfbuzz-sys`) for that case. |
| **Servo removes the HarfBuzz back end first.** | Step 5 is done for us, and our `preck-shaping-check` loses nothing (it has its own `harfbuzz-sys`). A conflict at the merge if we have changed the same lines. | Check upstream before step 5; keep to the steps that change no Servo file until then. |
| **The macOS and Android builds** are not in our checks. HarfRust is pure Rust and the same everywhere, but font handling is per platform. | A platform bug that CI does not see. | Not a shaping risk; the same for every Rust swap. Mentioned so that nobody counts the two systems as all of them. |
| **Costs of removal.** Step 5 touches 17 Servo files. | A conflict at each monthly merge until Servo has the same change. | Do it last, in one pull request, and list the files in the description ([decision record 0001](../decisions/0001-servo-fork-layout.md)). |

## 8. The first slice (this pull request)

The step was small enough for this issue, so it is landed here.

**What it adds.** The crate `preck/shaping-check` (package `preck-shaping-check`, in the workspace by the glob `preck/*`):

| File | What |
| --- | --- |
| `Cargo.toml` | Depends on `harfrust` (the workspace's 0.15). (Issue #70: the feature `harfbuzz`, which added `harfbuzz-sys`, moved out with the HarfBuzz side; see below.) |
| `src/lib.rs` | The 21 cases (`CASES`), and `shape_with_harfrust`. (Issue #70: `shape_with_harfbuzz` is in `measure/harfbuzz-side/`.) Each case is one text with its font, script, direction, language and features. |
| `src/harfbuzz.rs` | The HarfBuzz side, 138 lines with its `unsafe` FFI. Moved by issue #70 to `docs/design/shaping-harfrust/measure/harfbuzz-side/src/lib.rs`. |
| `src/bin/compare.rs` | `preck-shaping-compare`: prints, for each case, whether HarfBuzz and HarfRust agree, and with `--golden` prints the golden file. Moved by issue #70 to `measure/harfbuzz-side/src/bin/`. |
| `golden/harfbuzz.txt` | HarfBuzz 8.4.0's output for each case, recorded with the command above. |
| `tests/shaping.rs` | 10 tests. (The eleventh, the golden file against a live HarfBuzz, is `measure/harfbuzz-side/tests/golden.rs` since issue #70.) |

It reads two fonts that are already in the repository, and adds none: `components/fonts/tests/support/dejavu-fonts-ttf-2.37/ttf/DejaVuSans.ttf` and `tests/wpt/tests/fonts/noto/NotoSansDevanagari-Regular.ttf`.

**What else changes.**

| File | Change |
| --- | --- |
| `.github/workflows/build-linux.yml`, `build-windows.yml` | A step that runs `cargo test --locked -p preck-shaping-check`, after the unit tests. `./mach test-unit` does not cover crates under `preck/`. |
| `docs/checks.md` | Says so. |
| `ROADMAP.md` | The text shaping row of "Rust swaps" said HarfBuzz was in use and the choice was open. It now says what is so. |
| `Cargo.lock` | One new package, `preck-shaping-check`. **This is the only file of Servo's that the pull request changes.** |

**Run it.**

```sh
cargo test --locked -p preck-shaping-check                            # what CI runs; HarfRust only
(cd docs/design/shaping-harfrust/measure/harfbuzz-side && cargo test)                 # since #70: the golden file against a live HarfBuzz
(cd docs/design/shaping-harfrust/measure/harfbuzz-side && cargo run --bin preck-shaping-compare)   # the table
(cd docs/design/shaping-harfrust/measure/harfbuzz-side && cargo run -q --bin preck-shaping-compare -- --golden > ../../../../../preck/shaping-check/golden/harfbuzz.txt)   # record again
```

The crate `harfbuzz-side` builds C++ and needs a compiler for it; it is outside the workspace, and the checks on a pull request do not build it. (Before issue #70 this was the feature `harfbuzz` of `preck-shaping-check`, with `--features harfbuzz` in each command.)

**What was run** (on Linux, in a debug build of this branch; the Windows run is the pull request's):

- `cargo run -p preck-shaping-check --features harfbuzz --bin preck-shaping-compare` printed `HarfBuzz 8.4.0 against HarfRust`, one `same` line for each of the 21 cases, and `0 of 21 cases differ`.
- `cargo test --locked -p preck-shaping-check`: 10 passed. With `--features harfbuzz`: 11 passed.
- With one number of the golden file changed, `harfrust_matches_the_recorded_harfbuzz_output` failed and printed the case and both results.
- `cargo clippy --locked -p preck-shaping-check --all-targets -D warnings`, with and without the feature, and `cargo fmt --check`: clean.

## 9. How the figures were measured

On a checkout of `dev` at `775045d92d`:

```sh
# 2: every use, outside the tests, the lock file, the generated licence page, docs and our crates
git grep -n -i -c harfbuzz -- . ':!tests/wpt' ':!Cargo.lock' ':!resources/resource_protocol/license.html' ':!docs' ':!preck' | sort
git grep -n 'harfbuzz\|harfrust' -- '*.toml'
git grep -n 'cfg.*harfbuzz\|feature = "harfbuzz"' -- components ports
wc -l components/fonts/shapers/*.rs
# the engine code against Servo's baseline
git diff --stat 5118b4ac84f2 HEAD -- components
# 2.5: what a default build links
cargo tree --locked -p servoshell -i harfbuzz-sys
cargo tree --locked -p servoshell --features harfbuzz -i harfbuzz-sys
# 4: the crates
gh api repos/harfbuzz/harfrust/releases --jq '.[:6][]|[.tag_name,.published_at]|@tsv'
gh api repos/harfbuzz/rustybuzz --jq '[.archived,.pushed_at]|@tsv'
# upstream main, read through the API
gh api repos/servo/servo/contents/components/fonts/Cargo.toml?ref=f8da2e904111 --jq .content | base64 -d | grep -n -i harf
```

`cargo tree` results (run on Linux, on this branch):

```console
$ cargo tree --locked -p servoshell -i harfbuzz-sys
error: package ID specification `harfbuzz-sys` did not match any packages
$ cargo tree --locked -p servoshell --target x86_64-pc-windows-msvc -i harfbuzz-sys
error: package ID specification `harfbuzz-sys` did not match any packages
$ cargo tree --locked -p servoshell --features harfbuzz -i harfbuzz-sys
harfbuzz-sys v0.8.0
└── servo-fonts v0.9.0 (components/fonts)
    ├── servo v0.9.0 (components/servo)
    │   └── servoshell v0.9.0 (ports/servoshell)
    …
$ cargo tree --locked --workspace --all-features -i harfbuzz-sys   # the first lines
harfbuzz-sys v0.8.0
├── preck-shaping-check v0.1.0 (preck/shaping-check)
└── servo-fonts v0.9.0 (components/fonts)
$ grep -c 'name = "rustybuzz"' Cargo.lock
0
```

The first two say that the default graph, on Linux and on Windows, does not contain `harfbuzz-sys` at all. `cargo tree -i harfrust` shows that `servo-fonts` is not the only user of HarfRust: `epaint`, through `egui`, which draws servoshell's own window, depends on it too.

## 10. Proposed issues

Each follows from a step in section 5. They are proposals; the orchestrator files them.

1. **Compare Servo's two shaping back ends on the Web Platform Tests and the target sites** (step 1). Build with both back ends; run `css/css-text`, `css/css-fonts`, `css/css-writing-modes` and `css/css-counter-styles` under each; load the target sites with `preck-headless` under `harfrust`, `harfbuzz` and `compare`; report every difference. Needs: a Linux machine for a job of some hours (the Web Platform Tests) and a build with `--features harfbuzz`.
2. **A test of Servo's shaper adapter on complex scripts** (step 2). One new test file under `components/fonts/tests/`; make the font test context work on Windows.
3. **Take HarfRust 0.16** (step 3), with `read-fonts` 0.47 and `skrifa`, at the next monthly merge, or by us if Servo has not moved.
4. **Measure the speed of HarfRust on our pages** (step 4).
5. **Remove HarfBuzz from the tree** (step 5), after 1 and 4, and only if Servo has not. Lists the 17 files.
6. **Arabic in a font that lacks the substitutions, and fonts that break the shaper** (risks): add a test font and cases to `preck-shaping-check`, and decide what Servo does when HarfRust cannot shape.

**For the owner.** One decision is the owner's: is a shaper that is up to 10% slower than HarfBuzz on our sample acceptable? (Step 4 proposes 10%.) Nothing else in this plan needs the owner.

## Sources

- [1] https://github.com/servo/servo/pull/38707 — servo/servo#38707, "fonts: Add `harfrust` shaping backend" (merged 21 November 2026): the feature flags, the `compare` back end, the 20% figure.
- [2] https://github.com/servo/servo/issues/33482 — servo/servo#33482, "Tracking: use Rust font libraries (HarfRust, Skrifa/Fontations, etc)"
- [3] https://github.com/harfbuzz/harfrust — HarfRust: README (what it is, "Matches HarfBuzz 15.2.0", major changes, conformance, performance), `HARFBUZZ.md` (test results, the nine failures), `CHANGELOG.md` (0.15.0 to 0.16.2)
- [4] https://crates.io/crates/harfrust — versions, licence (MIT), Rust 1.85, release dates
- [5] https://github.com/harfbuzz/rustybuzz — rustybuzz: README ("not developed further, unmaintained, and archived", "Matches harfbuzz v10.1.0", what it lacks); the repository is archived
- [6] https://crates.io/crates/rustybuzz — last release 0.20.1, 12 November 2024
- [7] https://github.com/servo/rust-harfbuzz — `harfbuzz-sys`; its commit "Update bundled harfbuzz to 14.2.1 (#278)"
- [8] https://github.com/servo/servo/commit/f8da2e904111 — Servo `main`, 9 December 2026, where upstream was read
- [9] https://github.com/web-platform-tests/wpt/tree/master/css/css-text/shaping — the reference tests for shaping (also in `tests/wpt/tests/css/css-text/shaping/`)
