#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""docs/measurements/process-split/hang.py on Windows, with the stacks taken by cdb (issue #1268).

Usage: windows_hang.py OUT_DIR POSITION ROUNDS
"""

import subprocess
import sys
from pathlib import Path

sys.path.insert(0, "docs/measurements/process-split")

import hang  # noqa: E402
import measure  # noqa: E402


def stacks(browser: measure.Browser, path: Path) -> None:
    # One folder for each hang: etc/ci/hang_stacks.ps1 names its files by process id.
    folder = path.with_suffix("")
    for pid in measure.windows_children(browser.process.pid):
        command = ["pwsh", "-NoProfile", "-File", "etc/ci/hang_stacks.ps1"]
        command += ["-ProcessId", str(pid), "-Folder", str(folder)]
        try:
            subprocess.run(command, check=False, timeout=600)
        except subprocess.TimeoutExpired:
            print(f"no stacks of {pid}: the debugger did not end", flush=True)


measure.linux_children = measure.windows_children
hang.stacks = lambda browser, path: None
hang.LOAD_MS = 60000
hang.main()
