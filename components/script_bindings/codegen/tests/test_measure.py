# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Tests of the script that counts the generator's output (`docs/design/boa-swap/measure/generator_output.py`).

Milestone 3's check (issue 23, `docs/design/boa-swap/milestone-3-check.md`) puts the size of the Boa back end's
output beside SpiderMonkey's, and both come from that script. These tests check that `--engine` really changes the
back end that is counted: a run for Boa must count Boa's classes, and a run for SpiderMonkey must not.
"""

import os
import re
import subprocess
import sys
import tempfile
import unittest
from functools import cache

from harness import SCRIPT_BINDINGS

SCRIPT = os.path.join(SCRIPT_BINDINGS, "..", "..", "docs", "design", "boa-swap", "measure", "generator_output.py")


@cache
def count(engine: str) -> str:
    """What `generator_output.py` prints for a back end, on the 589 files and without Stylo's properties."""
    with tempfile.TemporaryDirectory() as directory:
        css_properties = os.path.join(directory, "css-properties.json")
        with open(css_properties, "w", encoding="utf-8") as file:
            file.write("{}")
        environment = dict(os.environ, PYTHONHASHSEED="0", PYTHONDONTWRITEBYTECODE="1", TMPDIR=directory)
        result = subprocess.run(
            [sys.executable, SCRIPT, SCRIPT_BINDINGS, css_properties, "--engine", engine],
            env=environment,
            capture_output=True,
            text=True,
            check=False,
        )
    if result.returncode != 0:
        raise AssertionError(f"generator_output.py --engine {engine} failed:\n{result.stdout}{result.stderr}")
    return result.stdout


def total(printed: str) -> int:
    match = re.search(r"^\s*(\d+)  total$", printed, re.MULTILINE)
    assert match is not None, printed
    return int(match.group(1))


class GeneratorOutputTests(unittest.TestCase):
    def test_each_run_says_which_back_end_it_counted(self) -> None:
        self.assertTrue(count("spidermonkey").startswith("Back end: spidermonkey\n"))
        self.assertTrue(count("boa").startswith("Back end: boa\n"))

    def test_the_classes_counted_are_those_of_the_back_end(self) -> None:
        spidermonkey, boa = count("spidermonkey"), count("boa")
        # SpiderMonkey's JIT tables have no counterpart on Boa, and the Boa back end's own classes (`boa.py`) have
        # none on SpiderMonkey. A run that counted the wrong back end, or did not count `boa.py`, shows it here.
        self.assertRegex(spidermonkey, r"\d+\s+\d+\.\d%\s+\d+  CGMemberJITInfo\n")
        self.assertNotRegex(boa, r"CGMemberJITInfo")
        self.assertRegex(boa, r"\d+\s+\d+\.\d%\s+\d+  CGBoaMembers\n")
        self.assertRegex(boa, r"\d+\s+\d+\.\d%\s+\d+  CGBoaCreateInterfaceObjects\n")
        self.assertNotRegex(spidermonkey, r"CGBoa")

    def test_the_output_of_boa_is_smaller_than_spidermonkeys(self) -> None:
        spidermonkey, boa = total(count("spidermonkey")), total(count("boa"))
        self.assertGreater(boa, 100_000)
        self.assertLess(boa, spidermonkey)


if __name__ == "__main__":
    unittest.main()
