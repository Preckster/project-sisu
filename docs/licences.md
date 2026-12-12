<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Licences: which files are under which licence

The repository holds three kinds of file: our own, Servo's, and a few that come from other projects. This page says which licence each kind is under and where its notice is. The header that a new file gets is in [CONTRIBUTING.md](../CONTRIBUTING.md#licence-and-file-header).

## Our own files

The files that this project wrote are under the [Mozilla Public License 2.0](../LICENSE). A file of ours that can hold a comment gets a header at its top: a Preck.Dev copyright line, then the licence notice. The notice is the one in Exhibit A of the licence, which reads in full:

> This Source Code Form is subject to the terms of the Mozilla Public
> License, v. 2.0. If a copy of the MPL was not distributed with this
> file, You can obtain one at https://mozilla.org/MPL/2.0/.

**This notice applies to every file of ours that cannot carry it.** Those are:

- result files: the output of a measurement or of a test run, kept beside the document that reports it;
- expected-output files, which a test compares its own output with;
- `.gitignore` files;
- JSON and CSV data;
- golden files;
- pictures;
- the two test fonts that this project made itself, `preck-bitmap-cbdt.ttf` and `preck-bitmap-sbix.ttf` in `components/fonts/tests/support/bitmap-strikes`;
- the diffs (`.patch`) that a measurement ran with, kept beside the document that reports it, and the lock file that Cargo writes for a throwaway measuring crate;
- test input that a parser reads and whose every line is part of the test, such as the made-up filter lists under `preck/blocker/tests/fixtures`.

[The `Style` check](checks.md#style) holds every file of ours to this: a file of ours has the header, or is covered by a line of `etc/ci/licence_header_exceptions.txt` that says which of these kinds it is.

## Servo's files

The files that came from Servo are under the Mozilla Public License 2.0, with Servo's own notices, unless a file's own header says otherwise. They keep the headers and notices they came with. We do not change, replace or add to those, and a file of Servo's that we change gets no notice of ours.

## Files from other projects that this fork added

Each of these keeps the licence it came with, and none carries our header.

| Path | Origin | Licence | Licence text |
| --- | --- | --- | --- |
| `components/fonts/tests/support/bitmap-strikes/NotoColorEmoji-subset.ttf` | Four glyphs cut from [Noto Color Emoji](https://github.com/googlefonts/noto-emoji). The `README.md` beside the font says how. | SIL Open Font License 1.1 | `OFL.txt`, beside the font |
| `components/fonts/tests/support/open-sans-variable/OpenSans-VF-subset.ttf` | A subset of the variable font [Open Sans](https://github.com/googlefonts/opensans). The `README.md` beside the font says how it was made. | SIL Open Font License 1.1 | `OFL.txt`, beside the font |
| `docs/third-party-licences/windows-build/`, every file but `index.txt` | The licence text of the library that travels with the Windows download besides Microsoft's runtime (ANGLE), taken from that project. (The texts of GStreamer, FFmpeg, GLib, OpenSSL and the others were here until issue #269: published builds are made without GStreamer.) `index.txt`, which is ours, says which libraries each text covers and where their source is; [checks.md](checks.md#the-windows-download) says how the download uses them. | `ANGLE-LICENSE.txt` is the licence document of its project | The file is the text |

The two `OFL.txt` files are the licence texts of the two font projects, unchanged. A licence text is its authors' own and never gets our header.

A file from another project is added only by the rules in [CONTRIBUTING.md](../CONTRIBUTING.md#code-and-files-from-other-projects), and gets a row in this table in the same pull request.

## Files from other projects that came with Servo

Servo's tree holds files from other projects too: the Web Platform Tests under `tests/wpt/tests`, for example, and the DejaVu and CSSTest fonts under `components/fonts/tests/support`. They keep the licences they came with. Each one's notice is where Servo left it, in the file or in a licence file near it. They are not listed here.

## What this page does not cover

- **The crates that a build takes from crates.io and from Git.** They are not files of this repository. Which licences a crate may have is the `allow` list in `deny.toml`, and the `Dependencies` check holds every pull request to it ([checks.md](checks.md#dependencies)).
- **The name and the logo.** The licence covers the code and gives no right to them: see "Name and logo" in the [README](../README.md#name-and-logo).
- **The libraries that are not crates.** The C and C++ libraries that travel beside a build or are compiled into it (ANGLE, SpiderMonkey's own libraries, AWS-LC and the others; GStreamer only in a build for local testing, which is not published) are listed with their versions and licences in [licences-native.md](licences-native.md).
