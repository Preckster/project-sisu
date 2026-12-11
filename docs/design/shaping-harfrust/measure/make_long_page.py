#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Writes a long page in English, Arabic and Hindi for the speed measure.

Usage: make_long_page.py CASES_DIR OUT.html DEJAVU_URL NOTO_DEVANAGARI_URL

CASES_DIR is what `preck-shaping-bench --write-cases` wrote: `long-english.txt`,
`long-arabic.txt` and `long-hindi.txt`, three texts of about 2,000 characters
that were written for this measure (not taken from a web page). Each is cut at
word boundaries into pieces of 30 words, and the page has 40 paragraphs of
them for each language. Every paragraph gets its number in front, so that no
two are the same (a text that Servo has shaped is kept in a cache, and a
repeated one would not be shaped again). The two fonts are named by URLs
(`file:///...`), so that the page does not depend on the fonts of the machine.
"""

import sys

PARAGRAPHS = 40
WORDS = 30


def paragraphs(text: str, count: int) -> list[str]:
    words = text.split()
    chunks = [" ".join(words[i : i + WORDS]) for i in range(0, len(words), WORDS)]
    return [f"{n + 1}. {chunks[n % len(chunks)]}" for n in range(count)]


def main() -> None:
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    cases, out, dejavu, noto = sys.argv[1:]
    sections = []
    for name, lang, direction, family in (
        ("english", "en", "ltr", "SpeedSans"),
        ("arabic", "ar", "rtl", "SpeedSans"),
        ("hindi", "hi", "ltr", "SpeedDeva"),
    ):
        with open(f"{cases}/long-{name}.txt", encoding="utf-8") as handle:
            text = handle.read()
        body = "\n".join(f"<p>{p}</p>" for p in paragraphs(text, PARAGRAPHS))
        sections.append(f'<section lang="{lang}" dir="{direction}" style="font-family: {family}">\n{body}\n</section>')
    page = f"""<!DOCTYPE html>
<meta charset="utf-8">
<title>Shaping speed: a long page in English, Arabic and Hindi</title>
<style>
@font-face {{ font-family: SpeedSans; src: url("{dejavu}"); }}
@font-face {{ font-family: SpeedDeva; src: url("{noto}"); }}
body {{ margin: 8px; font-size: 16px; }}
p {{ margin: 0 0 4px; }}
</style>
{chr(10).join(sections)}
"""
    with open(out, "w", encoding="utf-8") as handle:
        handle.write(page)
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
