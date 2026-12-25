<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Fonts through the first process

- **Status:** proposed; it becomes the design when its pull request is merged
- **Date:** 11 December 2026
- **Issue:** [#93](https://github.com/Preckster/project-sisu/issues/93)
- **Builds on:** [the process split](process-split.md) (#54), gap G4 in section 4 and step 9 in section 6; [the test lockdown on Linux](process-lockdown-linux.md) (#92), whose [section 5](process-lockdown-linux.md#5-the-work-list-for-93-and-94) is the work list of this issue; [Skrifa as the font backend](fonts-skrifa.md)
- **Feeds:** #94 (no other files, programs or media library in a content process); #96 (the Windows lockdown), which the [Windows section](#4-windows) is written for

## In brief

| Question | Answer |
| --- | --- |
| What was wrong? | A content process opened the system's font files itself, to build a font from them. With `--sandbox` (the test lockdown of #92) every such `open` is refused, no font is made, and pages of text have no glyphs. |
| What is it now? | The system font service, which runs in the first process, reads the file and sends the bytes. A content process makes the font from those bytes and opens no font file. |
| What was already there? | The font bytes already travelled between processes as shared memory for web fonts (`FontData::SharedMemory`, `GenericSharedMemory`), the system font service already answered the content processes' questions about which fonts exist, and `PlatformFontMethods::new_from_data` already made a font from bytes on every platform. Section 1 lists it. |
| What was added? | One message, `SystemFontServiceMessage::GetFontData`; one answer cache in the service and one in each content process; `PlatformFontMethods::new_from_local_font_data` for the two Linux backends; and a smoke-test step. Section 2. |
| What does a content process still ask the operating system? | On Linux, nothing about fonts. On macOS and Windows, nothing changed: they still build a system font from its name. Section 4 is the Windows design note. |
| How is it tested? | `cargo test` of the fonts crate (a system font whose file does not exist, made from the bytes the service sends); the headless smoke test with `--sandbox`, which now passes 8 of 8 as it does without it, and shows no font path refused; `probe.py` for the open files. Section 3. |

## 1. What was already there

Read from the source before anything was written. Upstream Servo's `main` (checked on 11 December 2026, commit `e202ff6`) has the same messages as this repository had: `SystemFontServiceMessage` there has no message for font data, and the files named below are unchanged by it.

| What | Where | What it does |
| --- | --- | --- |
| The system font service | `components/fonts/system_font_service.rs` | A thread of the first process. It lists the system's fonts (`fontconfig` on Linux) and answers `GetFontTemplates`, `GetFontInstance` and the key requests. It already handed a content process **identifiers** for fonts, and for a system font that is a path. |
| The proxy | `components/fonts/system_font_service_proxy.rs` | What each process holds: a channel to the service and caches of the answers. |
| Font bytes as shared memory | `components/shared/fonts/lib.rs`: `FontData`, `FontDataAndIndex`, `SerializableFontData` | A web font's bytes are `FontData::SharedMemory`, which `ipc-channel` sends as a file descriptor of a `memfd` (on Linux), so that the receiving process maps the same pages. `FontData::MemoryMapped` (a mapped file) is copied into shared memory when it is sent. In one process `GenericSharedMemory` is an ordinary vector and nothing is copied. |
| Making a font from bytes | `PlatformFontMethods::new_from_data` in every backend (FreeType, Skrifa, macOS, Windows) | Used for web fonts and `ArrayBuffer` fonts. |
| WebRender's own copy | `SystemFontService::get_font_instance` → `CrossProcessPaintApi::add_system_font` | Sends WebRender in the first process a native handle (a path) for a system font, so WebRender opens the file **in the first process**. This is not changed. |

What was **not** there: any way for a content process to get a system font's bytes. `FontContext::get_font_data` answered `None` for a system font, and `PlatformFontMethods::new_from_template` then called `new_from_local_font_identifier`, which does `File::open(path)` (in the FreeType backend at `components/fonts/platform/freetype/font.rs`, in the Skrifa backend, the default since #105, at `components/fonts/platform/skrifa/font.rs`). A second path did the same for the bytes themselves: `Font::font_data_and_index` (used for canvas text and SVG fonts) called `LocalFontIdentifier::font_data_and_index`, which opens the file too.

## 2. What was added

### 2.1 The message and the service

`SystemFontServiceMessage::GetFontData(LocalFontIdentifier, reply)` (`components/shared/fonts/system_font_service_proxy.rs`). The service (`SystemFontService::get_font_data`) answers with `Option<FontDataAndIndex>`:

- It reads the file with the function that was already there (`LocalFontIdentifier::font_data_and_index`, a memory map), once, and keeps the answer, so a font file is read once however many content processes and sizes ask for it.
- With more than one process (`use_ipc()`, which `GenericSharedMemory` already uses), it copies the map into shared memory once and sends that: the reply carries a file descriptor, and every content process maps the same pages. With one process the map itself is sent, as before, and nothing is copied.
- A file it cannot read is answered with `None`, and the content process then does what it did before (tries the file itself; under the test lockdown that is refused and logged).

The cost: the first request for a large font copies it once into memory of the first process. The biggest font a page on the test machine used was `NotoSansCJK-Regular.ttc`, 19 MB. The copy is kept for the life of the first process, and the answer is shared by all content processes, where before each process had its own map of the file (shared through the page cache but counted separately).

### 2.2 The content process

- `SystemFontServiceProxy::local_font_data` sends the message and caches the answer in the process (`None` too, but not a missing reply).
- `FontContext::get_font_data`, which answered `None` for every system font, asks the proxy, on a backend that can use the answer.
- `PlatformFontMethods` gets a constant, `LOCAL_FONTS_FROM_DATA` (false by default), and a method, `new_from_local_font_data`. The FreeType and Skrifa backends set the constant and build the font from the bytes and the identifier's face index (for FreeType, with the named instance, as before). `new_from_template` uses it when it has bytes, and otherwise keeps the old call, so macOS and Windows are unchanged.
- `Font::new` now keeps the bytes it was given, with the face index, as the font's `data_and_index`, so `Font::font_data_and_index` no longer opens the file for a system font either. (Canvas text still sends the identifier of a system font to the canvas thread, which is in the first process, and not its bytes; unchanged.)

### 2.3 Servo files that change

| File | Why |
| --- | --- |
| `components/fonts/system_font_service.rs` | The handler of the message and the cache of the bytes |
| `components/fonts/system_font_service_proxy.rs` | `local_font_data` and its cache |
| `components/shared/fonts/system_font_service_proxy.rs` | The message |
| `components/fonts/font_context.rs` | `get_font_data` asks the proxy for a system font |
| `components/fonts/font.rs` | `LOCAL_FONTS_FROM_DATA`, `new_from_local_font_data`, and the index kept with the bytes |
| `components/fonts/platform/freetype/font.rs`, `components/fonts/platform/skrifa/font.rs` | The two backends build a system font from bytes |
| `components/shared/base/generic_channel/mod.rs` | `use_ipc` is `pub` (one word), so that the service chooses between a map and shared memory in the same way `GenericSharedMemory` does |
| `components/fonts/tests/font_context.rs` | The test service answers the message; one new test |

No file of `components/constellation/` or `components/servo/` changes. WebRender's use of the font files, in the first process, is not changed: [#106](https://github.com/Preckster/project-sisu/issues/106) moves glyph drawing to Skrifa, and bytes in shared memory are what that needs too; nothing here has to change for it.

### 2.4 Each process's own answers (#1357)

Keys, their numbers and which fonts the service reads for a process do not depend on what other processes asked for: [the rules](process-broker/1357-keys-of-each-process.md). The fonts and their bytes are still shared.

Memory with ten sites that use the same fonts (serif, sans-serif and monospace, three styles, four sizes), a debug build on Linux without the sandbox, three runs each, the median and in brackets the lowest and highest, in MB (1 MB = 1000 kB of `/proc`):

| | Before (`137a75d593`) | After |
| --- | ---: | ---: |
| First process, PSS | 264 (258 to 275) | 272 (259 to 276) |
| First process, anonymous memory | 176 (172 to 186) | 182 (169 to 186) |
| Ten content processes, PSS together | 284 (284 to 293) | 283 (283 to 294) |

The differences of the medians are smaller than the spread between the runs of one build. The engine's memory report counted 0 bytes of fonts in WebRender in every run, before and after, so it shows nothing here about what painting shares.

## 3. How it is tested and what it showed

All in the team's build container (Debian 13, kernel 7.0), a debug build, on 11 December 2026. "Before" is `dev` at `efe66604` (the merge of #92); "after" is this branch.

| Test | Result |
| --- | --- |
| `cargo test -p servo-fonts` | Passes. New: `test_system_font_is_made_from_the_bytes_the_service_sends`. A test service answers `GetFontData`; the system font it describes has a path that does not exist, so a font made by opening the file would fail. The test requires that the font is made, that it has the right bytes and index, that the bytes are asked for once for two sizes, and that `Font::font_data_and_index` does not open the file. |
| `preck-headless smoke --sandbox`, **before** | **6 passed, 2 failed**: `fetch.html` and `text.html` ("the screenshot has one colour only"). 361 refusals in 18 content processes, **55 of them font files** (below). |
| `preck-headless smoke --sandbox`, **after** | **8 passed, 0 failed.** 306 refusals in 18 content processes, **no font path** (361 − 55 = 306). The 306 that remain are the lists of #94 in the work list of #92, unchanged. No `execve` and no `socket` was refused. |
| `preck-headless smoke`, before and after | 8 passed, 0 failed, both. The default is unchanged. |
| `preck-headless smoke --single-process`, after | 6 passed, 0 failed (the four pages, the error page and the isolation check; the content-process checks are not made in one process). |
| `probe.py` in the modes `multi` and `sandbox`, after | 38 content-process snapshots in each mode: **no font file open in any**. The first process has `DejaVuSans.ttf` open, in both modes, once; it is the broker, which may. |

The 55 font refusals before, by path (the work list of #92, [section 5](process-lockdown-linux.md#5-the-work-list-for-93-and-94)): `DroidSansFallbackFull.ttf` 13; `DejaVuSans.ttf`, `DejaVuSans-Bold.ttf`, `DejaVuSansMono.ttf`, `DejaVuSansMono-Bold.ttf`, `DejaVuSerif.ttf` and `DejaVuSerif-Bold.ttf` 6 each; `NotoSansCJK-Regular.ttc` 3; `DejaVuSans-Oblique.ttf`, `DejaVuSansMono-Oblique.ttf` and `DejaVuSerif-Italic.ttf` 1 each. After: none.

To run it yourself, on Linux after `./mach build` and `./mach build -p preck-headless`:

```sh
target/debug/preck-headless smoke --sandbox
python3 docs/design/process-split/probe/probe.py OUT_DIR multi sandbox   # then look for font files under each "content process"
```

The smoke test with `--sandbox` is now a step of the Linux job (`docs/checks.md`).

## 4. Windows

**Since issue #943** the design of 4.4 is built. Items 1 to 3 are as written there. For item 4 there is no `cfg`: the Windows backend sets `LOCAL_FONTS_FROM_DATA`, and its `new_from_local_font_identifier` only returns an error; a unit test requires that an installed font whose bytes are not sent is not made. DirectWrite itself works in the locked-down process when it is loaded before the lockdown ([process-lockdown-windows.md, 5.14](process-lockdown-windows.md#514-text-and-fonts-since-943)). The rest of this section is the note as it was written before.

**What this section is.** The third acceptance criterion of #93: a design note on replacing the system font service in content processes on Windows, with the approach that Servo's own comment points to as the reference. Nothing here is built or run: there is no Windows in the team's build container, and the Windows lockdown is [#96](https://github.com/Preckster/project-sisu/issues/96). It says what the Linux change above gives Windows, what it does not, and what to do.

### 4.1 What Servo's comment points to

`components/fonts/platform/windows/font.rs` begins with a note: [chromium.org/developers/design-documents/directwrite-font-proxy](https://www.chromium.org/developers/design-documents/directwrite-font-proxy/) "has useful information for an approach that we'll likely need to take when the renderer moves to a sandboxed process". What that page says:

- Chromium's sandbox keeps the renderer from using the system font collection. So the **browser process** (Chromium's broker) lists the system's fonts and answers questions over IPC, and the **renderer** loads only the font files it needs, each into its own DirectWrite font collection.
- In the browser, `DWriteFontProxyMessageFilter` talks to the system collection: whether a family exists, which files make it, and font fallback.
- In the renderer, `DWriteFontCollectionProxy` is an `IDWriteFontCollection` that Blink and Skia use as if it were the system's. It asks the browser whether a family exists (and remembers the answer, including "no"), and when a family's details are needed it asks for its font files and builds the family with `IDWriteFactory::CreateCustomFontCollection`. `DWriteFontFamilyProxy` is the family it hands out and loads on demand.
- Font fallback (`MapCharacters`) is also an IPC to the browser.
- The page's own note on what could come next: on Windows 10, `IDWriteFactory3::CreateFontCollectionFromFontSet` and `IDWriteFontSetBuilder` can build a collection from font face references, with their properties given, without opening the files until a font is used. The broker would serialise the list (file names and properties) and the sandboxed process would build the collection from it.

### 4.2 What Servo has, side by side

| Chromium | Servo |
| --- | --- |
| `DWriteFontProxyMessageFilter`, in the browser | `SystemFontService`, in the first process. It already lists families (`platform/windows/font_list.rs`, from `FontCollection::system()`), matches templates and finds fallback fonts, and a content process already asks it for all of this and not DirectWrite. |
| The renderer's `IDWriteFontCollection` that asks over IPC | Not needed. Servo does not give DirectWrite's collection to its layout: `FontContext` asks the proxy for templates, and a template is a `LocalFontIdentifier` (a `FontDescriptor`: family, weight, stretch, style). Servo has already put the proxy where Chromium has to build one. |
| Font files handed to the renderer | **New for system fonts in this change:** `GetFontData`. For Windows `LocalFontIdentifier::font_data_and_index` already reads the bytes (`FontFile::font_file_bytes`) and the face index; it runs in the first process when the service calls it. |
| A custom collection of the files loaded | `PlatformFont::new_from_data` (`FontFile::new_from_buffer`, `create_face`): a DirectWrite face made from a buffer. It exists, for web fonts; it uses face 0 and no simulations. |

### 4.3 What still reaches the system's font service from a content process on Windows

Read from the source, not measured.

1. `PlatformFont::new_from_local_font_identifier` calls `FontCollection::system().font_from_descriptor(...)`. This is the use that Servo's comment is about.
2. `LocalFontIdentifier::index` (`components/shared/fonts/font_identifier.rs`) calls the same collection to find the face index.
3. `LocalFontIdentifier::native_font_handle` asks it as well, but it is called by the system font service only, in the first process, so it is not a content process's.

Everything else a content process does with a Windows font goes through DirectWrite's `FontFace`, which does not need the collection once the face exists. It is still DirectWrite, in a process that a Windows lockdown will have taken things from (see 4.5).

### 4.4 The recommended design

1. **Send the bytes and the index, as on Linux.** `GetFontData` is already built on every platform. On Windows `font_data_and_index` returns the font's data and the face index; since #1082 it maps the file rather than reading it (4.6), and with more than one process the service copies it into shared memory.
2. **Set `LOCAL_FONTS_FROM_DATA` and write `new_from_local_font_data` for Windows**, which is `FontFile::new_from_buffer(bytes).create_face(index, DWRITE_FONT_SIMULATIONS_NONE)`, the code of `new_from_data` with the index instead of 0. About ten lines. The `FontDescriptor`'s synthetic bold stays Servo's decision (`copy_with_synthetic_bold`), as today.
3. **Make `LocalFontIdentifier::index` not ask DirectWrite in a content process.** The service knows the index when it lists the font; put it in the identifier (as the Linux one has `face_index`), so that the answer to "what is its index" is in the template.
4. **Take `FontCollection::system()` out of a content process's reach, with a test.** Build a content process without `new_from_local_font_identifier` on Windows (a `cfg` on the function and its two callers), so that the call cannot come back, and run the smoke test of #96 with the lockdown on.
5. **Leave the rest of Chromium's design out until it is needed.** The proxy collection is the part of Chromium's design that Servo does not need, because Servo's layout does not ask DirectWrite for a family. The font-set route (`CreateFontCollectionFromFontSet`) is for code that does ask, and nothing in Servo's does.

### 4.5 What is not known, and has to be measured on Windows

- **Memory and start-up.** The service holds each font file it has served for the life of the first process (section 2.1). On Windows the first process already holds every font DirectWrite opened for WebRender's own native handles; how large the two together grow on a page that uses many fonts (CJK, emoji) has to be measured. If it is too much, serve the file as a mapped file section, which the content process opens by handle, instead of copying it. With one process this has been measured (4.6).
- **Whether DirectWrite works in the locked-down process.** Chromium's renderer is a process whose resources the browser acquired and handed over (the "target process" of its [sandbox design](https://chromium.googlesource.com/chromium/src/+/HEAD/docs/design/sandbox.md)), and Chromium moved its text from GDI to DirectWrite so that the renderer could lose win32k (Project Zero, [Breaking the Chain](https://projectzero.google/2016/11/breaking-chain.html)). Whether Servo's use of `dwrote` (`FontFile::new_from_buffer` and the glyph code of the Windows backend) works under the policies that #96 will choose is not known until it is run. If it does not, the Skrifa backend is the way out: it reads the same bytes and makes no system call. It is Linux only today (`platform/skrifa`), so a Windows build of it is its own piece of work.
- **Fallback.** Chromium does font fallback over IPC. Servo's fallback already goes through the service: `find_fallback_using_system_font_list` (`components/fonts/font.rs`) asks the proxy for the templates of the families that `fallback_font_families` names (`platform/windows/font_list.rs`). Read, not run.

### 4.6 The memory, measured (issue #1082)

With #943 a system font on Windows is made from its bytes, and the service keeps what it answered until the browser ends. `font_data_and_index` read the whole file into memory. Since #1082 it maps the file, and reads it only if the font has no file that can be mapped.

Private bytes of `servoshell`, in MB, on a Windows machine of GitHub (a debug build, one process, headless). Each figure is the middle one of three runs, each of which started the browser anew. "Before" is `ff8856f3eda` (before #943), "read" is `48c8e434959` (#943) and "mapped" is #943 with the map. The script is [process-fonts/memory.py](process-fonts/memory.py), which also has the text of the pages; the CJK and emoji pages hold the Latin text too.

| Page | Tabs | Before | Read | Mapped | Read, more than before | Mapped, more than before |
| --- | --- | --- | --- | --- | --- | --- |
| Latin | 1 | 65.1 | 70.3 | 65.1 | 5.2 | 0.0 |
| Latin | 10 | 204.0 | 211.7 | 206.8 | 7.7 | 2.8 |
| Chinese, Japanese and Korean | 1 | 66.0 | 157.1 | 67.7 | 91.1 | 1.7 |
| Chinese, Japanese and Korean | 10 | 207.1 | 304.8 | 217.7 | 97.7 | 10.6 |
| Emoji | 1 | 65.5 | 72.5 | 65.8 | 7.0 | 0.3 |
| Emoji | 10 | 205.0 | 215.8 | 208.9 | 10.8 | 3.9 |
| All of them | 1 | 66.3 | 156.2 | 67.5 | 89.9 | 1.2 |
| All of them | 10 | 207.8 | 308.9 | 220.3 | 101.1 | 12.5 |

Reading the files took up to 101 MB more, over the 30 MB that the issue allows; with the map it is 12.5 MB at most. The working set moved in the same way (one tab with all of the pages' text: 102.5, 192.0 and 106.2 MB). The screenshots of the three builds are the same, byte for byte.

Not measured: a release build, and the browser with more than one process. There the service still copies each file into shared memory once, which every process maps (section 2.1).

## 5. What this does not do

| Not done | Why |
| --- | --- |
| macOS and Windows | Their backends build a system font from its name, and cannot be tested here. Section 4 says what Windows needs; macOS would be the same few lines (`new_from_local_font_data` through the existing `new_from_data`, and the face index from the PostScript name) and is not on the roadmap's first platforms. |
| WebRender's copy | WebRender opens the font files in the first process, which is the broker and is allowed to. |
| The other refusals of the lockdown | The GStreamer plugin directories, `/proc` and `/sys` reads and the rest are #94's. |
| Fontconfig in a content process | A content process does not call it: the service in the first process does. The lockdown showed no read of `/etc/fonts` in a content process. |
