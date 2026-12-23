# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.


def main(request, response):
    """An SVG file with a symbol that uses the one in the next file, which there always is."""
    level = int(request.GET.first(b"level"))
    content = f"""<svg xmlns="http://www.w3.org/2000/svg">
  <symbol id="icon" viewBox="0 0 10 10"><use href="endless.py?level={level + 1}#icon"/></symbol>
</svg>"""
    return [(b"Content-Type", b"image/svg+xml")], content
