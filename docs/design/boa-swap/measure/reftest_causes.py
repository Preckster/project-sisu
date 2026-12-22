# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Gives the cause of each test that `reftest_compare.py` found different, from the Boa run's raw log.

Usage: python3 reftest_causes.py <differences.tsv> <boa raw log> [--out <causes.tsv>]

`<differences.tsv>` is the `--out` file of `reftest_compare.py`. The process of a test prints the first line
of a panic (the panic hook of servoshell: the message, then `(thread NAME, at FILE:LINE)`) before its backtrace,
and its command line holds the test's URL, so the output of each process is the test's. The cause of a test
is the message of its first panic with the thread's name taken out; for a stub (`js::boa_stub!`) the line is
the stub's own words and its file and line. A test with a panic that is a stub for a classic script is told
apart by what made the script: the controls of an `audio` or `video` element (Servo builds a `script` element
in their shadow tree), a `script` element in a page that an `iframe` loads, or a `script` element of the test
itself.

With `--out`, one line per test is written, tab separated: id, status in the SpiderMonkey run, status in the Boa
run, the cause's name, the cause's first line. A test that neither run ended has the name `not-run`.
"""

import collections
import json
import re
import sys

URL = re.compile(r"servoshell .*?https?://web-platform\.test:\d+(/\S+)")
THREAD = re.compile(r"\(thread [^,]*, at ")
# A generated file's path in the build tree: only its name and line are kept.
ABSOLUTE = re.compile(r"\(at /[^ )]*/([^/ )]+:\d+)\)")


def first_panics(log_path: str, wanted: set[str]) -> dict[str, str]:
    first: dict[str, str] = {}
    with open(log_path, encoding="utf-8", errors="replace") as log:
        for line in log:
            if '"process_output"' not in line or "(thread " not in line:
                continue
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            found = URL.search(entry.get("command", ""))
            data = entry.get("data", "")
            if found is None or found.group(1) not in wanted or "(thread " not in data:
                continue
            message = ABSOLUTE.sub(r"(at \1)", THREAD.sub("(at ", data).strip())
            first.setdefault(found.group(1), message)
    return first


def name_of(test: str, message: str) -> str:
    if "creating a classic script" in message:
        if "interaction-with-placeholder" in test:
            return "classic-script-in-test"
        if "iframe" in test:
            return "classic-script-in-iframe"
        return "classic-script-media-controls"
    if "WindowProxy for a browsing context of another script thread" in message:
        return "window-proxy-other-thread"
    if "has the prototype id of an interface that derives from it" in message:
        return "type-id-unreachable"
    return "other"


def main(argv: list[str]) -> int:
    out = None
    if "--out" in argv:
        at = argv.index("--out")
        out = argv[at + 1]
        del argv[at : at + 2]
    differences_path, boa_path = argv
    rows: list[list[str]] = []
    with open(differences_path, encoding="utf-8") as differences:
        for line in differences:
            fields = line.rstrip("\n").split("\t")
            rows.append(fields[:3])
    first = first_panics(boa_path, {row[0] for row in rows})
    counts: collections.Counter[tuple[str, str]] = collections.Counter()
    lines: list[str] = []
    for test, sm, boa in rows:
        message = first.get(test)
        if message is None:
            name = "not-run" if sm == boa == "MISSING" else "no-output"
        else:
            name = name_of(test, message)
        counts[(name, message or "")] += 1
        lines.append("\t".join([test, sm, boa, name, message or ""]))
    for (name, message), count in counts.most_common():
        print(f"{count:4d}  {name}: {message}")
    print(f"{sum(counts.values()):4d}  tests")
    if out:
        with open(out, "w", encoding="utf-8") as file:
            file.write("\n".join(lines) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
