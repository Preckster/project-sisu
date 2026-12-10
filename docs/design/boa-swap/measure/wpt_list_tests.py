# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Prints the ids of the web platform tests that `./mach test-wpt` would run.

Usage, from the root of a checkout, with the Python that `mach` made:

    .venv/bin/python docs/design/boa-swap/measure/wpt_list_tests.py [options of test-wpt]

`mach test-wpt` has no way to list tests: it calls the runner's `run_tests`
and not the runner's own `main`, which has `--list-tests`. This script does
the same set-up as `mach test-wpt` (the same defaults, the same
`tests/wpt/include.ini`) and swaps the final call for the runner's listing.
Test ids start with a slash; everything else it prints is progress.

To list only reference tests, add `--test-types=reftest --no-default-test-types`.
"""

import os
import sys

ROOT = os.getcwd()
sys.path.insert(0, os.path.join(ROOT, "python"))
# The runner's Servo product imports `tools.serve`; `mach` finds it, a bare
# interpreter needs the directory that holds the `tools` package.
sys.path.append(os.path.join(ROOT, "tests", "wpt", "tests"))

import wpt  # noqa: E402
import wpt.run  # noqa: E402
from wptrunner import wptrunner  # noqa: E402

wptrunner.run_tests = wptrunner.list_tests

kwargs = vars(wpt.create_parser().parse_args(sys.argv[1:]))
for name in ("multiprocess", "update_expectations"):
    kwargs.pop(name, None)
sys.exit(wpt.run.run_tests("target/debug/servoshell", False, **kwargs))
