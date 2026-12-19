#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Do the log tools keep what a dying servoshell wrote, and find every panic? (issue #456)

From anywhere, with nothing built:

    python3 docs/design/process-split/wpt-multiprocess/test_log_tools.py

It makes a small raw log as the test runner writes it (two servoshells, a test that passes, one that crashes after
a panic of servoshell's panic hook and a refused call, one that times out after 600 lines), cuts it down with
`slice_filter.py`, and reads the result with `wpt_digest.py` and `wpt_lockdown.py`.
"""

import contextlib
import io
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import slice_filter  # noqa: E402
import wpt_digest  # noqa: E402
import wpt_lockdown  # noqa: E402
import wpt_mode_diff  # noqa: E402

RUNNER = "TestRunnerManager-0"
PANIC = "called `Option::unwrap()` on a `None` value (thread Script#4, at components/script/dom/node.rs:123)"
REFUSED = 'preck-lockdown: content process 101: openat("/proc/self/maps") was refused (EPERM)'


def output(time: int, process: int, data: str, thread: str = "ProcessReader") -> dict:
    return {"action": "process_output", "time": time, "thread": thread, "process": str(process), "data": data}


def test(time: int, action: str, name: str, status: str | None = None, process: int | None = None) -> dict:
    entry = {"action": action, "time": time, "thread": RUNNER, "test": name}
    if status:
        entry["status"] = status
        entry["extra"] = {"browser_pid": process}
    return entry


def raw_log() -> list[dict]:
    lines = [
        output(900, 100, "--sandbox: these are off in content processes: media", RUNNER),
        test(1000, "test_start", "/a.html"),
        output(1010, 100, "a line of a test that passes"),
        test(1100, "test_end", "/a.html", "OK", 100),
        test(2000, "test_start", "/b.html"),
        output(2010, 100, "before the panic"),
        output(2020, 100, PANIC),
        output(2021, 100, REFUSED),
        output(2022, 100, "   0: <unknown>"),
        {"action": "log", "time": 2090, "thread": RUNNER, "level": "ERROR", "message": "Browser not responding"},
        test(2100, "test_end", "/b.html", "CRASH", 100),
        # The runner reads what a servoshell wrote a moment later than it was written.
        output(2023, 100, "   1: <unknown>"),
        output(2200, 100, "[ERROR servo_constellation] Pipeline failed in hard-fail mode.  Crashing!"),
        output(8200, 100, "more than five seconds after the end"),
        # Another servoshell takes its place.
        test(9000, "test_start", "/c.html"),
        output(9010, 200, "a line of another test that passes"),
        test(9100, "test_end", "/c.html", "OK", 200),
        test(10000, "test_start", "/d.html"),
    ]
    lines += [output(10001 + number, 200, f"line {number}") for number in range(600)]
    lines.append(test(20000, "test_end", "/d.html", "TIMEOUT", 200))
    return lines


class LogTools(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        raw = io.StringIO("".join(json.dumps(line) + "\n" for line in raw_log()) + "not JSON\n")
        self.log = os.path.join(self.directory.name, "slice.log")
        with open(self.log, "w", encoding="utf-8") as out:
            slice_filter.filter_log(raw, out)
        with open(self.log, encoding="utf-8") as short:
            self.kept = [json.loads(line) for line in short]

    def data(self, name: str | None) -> list[str]:
        """The process output that is kept for the test `name`, or for no test."""
        return [entry["data"] for entry in self.kept if "data" in entry and entry.get("test") == name]

    def test_the_output_of_a_test_that_passes_is_not_kept(self) -> None:
        everything = json.dumps(self.kept)
        self.assertNotIn("a line of a test that passes", everything)
        self.assertNotIn("a line of another test that passes", everything)

    def test_the_output_of_a_crashed_test_is_kept_with_what_came_after_its_end(self) -> None:
        self.assertEqual(
            self.data("/b.html"),
            [
                "before the panic",
                "   0: <unknown>",
                "   1: <unknown>",
                "[ERROR servo_constellation] Pipeline failed in hard-fail mode.  Crashing!",
            ],
        )
        self.assertNotIn("more than five seconds after the end", json.dumps(self.kept))

    def test_a_panic_of_the_panic_hook_and_a_refusal_are_kept_once_each(self) -> None:
        # Neither "panicked at" nor "internal error" is in this panic's line: before issue #456 it was dropped.
        self.assertEqual(self.data(None).count(PANIC), 1)
        self.assertEqual(self.data(None).count(REFUSED), 1)
        self.assertEqual(self.data("/b.html").count(PANIC), 0)

    def test_the_end_of_a_test_names_its_servoshell(self) -> None:
        ends = {entry["test"]: entry.get("process") for entry in self.kept if entry["action"] == "test_end"}
        self.assertEqual(ends, {"/a.html": "100", "/b.html": "100", "/c.html": "200", "/d.html": "200"})

    def test_a_long_output_keeps_its_first_and_last_lines_and_says_how_many_are_left_out(self) -> None:
        lines = self.data("/d.html")
        self.assertEqual(len(lines), slice_filter.FIRST_LINES + slice_filter.LAST_LINES)
        self.assertEqual(lines[0], "line 0")
        self.assertEqual(lines[slice_filter.FIRST_LINES - 1], "line 399")
        self.assertEqual(lines[slice_filter.FIRST_LINES], "line 500")
        self.assertEqual(lines[-1], "line 599")
        cuts = [entry for entry in self.kept if entry["action"] == "process_output_cut"]
        self.assertEqual([(cut["test"], cut["lines"]) for cut in cuts], [("/d.html", 100)])

    def test_the_digest_and_the_comparison_count_the_panic(self) -> None:
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            wpt_digest.main([self.log])
        digest = os.path.join(self.directory.name, "run.digest")
        with open(digest, "w", encoding="utf-8") as out:
            out.write(printed.getvalue())
        self.assertEqual(printed.getvalue().count("Option::unwrap"), 1)
        self.assertEqual(
            dict(wpt_mode_diff.panics(digest)),
            {"components/script/dom/node.rs (thread Script#N)": 1},
        )

    def test_the_lockdown_tool_prints_the_dying_output_in_the_order_it_was_written(self) -> None:
        dying = os.path.join(self.directory.name, "dying.txt")
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            wpt_lockdown.main([self.log], None, dying)
        self.assertIn("refused calls: 1, in 1 tests; 0 with no test running", printed.getvalue())
        # A panic is not a line of the lockdown.
        self.assertNotIn("other preck-lockdown line", printed.getvalue())
        with open(dying, encoding="utf-8") as file:
            text = file.read()
        crashed, timed_out = text.split("== /d.html")
        self.assertTrue(crashed.startswith("== /b.html: CRASH after 100 ms (servoshell 100); 6 lines\n"), crashed)
        written = [line.split(" ms  ", 1)[1] for line in crashed.splitlines()[1:]]
        self.assertEqual(
            written,
            [
                "before the panic",
                PANIC,
                REFUSED,
                "   0: <unknown>",
                "   1: <unknown>",
                "[ERROR servo_constellation] Pipeline failed in hard-fail mode.  Crashing!",
            ],
        )
        self.assertIn("    +10 ms  before the panic\n", crashed)
        self.assertTrue(
            timed_out.startswith(": TIMEOUT after 10000 ms (servoshell 200); 500 lines, 100 more left out\n")
        )
        self.assertIn("    ... 100 lines left out ...\n", timed_out)


if __name__ == "__main__":
    unittest.main()
