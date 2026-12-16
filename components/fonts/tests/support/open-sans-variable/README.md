<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Open Sans (variable), subset

`OpenSans-VF-subset.ttf` is a variable font for the font tests. It is used by
`preck/fonts-check/tests/freetype_figures.rs`, which holds the Skrifa backend to what FreeType
returned at several weights and widths (the figures were recorded before FreeType was removed).

- **Font:** Open Sans, `OpenSans[wdth,wght].ttf`, by the Open Sans Project Authors
  (<https://github.com/googlefonts/opensans>), as distributed in
  <https://github.com/google/fonts/tree/main/ofl/opensans>.
- **Licence:** SIL Open Font License, Version 1.1 (`OFL.txt`, unchanged, beside the font). The
  licence allows redistribution and modification, including in a repository, as long as the
  licence travels with the font and the font is not sold on its own. The font declares no
  Reserved Font Name, so a subset may keep the name.
- **Axes:** `wght` 300 to 800 (default 400), `wdth` 75 to 100 (default 100). Tables `fvar`,
  `avar`, `gvar` and `HVAR` are present.
- **Why this one:** it is a plain text face under the OFL with two axes, one of them (`wdth`)
  with its default at the end of the range and one (`wght`) with the default inside it, and
  with `avar` and `HVAR`, so the test exercises the tables that the two backends read
  differently. Other candidates were larger (Roboto Flex has many axes and is several times
  the size) or have one axis only.
- **Subset:** 97 KB instead of 533 KB. Made with fontTools 4.69 `pyftsubset`:

  ```sh
  pyftsubset 'OpenSans[wdth,wght].ttf' \
    --unicodes='U+0020-007E,U+00A0-00FF' --layout-features='kern' --no-hinting \
    --drop-tables+=DSIG,STAT,GSUB --name-IDs='*' --notdef-outline \
    --output-file=OpenSans-VF-subset.ttf
  ```

  It keeps printable ASCII and Latin-1 (the rest of what the test looks up, Greek, Cyrillic
  and a CJK ideograph, is absent, which both backends must report in the same way), the
  variation tables and `kern`; the hinting instructions, `GSUB` and `STAT` are dropped.
