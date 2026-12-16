<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

These fonts test how a font backend of `servo-fonts` handles fonts with embedded
bitmaps (colour emoji): the test in `preck/fonts-check` loads each of them through the
Skrifa backend and compares what it says with what the FreeType backend said, which was
recorded before FreeType was removed
(`cargo test -p preck-fonts-check`). They are the test fonts of step 2 of
`docs/design/fonts-skrifa.md`.

| File | What it is | Licence |
| --- | --- | --- |
| `NotoColorEmoji-subset.ttf` | Four glyphs (U+0020, U+2764, U+1F44D, U+1F600) of Noto Color Emoji, `CBDT`/`CBLC`, one strike (109 ppem), no outlines. 8,544 bytes. | SIL Open Font License 1.1, `OFL.txt` |
| `preck-bitmap-cbdt.ttf` | Made by `make_bitmap_fonts.py`. `CBDT`/`CBLC`, four strikes (16, 24, 40 and 96 ppem), no outlines, image formats 17 and 18, one glyph in the strikes' range with no image. 3,116 bytes. | Mozilla Public License 2.0 |
| `preck-bitmap-sbix.ttf` | Made by `make_bitmap_fonts.py`. `sbix`, four strikes (64, 20, 128 and 32 ppem, in that order), with outlines (`glyf`). 3,216 bytes. | Mozilla Public License 2.0 |

## Noto Color Emoji

The subset is a modified version of Noto Color Emoji, copyright 2022 Google Inc., which is
licensed under the SIL Open Font License, version 1.1 (`OFL.txt`, a copy of the licence
file of <https://github.com/googlefonts/noto-emoji>, which names no Reserved Font Name).
It was cut from the font of the Debian package `fonts-noto-color-emoji` 2.051-0+deb13u1
(`NotoColorEmoji.ttf`, SHA-256
`dac5c27651082d6c53dab5081f50d2022ddf6877d730fa919cf6a4fc2af22de0`) with fontTools 4.69.1:

    python3 -m fontTools.subset NotoColorEmoji.ttf --unicodes=U+0020,U+1F600,U+1F44D,U+2764 \
        --layout-features= --name-IDs='*' --name-languages='*' --notdef-outline \
        --output-file=NotoColorEmoji-subset.ttf

The copyright and licence notices stay in the font's `name` table, as the licence asks.
Only the glyphs and their tables were removed; no image was changed.

## The two fonts of this repository

Colour emoji fonts have one strike, so they cannot show which strike a backend picks.
`make_bitmap_fonts.py` writes two small fonts with several, whose numbers differ from
strike to strike (so that no strike's advance is the scaled copy of another's), and with
the cases that FreeType has to repair: strikes that state no ascent or descent, or one with
the wrong sign, and a glyph in the range of a strike that has no image. Run it again with
`python3 make_bitmap_fonts.py` (it needs `pip install fonttools`) and it writes the same
bytes. The licence of both fonts is that of the repository, the Mozilla Public License 2.0.
