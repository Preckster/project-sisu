#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Makes the two bitmap test fonts of this directory, `preck-bitmap-cbdt.ttf` and
`preck-bitmap-sbix.ttf`.

Real colour emoji fonts have one strike (Noto Color Emoji has only 109 ppem), so they cannot
show which strike a font backend picks. These two have several, and the numbers in them are
chosen so that each strike gives a different answer for the same glyph. Run it with

    python3 make_bitmap_fonts.py [output directory]

It needs `fonttools` (`pip install fonttools`), and writes the same bytes each time it is run.
The fonts are released under the Mozilla Public License 2.0, like the rest of the repository.
"""

import struct
import sys
import zlib
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables.DefaultTable import DefaultTable

UNITS_PER_EM = 1000
ASCENT = 800
DESCENT = -200
LINE_GAP = 100

# The glyphs: name, code point, advance in font units, and the shape of its bitmaps, as
# fractions of the strike's size: width, height, left bearing, and the image format that the
# `CBDT` font stores it in (17 has small metrics, 18 has big ones). `None` is a glyph that has
# no bitmap in any strike.
GLYPHS = [
    (".notdef", None, 500, None),
    ("space", 0x20, 250, None),
    ("A", 0x41, 600, (0.50, 0.60, 0.05, 17)),
    ("B", 0x42, 900, (0.80, 0.70, 0.00, 17)),
    # In the range of glyphs that the index of each `CBDT` strike covers, but with no image.
    ("C", 0x43, 700, None),
    ("D", 0x44, 1000, (0.90, 0.90, 0.00, 18)),
]

# The strikes of the `CBDT` font, in the order of its table, and the line metrics that each
# states. Three show the cases that FreeType has to repair: no ascent or descent at
# all (the first), none but the extent of the bitmaps (the second), and a descent with the
# wrong sign (the fourth).
CBDT_STRIKES = [
    (16, dict(ascender=0, descender=0, before=0, after=0)),
    (24, dict(ascender=0, descender=0, before=19, after=-5)),
    (40, dict(ascender=32, descender=-8, before=32, after=-8)),
    (96, dict(ascender=77, descender=19, before=77, after=-19)),
]

# The strikes of the `sbix` font. They are in the order of the table, which is not ascending.
SBIX_STRIKES = [64, 20, 128, 32]


def advance_in_pixels(units, ppem):
    """What a strike states for an advance: the scaled one, rounded, and a pixel more for the
    sizes that a hinter might widen. So no strike is the scaled copy of another."""
    return max(1, int(units * ppem / UNITS_PER_EM + 0.5)) + (1 if ppem % 3 == 0 else 0)


def box(shape, ppem):
    width_fraction, height_fraction, bearing_fraction, _ = shape
    width = max(1, round(width_fraction * ppem))
    height = max(1, round(height_fraction * ppem))
    bearing = round(bearing_fraction * ppem)
    return width, height, bearing


def png(width, height, colour):
    """A PNG of `width` by `height` pixels: the colour, with a darker frame."""

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    frame = tuple(channel // 2 for channel in colour)
    rows = b""
    for y in range(height):
        row = b"\x00"
        for x in range(width):
            edge = x in (0, width - 1) or y in (0, height - 1)
            row += bytes((*(frame if edge else colour), 255))
        rows += row
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


COLOURS = {"A": (200, 40, 40), "B": (40, 160, 60), "D": (50, 80, 200)}


def sbit_line_metrics(ppem, spec):
    """The 12 bytes of an `SbitLineMetrics`."""
    return struct.pack(
        ">bbBbbbbbbbbb",
        spec["ascender"],
        spec["descender"],
        round(0.9 * ppem),  # widthMax
        0,
        0,
        0,  # the caret
        0,  # minOriginSB
        0,  # minAdvanceSB
        spec["before"],
        spec["after"],
        0,
        0,
    )


def build_cbdt_and_cblc():
    cbdt = bytearray(struct.pack(">HH", 3, 0))
    sizes = bytearray()
    index_tables = []

    # The glyphs with images, in two runs: A, B and the empty C use the small metrics, D the
    # big ones. The glyphs before them (`.notdef` and `space`) are outside every run.
    runs = [(2, 4, 17), (5, 5, 18)]
    for ppem, line in CBDT_STRIKES:
        subtables = bytearray()
        array = bytearray()
        array_size = 8 * len(runs)
        for first, last, image_format in runs:
            offsets = []
            blobs = bytearray()
            for glyph_id in range(first, last + 1):
                name, _, advance_units, shape = GLYPHS[glyph_id]
                offsets.append(len(blobs))
                if shape is None:
                    continue
                width, height, bearing = box(shape, ppem)
                advance = advance_in_pixels(advance_units, ppem)
                data = png(width, height, COLOURS[name])
                if image_format == 17:
                    metrics = struct.pack(">BBbbB", height, width, bearing, height, advance)
                else:
                    metrics = struct.pack(
                        ">BBbbBbbB",
                        height,
                        width,
                        bearing,
                        round(0.8 * ppem),
                        advance,
                        -(width // 2),
                        0,
                        ppem,
                    )
                blobs += metrics + struct.pack(">I", len(data)) + data
            offsets.append(len(blobs))
            table = struct.pack(">HHI", 1, image_format, len(cbdt))
            table += b"".join(struct.pack(">I", offset) for offset in offsets)
            array += struct.pack(">HHI", first, last, array_size + len(subtables))
            subtables += table
            cbdt += blobs
        index_tables.append((ppem, line, bytes(array + subtables), len(runs)))

    header_size = 8 + 48 * len(CBDT_STRIKES)
    position = header_size
    for ppem, line, tables, subtable_count in index_tables:
        sizes += struct.pack(">IIII", position, len(tables), subtable_count, 0)
        sizes += sbit_line_metrics(ppem, line) + sbit_line_metrics(ppem, line)
        sizes += struct.pack(">HHBBBb", 2, 5, ppem, ppem, 32, 1)
        position += len(tables)
    cblc = struct.pack(">HHI", 3, 0, len(CBDT_STRIKES)) + bytes(sizes)
    cblc += b"".join(tables for _, _, tables, _ in index_tables)
    return bytes(cbdt), cblc


def build_sbix(glyph_count):
    strikes = []
    for ppem in SBIX_STRIKES:
        records = []
        for name, _, advance_units, shape in GLYPHS:
            if shape is None:
                records.append(b"")
                continue
            width, height, bearing = box(shape, ppem)
            origin_x = {"A": 0, "B": 1, "D": -2}[name]
            origin_y = {"A": 0, "B": -1, "D": 2}[name]
            records.append(struct.pack(">hh4s", origin_x, origin_y, b"png ") + png(width, height, COLOURS[name]))
        offsets = []
        position = 4 + 4 * (glyph_count + 1)
        for record in records:
            offsets.append(position)
            position += len(record)
        offsets.append(position)
        strike = struct.pack(">HH", ppem, 72)
        strike += b"".join(struct.pack(">I", offset) for offset in offsets)
        strikes.append(strike + b"".join(records))
    position = 8 + 4 * len(strikes)
    offsets = []
    for strike in strikes:
        offsets.append(position)
        position += len(strike)
    # Version 1; the flags have bit 0 set, which the specification requires.
    table = struct.pack(">HHI", 1, 1, len(strikes))
    table += b"".join(struct.pack(">I", offset) for offset in offsets)
    return table + b"".join(strikes)


def base_font(family, with_outlines):
    builder = FontBuilder(UNITS_PER_EM, isTTF=with_outlines)
    names = [name for name, *_ in GLYPHS]
    builder.setupGlyphOrder(names)
    builder.setupCharacterMap({code: name for name, code, *_ in GLYPHS if code})
    if with_outlines:
        # Shapes in the middle of the em, so that the outlines and the bitmaps do not agree.
        glyphs = {}
        for name, _, _, shape in GLYPHS:
            pen = TTGlyphPen(None)
            if shape is not None:
                right = round(shape[0] * UNITS_PER_EM)
                top = round(shape[1] * UNITS_PER_EM)
                pen.moveTo((50, 0))
                pen.lineTo((50, top))
                pen.lineTo((50 + right, top))
                pen.lineTo((50 + right, 0))
                pen.closePath()
            glyphs[name] = pen.glyph()
        builder.setupGlyf(glyphs)
        metrics = {name: (advance, 50 if shape is not None else 0) for name, _, advance, shape in GLYPHS}
    else:
        metrics = {name: (advance, 0) for name, _, advance, _ in GLYPHS}
    builder.setupHorizontalMetrics(metrics)
    builder.setupHorizontalHeader(ascent=ASCENT, descent=DESCENT, lineGap=LINE_GAP)
    builder.setupNameTable(
        {
            "familyName": family,
            "styleName": "Regular",
            "copyright": "Copyright (c) Preck.Dev. Released under the Mozilla Public License 2.0.",
            "licenseDescription": "This font is released under the Mozilla Public License, "
            "version 2.0 (https://mozilla.org/MPL/2.0/).",
        }
    )
    builder.setupOS2(
        sTypoAscender=ASCENT,
        sTypoDescender=DESCENT,
        sTypoLineGap=LINE_GAP,
        usWinAscent=ASCENT,
        usWinDescent=-DESCENT,
        xAvgCharWidth=700,
        sxHeight=500,
        sCapHeight=700,
        fsType=0,
    )
    builder.setupPost(underlinePosition=-100, underlineThickness=50)
    if not with_outlines:
        # The builder makes a font without outlines an OpenType font with CFF outlines; this
        # one has no outlines at all, as colour emoji fonts have none, and is a TrueType file.
        builder.font.sfntVersion = "\x00\x01\x00\x00"
    builder.setupMaxp()
    head = builder.font["head"]
    head.created = head.modified = 3_700_000_000
    builder.font.recalcTimestamp = False
    return builder.font


def raw_table(tag, data):
    """A table that is written as it is: fontTools does not build these three."""
    table = DefaultTable(tag)
    table.data = data
    return table


def main():
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent

    font = base_font("Preck Bitmap CBDT", with_outlines=False)
    cbdt, cblc = build_cbdt_and_cblc()
    for tag, data in (("CBDT", cbdt), ("CBLC", cblc)):
        font[tag] = raw_table(tag, data)
    font.save(output / "preck-bitmap-cbdt.ttf")

    font = base_font("Preck Bitmap Sbix", with_outlines=True)
    font["sbix"] = raw_table("sbix", build_sbix(len(GLYPHS)))
    font.save(output / "preck-bitmap-sbix.ttf")


if __name__ == "__main__":
    main()
