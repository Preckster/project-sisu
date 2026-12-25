# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import os
import subprocess

PAINT = "components/shared/paint/rendering_context.rs"
DRAWING = "preck/shell/src/drawing.rs"
PAINT_TEST = ["cargo", "test", "-p", "servo-paint-api", "--lib", "--", "mesa_is_asked", "a_card_that_answers"]
SHELL_TEST = [
    "cargo", "test", "-p", "preck-shell", "--no-default-features", "--lib", "--",
    "the_software_renderer_is_asked_for",
]
MUTANTS = [
    ("baseline-paint", PAINT, None, None, PAINT_TEST),
    ("baseline-shell", DRAWING, None, None, SHELL_TEST),
    ("card-accepted", PAINT, "if !on_mesa || is_software_renderer(renderer)", "if true", PAINT_TEST),
    ("no-variable", PAINT, 'vec![("LIBGL_ALWAYS_SOFTWARE", "1")]', "Vec::new()", PAINT_TEST),
    ("never-asks", DRAWING, "    ask_for_software();\n", "", SHELL_TEST),
    ("card-not-tried", DRAWING, "if card_asked && card_starts()", "if card_asked", SHELL_TEST),
]

summary = []
for name, path, old, new, command in MUTANTS:
    original = open(path).read()
    if old is not None:
        assert original.count(old) == 1, name
        open(path, "w").write(original.replace(old, new))
    run = subprocess.run(command, capture_output=True, text=True)
    open(path, "w").write(original)
    lines = (run.stdout + run.stderr).splitlines()
    shown = [line for line in lines if line.startswith(("test ", "error", "running "))]
    print(f"== {name}: exit {run.returncode}", *shown[-20:], sep="\n", flush=True)
    summary.append(f"- {name}: exit {run.returncode}")

with open(os.path.join(os.environ["JOB_RESULTS"], "summary.md"), "w") as out:
    out.write("\n".join(summary) + "\n")
