# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Writes the scripts whose time is taken (#1672): python3 kernels.py WPT_TESTS OUT"""

import json
import pathlib
import sys

DECIMAL = r"/-?(?=[0-9]*\.|[0-9]+[eE])(([0-9]+\.[0-9]*|[0-9]*\.[0-9]+)([Ee][-+]?[0-9]+)?|[0-9]+[Ee][-+]?[0-9]+)/y"


def main() -> None:
    wpt, out = map(pathlib.Path, sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    for size in (1000, 2000, 4000):
        text = f"'interface abc '.repeat({size})"
        (out / f"split-{size}.js").write_text(f"{text}.split(/,/).length")
        (out / f"decimal-{size}.js").write_text(
            f"(function () {{ const s = {text}, r = {DECIMAL}; let n = 0;"
            "for (let i = 0; i < 2000; i++) { r.lastIndex = i; if (r.exec(s)) n++; } return n; })()"
        )
    parser = (wpt / "resources/webidl2/lib/webidl2.js").read_text(encoding="utf-8")
    for name in ("dom", "html"):
        idl = json.dumps((wpt / f"interfaces/{name}.idl").read_text(encoding="utf-8"))
        (out / f"idl-{name}.js").write_text(
            f"var self = globalThis, window = globalThis;{parser}\n;globalThis.WebIDL2.parse({idl}).length;"
        )


main()
