# Copyright (c) Preck.Dev

"""One more mutant of issue #1313: a page ended by a cut of ties keeps the first load's headers."""

import os
import subprocess

ENGINE = "components/constellation/constellation.rs"
OLD = """        for pipeline_id in left_pages {
            let Some(load_data) = self.load_data_to_load_again(pipeline_id) else {"""
NEW = """        for pipeline_id in left_pages {
            let Some(load_data) = self.refresh_load_data(pipeline_id) else {"""

results = os.environ["JOB_RESULTS"]
original = open(ENGINE, encoding="utf-8").read()
assert original.count(OLD) == 1, original.count(OLD)
lines = []
for name, text in (("baseline", original), ("cut-first-load", original.replace(OLD, NEW))):
    with open(ENGINE, "w", encoding="utf-8") as out:
        out.write(text)
    assert open(ENGINE, encoding="utf-8").read() == text
    log = os.path.join(results, name + ".log")
    with open(log, "w") as out:
        code = subprocess.call(
            ["./mach", "test-unit", "--nextest-profile", "ci", "-p", "servo"]
            + ["page_left_for_another_site"],
            stdout=out,
            stderr=subprocess.STDOUT,
        )
    output = open(log, errors="replace").read()
    shown = [
        line.strip()
        for line in output.splitlines()
        if line.strip().startswith(("PASS", "FAIL", "TIMEOUT", "error")) or "tests run:" in line
    ]
    lines.append(f"## {name}: exit {code}\n" + "\n".join(shown) + "\n")
    print(lines[-1], flush=True)
    with open(os.path.join(results, "summary.md"), "w") as out:
        out.write("\n".join(lines))
with open(ENGINE, "w", encoding="utf-8") as out:
    out.write(original)
