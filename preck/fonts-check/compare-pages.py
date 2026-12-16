#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares two screenshots of preck/fonts-check/pages/text.html, line of text by line of text: how many pixels
differ, how much ink each has, and how much colour fringing (what subpixel rendering gives) each has.

    preck/fonts-check/compare-pages.py A.png B.png [DIFF.png]

`preck-fonts-check diff` says whether two screenshots are the same and by how much they differ in all; this says
where, and what kind of difference it is, which is what the plan in docs/design/fonts-skrifa.md asks of step 4.
It shows a rasteriser that draws lighter or darker (the ratio of ink), one that has lost or gained subpixel
rendering (the fringing), and lines where the hinting differs (the pixels that differ).

DIFF.png, if given, is a picture of the difference: white where the two agree, redder and darker where they differ
more. Only the standard library is used. The screenshots must be 8-bit RGB or RGBA, not interlaced, of one size.
"""

import struct
import sys
import zlib

Image = list[bytearray]  # rows of RGB bytes


def read_png(path: str) -> Image:
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path} is not a PNG file")
    position = 8
    header = b""
    compressed = b""
    while position < len(data):
        (length,) = struct.unpack(">I", data[position : position + 4])
        kind = data[position + 4 : position + 8]
        body = data[position + 8 : position + 8 + length]
        if kind == b"IHDR":
            header = body
        elif kind == b"IDAT":
            compressed += body
        position += 12 + length
    width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", header)
    if depth != 8 or interlace != 0 or colour not in (2, 6):
        raise ValueError(f"{path}: only 8-bit RGB and RGBA PNG files that are not interlaced are read")
    channels = 3 if colour == 2 else 4
    stride = width * channels
    raw = zlib.decompress(compressed)
    rows: Image = []
    previous = bytearray(stride)
    offset = 0
    for _ in range(height):
        kind = raw[offset]
        row = bytearray(raw[offset + 1 : offset + 1 + stride])
        offset += 1 + stride
        for x in range(stride):
            left = row[x - channels] if x >= channels else 0
            up = previous[x]
            up_left = previous[x - channels] if x >= channels else 0
            if kind == 1:
                row[x] = (row[x] + left) & 255
            elif kind == 2:
                row[x] = (row[x] + up) & 255
            elif kind == 3:
                row[x] = (row[x] + ((left + up) >> 1)) & 255
            elif kind == 4:
                estimate = left + up - up_left
                distances = (abs(estimate - left), abs(estimate - up), abs(estimate - up_left))
                nearest = (left, up, up_left)[distances.index(min(distances))]
                row[x] = (row[x] + nearest) & 255
        rows.append(row)
        previous = row
    if channels == 3:
        return rows
    return [bytearray(b for i, b in enumerate(row) if i % 4 != 3) for row in rows]


def write_png(path: str, rows: Image) -> None:
    height, width = len(rows), len(rows[0]) // 3

    def chunk(kind: bytes, body: bytes) -> bytes:
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    raw = b"".join(b"\x00" + bytes(row) for row in rows)
    with open(path, "wb") as file:
        file.write(
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9))
            + chunk(b"IEND", b"")
        )


def ink(row: bytearray) -> float:
    """How much of the row is not white, in pixels (a black pixel is 1)."""
    return (255 * len(row) - sum(row)) / 765.0


def fringing(row: bytearray) -> float:
    """The sum of |red - blue|: what subpixel rendering adds and grey-scale rendering does not have."""
    return sum(abs(row[i] - row[i + 2]) for i in range(0, len(row), 3)) / 255.0


def lines_of_ink(image: Image) -> list[tuple[int, int]]:
    """The ranges of rows that have ink: a line of text with its accents and descenders."""
    found: list[tuple[int, int]] = []
    start: int | None = None
    for y, row in enumerate(image):
        has_ink = min(row) < 250
        if has_ink and start is None:
            start = y
        if not has_ink and start is not None:
            if found and start - found[-1][1] < 3:
                found[-1] = (found[-1][0], y)
            else:
                found.append((start, y))
            start = None
    if start is not None:
        found.append((start, len(image)))
    return found


def main() -> int:
    if len(sys.argv) not in (3, 4):
        print(f"usage: {sys.argv[0]} A.png B.png [DIFF.png]", file=sys.stderr)
        return 2
    a, b = read_png(sys.argv[1]), read_png(sys.argv[2])
    if len(a) != len(b) or len(a[0]) != len(b[0]):
        print(f"{sys.argv[0]}: the pictures are not the same size", file=sys.stderr)
        return 2
    width = len(a[0]) // 3

    def differing(first: Image, second: Image) -> int:
        return sum(
            1 for r1, r2 in zip(first, second) for x in range(width) if r1[3 * x : 3 * x + 3] != r2[3 * x : 3 * x + 3]
        )

    total = differing(a, b)
    largest = max(max(abs(p - q) for p, q in zip(r1, r2)) for r1, r2 in zip(a, b))
    print(f"{total} of {len(a) * width} pixels differ; largest difference in a channel: {largest}")
    for name, image in (("A", a), ("B", b)):
        print(
            f"{name}: ink {sum(map(ink, image)):.0f} pixel-equivalents; colour fringing {sum(map(fringing, image)):.0f}"
        )
    print("line  rows       pixels that differ  ink A  ink B  B/A    fringing A  fringing B")
    for number, (start, end) in enumerate(lines_of_ink(a), 1):
        ink_a, ink_b = sum(map(ink, a[start:end])), sum(map(ink, b[start:end]))
        print(
            f"{number:>4}  {start:>3}-{end:<3} {differing(a[start:end], b[start:end]):>18}  {ink_a:>5.0f}  {ink_b:>5.0f}  "
            f"{ink_b / ink_a if ink_a else 0:>5.3f}  {sum(map(fringing, a[start:end])):>10.0f}  "
            f"{sum(map(fringing, b[start:end])):>10.0f}"
        )
    if len(sys.argv) == 4:
        picture: Image = []
        for r1, r2 in zip(a, b):
            row = bytearray()
            for x in range(width):
                level = max(abs(r1[3 * x + c] - r2[3 * x + c]) for c in range(3))
                row += bytes((255 - level // 3, 255 - level, 255 - level))
            picture.append(row)
        write_png(sys.argv[3], picture)
        print(f"the difference: {sys.argv[3]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
