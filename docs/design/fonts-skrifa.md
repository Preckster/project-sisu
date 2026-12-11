<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Replacing FreeType with Skrifa: the plan

- **Status:** proposed; it becomes the plan when its pull request is merged
- **Date:** 10 December 2026
- **Issue:** [#52](https://github.com/Preckster/project-sisu/issues/52)
- **Builds on:** the roadmap's [Engine](../../ROADMAP.md#engine) section ("Rust swaps", the row for fonts) and [decision record 0001](../decisions/0001-servo-fork-layout.md)

The roadmap replaces FreeType, a C library that Servo uses to read fonts on Linux, with Skrifa, a font reader written in Rust. This document says where FreeType is used today, what Servo already does with Rust font crates, what Servo's own project is doing about it, and how the swap can be made in steps that each build and each have a test. It also says how it will be shown that text looks the same afterwards, and says honestly where it will not.

**What was looked at.** Everything below was measured on 10 December 2026 unless a source says otherwise.

| | Version | Commit |
| --- | --- | --- |
| This repository | branch `dev` | `775045d92dcc6427deed109861ef939bafc25e45`, where the figures were taken. `dev` has since moved to `935f3f4f65`, which adds other tickets' documents, crates and `Cargo.lock` entries and no font code, and this pull request is made on that. Its font code is Servo's at the baseline `5118b4a`: `git diff 5118b4a 935f3f4f65 -- components/fonts components/shared/fonts` is empty. |
| Servo | `main` of `servo/servo`, read only | `f8da2e904111d7aafae4f15317f9ee543d0243ba`, 9 December 2026, 20:24 UTC |
| Skrifa, read-fonts, font-types | 0.49.0, 0.46.0, 0.12.7 | pinned in `Cargo.toml` (lines 93, 215, 241) and `Cargo.lock` |
| FreeType | `freetype-sys` 0.23.0, which compiles FreeType from source (`bundled`) or finds it with `pkg-config` | `Cargo.lock` |
| WebRender | `webrender` and `wr_glyph_rasterizer` 0.70.1 from crates.io | `Cargo.lock`; the source is the branch `0.70` of [`servo/webrender`](https://github.com/servo/webrender/tree/0.70), tip `d399b904fd` ("Bump version to 0.70.1") |
| HarfRust, HarfBuzz | `harfrust` 0.15.0, `harfbuzz-sys` 0.8.0 | `Cargo.lock` |

Paths without a link are in this repository, at the commit above. Line counts are `wc -l`. [How the figures were measured](#10-how-the-figures-were-measured) gives the commands.

## In brief

| Question | Answer |
| --- | --- |
| Where is FreeType used? | In two places that matter, and one that looked like a third. **(1)** Our own tree: three files of the crate `servo-fonts` (`components/fonts/platform/freetype/`: `font.rs`, `freetype_face.rs`, `library_handle.rs`; 828 lines, 45 distinct FreeType names), used on Linux, Android, OpenHarmony and FreeBSD. They give a font's glyph numbers, advances, ink boxes and line measurements. **(2)** WebRender's glyph rasteriser, `wr_glyph_rasterizer` 0.70.1, a crate from crates.io, which draws every glyph on screen on the same platforms (`src/platform/unix/font.rs`, 1,182 lines, 75 distinct FreeType names). **(3, not a real use)** `components/fonts/Cargo.toml` asks `harfbuzz-sys` for its `freetype` feature, which only declares one function of HarfBuzz's FreeType bridge that Servo never calls and makes `harfbuzz-sys` depend on the `freetype-sys` crate; the HarfBuzz that is compiled has no FreeType in it. This pull request removes it. macOS and Windows use no FreeType. |
| Is Servo already moving this way? | Yes. Servo's tracking issue [#33482](https://github.com/servo/servo/issues/33482) has the same goal ("Skrifa instead of FreeType") and names the two jobs, a Skrifa backend in `servo-fonts` and one in `wr_glyph_rasterizer`, both still open. Servo has made Skrifa the reader for everything except those two jobs, and HarfRust the default shaper. A Skrifa rasteriser for WebRender exists as an unmerged branch of `servo/webrender` (10 commits by one of Servo's maintainers, most of them of August 2026). A Skrifa backend for `servo-fonts` has no pull request. |
| Can the swap be made in steps? | Yes: eight, each of which builds and has a test (section 4). The first, [landed by this pull request](#7-what-this-pull-request-lands), is the measuring stick: a test that sets what FreeType says beside what Skrifa says, and a way to compare screenshots of the same page. |
| Will text look the same afterwards? | **Not exactly, and the plan says where.** For letters and numbers on Linux at the default hinting, FreeType returns every glyph advance as a whole number of pixels, and Skrifa returns the advance the font states. Text laid out with Skrifa's would be shorter or longer by up to half a pixel for every letter unless the swap rounds the same way, which the plan makes step 1's job: a sentence of 44 characters comes out as much as 21 pixels shorter, or 20 pixels longer, than with FreeType's advances (the monospaced face at 12.5 and at 24 pixels; section 3). FreeType measures the outline for a glyph's ink box where Skrifa by default reads the box the font states, which differs by up to 0.08 em in some of the fonts tested. Drawing the glyphs (step 4) will change the pixels at the edges of letters whatever is done, because the two rasterisers are different programs. Section 3 gives the numbers. |
| What could stop it? | Hinting: FreeType's automatic hinter gives light hinting on Linux, and Skrifa's hinter is a different implementation. Bitmap fonts (colour emoji) need their own work. And step 4 depends on a WebRender change that Servo has not merged. Section 6 lists the risks and what would settle each. |

## 1. What issue #52 asks for, and where it is

| Issue #52 asks | Where |
| --- | --- |
| Measure where FreeType and its bindings are used, with crates, files and platforms, at a named commit | [2.1](#21-where-freetype-is-used) |
| What Servo already does with Skrifa or other Rust font crates | [2.3](#23-what-servo-already-does-with-rust-font-crates) |
| Check upstream Servo's `main`: is Servo already moving this way? | [2.4](#24-upstream-servo) |
| `docs/design/fonts-skrifa.md`: the steps, each buildable and testable | [4](#4-the-steps) |
| The risks | [6](#6-risks) |
| How text rendering is compared before and after | [3](#3-how-freetype-and-skrifa-differ-today) and [5](#5-how-text-rendering-is-compared) |
| The first slice, or the proposed issues for the steps | [7](#7-what-this-pull-request-lands) and [8](#8-proposed-issues) |
| A test that shows text renders the same, or what differs and why | [3](#3-how-freetype-and-skrifa-differ-today), [5](#5-how-text-rendering-is-compared) |

## 2. What was measured

### 2.1 Where FreeType is used

At `775045d`. The words "platforms" below follow Rust's `target_os`: Linux includes OpenHarmony (`target_env = "ohos"`, which Rust builds as Linux).

**In our tree, code that calls FreeType.** All of it is in the crate `servo-fonts` (`components/fonts`). The module `platform::freetype` is the font backend for `linux`, `android` and `freebsd` (`components/fonts/platform/mod.rs`, lines 24 to 25 and 31 to 32).

| File | Lines | What it does with FreeType | Platforms |
| --- | --- | --- | --- |
| `components/fonts/platform/freetype/font.rs` | 432 | `PlatformFont`, the type through which the rest of the engine asks about a font. Calls `FT_Get_Char_Index` (character to glyph), `FT_Load_Glyph` (advance of a glyph, ink box of a glyph), reads the fields of `FT_FaceRec` and `FT_Size_Metrics` for the font's ascent, descent, line height, underline and size, and, for synthetic bold, `FT_GlyphSlot_Embolden`, `FT_Outline_Embolden` and `FT_MulFix`. | Linux, Android, FreeBSD |
| `components/fonts/platform/freetype/freetype_face.rs` | 281 | `FreeTypeFace`, a safe wrapper over `FT_Face`. Calls `FT_New_Memory_Face`, `FT_Done_Face`, `FT_Set_Char_Size` and `FT_Select_Size` (scalable fonts and bitmap strikes), `FT_Get_MM_Var`, `FT_Done_MM_Var` and `FT_Set_Var_Design_Coordinates` (variable fonts), and chooses the load flags from the hinting setting. | same |
| `components/fonts/platform/freetype/library_handle.rs` | 115 | One `FT_Library` for the whole process: `FT_New_Library`, `FT_Add_Default_Modules`, `FT_Done_Library`, with an allocator that counts the memory FreeType uses for the memory report (`MallocSizeOf`). | same |

The three files hold 45 distinct FreeType names (`FT_…`) and 34 lines with `unsafe`. The other files of the directory do not call FreeType: `mod.rs` (30 lines), `font_list.rs` (333, Fontconfig on Linux and FreeBSD), `android/font_list.rs` (590) and `android/xml.rs` (61), `ohos/font_list.rs` (593) and `ohos/font_cache.rs` (163). They belong to the module because they choose which fonts the backend is given.

**In our tree, the build and the packaging.** These do not call FreeType; they make it available or name it.

| File and line | What |
| --- | --- |
| `Cargo.toml:96` | `freetype-sys = "0.23"` (the workspace dependency) |
| `components/fonts/Cargo.toml:21–25` | the feature `bundled_freetype` = `freetype-sys/bundled` (compile FreeType from source instead of finding it with `pkg-config`) |
| `components/fonts/Cargo.toml:83` | `freetype-sys` as a dependency on Linux, Android and FreeBSD |
| `components/fonts/Cargo.toml:84` | `harfbuzz-sys` with its feature `freetype` on the same targets, when the optional feature `harfbuzz` is on. Not a use of FreeType's code: see the table below. |
| `components/fonts/Cargo.toml:94–95` | `freetype-sys` always bundled on Android and OpenHarmony |
| `components/servo/Cargo.toml:45, 68, 79` | `bundled` includes `bundled_freetype`; `bundled_freetype` passes it on; `dynamic_freetype` = `webrender/dynamic_freetype` |
| `ports/servoshell/Cargo.toml:61`, `ffi/capi/Cargo.toml:30` | pass on `bundled_freetype` |
| `components/media/examples/Cargo.toml:16` | `freetype-sys` bundled, "used only to force bundled to make it standalone for CI" |
| `python/servo/platform/linux_packages/apt/apt_common.txt:16`, `…/dnf/dnf_base.txt:4`, `…/xbps/xbps_base.txt:4`, `shell.nix:85` | the system packages and Nix inputs that `./mach bootstrap` and the Nix shell install: `libfreetype6-dev`, `freetype-devel`, `freetype` |
| `etc/about.hbs:62–227` | the text of the FreeType Project licence in the template from which the licence page is generated (`cargo about generate etc/about.hbs`, run by `python/servo/package_commands.py:632`) |
| `resources/resource_protocol/license.html` | the generated page itself: the FreeType Project licence, 35 lines that name FreeType (the first at line 71). This is what servoshell shows as its licence page (`ports/servoshell/protocols/servo.rs:71`); `etc/about.hbs` is only its template. |
| `components/fonts/tests/font_context.rs:5–7` | the unit tests of `servo-fonts` (four tests) are compiled only with `cfg(target_os = "linux")`, with the comment "only works on FreeType platforms as it requires being able to create local font identifiers from paths". They run through the FreeType backend, on Linux only; they do not run on Windows or macOS. Not a call to FreeType, but they depend on that backend being the one in use. |
| `components/shared/fonts/font_identifier.rs:40, 80–87` | a name, `face_index_for_freetype`: the way a font file's face index is packed, which Fontconfig and FreeType share. Fontconfig stays, so this is not FreeType code. |
| `docs/building.md:90`, `ROADMAP.md:69`, `docs/decisions/0001-servo-fork-layout.md:141` | documents that mention it |

No file under `.github/` mentions FreeType; the Linux job gets it from `./mach bootstrap`.

**Outside our files, in the dependency tree.** `Cargo.lock` has four crates that depend on `freetype-sys` (three after this pull request, see section 7): `freetype` (the bindings that WebRender uses), `harfbuzz-sys`, `servo-fonts` and `servo-media-examples`.

| Crate | What it does with FreeType | Platforms |
| --- | --- | --- |
| `wr_glyph_rasterizer` 0.70.1, in `webrender` 0.70.1 (crates.io; source [here](https://github.com/servo/webrender/blob/0.70/wr_glyph_rasterizer/src/platform/unix/font.rs)) | Draws every glyph that appears on screen: loads the glyph, applies the hinting, subpixel position, synthetic bold and slant, renders it to a bitmap, and decodes embedded bitmap glyphs. `src/platform/unix/font.rs`, 1,182 lines, 75 distinct FreeType names, 57 lines with `unsafe`. It uses the crate `freetype` 0.8.0 over `freetype-sys` 0.23.0. WebRender's features `static_freetype` (default) and `dynamic_freetype` choose between linking FreeType and loading it when the program runs; Servo exposes the second as `dynamic_freetype` in `components/servo/Cargo.toml:79`. | Linux, Android, OpenHarmony, FreeBSD (`cfg(any(target_os = "android", all(unix, not(any(target_os = "macos", target_os = "ios")))))`) |
| `harfbuzz-sys` 0.8.0 | **Not a use of FreeType's code.** (Read from the repository `servo/rust-harfbuzz`, where this version is the tip of `main`.) The feature `freetype`, which `components/fonts/Cargo.toml:84` asks for, makes `harfbuzz-sys` depend on the `freetype-sys` crate and declare one function of HarfBuzz's FreeType bridge, `hb_ft_font_create_referenced` ([`src/freetype.rs`](https://github.com/servo/rust-harfbuzz/blob/main/harfbuzz-sys/src/freetype.rs)). Its `build.rs` defines no `HAVE_FREETYPE` when it compiles the bundled HarfBuzz, so the bridge is not even built. Servo's HarfBuzz shaper (`components/fonts/shapers/harfbuzz.rs`) calls no `hb_ft_*` function: it makes the face from the font's tables (`hb_face_create_for_tables`) and gives HarfBuzz the glyph advances through callbacks. What the feature leaves behind is a dependency edge from `harfbuzz-sys` to `freetype-sys` in `Cargo.lock`. | Linux, Android, FreeBSD, and only with the feature `harfbuzz`, which is off by default |

**Platform by platform.**

| Platform | FreeType in the build? | Font backend in `servo-fonts` | Glyph rasteriser in WebRender |
| --- | --- | --- | --- |
| Linux, FreeBSD | Yes (compiled from source in the default build; the system's with `pkg-config` otherwise) | FreeType | FreeType |
| Android | Yes, always compiled from source | FreeType | FreeType |
| OpenHarmony | Yes, always compiled from source | FreeType | FreeType |
| macOS | No | Core Text | Core Text |
| Windows | No | DirectWrite | DirectWrite |

### 2.2 What each use is, and what replaces it in Skrifa

Of the calls in `servo-fonts`, only a few are about drawing; the rest ask a font a question that Skrifa answers from the font's tables.

| What `servo-fonts` asks FreeType | Where | What Skrifa gives |
| --- | --- | --- |
| Glyph for a character | `FT_Get_Char_Index`, `platform/freetype/font.rs:149–163` | `Font::charmap().map_unicode(c)` |
| Advance of a glyph, in pixels, for the hinting in use | `FT_Load_Glyph`, `font.rs:166–188`, with flags from `freetype_face.rs:42–55` and `196–207` | `Font::glyph_metrics().h_advance_exact(glyph)`, in font units, to scale. **Not the same number** (section 3). |
| Ink box of a glyph, unhinted | `FT_Load_Glyph` with `FT_LOAD_NO_HINTING`, `font.rs:335–354`; used by `measureText` of the 2D canvas | `glyph_metrics().extents(glyph)`. **Not the same number** (section 3). |
| Ascent, descent, line height, em size, underline, strike-out, x height | fields of `FT_FaceRec` and `FT_Size_Metrics`, with the `OS/2` table read by Skrifa already, `font.rs:190–324` | `Font::metrics()` and `Font::style_metrics()`. The same to 0.01 pixel (section 3), with one convention to take care of. |
| Pick a size; pick a strike of a bitmap font | `FT_Set_Char_Size`, `FT_Select_Size`, `freetype_face.rs:143–193` | `Font::bitmap_strikes()` for the strike; the scale is arithmetic |
| Apply variations | `FT_Get_MM_Var`, `FT_Set_Var_Design_Coordinates`, `freetype_face.rs:210–259` | `Font::instance_builder()`. `components/fonts/font.rs:355` builds such an instance already, for the descriptor and the shaper. |
| Synthetic bold: widen the glyph and its advance | `FT_GlyphSlot_Embolden`, `FT_Outline_Embolden`, `font.rs:182–184` and `395–432` | The advance is arithmetic (one forty-eighth of the em, added). The outline is WebRender's job (step 4). |
| Memory report for FreeType | `library_handle.rs` | Not needed: Skrifa allocates through Rust's allocator. |

### 2.3 What Servo already does with Rust font crates

| Crate | Where it is used |
| --- | --- |
| `skrifa` 0.49.0, `read-fonts` 0.46.0, `font-types` 0.12.7 | **Everything about a font except what section 2.1 lists.** `servo-fonts-traits` (`components/shared/fonts/lib.rs`) wraps one `skrifa::Font` per font in `SkrifaFont`, shared by every size and every use of that font, kept in two caches (`components/fonts/font_context.rs:81–117`, `system_font_service_proxy.rs`). Servo reads the weight, width, style and variation axes of a font from it for font matching (`font.rs:1338, 1516`), the baseline table (`font.rs:827`), tables for the shaper, and the vertical metrics and the advance of a glyph in vertical text (`font.rs:420–547`). On macOS and Windows the backend's `PlatformFont` also gives out a `SkrifaFont` (`create_skrifa_font`). |
| `harfrust` 0.15.0 | The default shaper: `harfrust` is a default feature of `servo` and of servoshell, and `components/layout/Cargo.toml:83` turns it on. It shapes from the `SkrifaFont`, and asks the platform backend only for two things through callbacks: the glyph for a character and the advance of a glyph (`components/fonts/shapers/harfrust.rs:195–216`). That is why the advance that the FreeType backend returns decides how wide text is today. HarfBuzz was optional (the feature `harfbuzz`; the preference `fonts_shaping_backend` chose `harfrust`, `harfbuzz` or `compare`); issue #70 removed it, and HarfRust is the only shaper. |
| `fontsan` 0.7.0, with `wuff` | Cleans web fonts (OpenType Sanitiser, C++) and decodes WOFF2 in Rust (`font_context.rs:1097, 1502`). Not part of this issue. |
| `skrifa` 0.44.0 through `glifo` 0.3.0, `vello_common` 0.2.0, `vello_cpu` 0.2.0 | **Glyph drawing, for the 2D canvas.** `components/canvas/vello_cpu_backend.rs:348, 455` draws text with `vello_cpu`, which turns glyphs to outlines with Skrifa and fills them itself. So the tree already has a Rust program that draws text from Skrifa, for canvas text. It is not used for the text of pages, which WebRender draws. |
| `skrifa` 0.49.0, `harfrust`, `vello_cpu` 0.4.0 through `epaint` 0.38.0 | servoshell's own interface (egui) shapes and draws its text with the same Rust stack. Not in the engine. |
| `ttf-parser` 0.25.1 | Through `ab_glyph` and `sctk-adwaita`, the window decorations on Wayland. Not in the engine. |
| `yeslogic-fontconfig-sys` 6 (C) | Finds system fonts on Linux and FreeBSD. It stays: Fontconfig has no Rust port that Servo uses. |

### 2.4 Upstream Servo

Read from `servo/servo` and `servo/webrender` with `gh api`, read only; nothing was written there.

- **The tracking issue** [#33482](https://github.com/servo/servo/issues/33482), "Tracking: use Rust font libraries (HarfRust, Skrifa/Fontations, etc)", open, led by one maintainer (`nicoburns`), last updated 5 October 2026. Its goal: "eliminate unsafe C code from Servo's handling of fonts as possible by porting Servo to use Rust equivalents of those libraries (HarfRust instead of HarfBuzz, Skrifa instead of FreeType, etc)". Its list: the WOFF2 pull request [#46439](https://github.com/servo/servo/pull/46439) (merged 16 July 2026), the HarfRust backend [#38707](https://github.com/servo/servo/pull/38707) (merged 21 November 2026), and two open items: "Add `skrifa` backend to `servo-fonts` crate" and "Add `skrifa` backend to `wr_glyph_rasterizer`", the second with a work-in-progress branch. It says that removing the CoreText and DirectWrite backends is "a non-goal", that the aim is to make it possible to build without them, and that whether to keep a FreeType backend long term "is an open question".
- **The branch** [`fontations`](https://github.com/servo/webrender/compare/0.70...fontations) of `servo/webrender`: ten commits by that maintainer on top of WebRender 0.70, eight of them dated 6 August 2026 (the other two carry the author dates 8 June 2026 and 3 June 2025). They add a rasteriser `wr_glyph_rasterizer/src/platform/fontations/font.rs` (863 lines) behind a Cargo feature `fontations`, with subpixel positioning, hinting options, transforms, synthetic bold and slant, variations, and bitmap glyphs (`sbix`, `CBDT`, `EBDT`); and it moves `FastTransform` into `webrender_api`. It draws with `vello_cpu` and `skrifa`. It is built on Skrifa 0.44 and `vello_cpu` 0.1; this tree has Skrifa 0.49 and `vello_cpu` 0.2. It has not been merged into WebRender, there is no pull request for it, and the releases `0.70` (0.70.1, 29 October 2026) and `0.71` (16 November 2026) do not have it.
- **`servo-fonts` on `main`:** `components/fonts/platform/freetype/` is there with the same five files, last touched on 8 December 2026 (OpenHarmony font collections). The open pull requests that touch fonts (list checked 10 December 2026) are about synthetic oblique ([#49620](https://github.com/servo/servo/pull/49620)), a cache of the font chosen for each character, and font lists for OpenHarmony and Android. None adds a Skrifa backend.
- **An open pull request that bears on step 5:** [#45281](https://github.com/servo/servo/pull/45281), "fonts/layout: Stabilize glyph positions across viewport resizes", by another maintainer (`mrobinson`), open since 1 June 2026, not merged. It says what section 3 measures: "Servo was using rounded glyph advances from FreeType", and changes the backend to read the unrounded advance (`linearHoriAdvance`) and snap the text origin to device pixels. If it lands, the advance of the FreeType backend stops being a whole number, the test's second limit (the distance from a whole pixel) fails at that merge, and the right response is to move the limit to "equal to Skrifa's advance to 1/64 pixel", which is the end state of step 5. Step 5 may then be done by Servo.
- **Related changes on `main` that matter here:** "Make a `skrifa::Font` for every Servo `Font`" ([#50059](https://github.com/servo/servo/pull/50059)), "Create a shared LRU-based system font and `skrifa::Font` cache" ([#50162](https://github.com/servo/servo/pull/50162)) and "Share more variation code between platforms" ([#50175](https://github.com/servo/servo/pull/50175)), all merged in November and December 2026. They make the Skrifa font the thing every platform shares, which is the step before a Skrifa backend.

So Servo is moving this way, slowly and in the open, with the groundwork done and the two remaining jobs not started in `servo-fonts` and unfinished (a branch, not a pull request) in WebRender. We do not open pull requests on Servo's repository (decision record 0001), so what Servo lands reaches us at the monthly merge, and the plan below is built to take it: where Servo will do a job, our step is to wait, to test its result and to carry its work, not to do it twice.

## 3. How FreeType and Skrifa differ today

The pull request that adds this document adds a test that measures it: [`preck/fonts-check/tests/freetype_vs_skrifa.rs`](../../preck/fonts-check/tests/freetype_vs_skrifa.rs). For each of five of the DejaVu fonts that the repository already carries for its tests (Sans, Sans Bold, Sans Oblique, Serif, Sans Mono), at six sizes (10, 12.5, 16, 24, 48 and 100 pixels), it makes the FreeType backend of `servo-fonts` (the real `PlatformFont`, with the real hinting setting) and a Skrifa reader of the same bytes, and looks up 314 characters (printable ASCII, Latin-1, Greek and Cyrillic, a CJK ideograph and a private use character), comparing the 311 for which the fonts have a glyph. It runs on Linux, in the Linux job of every pull request, and prints the table below with `cargo test -p preck-fonts-check -- --nocapture`. FreeType is the bundled one (`bundled_freetype`), so the result does not depend on the machine's.

The largest difference over the six sizes, per font (the test prints all 30 rows, and says where each maximum is). Pixels, except where it says em:

| Font | Advance, against Skrifa's | FreeType's advance from a whole pixel | Ink box, a side | Ink box, a side, in em | Font-wide measurements |
| --- | --- | --- | --- | --- | --- |
| DejaVu Sans | 0.5078 | 0.0000 | 0.0645 | 0.0017 | 0.0083 |
| DejaVu Sans Bold | 0.5039 | 0.0000 | 0.1973 | 0.0024 | 0.0083 |
| DejaVu Sans Oblique | 0.5078 | 0.0000 | 7.8594 | 0.0797 | 0.0083 |
| DejaVu Serif | 0.5078 | 0.0000 | 5.7168 | 0.0581 | 0.0083 |
| DejaVu Sans Mono | 0.4744 | 0.0000 | 1.5098 | 0.0155 | 0.0083 |

What this comes to in a line of text. The width of "The quick brown fox jumps over the lazy dog." (44 characters), with no kerning, from the advances of FreeType and from the advances of Skrifa, in pixels (the test prints it for all five fonts):

| Font | Size | FreeType | Skrifa | Skrifa less FreeType |
| --- | --- | --- | --- | --- |
| DejaVu Sans | 10 | 224.000 | 228.623 | +4.623 |
| DejaVu Sans | 12.5 | 287.000 | 285.779 | −1.221 |
| DejaVu Sans | 16 | 363.000 | 365.797 | +2.797 |
| DejaVu Sans | 24 | 553.000 | 548.695 | −4.305 |
| DejaVu Sans | 48 | 1,088.000 | 1,097.391 | +9.391 |
| DejaVu Sans | 100 | 2,283.000 | 2,286.230 | +3.230 |
| DejaVu Sans Mono | 10 | 264.000 | 264.902 | +0.902 |
| DejaVu Sans Mono | 12.5 | 352.000 | 331.128 | −20.872 |
| DejaVu Sans Mono | 16 | 440.000 | 423.844 | −16.156 |
| DejaVu Sans Mono | 24 | 616.000 | 635.766 | +19.766 |
| DejaVu Sans Mono | 48 | 1,276.000 | 1,271.531 | −4.469 |
| DejaVu Sans Mono | 100 | 2,640.000 | 2,649.023 | +9.023 |

The difference goes either way, so it cannot be corrected by a constant. In the monospaced face every glyph has the same advance, so FreeType rounds all 44 the same way: at 12.5 pixels the advance is 7.526 and FreeType gives 8, which is 0.474 too much for each glyph. (The widths are sums of advances: they leave out kerning, which the shaper adds, and every line break that depends on them.)

What the numbers say, which is the same in every font and at every size tested:

1. **The glyph for a character is the same.** No mismatch in 5 fonts and 6 sizes, over 314 characters: 311 that all five fonts have, and three that none has (U+03A2, which is unassigned; U+6C34, a CJK ideograph; U+E000, private use). Skrifa's glyph 0, "the font has none", is read as none, as FreeType's is.

2. **FreeType's advance is a whole number of pixels, always, and Skrifa's is the advance the font states.** The difference is therefore up to half a pixel (0.5078 at most, the extra 1/128 being FreeType's own precision of 1/64 pixel), and the advance returned by FreeType is within 0.0000 pixels of a whole number in every one of the 9,330 glyph and size pairs. It is not always Skrifa's advance *rounded*: where Skrifa's number is within 1/64 of a half, FreeType goes the other way. The cause is the hinting that the backend asks for. On Linux it is `FontHinting::Light` (`freetype_face.rs:32`), which becomes `FT_LOAD_TARGET_LIGHT` (`freetype_face.rs:42–55`), and FreeType then gives hinted advances. On Android and OpenHarmony the backend asks for no hinting (`freetype_face.rs:40`, `FT_LOAD_NO_HINTING`), and there the advances should be the exact ones, which the test does not check because the test runs on desktop Linux only.
   *The cause was checked*, in a scratch copy that was not committed: with `FALLBACK_HINTING_STYLE` set to `None` for one run of the test (the Android and OpenHarmony setting, applied on Linux), FreeType's advance differs from Skrifa's by at most 0.0078 pixel (1/128, FreeType's own precision), and is no longer a whole number (up to 0.5 pixel from one). The ink boxes and the font-wide measurements do not change.
   *Why it matters:* the default shaper, HarfRust, asks the backend for this number for every glyph (section 2.3), so on Linux today every line of text is a sum of whole pixels. A backend that returns Skrifa's exact advances would change the width of every line, would move line breaks, and would change layout on every page. Step 1 therefore keeps the rounding, and the change to exact advances is made on its own, later, where its effect on tests and pages can be seen (step 5).

3. **The ink box of a glyph differs by up to 0.08 em in two of the five fonts.** For the regular and bold sans the two agree to 0.0024 em (FreeType's precision, 1/64 pixel, is 0.0016 em at 10 pixels). For the oblique sans, the serif and the monospaced faces they differ by up to 0.0797, 0.0581 and 0.0155 em: 7.9 pixels at 100 pixels for the oblique. The cause: for a font with TrueType outlines and no variations, Skrifa returns the box that the font *states* in each glyph's header, and FreeType measures the outline itself, and DejaVu's stated boxes are looser than its outlines in these faces. Skrifa measures the outline when the font is varied, so the method is available; the replacement has to ask for it. *Why it matters:* only `measureText` of the 2D canvas uses the ink box (`components/script/dom/canvas/2d/canvas_state.rs:2780`), so no page layout depends on it; but canvas text metrics are tested by the web platform tests.

4. **The font-wide measurements agree to 0.0083 pixel**, which is the precision of `Au`, Servo's unit of 1/60 pixel. One thing to take care of: **Skrifa's underline position is the top edge of the underline and FreeType's is its centre.** The difference is half the thickness (2.2 pixels at 100 pixels for DejaVu Sans). The backend adds half a pixel to FreeType's position (`platform/freetype/font.rs:255`), and the vertical-text code that Servo already runs on Skrifa uses Skrifa's number as it is (`components/fonts/font.rs:493–500`); the two are different conventions in one crate today. A replacement must keep the horizontal one.

What the test does *not* show, and what covers it instead:

- **Drawing.** The test does not draw. The rasteriser is a different program in step 4 and cannot be made to give the same pixels; see section 5.
- **Hinting of the shapes**, **bitmap fonts**, **variable fonts**, **synthetic bold's outline**: not in the DejaVu set. Section 6 says what is needed for each.
- **Android, OpenHarmony and FreeBSD:** the same code, other hinting default, other fonts. Not measured, since the machine and the continuous checks run Linux on x86-64.
- **Windows and macOS:** untouched, so not measured.

## 4. The steps

Each step leaves the tree building, with its tests passing on Linux and on Windows, and is its own pull request. The first is this one. "Servo's files" counts the files of Servo that the step edits, because each costs something at every monthly merge (decision record 0001); new files under `preck/` and new files in the tree cost nothing.

**Step 0. The measuring stick.** Landed by this pull request. A crate `preck/fonts-check`, a test that sets FreeType beside Skrifa (section 3), a page of text and a command to render it with `preck-headless`, and a command that compares two screenshots (section 5). It changes the engine in no way. *Servo's files edited:* none (the lock file `Cargo.lock` gains the crate).

**Step 1. Read glyphs, advances, boxes and measurements with Skrifa, on Linux, behind a feature.** A new `PlatformFont` in a new `components/fonts/platform/skrifa/` (ours), chosen by a Cargo feature, `skrifa_backend`, that is off. It answers `glyph_index`, `glyph_h_advance`, `typographic_bounds`, `metrics` and `table_for_tag` from the shared `SkrifaFont`. It must stay inside the limits in the test: advances rounded to whole pixels when the hinting is not `None` (and left alone when it is), the ink box from the outline, the underline's centre, synthetic bold's advance. Variations come from the instance that `font.rs:355` already builds. *Test:* the test of step 0 is turned from "FreeType beside Skrifa reader" to "FreeType beside the new backend", with the limits cut to the precision of `Au` for advances (0.00) and to FreeType's 1/64 pixel for boxes; and the page of section 5 is rendered with and without the feature and must be the **same file, byte for byte**, because layout and drawing are both unchanged. *Servo's files edited:* `components/fonts/platform/mod.rs`, `components/fonts/Cargo.toml`, `components/servo/Cargo.toml`, `ports/servoshell/Cargo.toml` (a feature and its plumbing). This is the largest step in code but not in risk, because it touches no drawing.

*Landed (issue [#101](https://github.com/Preckster/project-sisu/issues/101)).* The backend is `components/fonts/platform/skrifa/font.rs`; the feature `skrifa_backend` is off by default and chooses it on Linux (not Android, OpenHarmony or FreeBSD), and `./mach build --features skrifa_backend` turns it on. The FreeType backend stays in the tree and still gives the list of fonts. What was found while making it:
- The advance is FreeType's arithmetic on Skrifa's number: scale by the 16.16 factor FreeType uses (`FT_DivFix`, `FT_MulFix`), then round to a whole pixel (`FT_PIX_ROUND`) while the hinting is not `None`. That gives FreeType's advance exactly, including the glyphs where Skrifa's number is within 1/64 of a half pixel; a plain `round()` would not. The test sets the limit for the advance at 0, with and without synthetic bold.
- The ink box is measured from the outline (`ControlBoundsSink`, the box of the points) and scaled the same way. It agrees with FreeType within 1/64 of a pixel, which is FreeType's own precision, for all five faces (the 0.08 em of section 3 is gone).
- The font-wide measurements are the FreeType backend's formulas on Skrifa's numbers, and agree to the pixel of `Au`.
- Variations come from the instance that `Font::new` builds (`copy_with_variations`); the test covers them with a variable font since issue [#103](https://github.com/Preckster/project-sisu/issues/103): a subset of Open Sans (SIL Open Font Licence 1.1, 97 KB, `components/fonts/tests/support/open-sans-variable`), compared at nine settings of `wght` and `wdth` (the minimum, default and maximum of each, both axes together, and two places between). Advances and font-wide measurements agree exactly; the ink boxes agree to 1/64 of a pixel at the default, to 2/64 at the ends of the axes and to 4/64 between them, at 100 px (0.0006 em; the limit is `VARIABLE_BOUNDS` in the test). Fonts of bitmaps are read through their strikes (step 2, below).
- *Servo's files edited, in all, six rather than the four listed above:* `components/fonts/platform/mod.rs`, `components/fonts/Cargo.toml`, `components/servo/Cargo.toml`, `ports/servoshell/Cargo.toml`, and two that the test needed. In `components/fonts/font.rs` the trait `PlatformFontMethods` returned `PlatformFont`, the type of whichever backend is chosen, from three of its methods; they return `Self` now, so that both backends can implement the trait in one program, which the test needs. In `components/fonts/platform/freetype/font.rs` the two fields of `FontTable` are `pub(crate)`, so that the Skrifa backend hands out the same type (the trait names the table type of the chosen backend). Neither changes what the default build does.
- *Screenshots:* the page of section 5, rendered with and without the feature, is the same file, byte for byte (220,160 bytes both).

**Step 2. Bitmap strikes and colour fonts in the Skrifa backend.** The FreeType backend picks the nearest strike of a bitmap font (colour emoji, `CBDT` and `sbix`), scales the metrics by the size actually used (`unscalable_font_metrics_scale`, `platform/freetype/font.rs:385`), and treats a bitmap font as scalable for its metrics when it has colour (`font.rs:234`). The Skrifa backend needs the same, from `bitmap_strikes()`. *Test:* a small bitmap-strike font must be added to the repository (one with a licence that allows it: Noto Color Emoji is under the SIL Open Font Licence, and a subset of a few glyphs is small); then the step-0 test is run on it. This step is separate because there is no such font in the tree today, so nothing tests it yet. *Servo's files edited:* none beyond step 1's.

*Landed (issue [#104](https://github.com/Preckster/project-sisu/issues/104)).* The Skrifa backend reads a font of bitmaps as FreeType does (`components/fonts/platform/skrifa/bitmap.rs`, called from `font.rs`). What was found while making it, from FreeType 2.13.2's source, which is what `freetype-sys` 0.23.0 bundles:
- **When FreeType does not scale a font.** A font with `CBLC` or `CBDT` has no outlines for FreeType, even if it has a `glyf` table, and a font with `sbix` is not scalable either; both are fonts of strikes. A font with outlines and `EBLC` (monochrome bitmaps, as some Chinese fonts have) is scalable, and FreeType uses its strike only when the size asked for is exactly the strike's. The backend copies the first two cases and **does not copy the third**: such a font is read through its outlines, as before.
- **The strike.** The choice is the loop of `FreeTypeFace::set_size` (`freetype_face.rs:171–186`), ported line for line. It prefers a larger strike to a smaller one, and it depends on the order of the strikes in the font: with strikes of 64, 20, 128 and 32 pixels, 70 pixels picks 32, not the next larger, 128. It is not Skrifa's `BitmapStrikes::glyph_for_size`, which would choose 128.
- **The advance.** For `CBDT` it is the one the strike states. For `sbix` it is the advance of `hmtx` at the strike's size, cut to whole pixels. A glyph the strike has no image for is an empty glyph with the advance of `hmtx`, which is not rounded. The advance is then scaled by the size asked for over the strike's size, as `unscalable_font_metrics_scale` does. Synthetic bold adds a twenty-fourth of the strike's size, rounded down to whole pixels (one at least), and only to a glyph that has an image (`FT_GlyphSlot_Embolden`, which `mozilla_glyphslot_embolden_less` leaves to FreeType for a glyph that is not an outline).
- **The ink box** is the strike's own (bearings and size of the image, in pixels of the strike, not scaled, as the FreeType backend does not scale them).
- **The font-wide measurements** are the strike's, repaired as FreeType repairs them (a strike that states no ascent or descent, or a descent of the wrong sign); with colour the em is the size asked for and the rest is scaled to it (Mozilla's bug 1267909, which the FreeType backend copies). FreeType gives the face an underline only if it has outlines, so a font without gets none.
- **The test fonts**, in `components/fonts/tests/support/bitmap-strikes/` with their licences: a four-glyph subset of Noto Color Emoji (`CBDT`, one strike of 109 pixels, SIL Open Font Licence, 8,544 bytes), and two small fonts made by the script next to them (Mozilla Public Licence 2.0; 3,116 and 3,216 bytes): a `CBDT` font with four strikes and a `sbix` font with outlines and four strikes, whose numbers are chosen so that every strike gives another advance for the same glyph. `cargo test -p preck-fonts-check` runs them at 18 sizes from 8 to 200 pixels through both backends and requires the same figures, with the same limits as for DejaVu (advances and font-wide measurements exact, the ink box to 1/64 of a pixel), and sets some picks by hand (which strike, and so which advance, for a size) so that two backends that were wrong in the same way would fail too.
- **Not covered.** No real font with `sbix` is in the tree: Apple Color Emoji is not free to copy, and the one small `sbix` font found (a Noto Handwriting subset in the test data of `googlefonts/fontations`) comes with no licence or provenance of its own, so the `sbix` font is made here. It has the table's layout, with the strikes in the order that tests the choice, but not the PNGs of a real emoji font. Strikes of a kind that Skrifa does not read (`sbix` images that are not PNG, bitmaps in a format Skrifa does not decode) are treated as missing, where FreeType returns an error for the glyph. Nothing here draws: WebRender still draws every glyph, with FreeType, until step 4.
- *Servo's files edited:* none. All of it is in `components/fonts/platform/skrifa/`, which is ours.

**Step 3. Make the Skrifa backend the default on Linux.** The feature `skrifa_backend` is turned on in `components/servo/Cargo.toml`. FreeType stays in the build, because step 4 has not happened, and the FreeType backend stays in the tree for one release as the fall-back. *Test:* the Linux and Windows jobs; the web platform tests of the text directories, run before and after (section 5, level 3), with no test that passed failing; the screenshots of section 5. *Servo's files edited:* `components/servo/Cargo.toml`.

*Landed (issue [#105](https://github.com/Preckster/project-sisu/issues/105)).* On Linux (not Android, OpenHarmony or FreeBSD) the default build now reads fonts with Skrifa. What was done, and what was found:
- **The default.** `skrifa_backend` is in the `default` of `components/servo/Cargo.toml`, and in `default_base` of `ports/servoshell/Cargo.toml`, because servoshell does not take the default features of `servo` (the comment at the top of that list says so). Two more places name the engine's features in full, because the workspace takes `servo` without its defaults, and got the feature added: `ffi/capi/Cargo.toml` (the C API) and `preck/shell/Cargo.toml` (our window). `preck-headless` runs whatever servoshell it is given, so it follows the build of servoshell.
- **The fall-back, for one release.** A feature `freetype_backend` in `servo-fonts`, `servo` and `servoshell` chooses the FreeType backend on Linux again, even with `skrifa_backend` on: `./mach build --features freetype_backend`. It wins over `skrifa_backend` because Cargo features can only be added and not taken away: `--no-default-features` would also drop the other default features, and the list of them is longer than the feature. The FreeType backend and the module of the Skrifa backend are both compiled in either case (the test of `preck/fonts-check` needs both); only the choice of `font` in `components/fonts/platform/mod.rs` changes. The feature goes with the FreeType backend, in step 6.
- **Windows and macOS.** Nothing changes. The feature is on there too, but every line that it controls is for `target_os = "linux"`, and the Windows and macOS backends are chosen by `target_os` as before.
- **The unit tests of `servo-fonts`** (`cargo test -p servo-fonts`, which `./mach test-unit` runs) now run the Skrifa backend: the dev-dependency of the crate on itself turns the feature on, because `cargo test -p servo-fonts` does not take the defaults of `servo`. Without that, the checks would have tested FreeType while the browser ships Skrifa.
- **Tests.** The web platform tests of the text directories: no test that passed in the baseline fails, and every difference is a test that also moves between two runs of the same binary ([`fonts-skrifa/baseline/README.md`](fonts-skrifa/baseline/README.md), "Step 3"). The page of section 5, rendered with the default build and with `--features freetype_backend`, is the same file, byte for byte, as in step 1.
- *Servo's files edited, in all, five rather than the one listed above:* `components/servo/Cargo.toml`, `ports/servoshell/Cargo.toml` (the default; and the fall-back's feature in both), `ffi/capi/Cargo.toml` (the default), `components/fonts/Cargo.toml` and `components/fonts/platform/mod.rs` (the fall-back's feature and the choice it makes, and in the first the dev-dependency), and, of ours, `components/fonts/platform/skrifa/mod.rs` (a comment) and `preck/shell/Cargo.toml` (the default). The fall-back feature is passed on by `servo` and `servoshell` only; `ffi/capi` and `preck-shell` have no pass-through for it, to keep the edits to Servo's files few (to build either with FreeType, add `servo/freetype_backend` to the features of the build). Upstream Servo's `main` (`6099a351`, 10 December 2026) has two commits to `components/fonts` since this tree's merge (`b5c82cf0`, baselines, and `7e190feb`, vertical text); they change `font.rs`, `font_context.rs`, `lib.rs` and the shapers and nothing in `platform/`, so they do not touch these files and the Skrifa backend does not name the type they rename.

**Step 4. Draw glyphs with Skrifa in WebRender.** This is the step with real change. WebRender's glyph rasteriser has to stop using FreeType on these platforms, by one of the three ways in [question 1](#9-questions-for-the-owner). The working branch at `servo/webrender` is the starting point; the work is bringing it to Skrifa 0.49, `vello_cpu` 0.2 and WebRender 0.70.1 or later, and then to parity: the light hinting, the subpixel rendering that WebRender's font settings ask for (`FontHinting::LCD`), the synthetic bold's outline (`mozilla_glyphslot_embolden_less`, which is `FT_Outline_Embolden` with half the strength of `FT_GlyphSlot_Embolden`) and the bitmap glyphs. *Test:* the screenshots of section 5; the reference tests; the number of pixels that differ is measured, looked at, and written down in the pull request. It will not be zero. *Servo's files edited:* the root `Cargo.toml` (a `[patch]` entry, or a version), `components/servo/Cargo.toml` and `deny.toml` if the source is not in the `servo` organisation on GitHub.

**Step 5. Exact advances.** Drop the rounding of step 1 on Linux where hinting is on, so that a glyph's advance is what the font says, as it should already be on Android and OpenHarmony (where no hinting is asked for; not measured there). This changes the width of text on every page and is a decision about how Servo should look, not about a font reader, so it comes as its own pull request with its own before and after. Servo's reference tests that depend on the exact width of text will have to be looked at one by one. *Servo's files edited:* the new backend only.

**Step 6. Remove FreeType from `servo-fonts`.** Delete `components/fonts/platform/freetype/{font.rs, freetype_face.rs, library_handle.rs}`, the dependency `freetype-sys` of `components/fonts/Cargo.toml`, and the features `bundled_freetype` and `dynamic_freetype` wherever they are passed on. Move the Android, OpenHarmony and FreeBSD font lists (`font_list.rs`, `android/`, `ohos/`) to wherever the Skrifa backend is, or leave the directory named `freetype`, which is the lesser change at merge time. `components/fonts/tests/font_context.rs` is compiled on Linux only because it needs the FreeType backend's way of making font identifiers from paths (section 2.1); with the backend gone it has to be made to work with the Skrifa backend's identifiers, and its `cfg(target_os = "linux")` can then be dropped so that the tests also run on Windows (which would make them a check of the Windows backend too). That is part of this step, not a later one: left alone, the tests would no longer work with the backend gone. *Test:* the Linux and Windows jobs, with `font_context.rs` running on both; building for Android and OpenHarmony, which the continuous checks do not do (section 6). *Servo's files edited:* `components/fonts/Cargo.toml`, `components/fonts/platform/mod.rs`, `components/servo/Cargo.toml`, `ports/servoshell/Cargo.toml`, `ffi/capi/Cargo.toml`, `components/media/examples/Cargo.toml`, `Cargo.toml`, `components/fonts/tests/font_context.rs`.

**Step 7. Remove FreeType from the build and the documents.** `python/servo/platform/linux_packages/*/…` (the three package lists), `shell.nix`, the licence text in the template `etc/about.hbs` and in the page generated from it, `resources/resource_protocol/license.html` (regenerate it with `cargo about generate etc/about.hbs`, as `python/servo/package_commands.py:632` does, which needs `cargo-about`; do it once nothing that is linked needs the FreeType licence), `docs/building.md:90`, and the roadmap's row. *Test:* `./mach bootstrap` and the build in a clean environment with no FreeType headers installed; `cargo tree -i freetype-sys` finds nothing; `grep -il freetype resources/resource_protocol/license.html etc/about.hbs` finds nothing, so the licence page servoshell shows no longer names FreeType. *Servo's files edited:* those listed.

One more removal is independent of these and is already made by this pull request: [the `freetype` feature of `harfbuzz-sys`](#7-what-this-pull-request-lands). It is small, because it was never a use of FreeType's code; it takes out a dependency edge and a binding that nothing calls.

## 5. How text rendering is compared

Four levels, from the cheapest to the dearest. Each says what it can show and what it cannot.

**Level 1: the numbers of section 3 (seconds).** `cargo test -p preck-fonts-check`. It shows that the glyphs, advances, boxes and measurements are the same, or by how much they differ. It cannot show anything about drawing. Every step that changes what `servo-fonts` returns has to keep it passing, or change a limit in the test and say why in its pull request.

**Level 2: the same page through `preck-headless`, compared pixel by pixel (a minute).** `preck/fonts-check/pages/text.html` is a page of text that uses only the DejaVu fonts of the repository, as web fonts, at sizes from 10 to 48 pixels: Latin, accents, Greek and Cyrillic, bold and oblique faces, a serif and a monospaced face, synthetic bold and oblique (a font with only one face asked for in bold and italic), underline and strike-through, small capitals, letter spacing, a fractional size with and without kerning, and a justified paragraph (where a change of a fraction of a pixel can move a line break). `preck/fonts-check/render-text-page.py OUT.png` renders it at a fixed window size, and `preck-fonts-check diff BEFORE.png AFTER.png` says how many pixels differ and by how much, with a nonzero exit code when they differ by more than `--max-pixels` and `--max-delta`. The renderer serves the checkout to the engine from a small web server on the loopback address (Servo does not load web fonts into a page opened from `file:`; found when the first version of this page did exactly that and fell back to the machine's fonts without saying so), drives `preck-headless webdriver`, and **checks that the fonts loaded**: the page sets its title to "all 4 font families loaded" only when its four families (sans, serif, monospaced, and the one used for synthetic bold) are in use, and the renderer takes the screenshot after that and exits with 1, saying so, if the page does not say it. Measured on 10 December 2026 in a debug build: with the right paths the title says so; with the paths of the first version it says "0 of 4 font families loaded" and the renderer fails, as it should. Rendered twice by the same build, the page gives the same file, byte for byte: both renderings were 220,160 bytes, `cmp` found no difference, and `preck-fonts-check diff` said `0 of 512000 pixels differ`. A copy of the page with one word changed on two lines (`dog` for `cat`) gave `2291 of 512000 pixels differ; largest difference in a channel: 255`, so the comparison does notice a change of a word. That is what makes the comparison meaningful. **What the screenshot shows, looked at:** every line is in its face: DejaVu Sans, Bold and Oblique for the first lines, DejaVu Serif and DejaVu Sans Mono for theirs, and the synthetic bold line in a bold made by the engine from the one regular face. **The synthetic oblique is not drawn: that line is upright**, because this Servo does not make a synthetic oblique (an open pull request of Servo's, [#49620](https://github.com/servo/servo/pull/49620), is about that). The line is left in the page on purpose: when a merge brings synthetic oblique in, the screenshot changes there and nowhere else, which is a change to expect and to explain, not to chase. What to expect:
- Steps 1 to 3 change what the font backend returns and nothing else: **the two screenshots must be identical**, and `diff` with its defaults, which allow no difference, is the test.
- Step 4 changes the rasteriser: **the layout must be identical and the glyph edges will differ.** To tell the two apart, the first thing checked is the text itself (the same words on the same lines: `preck-headless load … --text`), the second is the number of pixels that differ and where they are, by eye on the two images. The limit for step 4 is set from its first measurement, written down, and kept after.
- Step 5 changes the layout on purpose; the screenshots will differ and the pull request says how.

**Level 3: the web platform tests that draw text (an hour).** The reference tests of `css/css-fonts`, `css/css-text`, `css/css-text-decor`, `css/css-writing-modes`, `css/css-font-loading` and `css/WOFF2`, run with `./mach test-wpt` before and after the step, with the command and the way of counting of [`docs/design/boa-swap/baseline/README.md`](boa-swap/baseline/README.md). A test that passed before must pass after, or the pull request says which and why. The baseline on `dev` has one line for all of `css` (of the 21,066 reference tests without script, 19,088 are in `css`, and 2,139 of those are in `css-fonts`, `css-text`, `css-text-decor` and `css-font-loading`), not one for these directories, so the first thing to do for step 3 is to run the directories once on the commit before and record them: an issue of its own (section 8). It is dear in time, which is why it is not run for each step.

*Landed (issue [#102](https://github.com/Preckster/project-sisu/issues/102)).* The directories were run on `dev` (commit `222ebf5`) with FreeType and with `--features skrifa_backend`, twice each, and are recorded in [`fonts-skrifa/baseline/`](fonts-skrifa/baseline/README.md), one line per directory: of 4,847 tests, 3,012 pass completely, with either backend. No test differs between the two backends, apart from two that also differ between two runs of the same backend. The whole set takes about 7 minutes of test time for one backend, not an hour. The summary script has a new option, `--depth 2`, for a line per directory below `css`.

**Level 4: the checks that every pull request already runs (30 minutes).** The Linux and Windows jobs build the browser, run its smoke tests, and run the unit tests of `servo-fonts` (`components/fonts/tests/`). Of those, `font_template.rs` runs on every platform, and `font_context.rs`, the tests that load the DejaVu fonts through the real backend, is compiled for Linux only (section 2.1), so **on Windows these four tests do not run**; today they are a check of the FreeType backend and of nothing else, and the Windows job tests the fonts code only through `font_template.rs` and the smoke tests. Step 6 is the step that changes this. The Windows job is still the check that a step has not broken the platform that does not use FreeType, which is worth having: the Windows backend has to keep returning the same `SkrifaFont` for the same font.

*What is not covered.* No level compares against another browser. No level covers Android, OpenHarmony or FreeBSD, or a font that a user installed. Colour fonts are covered only by step 2's test fonts (section 4).

## 6. Risks

| Risk | What would settle it |
| --- | --- |
| **Hinting.** FreeType's automatic hinter in light mode changes advances (section 3) and shapes. Skrifa has its own hinting (an auto-hinter and a TrueType bytecode interpreter) that follows FreeType's algorithms but is not the same program. | Step 4's measurement of the pixels that differ, on a page of small sizes. If the differences show as worse text at 10 to 16 pixels, the choice is to run with no hinting and exact advances (the Android and OpenHarmony choice) on Linux too, which step 5 makes possible. |
| **Advance rounding.** A backend that does not round the way FreeType does changes the width of all text. | The test of section 3, which fails if advances stop being whole pixels while the hinting is on. |
| **The ink box.** A replacement that reads the box from the glyph header gets a looser one in some fonts. | The test of section 3 (0.08 em for the faces where it shows); the replacement has to measure the outline. |
| **Bitmap and colour fonts** (emoji). FreeType picks strikes and scales metrics; the Skrifa backend must do the same, and step 2's test fonts now test it (what they leave out is listed in step 2's account in section 4). | Step 2's test fonts, which are in the tree. |
| **Variable fonts.** DejaVu has no variations. The FreeType backend sets them on its own face and the Skrifa backend gets them from the instance the `Font` already builds, so the two could disagree. | A test with a variable font; the repository has none for this (the web platform tests have some). Step 1 must add one or say that it did not. *Done in #103: Open Sans, a subset, in the test of step 1.* |
| **WebRender is not ours.** Step 4 depends on a rasteriser that is not merged in Servo and is built on older versions of Skrifa and `vello_cpu`. | [Question 1](#9-questions-for-the-owner); the next monthly merge, which shows whether Servo has moved. |
| **Servo may do steps 1 and 4 itself.** Then ours is wasted work, and a merge is harder. | Read the tracking issue and `components/fonts/platform/` at each monthly merge before starting a step. The plan does steps 0, 2 and 5 first, which Servo does not plan. |
| **The two Skrifa versions.** The tree has Skrifa 0.49 (fonts) and 0.44 (canvas, through `glifo`). A rasteriser from the 0.70 branch is on 0.44. | Updating the branch to 0.49 is part of step 4. |
| **Platforms the continuous checks do not build.** Android, OpenHarmony and FreeBSD use the same backend and the same code to remove. | Step 6 has to be built for them by hand; it says so in its pull request. |
| **Merge cost.** Every Servo file a step edits can conflict at each monthly merge. | Section 4 counts them: step 1 edits four, step 6 seven, the others one or none. All are manifests and one module list, not logic. |
| **Skrifa's API moves.** Skrifa went from 0.44 to 0.50 between July and December 2026, and `skrifa::Font` in 0.49 is a new type. | Servo bumps Skrifa often; we take it at the merge. The test of section 3 shows if a bump changes a number. |

## 7. What this pull request lands

1. **This document.**
2. **`preck/fonts-check`, a crate of ours** (`preck-fonts-check`, in the workspace by the pattern `preck/*`):
   - `src/reader.rs`: Skrifa's answer to each of the four questions of `servo-fonts`, in the same units, so that the test and, later, the backend share one reading;
   - `tests/freetype_vs_skrifa.rs`: the test of section 3, Linux only, run by the Linux job;
   - `src/png.rs`, `src/main.rs`: `preck-fonts-check diff`, the screenshot comparison, with unit tests that run everywhere;
   - `pages/text.html` and `render-text-page.py`: the page of section 5, level 2, and the renderer that waits for its fonts to load, takes the screenshot and refuses one made without them.
3. **A step in the Linux job** (`.github/workflows/build-linux.yml`) that runs `cargo test -p preck-fonts-check`, and the paragraph for it in `docs/checks.md`. `./mach test-unit` does not cover `preck/`.
4. **One Servo file, one line:** `components/fonts/Cargo.toml:84`, `harfbuzz-sys` no longer asks for its `freetype` feature. Nothing in Servo's code uses what the feature gives (section 2.1), so nothing that Servo does changes, and the default build, which has the feature `harfbuzz` off, is unchanged. It was checked by building and testing the crate with `--features harfbuzz`: `cargo test -p servo-fonts --features harfbuzz` builds HarfBuzz from source and passes its tests, and `cargo tree -p servo-fonts --features harfbuzz -e features -i harfbuzz-sys` shows that the only feature of `harfbuzz-sys` that `servo-fonts` enables is `bundled`. `Cargo.lock` loses the line that made `harfbuzz-sys` depend on `freetype-sys`. It is a small change: no FreeType code was linked through the feature. It takes out a dependency edge, which leaves the two real uses.

How it was checked is in section 10. **Servo's own files edited, in all:** `components/fonts/Cargo.toml` (one line) and `Cargo.lock` (the new crate, and the line it loses). The workflow and `docs/checks.md` are ours.

## 8. Proposed issues

Not filed: workers do not file issues. Each is sized for one pull request, with its test.

1. **Fonts: a Skrifa backend for `servo-fonts` on Linux, behind a feature** (step 1). Test: the step-0 test against the new backend, and byte-identical screenshots.
2. **Fonts: bitmap strikes and colour fonts in the Skrifa backend, with a test font** (step 2). Needs a decision on which font to add (Noto Color Emoji subset, OFL).
3. **Fonts: baseline of the text web platform tests** (level 3 of section 5): run `css/css-fonts`, `css/css-text`, `css/css-text-decor`, `css/css-writing-modes`, `css/css-font-loading`, `css/WOFF2` and `css/css-inline` on `dev` with FreeType, and record them as the SpiderMonkey baselines were. About an hour of test time. This comes before step 3.
4. **Fonts: a variable font in the font tests** (step 1's risk): add a small variable font to `components/fonts/tests/support` and extend the test of step 0 to variations.
5. **Fonts: the rasteriser for WebRender** (step 4), after question 1 is answered. Probably two issues: bring the `fontations` branch up to the versions in this tree; then parity and the screenshot measurement.
6. **Fonts: exact advances on Linux** (step 5).
7. **Fonts: remove FreeType from `servo-fonts`, the features and the packages** (steps 6 and 7).
8. **Fonts: remove HarfBuzz** is not on this list: it belongs to the roadmap's row for shaping. Until it was removed, `--features harfbuzz` builds compiled HarfBuzz from source (C++); issue #70 removed it, and the feature is gone.

## 9. Questions for the owner

1. **How should WebRender draw glyphs with Skrifa?** Three ways, and it is a choice of what we depend on, not only of code. (a) **Carry Servo's `fontations` branch**: a `[patch]` in `Cargo.toml` pointing at the `servo/webrender` repository, which `deny.toml` already allows because it is in the `servo` organisation. Cheapest to start, and the code is Servo's maintainer's. Risk: it is a work-in-progress branch that may change or vanish. (b) **Wait for Servo to merge it** and take it with a monthly merge. Cheapest in work, and means FreeType stays for as long as Servo takes (the tracking issue shows no date). (c) **Fork WebRender into `Preckster/webrender`** and carry the branch there. Most control, but it is a second repository to keep up to date, and `deny.toml` would have to allow it. I recommend (a) for the first measurements and (b) for the decision to ship; the answer is wanted before step 4, not before steps 1 to 3.
2. **Should macOS and Windows also read fonts with Skrifa?** The roadmap row says "FreeType → Skrifa", and FreeType is not used on either. Servo calls removing the system backends a non-goal. This plan leaves them alone. If the answer is that all platforms should use Skrifa, there is more work than this plan has, and the round trip through the system's rasteriser goes with it.
3. **Is it acceptable for text on Linux to change width in step 5?** Whole-pixel advances are what Servo has on Linux now. Exact advances look better at some sizes and worse at others with light hinting, and break pixel-exact reference tests that depend on it. If the answer is no, step 5 is dropped and the rounding stays.

## 10. How the figures were measured

On the commit `775045d92dcc6427deed109861ef939bafc25e45` of `dev`, with this pull request's files added.

- **Uses of FreeType in the tree:** `git ls-files | grep -v -E '^(tests/wpt|third_party)' | xargs grep -il -E 'freetype|skrifa|read-fonts|font-types|fontations|ttf-parser|allsorts|swash|harfbuzz|fontconfig|fontkit|read_fonts'` for the list of files, then each file read; `grep -c -E '\bFT_[A-Za-z0-9_]+'` and `grep -h -o -E '\bFT_[A-Za-z0-9_]+' … | sort -u | wc -l` for the counts of names (45 across the three files; 75 in WebRender's `unix/font.rs`); `grep -c unsafe` for the lines with `unsafe` (34 and 57); `wc -l` for the lines.
- **Dependency graph:** `Cargo.lock`, read for every package that lists `freetype-sys`, `freetype`, `skrifa`, `read-fonts`, `harfrust`, `ttf-parser` or `glifo` as a dependency.
- **WebRender:** `gh api repos/servo/webrender/contents/wr_glyph_rasterizer/src/platform/unix/font.rs?ref=0.70`; the branch with `gh api repos/servo/webrender/compare/0.70...fontations`.
- **Upstream Servo:** `gh api repos/servo/servo/commits/main`, `gh issue view 33482 --repo servo/servo`, `gh search issues --repo servo/servo freetype`, `gh search prs --repo servo/servo skrifa`, `gh api 'repos/servo/servo/pulls?state=open'` filtered for font, skrifa, freetype and fontations in the title; `gh api 'repos/servo/servo/commits?path=components/fonts/platform/freetype'`. Reading only.
- **The test and the screenshots:** on Linux, in a debug build, with Rust 1.99.1 and the commands below, from the root of the checkout.

```sh
cargo test -p preck-fonts-check -- --nocapture       # the table of section 3
./mach build && ./mach build -p preck-headless        # then:
preck/fonts-check/render-text-page.py before.png
preck/fonts-check/render-text-page.py again.png
cmp before.png again.png && target/debug/preck-fonts-check diff before.png again.png
```

What these printed on 10 December 2026, on a debug build of this branch (Linux, FreeType 2.13.2 as bundled by `freetype-sys` 0.23.0). The port in each address is a free one that the script chose; it differs from run to run:

```console
$ preck/fonts-check/render-text-page.py before.png
url:        http://127.0.0.1:36881/preck/fonts-check/pages/text.html
title:      Text through the font reader: all 4 font families loaded
screenshot: before.png (220160 bytes)
$ preck/fonts-check/render-text-page.py again.png
url:        http://127.0.0.1:38395/preck/fonts-check/pages/text.html
title:      Text through the font reader: all 4 font families loaded
screenshot: again.png (220160 bytes)
$ cmp before.png again.png && target/debug/preck-fonts-check diff before.png again.png
0 of 512000 pixels differ; largest difference in a channel: 0; sum of differences: 0
```

With the word changed on two lines of the page, `preck-fonts-check diff before.png changed.png` printed `2291 of 512000 pixels differ; largest difference in a channel: 255; sum of differences: 718652` and exited with 1.

With the `@font-face` paths of the first version of the page (one `../` short), the renderer printed `title:      Text through the font reader: 0 of 4 font families loaded` and `render-text-page.py: the web fonts of the page did not all load (see the title above); the screenshot is not the one the plan compares`, and exited with 1. Its screenshot, 235,806 bytes, is in the machine's own fonts, which is how the first version went wrong unseen.

The web platform tests (level 3) were **not** run for this pull request: it changes no behaviour of the engine, and an hour of test time is not spent on it. They are the work of the third proposed issue.
