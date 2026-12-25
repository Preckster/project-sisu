# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Run the test of `lastModified` (issue #1602) as it is, then with one rule taken out at a time."""

import os
import pathlib
import subprocess

FILE = "components/script/dom/file/file.rs"
KEY = "components/script/dom/indexeddb/key.rs"
MUTANTS = {
    "as-it-is": None,
    "no-time-clip": (KEY, "milliseconds.abs() <= 8.64e15", "milliseconds.abs() <= f64::MAX"),
    "sign-lost": (FILE, "Err(before) => -milliseconds(", "Err(before) => milliseconds("),
    "clone-loses-date": (FILE, "Some(serialized.modified),", "None,"),
    "as-on-dev": "dev",
}

results = pathlib.Path(os.environ["JOB_RESULTS"])
environment = dict(os.environ, RUSTFLAGS="-D warnings", LANG="en-US")
lines = ["| Mutant | Test |", "| --- | --- |"]
for name, mutant in MUTANTS.items():
    if mutant == "dev":
        subprocess.run(["git", "fetch", "--depth", "1", "origin", "be25d36de6"], check=False)
        subprocess.run(["git", "checkout", "FETCH_HEAD", "--", FILE, KEY,
                        "components/script/dom/form/formdata.rs"], check=True)
    elif mutant:
        path, old, new = mutant
        source = pathlib.Path(path).read_text()
        assert source.count(old) == 1, name
        pathlib.Path(path).write_text(source.replace(old, new))
    log = results / f"{name}.log"
    with log.open("w") as out:
        code = subprocess.run(
            ["./mach", "test-unit", "-p", "servo", "--", "--test", "multiprocess", "file_dates"],
            env=environment, stdout=out, stderr=subprocess.STDOUT,
        ).returncode
    tail = log.read_text(errors="replace").splitlines()[-60:]
    print(f"== {name}: exit {code}", *tail, sep="\n", flush=True)
    lines.append(f"| {name} | {'passes' if code == 0 else f'fails ({code})'} |")
    (results / "summary.md").write_text("\n".join(lines) + "\n")
    subprocess.run(["git", "checkout", "HEAD", "--", FILE, KEY, "components/script/dom/form/formdata.rs"], check=True)
