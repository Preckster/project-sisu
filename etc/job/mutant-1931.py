# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import os
import subprocess
from pathlib import Path

FILE = Path("components/webgl/webgl_thread.rs")
OUT = Path(os.environ["JOB_RESULTS"])
OLD = "self.contexts.get(&context_id).filter(|data| !data.failed) else {"
NEW = "self.contexts.get(&context_id) else {"


def run(name, *filters):
    log = OUT / f"{name}.log"
    with log.open("w") as out:
        code = subprocess.call(["./mach", "test-unit", "-p", "servo-webgl", *filters], stdout=out, stderr=out)
    print(name, "exit", code, flush=True)
    return code


original = FILE.read_text()
if run("baseline") == 0:
    if original.count(OLD) != 1:
        print("DOES NOT APPLY", original.count(OLD), flush=True)
    else:
        FILE.write_text(original.replace(OLD, NEW))
        run("translate-unfiltered", "a_context_whose_swap_failed")
        FILE.write_text(original)
