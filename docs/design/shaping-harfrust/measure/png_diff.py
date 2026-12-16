#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares PNG screenshots pixel by pixel, with the standard library only.

Usage: png_diff.py A.png B.png [C.png ...]

Compares A with each of the others and prints, for each pair, the number of
pixels that differ, their share of the image, and the bounding box of the
differences (x0,y0-x1,y1). Handles the 8-bit, non-interlaced RGB and RGBA PNGs
that servoshell writes.
"""

import struct
import sys
import zlib


def read_png(path: str) -> tuple[int, int, int, list[bytes]]:
    with open(path, "rb") as handle:
        data = handle.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
    position, idat, width, height, depth, color, interlace = 8, b"", 0, 0, 0, 0, 0
    while position < len(data):
        length, kind = struct.unpack(">I4s", data[position : position + 8])
        body = data[position + 8 : position + 8 + length]
        if kind == b"IHDR":
            width, height, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        position += 12 + length
    assert depth == 8 and interlace == 0 and color in (2, 6), "unsupported PNG"
    channels = 3 if color == 2 else 4
    raw = zlib.decompress(idat)
    stride = width * channels
    rows: list[bytes] = []
    previous = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        kind = raw[start]
        line = bytearray(raw[start + 1 : start + 1 + stride])
        if kind == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 255
        elif kind == 2:
            for i in range(stride):
                line[i] = (line[i] + previous[i]) & 255
        elif kind == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + previous[i]) >> 1)) & 255
        elif kind == 4:
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = previous[i]
                c = previous[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                predictor = a if pa <= pb and pa <= pc else b if pb <= pc else c
                line[i] = (line[i] + predictor) & 255
        rows.append(bytes(line))
        previous = line
    return width, height, channels, rows


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    wa, ha, ca, rows_a = read_png(sys.argv[1])
    for other in sys.argv[2:]:
        wb, hb, cb, rows_b = read_png(other)
        if (wa, ha, ca) != (wb, hb, cb):
            print(f"{other}: different size {wb}x{hb}")
            continue
        count, x0, y0, x1, y1 = 0, wa, ha, -1, -1
        for y in range(ha):
            if rows_a[y] == rows_b[y]:
                continue
            for x in range(wa):
                if rows_a[y][x * ca : (x + 1) * ca] != rows_b[y][x * ca : (x + 1) * ca]:
                    count += 1
                    x0, x1, y0, y1 = min(x0, x), max(x1, x), min(y0, y), max(y1, y)
        box = f"{x0},{y0}-{x1},{y1}" if count else "-"
        print(f"{other}: {count} pixels differ ({100 * count / (wa * ha):.2f}%), box {box}")


if __name__ == "__main__":
    main()
