#!/usr/bin/env python3
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Take one rule out and see a test fail (part of the work on issue 607).
import pathlib
import subprocess

file = pathlib.Path("preck/shell/src/app/private.rs")
line = "            Message::Command(_) |\n"
before = file.read_text()
assert before.count(line) == 1
file.write_text(before.replace(line, ""))
done = subprocess.run(
    ["cargo", "test", "--locked", "-p", "preck-shell", "--lib", "--", "private"],
    capture_output=True,
    text=True,
)
file.write_text(before)
print(done.stdout[-4000:], done.stderr[-4000:])
caught = done.returncode != 0 and "Enter went to the address" in done.stdout
print("enter-gets-past:", "caught" if caught else "NOT caught")
raise SystemExit(0 if caught else 1)
