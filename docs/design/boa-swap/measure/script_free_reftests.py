# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Lists the reference tests that contain no script.

Usage: python3 script_free_reftests.py <tests/wpt> <list of reftest ids>

The list holds one test id per line, such as `/css/css-text/example.html`,
as `./mach test-wpt --list-tests --test-types=reftest` prints it. A test is
script-free if neither the test file nor any reference it names, directly or
through a reference's own `match` or `mismatch` links, has

- a `script` element (HTML or SVG),
- an attribute whose name starts with `on` (an event handler), or
- an attribute value that starts with `javascript:`.

The ids of the tests that pass go to standard output, in the order of the
input. A summary goes to standard error. Files are read as they are on disk;
what a page loads through `iframe`, `object` or `img` is not followed.
"""

import html.parser
import os
import sys


class Scan(html.parser.HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.script = False
        self.wait = False
        self.references: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag == "script":
            self.script = True
        names = {}
        for name, value in attrs:
            names[name] = value or ""
            if name.startswith("on"):
                self.script = True
            if (value or "").strip().lower().startswith("javascript:"):
                self.script = True
        if tag == "link" and names.get("rel", "").lower() in ("match", "mismatch") and "href" in names:
            self.references.append(names["href"])
        if tag == "html" and "reftest-wait" in names.get("class", "").split():
            self.wait = True


def scan(path: str) -> Scan:
    scanner = Scan()
    with open(path, encoding="utf-8", errors="replace") as file:
        scanner.feed(file.read())
    scanner.close()
    return scanner


def main(root: str, ids_path: str) -> None:
    roots = {
        "_mozilla": os.path.join(root, "mozilla", "tests"),
        "_webgl": os.path.join(root, "webgl", "tests"),
    }
    default_root = os.path.join(root, "tests")
    cache: dict[str, Scan | None] = {}

    def locate(test_id: str) -> str:
        top = test_id.lstrip("/").split("/", 1)[0]
        base = roots.get(top, default_root)
        rest = test_id.lstrip("/")
        if top in roots:
            rest = rest.split("/", 1)[1]
        return os.path.join(base, rest.split("?", 1)[0])

    def clean(path: str, seen: set[str]) -> bool:
        """True if the file and everything it refers to have no script."""
        if path in seen:
            return True
        seen.add(path)
        if path not in cache:
            cache[path] = scan(path) if os.path.isfile(path) else None
        scanned = cache[path]
        if scanned is None or scanned.script:
            return False
        for reference in scanned.references:
            href = reference.split("?", 1)[0].split("#", 1)[0]
            if href.startswith("/"):
                target = os.path.join(default_root, href.lstrip("/"))
            else:
                target = os.path.normpath(os.path.join(os.path.dirname(path), href))
            if not clean(target, seen):
                return False
        return True

    total = kept = waiting = 0
    with open(ids_path, encoding="utf-8") as ids:
        for line in ids:
            test_id = line.strip()
            if not test_id.startswith("/"):
                continue
            total += 1
            path = locate(test_id)
            if clean(path, set()):
                kept += 1
                scanned = cache[path]
                waiting += scanned is not None and scanned.wait
                print(test_id)
    print(
        f"{kept} of {total} reference tests have no script; {waiting} of those wait for script to end (reftest-wait)",
        file=sys.stderr,
    )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
