# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Groups the tests that crash with `--sandbox` in run 1 and do not crash without it, by what the logs and the source say.

Usage: python3 wpt_sandbox_crashes.py --tests TESTS_DIR --ids IDS --common IDS --only-sandbox TSV [--tsv FILE]
           --without DIGEST,DIGEST --with DIGEST,DIGEST

`--ids` is the list of the 63,968 test ids (the digests also hold tests that the run skips).
`--without` and `--with` are the digests (`wpt_digest.py`) of runs 1 and 2 without and with `--sandbox`, in that order.
`--common` is the list of tests that have a result in all four runs. `--only-sandbox` is the `--tsv` file of
`wpt_sandbox_trace.py` (the tests that fail only with `--sandbox`). `--tests` is `tests/wpt/tests` of a checkout.

A test is counted when run 1 with `--sandbox` reports `CRASH` and run 1 without it does not. Each is put in the first
group that fits:

1. it fails only with `--sandbox` (it is in `--only-sandbox`);
2. it is among the common tests (so it has a result in every run) and is not in group 1: it did not pass completely in
   every run without `--sandbox`;
3. it is not among the common tests, because its slice was killed in one of the runs.

Each test also gets a marker for media, found in the test's own file and the script it names (one level): `source` (the
file mentions a media element or a media file), `helper` (only a script that the file loads does), `name` (only the
test's name does) or `none`. The marker is a reading of the source and not a trace. The status of the test in each of the
four runs is shown, to see whether the same mode crashes it in the other run.
"""

import importlib.util
import os
import re
import sys

_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "probe", "wpt_compare.py")
_spec = importlib.util.spec_from_file_location("wpt_compare", _path)
assert _spec is not None and _spec.loader is not None
_compare = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_compare)

MEDIA = re.compile(
    r"<(video|audio|track|source)\b|new Audio|createElement\(.(video|audio|track|source)|HTMLMediaElement"
    r"|\.(mp4|webm|ogg|ogv|mp3|wav|oga|m4a|vtt)\b|autoplay|canPlayType|\b(video|audio)-tag\b",
    re.IGNORECASE,
)
SCRIPTS = re.compile(r"""(?:<script[^>]*\ssrc=["']([^"']+)["']|//\s*META:\s*script=(\S+))""")
NAME = re.compile(r"video|audio|media|track|vtt|cue|autoplay|canplay", re.IGNORECASE)


def resolve(root: str, path: str) -> str:
    """The file of a test id or of a script named by an absolute path; `/_webgl/` and `/_mozilla/` are other trees."""
    for prefix, tree in (("/_webgl/", "webgl/tests"), ("/_mozilla/", "mozilla/tests")):
        if path.startswith(prefix):
            return os.path.join(os.path.dirname(root), tree, path[len(prefix) :])
    return root + path


def source_files(root: str, test: str) -> list[str]:
    """The files that make up a test: its own file or the script that an `.any.html` or `.window.html` comes from."""
    path = resolve(root, test.split("?")[0])
    names = [path]
    for suffix in (".any.html", ".any.worker.html", ".any.serviceworker.html", ".any.sharedworker.html"):
        if path.endswith(suffix):
            names.append(path[: -len(suffix)] + ".any.js")
    for suffix in (".window.html", ".worker.html"):
        if path.endswith(suffix):
            names.append(path[: -len(suffix)] + suffix[:-5] + ".js")
    return [name for name in names if os.path.isfile(name)][:1] or []


def read(path: str) -> str:
    with open(path, encoding="utf-8", errors="replace") as handle:
        return handle.read()


def media_marker(root: str, test: str) -> str:
    files = source_files(root, test)
    if not files:
        return "name" if NAME.search(test) else "no file"
    text = read(files[0])
    if MEDIA.search(text):
        return "source"
    for match in SCRIPTS.finditer(text):
        reference = match.group(1) or match.group(2)
        if reference.startswith("/resources/") or reference.startswith("http"):
            continue
        reference = reference.split("?")[0]
        helper = (
            resolve(root, reference)
            if reference.startswith("/")
            else os.path.join(os.path.dirname(files[0]), reference)
        )
        if os.path.isfile(helper) and MEDIA.search(read(helper)):
            return "helper"
    return "name" if NAME.search(test) else "none"


def main(arguments: list[str]) -> int:
    options: dict[str, str] = {}
    while arguments:
        if (
            arguments[0] not in ("--tests", "--ids", "--common", "--only-sandbox", "--tsv", "--without", "--with")
            or len(arguments) < 2
        ):
            print(__doc__)
            return 2
        options[arguments[0][2:]] = arguments[1]
        arguments = arguments[2:]
    for needed in ("tests", "ids", "common", "only-sandbox", "without", "with"):
        if needed not in options:
            print(__doc__)
            return 2
    common = _compare.read_ids(options["common"])
    ids = _compare.read_ids(options["ids"])
    with open(options["only-sandbox"], encoding="utf-8") as handle:
        next(handle, None)
        only_sandbox = {line.split("\t")[0] for line in handle}
    without = [_compare.load(path, ids) for path in options["without"].split(",")]
    with_ = [_compare.load(path, ids) for path in options["with"].split(",")]
    runs = without + with_

    def status(run: dict, test: str) -> str:
        return run[test][0] if test in run else "-"

    def short(run: dict, test: str) -> str:
        return _compare.describe(run[test]) if test in run else "not run"

    rows = []
    reverse = 0
    for test in sorted(with_[0]):
        crashed_with = with_[0][test][0] == "CRASH"
        crashed_without = test in without[0] and without[0][test][0] == "CRASH"
        if crashed_without and not crashed_with:
            reverse += 1
        if not (crashed_with and test in without[0] and not crashed_without):
            continue
        if test in only_sandbox:
            group = "1 fails only with --sandbox"
        elif test in common:
            group = "2 not passed completely without --sandbox"
        else:
            group = "3 in a slice that was killed"
        rows.append(
            (
                group,
                test,
                media_marker(options["tests"], test),
                [status(run, test) for run in runs],
                short(without[0], test),
            )
        )

    print(f"tests that crash in run 1 with --sandbox and not without it: {len(rows)}; the other way: {reverse}")
    print(f"{'group':<46} {'tests':>5}  media in source / through a helper / in the name only / none")
    for group in sorted({row[0] for row in rows}):
        part = [row for row in rows if row[0] == group]
        counts = {
            marker: sum(1 for row in part if row[2] == marker)
            for marker in ("source", "helper", "name", "none", "no file")
        }
        print(
            f"{group:<46} {len(part):>5}  {counts['source']} / {counts['helper']} / {counts['name']} / {counts['none']}"
            + (f" / no file {counts['no file']}" if counts["no file"] else "")
        )
    print()
    print(
        "tests with no media marker and no other explanation, with the status in without run 1, without run 2, with run 1, with run 2:"
    )
    for group, test, marker, statuses, _ in rows:
        if marker in ("none", "no file"):
            print(f"  {test}  {', '.join(statuses)}  ({group})")
    if "tsv" in options:
        with open(options["tsv"], "w", encoding="utf-8") as handle:
            handle.write(
                "test\tgroup\tmedia\twithout run 1\twithout run 2\twith run 1\twith run 2\tresult without run 1\n"
            )
            for group, test, marker, statuses, described in rows:
                handle.write("\t".join([test, group, marker, *statuses, described]) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
