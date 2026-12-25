#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Count what the test lockdown refused in a run, by kind.

Usage:
    target/debug/preck-headless smoke --sandbox 2> smoke.err
    python3 docs/design/process-split/probe/refusals.py smoke.err [more files]

`preck-headless` prints each refusal of a content process on its standard error as
`servoshell log: [content 4242] preck-lockdown: content process 4242: openat("/etc/hosts") was refused (EPERM)`.
A file that was not let be read is written by the first process, in a developer build and with
`PRECK_LOCKDOWN_LOG=files` (the smoke test sets it itself; set it for any other run), as
`preck-lockdown-log: content process 4242: opened a file that is not listed: "/etc/hosts"`.
This script reads both kinds of line (from files, or from standard input if none is given) and prints
how many there are of each kind, and for each kind the paths, programs and socket families with
the number of content processes that asked. It exits with 0 if nothing was refused and 1 if
something was, so it can be used as a check.

The kinds, in the order in which a line is given the first that fits:

    media library   a path with `gstreamer` in it
    glib start-up   what the media library's start-up reads in glib: `charset.alias`, `gconv`
                    and `/proc/self/cmdline`
    fonts           a path under a `fonts` directory
    machine info    any other path under `/proc` or `/sys`
    other files     any other path
    programs        `execve` and `execveat`
    sockets         `socket`
    other           everything else (`io_uring_setup`, `open_by_handle_at`)
"""

import collections
import re
import sys

LINE = re.compile(
    r"preck-lockdown: (?P<who>content|worker) process (?P<pid>\d+): "
    r"(?P<call>[a-z_0-9]+)\((?P<what>.*)\) was refused"
)
FILE_LINE = re.compile(
    r"preck-lockdown-log: (?P<who>content|worker) process (?P<pid>\d+): "
    r"opened a file that is not listed: (?P<what>.*)"
)
KINDS = (
    "media library",
    "glib start-up",
    "fonts",
    "machine info",
    "other files",
    "programs",
    "sockets",
    "other",
)


def kind_of(call: str, what: str) -> str:
    if call in ("execve", "execveat"):
        return "programs"
    if call == "socket":
        return "sockets"
    if call not in ("open", "openat", "openat2", "creat", "open_tree"):
        return "other"
    path = what.strip('"')
    if "gstreamer" in path:
        return "media library"
    if "charset.alias" in path or "/gconv" in path or path == "/proc/self/cmdline":
        return "glib start-up"
    if "/fonts/" in path or path.endswith("/fonts"):
        return "fonts"
    if path.startswith("/proc/") or path.startswith("/sys/"):
        return "machine info"
    return "other files"


def normal(what: str) -> str:
    """Make the numbers of processes and threads in a path the same, so that they group."""
    return re.sub(r"/task/\d+/", "/task/<id>/", what)


def main(argv: list[str]) -> int:
    if argv and argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    lines: list[str] = []
    if argv:
        for name in argv:
            with open(name, encoding="utf-8", errors="replace") as handle:
                lines.extend(handle.read().splitlines())
    else:
        lines = sys.stdin.read().splitlines()

    total = 0
    processes: set[str] = set()
    by_kind: dict[str, collections.Counter] = {kind: collections.Counter() for kind in KINDS}
    asked_by: dict[tuple[str, str], set[str]] = collections.defaultdict(set)
    counts: dict[str, int] = {kind: 0 for kind in KINDS}
    for line in lines:
        match = LINE.search(line) or FILE_LINE.search(line)
        if not match:
            continue
        total += 1
        pid = match["pid"]
        processes.add(pid)
        call = match.groupdict().get("call", "open")
        what = normal(match["what"])
        kind = kind_of(call, what)
        counts[kind] += 1
        key = f"{call}({what})"
        by_kind[kind][key] += 1
        asked_by[(kind, key)].add(pid)

    print(f"refusals: {total} in {len(processes)} process(es)")
    for kind in KINDS:
        print(f"  {kind:14} {counts[kind]}")
    for kind in KINDS:
        if not by_kind[kind]:
            continue
        print(f"\n{kind}:")
        for key, count in sorted(by_kind[kind].items()):
            print(f"  {count:4} x {len(asked_by[(kind, key)]):3} process(es)  {key}")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
