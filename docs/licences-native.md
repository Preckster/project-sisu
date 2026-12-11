<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Native libraries: what travels with a build, and under which licence

Issue #191, from the licence review (#173). The licence page of a build is made from Rust crates ([licences.md](licences.md), `etc/about.hbs`). This page lists the rest: every library that is **not** a Rust crate and that is either copied beside the programs or compiled into them. For each one it says the version, the licence, where the licence text is, and how a published build gives its notice. It ends with the decision about GStreamer ([section 4](#4-gstreamer-what-to-do)).

The releasing steps ([releasing.md](releasing.md), step 4) hold this page to a rule: each library of a package has its place here. Each file name is written out in full in the tables, so that `unzip -Z1 <zip> | grep -i '\.dll$'` can be read against them.

**What this page covers and does not cover**

- **Covered:** the Windows download (x86-64) and the Linux build (x86-64, glibc), for the programs `preck-shell` and `servoshell`, in their default build (`./mach build`, `./mach build -p preck-shell`). Features that are off by default are not covered: the `boa` feature in particular replaces SpiderMonkey, and has not been looked at for this page.
- **Not covered:** the crates (the licence page and the `Dependencies` check, [checks.md](checks.md#dependencies)); Servo's own files and ours ([licences.md](licences.md)); what the build needs only while it is being made (the C and C++ compilers, `libclang` for `bindgen`, CMake, NASM, Python, the Windows SDK): none of it is in a package. macOS is not built; [section 3](#3-macos).
- **Checked against:** the Windows files of two real downloads, the test build of commit `4d5f3b8` (a debug build, artefact `windows-test-build-4d5f3b8…`) and the published test release `v0.2.0-rc.1` (a release build): 91 DLLs, and the same 91 in both. The linked code against `Cargo.lock` of `dev` at `b5ce8a5` (`cargo tree` ran in the build container on a tree whose `Cargo.lock` is that of `dev` a few commits earlier, with one line of difference) (for both targets: which crates have a `links` key or a C or C++ build step), against the sources of those crates, and against the object files that a Linux debug build made from them. The Linux libraries against `readelf` and `ldd` of a debug build in the team's container (Debian 13). 11 December 2026.

## How a published build gives its notice

| Where | What it holds | Which libraries |
| --- | --- | --- |
| `licences\` in the Windows zip | A licence text for each library whose DLL is in the zip, and `index.txt`, which says which text covers which DLL, what the library is and where its source is. The texts are in [`docs/third-party-licences/windows-build/`](third-party-licences/windows-build/). The download fails to be made if a DLL has no line in `index.txt` ([checks.md](checks.md#the-windows-download)). | Every DLL of [section 1.1](#11-files-beside-the-programs) |
| The licence page of the program (`etc/about.hbs`, section "Libraries that are not Rust crates") | The notice and licence text of each library of [section 1.2](#12-code-compiled-into-the-programs), put in as they stand in the sources. It is the page that shows the licences of the crates, and is shown by the program ([releasing.md](releasing.md), step 3). | Every library of section 1.2 |
| `LICENSE`, `SOURCE.txt`, `README.txt` in the zip | The licence of the programs, the commit that was built with the address of its source, and a pointer to `licences\index.txt`. | The programs; source of the whole build |
| This repository, at the commit named in `SOURCE.txt` | The source of the programs and of `Cargo.lock`, which names the exact version of each crate, so also of the C and C++ code that is inside the crates. | All code linked into the programs |

Where a licence asks for more than a notice (the LGPL, [section 4](#4-gstreamer-what-to-do)), that section says what is done and what is not.

## 1. Windows (x86-64)

### 1.1 Files beside the programs

`./mach build` copies these beside the programs: ANGLE's two DLLs (`copy_windows_dlls_to_build_directory` in `python/servo/build_commands.py`), GStreamer's DLLs (the lists in `python/servo/gstreamer.py` and `components/servo/gstreamer_plugin_lists/`, from the GStreamer 1.22.8 build that the Servo project keeps in `servo-build-deps`), and Microsoft's runtime DLLs. The DLLs of the package are the same 91 files in a debug and in a release download. Every one is a separate file that a person can replace.

Versions are those the DLL itself reports (read with `strings`), except where the table says "recipe": then the version is the one in Cerbero's recipe for the tag 1.22.8 and has not been read from the DLL. "Text" is a file in `licences\`.

| Library | Version | Files | Licence | Text | Source |
| --- | --- | --- | --- | --- | --- |
| GStreamer libraries (21) | 1.22.8 | `gstapp-1.0-0.dll`, `gstaudio-1.0-0.dll`, `gstbase-1.0-0.dll`, `gstcodecparsers-1.0-0.dll`, `gstcontroller-1.0-0.dll`, `gstfft-1.0-0.dll`, `gstgl-1.0-0.dll`, `gstnet-1.0-0.dll`, `gstpbutils-1.0-0.dll`, `gstplay-1.0-0.dll`, `gstplayer-1.0-0.dll`, `gstreamer-1.0-0.dll`, `gstriff-1.0-0.dll`, `gstrtp-1.0-0.dll`, `gstrtsp-1.0-0.dll`, `gstsctp-1.0-0.dll`, `gstsdp-1.0-0.dll`, `gsttag-1.0-0.dll`, `gstvideo-1.0-0.dll`, `gstwebrtc-1.0-0.dll`, `gstwebrtcnice-1.0-0.dll` | LGPL 2.1 or later | `GStreamer-COPYING.txt` | gstreamer.freedesktop.org/src (gstreamer, gst-plugins-base, gst-plugins-good, gst-plugins-bad, gst-libav) |
| GStreamer plug-ins (36) | 1.22.8 | See the next table | LGPL 2.1 or later; `gstdtls.dll` is BSD (2-clause) | `GStreamer-COPYING.txt`; none for `gstdtls.dll`'s own BSD notice (see [section 4](#4-gstreamer-what-to-do)) | as above |
| FFmpeg (5) | 5.0.3 (libavcodec 59.18.100); built with `--disable-nonfree --disable-version3` and without `--enable-gpl`, so LGPL 2.1 or later (each DLL reports "LGPL version 2.1 or later") | `avcodec-59.dll`, `avfilter-8.dll`, `avformat-59.dll`, `avutil-57.dll`, `swresample-4.dll` | LGPL 2.1 or later | `FFmpeg-COPYING.LGPLv2.1.txt` | ffmpeg.org/releases (5.0.3) |
| GLib (4) | 2.74.4 (recipe) | `glib-2.0-0.dll`, `gio-2.0-0.dll`, `gmodule-2.0-0.dll`, `gobject-2.0-0.dll` | LGPL 2.1 or later | `LGPL-2.1.txt` | download.gnome.org/sources/glib/2.74 |
| GNU gettext, libintl | not read from the DLL | `intl-8.dll` | LGPL 2.1 or later | `LGPL-2.1.txt` | ftp.gnu.org/gnu/gettext |
| libnice | 0.1.21 (recipe) | `nice-10.dll` | LGPL 2.1 or later (also offered under the MPL 1.1) | `LGPL-2.1.txt` | nice.freedesktop.org/releases |
| OpenSSL | 1.1.1s, 1 November 2022 | `libssl-1_1-x64.dll`, `libcrypto-1_1-x64.dll` | OpenSSL licence and original SSLeay licence | `OpenSSL-1.1.1-LICENSE.txt` | github.com/openssl/openssl, tag `OpenSSL_1_1_1s` |
| libffi | not read from the DLL | `ffi-7.dll` | MIT | `libffi-LICENSE.txt` | github.com/libffi/libffi |
| bzip2 | 1.0.8 (recipe) | `bz2.dll` | BSD-style | `bzip2-LICENSE.txt` | sourceware.org/bzip2 |
| Graphene | 1.10.8 (recipe) | `graphene-1.0-0.dll` | MIT | `graphene-LICENSE.txt` | github.com/ebassi/graphene |
| libjpeg-turbo | 1.5.3 | `libjpeg-8.dll` | BSD-style (the IJG licence, BSD 3-clause and the zlib licence) | `libjpeg-turbo-LICENSE.txt` | libjpeg-turbo.org |
| libogg | 1.3.5 (recipe) | `libogg-0.dll` | BSD 3-clause | `libogg-COPYING.txt` | xiph.org/downloads |
| libvorbis | 1.3.6 | `libvorbis-0.dll`, `libvorbisenc-2.dll` | BSD 3-clause | `libvorbis-COPYING.txt` | xiph.org/downloads |
| libtheora | 1.1.1 (recipe) | `theora-0.dll`, `theoradec-1.dll`, `theoraenc-1.dll` | BSD 3-clause | `libtheora-COPYING.txt` | xiph.org/downloads |
| Opus | 1.3.1 | `opus-0.dll` | BSD 3-clause | `opus-COPYING.txt` | opus-codec.org/downloads |
| Orc | 0.4.34 | `orc-0.4-0.dll` | BSD 2-clause | `orc-COPYING.txt` | gstreamer.freedesktop.org/src/orc |
| PCRE2 | 10.42 | `pcre2-8-0.dll` | BSD | `pcre2-LICENCE.txt` | github.com/PCRE2Project/pcre2 |
| libpng | 1.6.37 | `libpng16-16.dll` | PNG Reference Library licence | `libpng-LICENSE.txt` | libpng.org |
| zlib | 1.2.12 | `z-1.dll` | zlib licence | `zlib-LICENSE.txt` | zlib.net/fossils |
| winpthreads (mingw-w64) | not read from the DLL | `libwinpthread-1.dll` | MIT | `winpthreads-COPYING.txt` | mingw-w64.org |
| ANGLE | the ANGLE sources of Firefox 153.3.0 ESR (commit `861fdeb0d32f`), built by the `mozangle` crate 0.7.1 | `libEGL.dll`, `libGLESv2.dll` | BSD 3-clause | `ANGLE-LICENSE.txt` | github.com/servo/mozangle and chromium.googlesource.com/angle/angle |
| Microsoft Visual C++ runtime | the one of the Visual Studio 2022 on the build machine; not read from the DLLs | `msvcp140.dll`, `vcruntime140.dll` | Microsoft's terms for redistributable code | `Microsoft-VC-Redist.txt` (a pointer only: see [section 5](#5-what-is-not-settled)) | Microsoft |
| Universal C runtime, forwarder | the one of the Windows SDK on the build machine | `api-ms-win-crt-runtime-l1-1-0.dll` | Microsoft's terms for redistributable code | `Microsoft-VC-Redist.txt` | Microsoft |

The plug-ins, the licence each states in its own plug-in descriptor (read with `strings`), and what each is for. They come from the GStreamer modules `gstreamer`, `gst-plugins-base`, `gst-plugins-good` and `gst-plugins-bad`, except `gstlibav.dll` (`gst-libav`) and `gstnice.dll` (libnice); which module holds which plug-in has not been checked one by one.

| File | What it does | Licence |
| --- | --- | --- |
| `gstapp.dll` | Lets the program feed data into, and take data out of, a pipeline | LGPL |
| `gstaudiobuffersplit.dll` | Cuts audio into equal buffers | LGPL |
| `gstaudioconvert.dll` | Converts the sample format of audio | LGPL |
| `gstaudiofx.dll` | Audio effects | LGPL |
| `gstaudioparsers.dll` | Reads the frames of AAC, MP3, AC-3 and other audio | LGPL |
| `gstaudioresample.dll` | Changes the sample rate of audio | LGPL |
| `gstautodetect.dll` | Picks the audio and video output | LGPL |
| `gstcoreelements.dll` | The basic elements (queues, tees, file source) | LGPL |
| `gstdeinterlace.dll` | Removes interlacing from video | LGPL |
| `gstdtls.dll` | DTLS encryption for WebRTC; uses OpenSSL | BSD 2-clause (Ericsson AB, 2014) |
| `gstgio.dll` | Reads and writes through GIO | LGPL |
| `gstid3demux.dll`, `gstid3tag.dll` | Read and write ID3 tags | LGPL |
| `gstinterleave.dll` | Joins and splits audio channels | LGPL |
| `gstisomp4.dll` | MP4 and QuickTime files | LGPL |
| `gstlibav.dll` | Audio and video decoders and encoders of FFmpeg: H.264, H.265, AAC, MP3 and many more | LGPL (from `gst-libav`, with FFmpeg's LGPL) |
| `gstmatroska.dll` | Matroska and WebM files | LGPL |
| `gstnice.dll` | ICE connection set-up for WebRTC, with libnice | LGPL |
| `gstogg.dll` | Ogg files | LGPL |
| `gstopengl.dll` | Video through OpenGL | LGPL |
| `gstopus.dll` | Opus audio, with libopus | LGPL |
| `gstplayback.dll` | `playbin` and `decodebin`: the elements that choose what to decode | LGPL |
| `gstproxy.dll` | Joins two pipelines | LGPL |
| `gstrtp.dll`, `gstrtpmanager.dll` | RTP, for WebRTC | LGPL |
| `gsttheora.dll` | Theora video, with libtheora | LGPL |
| `gsttypefindfunctions.dll` | Recognises the format of a file | LGPL |
| `gstvideoconvertscale.dll` | Converts and scales video | LGPL |
| `gstvideofilter.dll` | Video filters | LGPL |
| `gstvideoparsersbad.dll` | Reads the frames of H.264, H.265, MPEG and other video | LGPL |
| `gstvolume.dll` | Volume | LGPL |
| `gstvorbis.dll` | Vorbis audio, with libvorbis | LGPL |
| `gstvpx.dll` | VP8 and VP9 video, with libvpx 1.12.0 built into the plug-in (BSD 3-clause with a patent grant: `libvpx-LICENSE.txt`, `libvpx-PATENTS.txt`) | LGPL |
| `gstwasapi.dll` | Audio output through Windows (WASAPI) | LGPL |
| `gstwavparse.dll` | WAV files | LGPL |
| `gstwebrtc.dll` | WebRTC; uses OpenSSL | LGPL |

### 1.2 Code compiled into the programs

`servoshell.exe` and `preck-shell.exe` contain C and C++ code from other projects, inside crates. They are listed by the crate that brings them (found by `links` keys and C or C++ build steps in `cargo metadata`, for the target `x86_64-pc-windows-msvc`), with the version found in the crate's source and the licence file that the crate carries. The notice of each is in the licence page, section "Libraries that are not Rust crates".

| Library | Version | Brought by | Licence | Notes |
| --- | --- | --- | --- | --- |
| SpiderMonkey | Firefox 153.8.0 | `mozjs_sys` 153.8.0-0 | MPL 2.0 | The source of the crate is the source that the licence asks for: `Cargo.lock` names it, and it is at github.com/servo/mozjs and crates.io. The licence text is on the page with the other MPL 2.0 code. |
| ICU (C++) | 78.3 | `mozjs_sys` | Unicode licence 3.0, with the other notices of ICU's `LICENSE` | Built into SpiderMonkey (about 370 object files). The whole `LICENSE` of ICU 78.3 is on the page. |
| Irregexp (V8) | the copy in SpiderMonkey | `mozjs_sys` | BSD 3-clause (V8 project authors) | `js/src/irregexp/LICENSE.v8` |
| double-conversion | the copy in SpiderMonkey | `mozjs_sys` | BSD 3-clause (V8 project authors) | `mfbt/double-conversion/LICENSE`; the same text as Irregexp's |
| fdlibm | the copy in SpiderMonkey | `mozjs_sys` | BSD 2-clause (FreeBSD Project) | `modules/fdlibm/src/LICENSE` |
| LZ4 | 1.10.0 | `mozjs_sys`; also `fontsan` | BSD 2-clause (Yann Collet) | `mozglue/static/lz4/LICENSE` |
| xxHash | the copy in SpiderMonkey | `mozjs_sys` | BSD 2-clause (Yann Collet) | In `mozglue/static/lz4`; the notice is the header of `xxhash.c` |
| xsum | the copy in SpiderMonkey | `mozjs_sys` | MIT (Radford M. Neal) | `js/src/xsum/LICENSE` |
| {fmt} | the copy in SpiderMonkey | `mozjs_sys` | MIT | `third_party/fmt/LICENSE` |
| gemmology, xsimd | the copies in SpiderMonkey | `mozjs_sys` | MIT; BSD 3-clause | Headers that the engine's integer matrix functions (`js/src/intgemm`) are compiled with |
| function2 | the copy in SpiderMonkey | `mozjs_sys` | Boost Software Licence 1.0 | Headers only; the licence asks for no notice with a binary, so none is on the page |
| AWS-LC | 5.12.0 (as its header says) | `aws-lc-sys` 0.47.0, for `aws-lc-rs` and rustls | Apache 2.0 or ISC; ISC (BoringSSL); MIT (fiat-crypto); Apache 2.0 or ISC or MIT-0 (s2n-bignum); BSD 3-clause (jitterentropy, used under the BSD licence) | `aws-lc/LICENSE`, put in the page as it is. AWS-LC's own code is Apache 2.0 or ISC, so the OpenSSL and SSLeay advertising clauses do not apply to it. |
| ANGLE (the shader translator) | as the DLLs above | `mozangle` 0.7.1 | BSD 3-clause | The DLLs of section 1.1 are built from the same sources |
| zlib | the sources in `libz-sys` 1.1.33 (their header says 1.4) | `libz-sys` | zlib licence | On Windows the sources of the crate are compiled in; on Linux the system's library is used (section 2) |
| Zstandard | 1.6.0 | `zstd-sys` 2.2.0 | BSD 3-clause (taken from the BSD or GPL 2.0 dual licence) | `zstd/LICENSE` |
| SQLite | 3.51.1 | `libsqlite3-sys` 0.36.0 (feature `bundled`) | Public domain | The source files say so; the page repeats the sentence |
| OpenType Sanitiser (OTS) | 9.2.0 | `fontsan` 0.7.0 | BSD 3-clause (OTS authors; Servo Project Developers) | Takes WOFF2 decoding from the Rust crate `wuff` |
| GLSL Optimizer | the copy in `glslopt` 0.1.14 | `glslopt` | MIT (Brian Paul, Unity Technologies) | `glsl-optimizer/license.txt` |

What is **not** in the table, and why:

- **Windows' own libraries** (`kernel32.dll` and the rest that `windows-sys` and the programs import) belong to Windows and are not copied.
- **The OpenXR loader** (`openxr-sys`) is not in the download, and `servoshell.exe` starts without it (the release build starts it once from the unzipped copy), so it is loaded only if a program asks for WebXR.
- **FreeType, libpng, jemalloc and fontconfig**: not on Windows. Servo's fonts on Windows come from the Rust shaper and rasteriser.
- **Zydis, NSPR and the other notice files in SpiderMonkey's source tree** (the Zydis disassembler, NSPR, the fuzzing and test tools, Python): their code has no object file in the build of a Linux debug build, or is a build tool or a test.

## 2. Linux (x86-64, glibc)

Linux builds are made by the `Linux build and test` check and by the team's build container. **None is published**, and `./mach build` copies no library beside the program on Linux: the system supplies the shared libraries. So a Linux build today carries no licence duty for them. A Linux package or archive that is published later needs this section read again, and a decision on each library of 2.1 (the GStreamer question comes back with it).

### 2.1 Libraries that the programs load from the system

From `readelf -d` of a debug build of `servoshell` and `preck-shell` (the same list for both). These are the ones the programs name; their own dependencies (about 50 more in `ldd`: Mesa, X11, Wayland, GLib, FreeType, libpng, brotli and others) come with them.

| Library (file) | Licence | Taken from |
| --- | --- | --- |
| GStreamer: `libgstreamer-1.0.so.0`, `libgstbase-1.0.so.0`, `libgstapp-1.0.so.0`, `libgstaudio-1.0.so.0`, `libgstvideo-1.0.so.0`, `libgstgl-1.0.so.0`, `libgstplay-1.0.so.0` | LGPL 2.1 or later | The system (1.26 in the build container) |
| GLib: `libglib-2.0.so.0`, `libgobject-2.0.so.0`, `libgio-2.0.so.0` | LGPL 2.1 or later | The system |
| `libudev.so.1` | LGPL 2.1 or later | The system |
| `libfontconfig.so.1` | The fontconfig licence (MIT-style) | The system |
| `libz.so.1` | zlib licence | The system (`libz-sys` finds it with pkg-config) |
| `libstdc++.so.6`, `libgcc_s.so.1` | GPL 3 with the GCC runtime library exception | The system |
| `libc.so.6`, `libm.so.6` | LGPL 2.1 or later | The system |

The X11, Wayland, xkbcommon, EGL and OpenGL libraries are opened at run time (`x11-dl`, `wayland-sys`, `xkbcommon-dl`, `libloading`), and come from the system or the graphics driver.

### 2.2 Code compiled into the programs

The same as [section 1.2](#12-code-compiled-into-the-programs), with these differences:

| Library | Version | Brought by | Licence | Difference from Windows |
| --- | --- | --- | --- | --- |
| zlib | the system's | `libz-sys` | zlib licence | Not compiled in: the system's (2.1) |
| jemalloc | 5.4.0 | `tikv-jemalloc-sys` 0.8.0 | BSD 2-clause | `servoshell` only; `preck-shell` uses the system allocator. The notice is on the page. |
| FreeType | 2.13.2 | `freetype-sys` 0.23.0 (feature `bundled`), for WebRender's `freetype` crate | FreeType licence (or GPL 2.0, which we do not take) | Both programs. The FreeType licence is the first entry of the page. |
| libpng | 1.6.44 | `freetype-sys` | PNG Reference Library licence | Both programs; the notice is on the page. |
| ANGLE (shader translator only) | as on Windows | `mozangle` | BSD 3-clause | No DLLs on Linux |

## 3. macOS

macOS is not built, and no build is planned for the first release. `./mach build` there packages GStreamer's libraries into a `lib` folder (`package_gstreamer_dylibs` in `python/servo/gstreamer.py`), with the plug-ins of `components/servo/gstreamer_plugin_lists/macos.rs.in`. The same decision as for Windows ([section 4](#4-gstreamer-what-to-do)) holds for the first macOS build, and this page gets a macOS section before it.

## 4. GStreamer: what to do

**Recommendation (for the orchestrator to decide): leave GStreamer out of the first published build** (`--media-stack dummy`, which builds without the `media-gstreamer` feature and without the copying step), and ship the Windows zip without its 86 DLLs. The evidence follows. The decision is not made by this page.

### 4.1 What the browser has with GStreamer, and what it loses without it

GStreamer is the engine's only media backend (`media-gstreamer` of `components/servo`; both programs turn it on). Without it the engine builds with the dummy backend (`components/media/backends/dummy/lib.rs`): `canPlayType` answers "no" for every type, the player's `play`, `seek` and `pause` do nothing, and decoding of audio data does nothing. A page with `<video>` or `<audio>` has an element that cannot play anything.

**Measured.** A page that asks the engine what it can play was loaded in two debug builds of `servoshell` made from the same commit (`dev` at `b5ce8a5`), in the team's build container: one built as it is (`./mach build -d`), one with `--media-stack dummy`. The page prints `typeof` of the streaming, protection and WebCodecs interfaces and the answer of `canPlayType` for sixteen types. (The page is not in the repository; it is twenty lines.)

| Asked | With GStreamer | Without |
| --- | --- | --- |
| `MediaSource`, `MediaKeySystemAccess`, `VideoDecoder`, `RTCPeerConnection` | not defined | not defined |
| `AudioContext` | defined | defined |
| `video/mp4` with H.264 (`avc1.42E01E`, `avc1.64001F` and AAC) | "probably" | "" |
| `video/mp4` with AV1 | "probably" | "" |
| `video/mp4` with H.265 | "" | "" |
| `video/webm` with VP8 or VP9 | "probably" | "" |
| `video/webm` with AV1 | "" | "" |
| `video/ogg` with Theora | "probably" | "" |
| `audio/mp4` (AAC), `audio/ogg` (Vorbis, Opus), `audio/webm` (Opus) | "probably" | "" |
| `audio/mpeg`, `audio/wav`, `audio/flac`, an HLS list (`application/vnd.apple.mpegurl`) | "maybe" | "" |

Without GStreamer every answer is empty. The first row is the same in both builds: no streaming, no protected playback and no WebRTC object, with GStreamer or without. The container's GStreamer is the system's (1.26), not the 86 DLLs of the download, so the middle column is what the engine asks of a full GStreamer; for the download, the types that need FFmpeg (H.264, AAC, MP3) follow `gstlibav.dll`, and are the ones that option B in 4.3 gives up.

What the loss is worth is smaller than it looks, because the engine lacks what the big video sites use:

- **No streaming API.** `MediaSource` is not in the engine: its type is commented out in `components/script_bindings/webidls/HTMLMediaElement.webidl` (line 8, `MediaStream /*or MediaSource */`) and `htmlmediaelement.rs` has a `TODO` for it (line 1864). The ROADMAP lists "Media Source Extensions for streaming sites" as work of the Rust media pipeline. A site that plays its video by feeding segments to `MediaSource` cannot play in this browser, with GStreamer or without it.
- **No protected content.** There is no Encrypted Media Extensions (`MediaKeySystemAccess`), and the ROADMAP lists it as work to do. Sites with protected video cannot play either way.
- **WebRTC is off** (`dom_webrtc_enabled: false` in `components/config/prefs.rs`). `gstdtls`, `gstnice`, `gstrtp`, `gstrtpmanager`, `gstwebrtc` and the OpenSSL DLLs are in the zip for a feature that is switched off.

What GStreamer would still give, today, is a plain file in an `<audio>` or `<video>` element (a `src` that names an MP4, WebM or Ogg file, which is how a site serves a short clip or an animated picture), and Web Audio's decoding of a sound. Of the target sites ([compatibility-target-sites.csv](../compatibility-target-sites.csv)), the sites whose main product is video (YouTube, Netflix, Twitch, Spotify and the like) are known to play through `MediaSource` or protected playback, so they do not play now and do not start to play with GStreamer. What would play is the plain file: a clip in a GitHub issue or README, a video on a Wikipedia page, an animated clip on X or Reddit. **This split is from how those sites are known to serve video, and has not been measured here.** It can be measured when the first build runs those pages well enough to ask, and the decision can be taken again then; leaving GStreamer out of the first build does not close the door.

### 4.2 What keeping it asks for under the LGPL

GStreamer (all the `gst*.dll` files), GLib, libintl, libnice and FFmpeg are under the LGPL 2.1 or later. A program that uses such a library, and is not itself under the LGPL, may be distributed on the terms of section 6 of the licence. As the build is made, they come to this:

1. **Carry the licence text, and a notice that the libraries are used and are covered by it.** Done: `licences\` holds `GStreamer-COPYING.txt`, `FFmpeg-COPYING.LGPLv2.1.txt` and `LGPL-2.1.txt`, and `README.txt` and `SOURCE.txt` say so. If the program shows copyright notices while it runs, as the licence page does, the notice of each library and a pointer to the licence goes among them: the page does not carry them now, so that would be added to `etc/about.hbs`.
2. **Use a shared-library mechanism, and allow the user to replace the library with a changed version.** Done: the DLLs are separate files and `SOURCE.txt` says that they may be replaced. The terms of the work must then allow changing the work for one's own use and reverse engineering to debug such changes. The MPL 2.0 does; the terms of use that the project has not yet approved (#172) must not take that away.
3. **Give the source of exactly those libraries**, or a written offer valid for at least three years, for no more than the cost of copying; or offer the source for copying from the same place as the binary. **Not met today, and hard to meet.** `licences\index.txt` points to the upstream projects' pages for 1.22.8, which is a pointer to other people's sites and not an offer by us. And the pointers do not match the binaries: the DLLs are the Servo project's build from the *branch* 1.22 of Cerbero (the paths inside them say `cerbero.git\1.22`, not a tag), and they hold FFmpeg 5.0.3 and Opus 1.3.1 where the recipes of the tag 1.22.8 name FFmpeg 6.0 and Opus 1.4. To give the source of exactly those libraries we would have to find or mirror the sources of nine projects at the versions the DLLs report (the five GStreamer modules, FFmpeg, GLib, gettext and libnice, with the scripts that built them), and mirror them again for each new set of DLLs; or build GStreamer ourselves, which is a project of its own.

Two more costs that are not the LGPL's, and that come with this particular set of DLLs:

- **Security.** The zip carries OpenSSL 1.1.1s (1 November 2022); the 1.1.1 series has been out of support since 11 September 2023. It is there only for WebRTC, which is off. A published browser should not carry it.
- **Patents.** FFmpeg here is built with all its decoders (H.264, H.265, AAC, MP3 and the rest: the configuration has no `--disable-decoder`). The LGPL gives no patent licence; whether decoders of those formats can be published without one depends on where, and is a question for legal advice, not one this page answers. Leaving `gstlibav.dll` and FFmpeg out would remove the question. `gstvpx.dll` carries the patent grant of libvpx, which is a grant and not a risk.

And what it weighs: the GStreamer DLLs are 86 of the 91 DLLs, and in the 118 MB release zip they take 58.6 MB (half of it); FFmpeg and `gstlibav.dll` alone take 45.7 MB (39%).

### 4.3 The three ways

| | Ships | What it asks | What the browser has |
| --- | --- | --- | --- |
| **A. As it is now** | The 86 DLLs | Everything in 4.2: a source offer for nine projects at exact versions, a newer OpenSSL or no WebRTC plug-ins, the DTLS notice, the notices on the page, a view on patents, and terms of use that keep the replacement right | Plain-file audio and video, Web Audio decoding |
| **B. GStreamer without FFmpeg** (drop `gstlibav.dll` and the five FFmpeg DLLs from the lists in `python/servo/gstreamer.py` and `components/servo/gstreamer_plugin_lists/common.rs.in`) | About 80 DLLs; 45.7 MB less | The same, less the patent question and FFmpeg's source offer | WebM (VP8, VP9), Ogg (Theora, Vorbis, Opus) and WAV; no H.264 or AAC, which most MP4 files need |
| **C. No GStreamer** (`--media-stack dummy`) | 5 DLLs (ANGLE and the Microsoft runtime) | The LGPL duties are gone with the libraries; of section 1.1 only the ANGLE and Microsoft rows remain | No media. Nothing that plays today on the sites that stream is lost (4.1) |

**Why C for the first build.** It removes every cost of 4.2 in one step; what it loses is little on the sites that matter (4.1); GStreamer is to be replaced by a Rust pipeline in any case (ROADMAP, "Media"), which is when the media comes back, with MSE; and a test release with GStreamer is already public (below), so the first *release* is the right time to stop. If the owner wants plain-file media in the first build, B is the next best, and still needs the source offer (3 above), which the team has to be able to make before then.

**What has to be said about the test release that is out.** The pre-release `v0.2.0-rc.1` ("a test build", published 11 December 2026) carries all 86 GStreamer DLLs, with the licence texts and the index in `licences\`, but without a source offer by us. The LGPL asks for that source with anything that is published with these libraries, so point 3 of 4.2 is already open for that test release. If C is chosen, the zip stops carrying GStreamer from the next release; the test release can be left, or its assets replaced.

**If C is chosen,** the build change goes in its own pull request after the decision (issue #191 says so). What it touches, from reading the code: `copy_windows_dlls_to_build_directory` in `python/servo/build_commands.py` copies GStreamer's DLLs on every Windows build, and is to get the test (`self.enable_media`) that the macOS branch of `run_post_build_tasks`, which calls it, already has; the release build is made with `.\mach build --media-stack dummy`, which `mach` turns into `--no-default-features --features default_base` for `servoshell`; for `preck-shell`, which names `media-gstreamer` among the engine features in `preck/shell/Cargo.toml`, the feature becomes one of `preck-shell` that the release build leaves off; the release workflow no longer runs `bootstrap-gstreamer`; and the download check in `etc/ci/collect-windows-build.ps1` and `licences\index.txt` (which names the GStreamer version) are made to accept a build without GStreamer. The test build and the `Windows build and test` check can keep GStreamer.

## 5. What is not settled

- **The Microsoft runtime terms.** `licences\Microsoft-VC-Redist.txt` is a 187-byte pointer to `https://aka.ms/vs/17/redist.txt`, not the terms. Microsoft lets these DLLs travel with a program as "distributable code" under the terms of Visual Studio. Someone has to read those terms (the `redist.txt` of the Visual Studio on the runner) and the file in the download has to be the real text.
- **The DTLS plug-in's own notice.** `gstdtls.dll` is BSD 2-clause (Ericsson AB, 2014), which asks that a binary reproduces the notice in its documentation. The folder has no text for it. Only needed if A or B is chosen.
- **Versions not read from the DLL** (marked "recipe" or "not read" in 1.1): they come from Cerbero's recipes for 1.22.8, which already differ from the DLLs for FFmpeg and Opus, so each could differ.
- **Which parts of SpiderMonkey are compiled** was read from the object files of a Linux debug build and the `moz.build` lists; the Windows build uses the same lists with platform files added. The Windows executable itself has not been taken apart.
- **ANGLE's own `third_party`** (`vulkan-deps`, `zlib`): not checked for what goes into the two DLLs. The text that ships is ANGLE's own `LICENSE`.
- **Builds with the `boa` feature**, and every feature that is off by default (WebXR through the OpenXR loader, the Android and OpenHarmony parts), have not been looked at.
- **The licence page's static section** puts in the texts of this page's 1.2 as they stand in the crate sources. When a crate is updated, the section is read again: `releasing.md` step 4 asks for it, and a check that compares `Cargo.lock` with this page is not written.

## How to check this page again

From a Windows download (`$zip`):

```sh
unzip -Z1 "$zip" | grep -i '\.dll$' | sort    # every name must be in section 1.1
unzip -Z1 "$zip" | grep '^licences/' | sort   # every text must be in docs/third-party-licences/windows-build
```

And for the code that is linked in, in a checkout (needs a Rust toolchain):

```sh
cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc \
  | jq -r '.packages[] | select(.links != null or any(.dependencies[]; .kind == "build" and (.name == "cc" or .name == "cmake"))) | "\(.name) \(.version)"' | sort
# every name in this list is either in section 1.2 or is a crate with no C or C++ code of another project
```
