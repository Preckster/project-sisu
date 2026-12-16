# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Makes the list of the window, popup and fullscreen tests, and the paths to give `./mach test-wpt`.

Usage: python3 window_tests.py IDS DIGEST... --ids-out FILE --args-out FILE

IDS is the list of the test ids of the default selection (`ids.txt` of the README). Each DIGEST is the
digest of a run (`suite/digests/single-1.digest.xz`), whose tests are added to the list, as the
selection of the runs of part 2 is not quite the one of today's tree. A test is chosen when its id has
`fullscreen`, `BarProp`, `window-open` or `popup` in it (the cut-down logs have no message text, so the
name is all there is). `--ids-out` gets the test ids, one per line, and `--args-out` the paths for the
command line, one per line, each once.

A test whose id ends in `.window.html`, `.any.html` or `.worker.html` is made by the runner from a
`.js` file, and `./mach test-wpt` only takes the `.js` path of it, so that is what the paths hold. (A
first list that had the `.html` path left out 18 of the 228 tests without a word.)
"""

import argparse
import json
import lzma
import re

PATTERN = re.compile("fullscreen|BarProp|window-open|popup")
GENERATED = (".window.html", ".any.html", ".worker.html")


def test_path(test_id: str) -> str:
    """The path in the tree that `./mach test-wpt` takes for a test id."""
    path = test_id.split("?")[0]
    if path.startswith("/_mozilla/"):
        path = "tests/wpt/mozilla/tests/" + path[len("/_mozilla/") :]
    else:
        path = "tests/wpt/tests" + path
    for suffix in GENERATED:
        if path.endswith(suffix):
            path = path[: -len(".html")] + ".js"
    return path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("ids")
    parser.add_argument("digests", nargs="*")
    parser.add_argument("--ids-out", required=True)
    parser.add_argument("--args-out", required=True)
    options = parser.parse_args()

    chosen = set()
    with open(options.ids, encoding="utf-8") as ids_file:
        chosen.update(line.strip() for line in ids_file if PATTERN.search(line))
    for digest in options.digests:
        with lzma.open(digest, "rt", encoding="utf-8") as lines:
            for line in lines:
                test = json.loads(line).get("test")
                if test and PATTERN.search(test):
                    chosen.add(test)

    paths = []
    for test_id in sorted(chosen):
        path = test_path(test_id)
        if path not in paths:
            paths.append(path)
    with open(options.ids_out, "w", encoding="utf-8") as out:
        out.write("\n".join(sorted(chosen)) + "\n")
    with open(options.args_out, "w", encoding="utf-8") as out:
        out.write("\n".join(paths) + "\n")
    print(f"{len(chosen)} tests, {len(paths)} paths")


if __name__ == "__main__":
    main()
