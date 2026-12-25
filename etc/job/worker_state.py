# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""The tests of the answer to a service worker's state update, and a mutant for each."""

import os
import pathlib
import subprocess

ST = pathlib.Path("components/script/event_loop/script_thread.rs")
UNIT = "cargo test --locked -p script_tests service_worker::"
ENGINE = "cargo test --locked -p servo --test private_pages test_service_worker_install"
# The tests draw in software, as `./mach test-unit` has it.
os.environ["LIBGL_ALWAYS_SOFTWARE"] = "1"
RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])


def run(name, command):
    print(f"=== {name}: {command}", flush=True)
    code = subprocess.call(f"timeout 3600 {command}", shell=True)
    print(f"=== {name}: exit {code}", flush=True)
    with (RESULTS / "summary.md").open("a") as summary:
        summary.write(f"- {name}: exit {code}\n")


def mutant(name, old, new, command):
    original = ST.read_text()
    assert original.count(old) == 1, (name, original.count(old))
    ST.write_text(original.replace(old, new))
    assert new in ST.read_text()
    try:
        run(name, command)
    finally:
        ST.write_text(original)


run("unit", UNIT)
run("engine", ENGINE)
# A page without a global is not answered for, as before.
mutant(
    "mutant-no-answer",
    "        let Some(global) = global.filter(",
    "        if global.is_none() {\n            return;\n        }\n        let Some(global) = global.filter(",
    ENGINE,
)
# Any document takes the state, whatever its origin.
mutant(
    "mutant-any-document",
    "    document == Some(worker)\n",
    "    let _ = worker;\n    document.is_some()\n",
    UNIT,
)
