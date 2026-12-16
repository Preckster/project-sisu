#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Does `./mach test-wpt --multiprocess` start content processes? (issue #353)

From the root of a checkout, with a built servoshell (a debug build is `target/debug/servoshell`):

    SERVOSHELL=target/debug/servoshell python3 docs/design/process-split/wpt-multiprocess/test_multiprocess_option.py

It runs one short test through `./mach test-wpt` twice, and counts the processes of the tested servoshell whose
command line has `--content-process`, scanning `/proc` every 0.1 s while the runner works:

- with `--multiprocess` there must be at least one (the run before issue #353 had none);
- without it there must be none;
- `--binary-arg=--multiprocess`, the way that worked before, still gives at least one, and `-M` is on the browser's
  command line once only when both are given.

The run needs the test machine's usual set-up (a display or `--headless` is added by the runner itself). It is
Linux only (it reads `/proc`) and is skipped elsewhere.
"""

import os
import subprocess
import sys
import threading
import unittest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..", ".."))
BINARY = os.path.abspath(os.environ.get("SERVOSHELL", os.path.join(ROOT, "target", "debug", "servoshell")))
# One small test that loads a page in a content process and finishes in a second or two.
TEST = os.environ.get("MULTIPROCESS_TEST", "dom/nodes/Node-appendChild.html")


def servoshell_command_lines() -> list[list[str]]:
    """The command lines of every running process whose program is the tested servoshell."""
    found = []
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            with open(f"/proc/{entry}/cmdline", "rb") as cmdline:
                args = cmdline.read().decode("utf-8", "replace").split("\0")
        except OSError:
            continue  # the process ended while we looked
        if args and os.path.abspath(args[0]) == BINARY:
            found.append(args)
    return found


class Sampler(threading.Thread):
    """Counts the content processes, and keeps the browser command lines, of one run."""

    def __init__(self) -> None:
        super().__init__(daemon=True)
        self.stop = threading.Event()
        self.most_content_processes = 0
        self.content_process_commands: set[tuple[str, ...]] = set()
        self.browser_commands: set[tuple[str, ...]] = set()

    def run(self) -> None:
        while not self.stop.is_set():
            lines = servoshell_command_lines()
            content = [args for args in lines if "--content-process" in args]
            self.most_content_processes = max(self.most_content_processes, len(content))
            self.content_process_commands.update(tuple(args) for args in content)
            self.browser_commands.update(tuple(args) for args in lines if "--content-process" not in args)
            self.stop.wait(0.1)


def run_wpt(*flags: str) -> Sampler:
    command = [
        "./mach",
        "test-wpt",
        "--processes",
        "1",
        "--bin",
        BINARY,
        "--binary",
        BINARY,
        *flags,
        TEST,
    ]
    sampler = Sampler()
    sampler.start()
    try:
        # `./mach test-wpt` exits with 1 when any test has an unexpected result, so the status is not checked.
        subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=900, check=False)
    finally:
        sampler.stop.set()
        sampler.join()
    print(
        f"\n  ./mach test-wpt {' '.join(flags)}: most content processes at one moment: "
        f"{sampler.most_content_processes}, different command lines: {len(sampler.content_process_commands)}",
        file=sys.stderr,
    )
    return sampler


@unittest.skipUnless(sys.platform.startswith("linux"), "reads /proc")
class MultiprocessOption(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        if not os.path.exists(BINARY):
            raise unittest.SkipTest(f"no servoshell at {BINARY}; build it or set SERVOSHELL")

    def test_without_the_option_there_is_no_content_process(self) -> None:
        run = run_wpt()
        self.assertTrue(run.browser_commands, "the runner started no servoshell at all, so the count means nothing")
        self.assertEqual(run.most_content_processes, 0)

    def test_the_option_starts_content_processes(self) -> None:
        run = run_wpt("--multiprocess")
        self.assertTrue(run.browser_commands, "the runner started no servoshell at all")
        self.assertGreaterEqual(run.most_content_processes, 1)
        self.assertTrue(all("-M" in args for args in run.browser_commands), run.browser_commands)

    def test_the_binary_arg_still_works_and_is_not_added_twice(self) -> None:
        run = run_wpt("--multiprocess", "--binary-arg=--multiprocess")
        self.assertGreaterEqual(run.most_content_processes, 1)
        for args in run.browser_commands:
            self.assertEqual(sum(arg in ("-M", "--multiprocess") for arg in args), 1, args)


if __name__ == "__main__":
    unittest.main(verbosity=2)
