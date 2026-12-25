# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import os
import pathlib
import subprocess

# GitHub sets JOB_RESULTS, the other machine OUT.
OUT = pathlib.Path(os.environ.get("JOB_RESULTS") or os.environ["OUT"])
THREAD = "components/script/event_loop/script_thread.rs"
MUTANTS = {
    "2-window-hosts": (
        "components/script/dom/document/document_event_handler.rs",
        ".inherited_upgrade_insecure_navigations_set\n                .into_iter()",
        ".inherited_upgrade_insecure_navigations_set\n                .into_iter()\n                .take(0)",
    ),
    "3-tab-keeps-hosts": (
        "components/constellation/constellation.rs",
        "upgrade_insecure_navigations_set: load_data\n                    .inherited_upgrade_insecure_navigations_set\n                    .clone(),",
        "upgrade_insecure_navigations_set: HashSet::new(),",
    ),
    "7-no-kind-check": (
        "components/constellation/constellation.rs",
        "if link.private == is_private &&",
        "if true &&",
    ),
    "6-top-level-inherits": (THREAD, ".filter(|_| incomplete.parent_info.is_some()),", ","),
}


def test(name, args, log):
    with open(OUT / log, "a") as file:
        code = subprocess.call(
            ["timeout", "3600", "cargo", "test", "--locked", *args], stdout=file, stderr=file
        )
    with open(OUT / "summary.txt", "a") as file:
        file.write(f"{name} {' '.join(args)}: {code}\n")


for name, mutant in [("0-none", (THREAD, "", "")), *MUTANTS.items()]:
    path, old, new = mutant
    original = pathlib.Path(path).read_text()
    if old:
        assert original.count(old) == 1, name
        pathlib.Path(path).write_text(original.replace(old, new))
    try:
        for which in ("in", "private_in", "other_kind_in"):
            for processes in ("one_process", "several_processes"):
                args = ["-p", "servo", "--test", "multiprocess", "--", f"test_link_upgrade_{which}_{processes}"]
                test(name, args, f"{name}.log")
    finally:
        pathlib.Path(path).write_text(original)
